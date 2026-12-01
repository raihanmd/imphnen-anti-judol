//! Hunt: SearXNG metadata miner. Deterministic part of Path B — turns search
//! results into `url<TAB>source` candidate lines (probe-ready). Query orbiting
//! creativity stays with the agent; this module only harvests faithfully.

use crate::canon;
use regex::Regex;
use serde_json::Value;
use std::collections::HashSet;
use std::io::{BufWriter, Write};
use std::sync::OnceLock;
use std::time::Duration;

/// Mega-platforms/CDNs that pollute snippet mining without ever being judol.
const PLATFORM_DENYLIST: &[&str] = &[
    "google.com", "youtube.com", "facebook.com", "tiktok.com", "instagram.com",
    "twitter.com", "x.com", "reddit.com", "quora.com", "wikipedia.org",
    "amazon.com", "medium.com", "linkedin.com", "pinterest.com", "apple.com",
    "microsoft.com", "whatsapp.com", "telegram.org", "t.me", "discord.com",
    "github.com", "stackoverflow.com", "wordpress.com", "gravatar.com",
    "wp.com", "cloudflare.com", "googleapis.com", "gstatic.com",
    "jsdelivr.net", "fontawesome.com", "schema.org", "w3.org", "ampproject.org",
    "googletagmanager.com", "google-analytics.com", "doubleclick.net",
    "facebook.net", "bing.com", "yandex.ru", "searx.me", "searxng.org",
    " Mozilla", // never matches a token; keeps list comma-safe
];

const FILE_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "svg", "css", "js", "webp", "pdf", "woff",
    "woff2", "ico", "mp4", "mp3", "webm", "json", "xml", "rss",
];

fn dom_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,24}\b").unwrap()
    })
}

/// Percent-encode a query string for URL use (space -> '+').
fn urlenc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn is_noise_token(t: &str) -> bool {
    if t.len() < 4 || !t.contains('.') {
        return true;
    }
    let tld = t.rsplit('.').next().unwrap_or("");
    if FILE_EXTS.contains(&tld) {
        return true;
    }
    PLATFORM_DENYLIST.iter().any(|p| t == *p || t.ends_with(&format!(".{p}")))
}

/// Harvest domain-looking tokens from free text (title/snippet).
pub fn snippet_domains(text: &str, out: &mut HashSet<String>) {
    let lower = text.to_ascii_lowercase();
    for m in dom_re().find_iter(&lower) {
        let tok = m.as_str().trim_end_matches('.');
        if !is_noise_token(tok) {
            out.insert(tok.to_string());
        }
    }
}

fn result_field<'a>(r: &'a Value, key: &str) -> &'a str {
    r.get(key).and_then(|v| v.as_str()).unwrap_or("")
}

pub struct HuntSummary {
    pub queries: usize,
    pub results_seen: usize,
    pub candidates: usize,
}

/// Run queries against SearXNG; print `candidate<TAB>source` lines to stdout.
pub async fn run(
    queries: Vec<String>,
    pages: usize,
    language: &str,
    delay_ms: u64,
) -> Result<HuntSummary, String> {
    let base = std::env::var("SEARXNG_URL")
        .map_err(|_| "SEARXNG_URL unset".to_string())?;
    let base = base.trim_end_matches('/').to_string();

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36")
        .build()
        .map_err(|e| e.to_string())?;

    let stdout = std::io::stdout();
    let mut w = BufWriter::new(stdout.lock());
    let mut emitted: HashSet<String> = HashSet::new();
    let mut results_seen = 0usize;
    let mut candidates = 0usize;

    for q in &queries {
        for page in 1..=pages {
            let url = format!(
                "{base}/search?q={}&format=json&pageno={page}&language={language}&safesearch=0",
                urlenc(q)
            );
            let resp = match client.get(&url).send().await {
                Ok(r) => r,
                Err(e) => return Err(format!("fetch [{q} p{page}]: {e}")),
            };
            let status = resp.status();
            let body: Value = match resp.json().await {
                Ok(v) => v,
                Err(e) => return Err(format!("json [{q} p{page}] status {status}: {e}")),
            };
            if !status.is_success() {
                return Err(format!("searxng status {status} [{q} p{page}]: {body}"));
            }

            let rs = body.get("results").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            for r in &rs {
                results_seen += 1;
                let engine = result_field(r, "engine");
                let engine = if engine.is_empty() {
                    r.get("engines")
                        .and_then(|e| e.as_array())
                        .and_then(|a| a.first())
                        .and_then(|s| s.as_str())
                        .unwrap_or("?")
                } else {
                    engine
                };
                let title = result_field(r, "title");
                let content = result_field(r, "content");
                let rurl = result_field(r, "url");

                let mut ann = |cand: &str, kind: &str| -> bool {
                    let key = canon::canonical(cand).unwrap_or_default();
                    if key.is_empty() || emitted.contains(&key) {
                        return false;
                    }
                    emitted.insert(key);
                    let _ = writeln!(
                        w,
                        "{}\tsearxng-{kind}:{engine}:{}",
                        cand.trim(),
                        q.replace('\t', " ")
                    );
                    candidates += 1;
                    true
                };

                // Candidate 1: the result URL itself (full form; probe canon-izes)
                if !rurl.is_empty() {
                    ann(rurl, "serp");
                }
                // Candidates 2..n: naked domains leaked inside title/snippet
                let mut toks: HashSet<String> = HashSet::new();
                snippet_domains(title, &mut toks);
                snippet_domains(content, &mut toks);
                // A token equal to the result host is already covered by candidate 1
                for t in toks {
                    ann(&format!("https://{t}/"), "snippet");
                }
            }
            let _ = w.flush();
        }
        eprintln!(
            "hunt[{q}]: cumulative {candidates} candidates from {results_seen} results"
        );
        if delay_ms > 0 && q != queries.last().unwrap() {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }
    }

    Ok(HuntSummary { queries: queries.len(), results_seen, candidates })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mines_domains_not_platforms_nor_files() {
        let mut out = HashSet::new();
        snippet_domains(
            "Daftar sekarang di RUPIAH-TOTO88.com atau bandarslot777.vip review by quora.com",
            &mut out,
        );
        assert!(out.contains("rupiah-toto88.com"));
        assert!(out.contains("bandarslot777.vip"));
        assert!(!out.contains("quora.com"));

        let mut out2 = HashSet::new();
        snippet_domains("logo banner.png lihat gambar.jpg di halaman", &mut out2);
        assert!(!out2.contains("logo"), "{out2:?}");
        assert!(!out2.contains("banner"), "{out2:?}");
    }

    #[test]
    fn encoder_basic() {
        assert_eq!(urlenc("slot gacor 2026"), "slot+gacor+2026");
        assert_eq!(urlenc("a&b=c"), "a%26b%3Dc");
    }
}
