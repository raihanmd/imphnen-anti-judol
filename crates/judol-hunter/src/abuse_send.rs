//! abuse-send: transmit staged .eml complaints via Resend HTTP API.
//! Uses RESEND_API_KEY + RESEND_FROM from env. Converts .eml (multipart,
//! base64 attachments) into Resend JSON (attachments as base64 blocks).
//! Captures the returned email id as the preliminary ACT_TICKET ref
//! (final ticket-number comes from the provider reply).

use crate::abuse;
use serde_json::{json, Value};

fn api_key() -> Result<String, String> {
    std::env::var("RESEND_API_KEY").map_err(|_| "RESEND_API_KEY unset".into())
}

fn from_hdr() -> Result<String, String> {
    std::env::var("RESEND_FROM").map_err(|_| "RESEND_FROM unset".into())
}

/// Minimal parse of a staged .eml: To:, Subject:, text-part, attachments
/// (Content-Type image/* base64 blocks). Enough for our own composer output.
struct EmlParts {
    to: String,
    subject: String,
    text: String,
    attachments: Vec<(String, Vec<u8>)>, // (filename, bytes)
}

fn parse_eml(raw: &str) -> EmlParts {
    let mut p = EmlParts { to: String::new(), subject: String::new(), text: String::new(), attachments: vec![] };
    let raw = raw.replace("\r\n", "\n"); // ponytail: LF-normalize only; MIME quirks beyond plain text parts → switch to `mailparse` crate
    // headers until first blank line
    let (heads, rest) = raw.split_once("\n\n").unwrap_or((raw.as_str(), ""));
    for line in heads.lines() {
        let l = line.trim();
        if let Some(v) = l.strip_prefix("To:") {
            let v = v.trim();
            // extract address inside <>
            p.to = v
                .rsplit('<')
                .next()
                .unwrap_or(v)
                .trim_end_matches('>')
                .trim()
                .to_string();
        } else if let Some(v) = l.strip_prefix("Subject:") {
            p.subject = v.trim().to_string();
        }
    }
    // split parts on boundary
    let boundary = heads
        .lines()
        .find_map(|l| l.split("boundary=\"").nth(1).map(|b| b.trim_end_matches('"').to_string()))
        .unwrap_or_default();
    if boundary.is_empty() {
        p.text = rest.to_string();
        return p;
    }
    for part in rest.split(&format!("--{boundary}")) {
        let part = part.trim_start_matches("\n");
        if part.is_empty() || part.starts_with("--") {
            continue;
        }
        let is_attachment = part.contains("Content-Disposition: attachment");
        if is_attachment {
            let fname = part
                .lines()
                .find_map(|l| l.split("filename=\"").nth(1).map(|f| f.trim_end_matches('"').to_string()))
                .unwrap_or_else(|| "attachment.bin".into());
            if let Some((_h, b64)) = part.split_once("\n\n") {
                // base64 decode (RFC 4648 tolerant: strip ws)
                let clean: String = b64.chars().filter(|c| !c.is_whitespace()).collect();
                if let Some(bytes) = b64_decode(&clean) {
                    p.attachments.push((fname, bytes));
                }
            }
        } else if let Some((_h, body)) = part.split_once("\n\n") {
            p.text = body.trim_end().to_string();
        }
    }
    p
}

pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    const REV: fn(char) -> u8 = |c| match c {
        'A'..='Z' => c as u8 - b'A',
        'a'..='z' => c as u8 - b'a' + 26,
        '0'..='9' => c as u8 - b'0' + 52,
        '+' => 62,
        '/' => 63,
        _ => 0,
    };
    let s: Vec<char> = s.chars().filter(|c| *c != '=').collect();
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    for chunk in s.chunks(4) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |acc, (i, c)| acc | ((REV)(*c) as u32) << (18 - 6 * i));
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Some(out)
}

async fn resend_send(to: &str, subject: &str, text: &str, attachments: &[(String, Vec<u8>)]) -> Result<String, String> {
    let client = reqwest::Client::new();
    let mut atts = Vec::new();
    for (fname, bytes) in attachments {
        atts.push(json!({
            "filename": fname,
            "content": crate::abuse::b64_encode_pub(bytes),
        }));
    }
    let payload = json!({
        "from": from_hdr()?,
        "to": [to],
        "subject": subject,
        "text": text,
        "attachments": atts,
    });
    let resp = client
        .post("https://api.resend.com/emails")
        .bearer_auth(api_key()?)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("http: {e}"))?;
    let status = resp.status();
    let body: Value = resp.json().await.map_err(|e| format!("body: {e}"))?;
    if !status.is_success() {
        return Err(format!("resend {status}: {body}"));
    }
    Ok(body
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("no-id")
        .to_string())
}

/// Stage: for every .eml in dir → send → write receipt.
pub async fn run(dir: &str, dry: bool) -> Result<usize, String> {
    let mut sent = 0usize;
    let paths = std::fs::read_dir(dir)
        .map_err(|e| format!("read {dir}: {e}"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "eml").unwrap_or(false))
        .collect::<Vec<_>>();

    for p in paths {
        let raw = std::fs::read_to_string(&p).map_err(|e| e.to_string())?;
        let parts = parse_eml(&raw);
        if parts.to.is_empty() {
            eprintln!("✗ {:?}: no To: header", p);
            continue;
        }
        if dry {
            eprintln!("⊙ dry: {:?} → {} | {}", p.file_name().unwrap_or_default().to_string_lossy(), parts.to, parts.subject);
            sent += 1;
            continue;
        }
        match resend_send(&parts.to, &parts.subject, &parts.text, &parts.attachments).await {
            Ok(id) => {
                sent += 1;
                eprintln!("✓ sent {} → {} (email-id {id})", p.file_name().unwrap_or_default().to_string_lossy(), parts.to);
                // receipt next to eml
                let receipt = p.with_extension("receipt.txt");
                let _ = std::fs::write(&receipt, format!("{}\n{}", id, chrono_now_iso()));
                // abuse.rs ledger: write to companion table via small sql-less csv append
                let ledger = format!("{dir}/sent-ledger.csv");
                let line = format!(
                    "{},{},{},\"{}\"\n",
                    chrono_now_iso(),
                    parts.to,
                    id,
                    parts.subject.replace(',', ";")
                );
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&ledger) {
                    let _ = f.write_all(line.as_bytes());
                }
            }
            Err(e) => eprintln!("✗ {}: {e}", p.file_name().unwrap_or_default().to_string_lossy()),
        }
    }
    Ok(sent)
}

fn chrono_now_iso() -> String {
    // same civil-from-days trick as abuse.rs
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (hh, mm, ss) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dd = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let yy = if mo <= 2 { y + 1 } else { y };
    format!("{yy:04}-{mo:02}-{dd:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// Ticket-id extractor: after provider reply lands (IMAP later), parse
/// common patterns. Stub entry used by report-side tooling.
pub fn extract_ticket_ref(reply_text: &str) -> Option<String> {
    // Strategy 1: look like ticket-id directly: ABC-123 / AB123456 / AB-123-XY
    let strong = regex::Regex::new(r"\b([A-Z]{1,6}-[A-Z0-9]{2,8}(?:-[A-Z0-9]{2,8}){0,2})\b").ok()?;
    if let Some(c) = strong.captures(reply_text) {
        return c.get(1).map(|m| m.as_str().to_string());
    }
    // Strategy 2: keyword + token-with-digit (handles 'ticket 55391')
    let loose = regex::Regex::new(
        r#"(?i)(?:ticket|tiket|case|complaint|aduan|reference)[^A-Za-z0-9]{0,10}([A-Za-z0-9][A-Za-z0-9-]{2,24})"#,
    )
    .ok()?;
    for c in loose.captures_iter(reply_text) {
        if let Some(v) = c.get(1) {
            let v = v.as_str().to_string();
            let lower = v.to_ascii_lowercase();
            let junk = ["the", "has", "been", "created", "your", "and", "with", "for", "was", "is"];
            if v.chars().any(|ch| ch.is_ascii_digit()) && !junk.contains(&lower.as_str()) {
                return Some(v);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_own_composer_output() {
        let cmp = abuse::Complaint {
            team: "T",
            contact_email: "t@e.com",
            seed_domain: "evil-slot.com",
            cluster_size: 2,
            pay_lines: vec!["PAY_BANK BCA 123 a/n X".into()],
            sysreport_lines: vec![],
            attach_paths: vec![],
            report_time_utc: "2026-12-05T10:00:00Z".into(),
        };
        let eml = abuse::render_eml(&cmp, "abuse@namecheap.com");
        let parts = parse_eml(&eml);
        assert_eq!(parts.to, "abuse@namecheap.com");
        assert!(parts.subject.contains("evil-slot.com"));
        assert!(parts.text.contains("PAY_BANK BCA 123"));
    }

    #[test]
    fn b64_roundtrip() {
        let orig = b"The quick brown fox jumps over the lazy dog 0123456789".to_vec();
        let enc = crate::abuse::b64_encode_pub(&orig);
        let dec = b64_decode(&enc).unwrap();
        assert_eq!(dec, orig);
    }

    #[test]
    fn ticket_patterns() {
        assert_eq!(extract_ticket_ref("Your ticket #: HS-2291-XYZ has been created").as_deref(), Some("HS-2291-XYZ"));
        assert_eq!(extract_ticket_ref("Case reference: NC-77120 created").as_deref(), Some("NC-77120"));
        assert!(extract_ticket_ref("nothing here").is_none());
    }
}
