//! L2 verifier: OpenAI-compatible /chat/completions for the doubt zone.
//! Env: JUDOL_LLM_BASE_URL (may be bare host or full /v1), JUDOL_LLM_API_KEY, JUDOL_LLM_MODEL.

use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

fn build_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(45))
        .build()
        .expect("llm client")
}

fn api_url(base: &str) -> String {
    let b = base.trim_end_matches('/');
    if b.ends_with("/chat/completions") {
        b.to_string()
    } else if b.ends_with("/v1") {
        format!("{b}/chat/completions")
    } else {
        format!("{b}/v1/chat/completions")
    }
}

fn extract_json_object(s: &str) -> Option<Value> {
    let trimmed = s.trim();
    if let (Some(start), Some(end)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if let Ok(v) = serde_json::from_str::<Value>(&trimmed[start..=end]) {
            return Some(v);
        }
    }
    // tolerant fallback: "verdict":"judol" / verdict: judol / verdict=judol
    // appearing anywhere in a chatty reply (rule-broken LLM responses).
    let re = regex::Regex::new(
        r#"(?i)verdict\s*[:=]\s*[\\"\`]*(judol|bukan|ref)"#,
    )
    .ok()?;
    let caps = re.captures(trimmed)?;
    let verdict = caps.get(1)?.as_str().to_ascii_lowercase();
    if !["judol", "bukan", "ref"].contains(&verdict.as_str()) {
        return None;
    }
    let conf_re = regex::Regex::new(r#"(?i)(?:confidence|conf)\s*[:=]\s*(0?\.\d+|1(?:\.0+)?)"#).ok()?;
    let conf = conf_re
        .captures(trimmed)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<f64>().ok())
        .unwrap_or(0.0);
    let reason = trimmed.chars().take(140).collect::<String>();
    let mut targets: Vec<String> = Vec::new();
    if verdict == "ref" {
        if let Ok(v) = serde_json::from_str::<Value>(&trimmed) {
            if let Some(arr) = v.get("targets").and_then(|t| t.as_array()) {
                for t in arr.iter().filter_map(|x| x.as_str()).take(5) {
                    let t = t.to_ascii_lowercase();
                    if t.contains('.') && !t.is_empty() {
                        targets.push(t);
                    }
                }
            }
        }
    }
    Some(serde_json::json!({"verdict": verdict, "confidence": conf, "reason": reason, "targets": targets}))
}

const SYSTEM_PROMPT: &str = "\
Kamu adalah penilai konten web untuk berantaskan judi online (judol) di Indonesia. \
Diberi kartu konten (host, judul, og:site_name, cuplikan teks, host eksternal). \
Halaman judol sering MENYAMARKAN judul dengan teks ilmiah/berita — fokus pada isi \
badan, promo, host asset, dan sinyal struktural. Jawab HANYA JSON object: \
{\"verdict\":\"judol\"|\"bukan\",\"confidence\":0.0-1.0,\"reason\":\"singkat <=120 char\"}";

fn prompt_for(k: &str, title: &str, og: &str, hosts: &str, text: &str) -> String {
    // Sanitize control chars / null bytes (observed: bbtogel2.com caused LLM 400)
    let clean = |s: &str| -> String {
        s.chars()
            .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
            .take(3000)
            .collect()
    };
    let text_clip: String = clean(text).chars().take(2200).collect();
    format!(
        "HOST: {}\nTITLE: {}\nOG_SITE_NAME: {}\nEXT_HOSTS: {}\nTEXT_SAMPLE:\n{}",
        clean(k),
        clean(title),
        clean(og),
        clean(hosts),
        text_clip
    )
}

async fn ask(client: &reqwest::Client, base: &str, key: &str, model: &str, content: &str) -> Result<Value, String> {
    let payload = json!({
        "model": model,
        "temperature": 0.0,
        "max_tokens": 1500,
        "messages": [
            {"role": "system", "content": SYSTEM_PROMPT},
            {"role": "user", "content": content}
        ]
    });
    let resp = client
        .post(api_url(base))
        .bearer_auth(key)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("http: {e}"))?;

    let status = resp.status();
    let body: Value = resp.json().await.map_err(|e| format!("json body: {e}"))?;
    if !status.is_success() {
        return Err(format!("llm status {status}: {}", body));
    }
    let content = body
        .pointer("/choices/0/message/content")
        .and_then(|c| c.as_str())
        .filter(|c| !c.trim().is_empty())
        .or_else(|| {
            body.pointer("/choices/0/message/reasoning_content")
                .and_then(|c| c.as_str())
        })
        .or_else(|| {
            // some backends nest content under tool_calls when tools accidentally triggered
            body.pointer("/choices/0/message/tool_calls/0/function/arguments")
                .and_then(|c| c.as_str())
        })
        .ok_or_else(|| format!("unexpected shape: {}", body))?;
    let parsed = extract_json_object(content).ok_or_else(|| format!("non-json reply: {content:.200}"))?;
    Ok(parsed)
}

pub async fn run(db_path: &Path, limit: usize) -> Result<usize, String> {
    let base = std::env::var("JUDOL_LLM_BASE_URL").map_err(|_| "JUDOL_LLM_BASE_URL unset")?;
    let key = std::env::var("JUDOL_LLM_API_KEY").map_err(|_| "JUDOL_LLM_API_KEY unset")?;
    let model = std::env::var("JUDOL_LLM_MODEL").map_err(|_| "JUDOL_LLM_MODEL unset")?;

    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    let rows: Vec<(String, String, String, String, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT canon, title, og_site_name, ext_hosts, text_sample FROM entries \
                 WHERE verdict='' AND l1_label IN ('doubt','ok') LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let mapped = stmt
            .query_map([limit as i64], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?))
            })
            .map_err(|e| e.to_string())?;
        mapped.filter_map(|x| x.ok()).collect()
    };

    let client = build_client();
    let mut judged = 0usize;
    for (k, title, og, hosts, text) in rows {
        let content = prompt_for(&k, &title, &og, &hosts, &text);
        match ask(&client, &base, &key, &model, &content).await {
            Ok(v) => {
                let verdict = v.get("verdict").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let mut enqueue_targets: Vec<String> = Vec::new();
                let conf = v.get("confidence").and_then(|x| x.as_f64()).unwrap_or(0.0);
                let reason = v.get("reason").and_then(|x| x.as_str()).unwrap_or("").to_string();
                if verdict.is_empty() {
                    eprintln!("!skip {k}: empty verdict ({v})");
                    continue;
                }
                conn.execute(
                    "UPDATE entries SET verdict=?1, verdict_conf=?2, verdict_reason=?3 WHERE canon=?4",
                    rusqlite::params![verdict, conf, reason, k],
                )
                .map_err(|e| e.to_string())?;
                if verdict == "ref" {
                    if let Some(Value::Array(arr)) = v.get("targets") {
                        for t in arr.iter().filter_map(|x| x.as_str()).take(5) {
                            enqueue_targets.push(t.to_string());
                        }
                    }
                    for t in &enqueue_targets {
                        let _ = conn.execute(
                            "INSERT INTO ref_targets (host, referred_by, ts, enqueued) VALUES (?1, ?2, strftime('%s','now'), 0)
                             ON CONFLICT(host) DO NOTHING",
                            rusqlite::params![t, k],
                        );
                    }
                }
                judged += 1;
                eprintln!("verdict[{k}] = {verdict} ({conf:.2}) :: {reason}");
                if !enqueue_targets.is_empty() {
                    eprintln!("  ↳ ref-targets[{k}]: {:?}", enqueue_targets);
                }
            }
            Err(e) => eprintln!("!err [{k}]: {e}"),
        }
    }
    Ok(judged)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fenced_json_reply() {
        let reply = "Sure! ```json\n{\"verdict\":\"judol\",\"confidence\":0.87,\"reason\":\"promo wd\"}\n``` hope this helps";
        let v = extract_json_object(reply).unwrap();
        assert_eq!(v["verdict"], "judol");
    }

    #[test]
    fn api_url_variants() {
        assert_eq!(api_url("https://x.io"), "https://x.io/v1/chat/completions");
        assert_eq!(api_url("https://x.io/v1/"), "https://x.io/v1/chat/completions");
        assert_eq!(api_url("https://x.io/v1/chat/completions"), "https://x.io/v1/chat/completions");
    }
}
