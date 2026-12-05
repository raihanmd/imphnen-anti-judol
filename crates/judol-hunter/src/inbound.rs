//! inbound: receives Resend receiving-webhook POSTs, extracts ticket refs,
//! stores them into ref_ledger keyed by the seed found in the subject/body.

use rusqlite::Connection;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;

/// Naïve match of Sent-ledger subjects: "…<seed-domain> (cluster…)"
fn seed_from_subject(subj: &str) -> Option<String> {
    let re = regex::Regex::new(r"(?:site|situs)[:\s]+([a-z0-9.-]+\.[a-z]{2,12})").ok()?;
    re.captures(&subj.to_ascii_lowercase()).and_then(|c| c.get(1)).map(|m| m.as_str().to_string())
}

fn handle(db_path: &Path, body: &str) -> String {
    let v: serde_json::Value = serde_json::from_str(body).unwrap_or(serde_json::Value::Null);
    let subject = v.pointer("/subject").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let from = v.pointer("/from").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let text = v.pointer("/text").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let full = format!("{subject} {text}");
    let ticket = crate::abuse_send::extract_ticket_ref(&full);
    let seed = seed_from_subject(&subject).or_else(|| seed_from_subject(&text));

    let mut out = serde_json::json!({"ok": true});
    if let (Some(seed), Some(ticket)) = (&seed, &ticket) {
        let Ok(conn) = Connection::open(db_path) else { return out.to_string() };
        conn.execute_batch("CREATE TABLE IF NOT EXISTS ref_ledger (seed TEXT, ref_id TEXT, channel TEXT, ts INTEGER DEFAULT 0);").ok();
        let _ = conn.execute(
            "INSERT INTO ref_ledger (seed, ref_id, channel, ts) VALUES (?1, ?2, 'inbound', strftime('%s','now'))",
            rusqlite::params![seed, ticket],
        );
        out["captured"] = serde_json::json!({"seed": seed, "ticket": ticket});
    }
    out.to_string()
}

pub fn listen(db_path: &Path, addr: &str) {
    let listener = TcpListener::bind(addr).expect("bind");
    for stream in listener.incoming() {
        let mut stream = match stream { Ok(s) => s, Err(_) => continue };
        let mut buf = vec![0u8; 65536];
        let n = stream.read(&mut buf).unwrap_or(0);
        let req = String::from_utf8_lossy(&buf[..n]);
        let body = req.split("\r\n\r\n").nth(1).unwrap_or("{}");
        let resp_body = handle(db_path, body);
        let http = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            resp_body.len(), resp_body
        );
        let _ = stream.write_all(http.as_bytes());
        let _ = stream.flush();
    }
}
