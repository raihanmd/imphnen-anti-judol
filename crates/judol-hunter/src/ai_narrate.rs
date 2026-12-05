//! ai-narrate: LLM-powered narrative augmentation for dossiers.
//!
//! Takes the structured evidence card (from DB) and generates natural-language
//! analytical observations for sections that benefit from prose. The AI is a
//! curator, not a fact-writer — it only interprets data that already exists.
//!
//! Output: `data/dossier/<seed>-narrative.json` — keyed by section, containing
//! narrative paragraphs. `dossier::build()` consumes this file if present.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

const SYSTEM_PROMPT: &str = r#"Kamu adalah analis keamanan digital yang menulis laporan untuk panitia Hackathon-303.
Diberikan evidence-card (JSON berisi data situs yang terverifikasi), tulis observasi
analitis untuk bagian-bagian yang diminta. ATURAN:

1. HANYA interpretasi data yang ada di evidence-card. JANGAN mengarang fakta baru.
2. Bahasa Indonesia formal, lugas, tidak defensif.
3. Setiap paragraf 2-4 kalimat — ringkas dan tajam.
4. Fokus pada POLA yang mungkin luput dari pembaca biasa (misal: "registrasi domain
   yang sangat baru biasanya menandakan fleet-rotation untuk menghindari blokir").
5. Output JSON: {"<section_key>": "<paragraf narasi>", ...}
6. Section keys yang diharapkan: "ringkasan", "klaster_insight", "payment_analysis",
   "closing_observation". Berikan minimal 3, maksimal 4.
7. Jangan mengulang data mentah yang sudah ada di tabel — tulis interpretasi yang
   menambah nilai."#;

pub struct NarrativeRequest<'a> {
    pub canon: &'a str,
    pub title: &'a str,
    pub og: &'a str,
    pub verdict_conf: f64,
    pub source: &'a str,
    pub ext_hosts_json: &'a str,
    pub pay_json: Option<&'a str>,
    pub contacts_json: Option<&'a str>,
    pub cluster_size: usize,
    pub domain_creation_date: Option<&'a str>,
}

pub struct Narrative {
    pub sections: BTreeMap<String, String>,
}

/// Build a compact evidence summary for the LLM to reason about.
fn evidence_digest(req: &NarrativeRequest) -> Value {
    let ext: Vec<String> = serde_json::from_str(req.ext_hosts_json).unwrap_or_default();
    let pay: Option<Value> = req.pay_json.and_then(|s| serde_json::from_str(s).ok());
    let contacts: Option<Value> = req.contacts_json.and_then(|s| serde_json::from_str(s).ok());

    json!({
        "domain": req.canon,
        "title": req.title,
        "og_site_name": req.og,
        "confidence": req.verdict_conf,
        "discovery_source": req.source,
        "ext_hosts_count": ext.len(),
        "ext_hosts_sample": ext.iter().take(10).collect::<Vec<_>>(),
        "payment": pay.as_ref().map(|p| json!({
            "banks": p.get("banks").and_then(|b| b.as_array()).map(|a| a.len()).unwrap_or(0),
            "ewallets": p.get("ewallets").and_then(|b| b.as_array()).map(|a| a.len()).unwrap_or(0),
            "va_prefixes": p.get("va_prefixes").and_then(|b| b.as_array()).map(|a| a.len()).unwrap_or(0),
            "qris_notes": p.get("qris_lines").and_then(|b| b.as_array()).map(|a| a.len()).unwrap_or(0),
        })),
        "contacts": contacts.as_ref().map(|c| json!({
            "whatsapp": c.get("whatsapp").and_then(|b| b.as_array()).map(|a| a.len()).unwrap_or(0),
            "telegram": c.get("telegram").and_then(|b| b.as_array()).map(|a| a.len()).unwrap_or(0),
            "canonical_present": c.get("canonical").and_then(|b| b.as_array()).map(|a| !a.is_empty()).unwrap_or(false),
            "amp_mirror_present": c.get("amphtml").and_then(|b| b.as_array()).map(|a| !a.is_empty()).unwrap_or(false),
            "google_verify_token_present": c.get("google_verification").and_then(|b| b.as_array()).map(|a| !a.is_empty()).unwrap_or(false),
        })),
        "cluster_size_estimate": req.cluster_size,
        "domain_creation_date": req.domain_creation_date,
    })
}

async fn call_llm(client: &reqwest::Client, base: &str, key: &str, model: &str, evidence: &Value) -> Result<Narrative, String> {
    let url = format!("{}/chat/completions", base.trim_end_matches('/'));
    let payload = json!({
        "model": model,
        "temperature": 0.4, // slight creativity but still grounded
        "max_tokens": 1200,
        "messages": [
            {"role": "system", "content": SYSTEM_PROMPT},
            {"role": "user", "content": format!(
                "Evidence-card:\n{}", serde_json::to_string_pretty(evidence).unwrap_or_default()
            )}
        ]
    });
    let resp = client.post(&url)
        .bearer_auth(key)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("llm http: {e}"))?;
    let status = resp.status();
    let body: Value = resp.json().await.map_err(|e| format!("body: {e}"))?;
    if !status.is_success() {
        return Err(format!("llm {status}: {body}"));
    }
    let content = body.pointer("/choices/0/message/content")
        .and_then(|c| c.as_str())
        .ok_or("no content")?;

    // extract JSON from fenced or raw
    let s = content.trim();
    let start = s.find('{').ok_or("no JSON start")?;
    let end = s.rfind('}').ok_or("no JSON end")?;
    let parsed: Value = serde_json::from_str(&s[start..=end]).map_err(|e| format!("parse: {e}"))?;

    let mut sections = BTreeMap::new();
    if let Some(obj) = parsed.as_object() {
        for (k, v) in obj {
            if let Some(txt) = v.as_str() {
                sections.insert(k.clone(), txt.to_string());
            }
        }
    }
    Ok(Narrative { sections })
}

/// Generate narrative file for a seed. Returns path to the narrative.json.
pub async fn generate(
    db_path: &Path,
    canon_key: &str,
    out_dir: &Path,
) -> Result<PathBuf2, String> {
    let conn = rusqlite::Connection::open(db_path).map_err(|e| e.to_string())?;
    let row = conn.query_row(
        "SELECT canon, title, og_site_name, verdict_conf, source, ext_hosts, pay_blob \
         FROM entries WHERE canon=?1 AND final_status=200",
        [canon_key],
        |r| Ok((
            r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?,
            r.get::<_, f64>(3)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
        )),
    ).map_err(|e| format!("seed not found: {e}"))?;

    let (canon, title, og, conf, source, ext_hosts, pay_blob) = row;
    let pay_opt = if pay_blob.is_empty() { None } else { Some(pay_blob.as_str()) };

    // contacts lookup from evidence dir
    let stem = canon.split('/').next().unwrap_or("").replace('.', "_");
    let contacts_path = Path::new("./data/evidence").join(format!("{stem}-contacts.json"));
    let contacts_opt = std::fs::read_to_string(&contacts_path).ok();

    // domain creation date from evidence/dns if available
    let dns_path = Path::new("./data/evidence/dns").join(format!("{stem}_dns_whois.txt"));
    let domain_created = std::fs::read_to_string(&dns_path).ok().and_then(|s| {
        let re = regex::Regex::new(r"(?i)Creation Date:\s*(\S+)").ok()?;
        re.captures(&s).and_then(|c| c.get(1)).map(|m| m.as_str().to_string())
    });

    let req = NarrativeRequest {
        canon: &canon,
        title: &title,
        og: &og,
        verdict_conf: conf,
        source: &source,
        ext_hosts_json: &ext_hosts,
        pay_json: pay_opt,
        contacts_json: contacts_opt.as_deref(),
        cluster_size: 1, // estimated; cluster detection runs separately
        domain_creation_date: domain_created.as_deref(),
    };

    let evidence = evidence_digest(&req);

    let base = std::env::var("JUDOL_LLM_BASE_URL").map_err(|_| "JUDOL_LLM_BASE_URL unset")?;
    let key = std::env::var("JUDOL_LLM_API_KEY").map_err(|_| "JUDOL_LLM_API_KEY unset")?;
    let model = std::env::var("JUDOL_LLM_MODEL").map_err(|_| "JUDOL_LLM_MODEL unset")?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;

    let narrative = call_llm(&client, &base, &key, &model, &evidence).await?;

    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let fp = out_dir.join(format!("{}-narrative.json", stem));
    std::fs::write(&fp, serde_json::to_string_pretty(&narrative.sections).unwrap_or_default())
        .map_err(|e| e.to_string())?;

    Ok(PathBuf2(fp))
}

pub struct PathBuf2(pub std::path::PathBuf);

impl std::fmt::Display for PathBuf2 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.display())
    }
}

/// Load narrative.json if exists, else return None.
pub fn load(out_dir: &Path, canon_key: &str) -> Option<BTreeMap<String, String>> {
    let stem = canon_key.split('/').next().unwrap_or("").replace('.', "_");
    let fp = out_dir.join(format!("{stem}-narrative.json"));
    let s = std::fs::read_to_string(&fp).ok()?;
    let parsed: BTreeMap<String, String> = serde_json::from_str(&s).ok()?;
    Some(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evidence_digest_shape() {
        let req = NarrativeRequest {
            canon: "test.com",
            title: "SLOT GACOR",
            og: "SLOT GACOR",
            verdict_conf: 0.95,
            source: "searxng:test",
            ext_hosts_json: r#"["a.com","b.com"]"#,
            pay_json: None,
            contacts_json: None,
            cluster_size: 3,
            domain_creation_date: Some("2026-11-24"),
        };
        let digest = evidence_digest(&req);
        assert_eq!(digest["domain"], "test.com");
        assert_eq!(digest["ext_hosts_count"], 2);
        assert_eq!(digest["domain_creation_date"], "2026-11-24");
    }

    #[test]
    fn narrative_parse_multi_sections() {
        let raw = r#"{"ringkasan": "a", "klaster_insight": "b", "payment_analysis": "c"}"#;
        let v: Value = serde_json::from_str(raw).unwrap();
        let mut m = BTreeMap::new();
        if let Some(obj) = v.as_object() {
            for (k, v) in obj { m.insert(k.clone(), v.as_str().unwrap_or("").to_string()); }
        }
        assert_eq!(m.len(), 3);
        assert!(m.contains_key("payment_analysis"));
    }
}
