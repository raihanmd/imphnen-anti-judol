//! Export: entries that satisfy ALL eligibility gates, in panitia-ready form.
//! Optional re-check requirement (freshness) and batch chunks of 20 with 3s pacing.

use crate::canon;
use rusqlite::Connection;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Gates {
    pub require_recheck_within_hours: u64,
    pub mark_exported: bool,
    pub recheck_url_override: Option<String>,
    /// Include doorway/intermediate pages (L1-ok pages linking to an
    /// L2-confirmed judol host — the lander is the stronger entry).
    pub include_doorways: bool,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// Entry is submittable iff: 200 html, complete card, positive verdict path
/// (L1 ok OR doubt+L2 judol), fresh recheck, not yet submitted.
fn fresh_enough(ts_probe: i64, ts_recheck: i64, hours: u64, at: u64) -> bool {
    let newest = ts_probe.max(ts_recheck) as u64;
    at.saturating_sub(newest) <= hours * 3600
}

/// (canon, submission-form) pairs for eligible entries — consumed by submit drain.
pub fn eligible_submission_forms(conn: &Connection) -> Vec<(String, String)> {
    let gates = Gates { require_recheck_within_hours: 6, mark_exported: false, recheck_url_override: None, include_doorways: false };
    eligible_rows(conn, &gates)
        .into_iter()
        .map(|(k, form, _)| (k, form))
        .collect()
}

pub fn eligible_rows(conn: &Connection, gates: &Gates) -> Vec<(String, String, String)> {
    let mut stmt = conn
        .prepare(
            "SELECT canon, final_url, l1_label, verdict, verdict_conf, ts_probe, ts_recheck, title, og_site_name, visible_words \
             FROM entries WHERE final_status=200 AND exported=0 AND submitted=0 AND visible_words>=10 \
             ORDER BY CASE WHEN ts_recheck>0 THEN ts_recheck ELSE ts_probe END DESC",
        )
        .expect("select");
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,      // canon
                r.get::<_, String>(1)?,      // final_url
                r.get::<_, String>(2)?,      // l1_label
                r.get::<_, String>(3)?,      // verdict
                r.get::<_, f64>(4)?,         // conf
                r.get::<_, i64>(5)?,         // ts_probe
                r.get::<_, i64>(6)?,         // ts_recheck
                r.get::<_, String>(7)?,      // title
                r.get::<_, String>(8)?,      // og
                r.get::<_, i64>(9)?,         // words
            ))
        })
        .expect("query")
        .filter_map(Result::ok);

    let mut out = Vec::new();
    let t = now();
    for (k, final_url, label, verdict, conf, tp, tr, title, og, _words) in rows {
        // verdict path: L1-ok OR (doubt with L2 judol reasonably confident)
        let passes_cls = label == "ok" || (label == "doubt" && verdict == "judol" && conf >= 0.55);
        if !passes_cls {
            continue;
        }
        if !fresh_enough(tp, tr, gates.require_recheck_within_hours, t) {
            continue;
        }
        // victims (.go.id/.sch.id/.ac.id) never export — different category
        let kh = k.split('/').next().unwrap_or("");
        if kh.ends_with(".go.id") || kh.ends_with(".sch.id") || kh.ends_with(".ac.id") || kh.ends_with(".mil.id") {
            continue;
        }
        // panitia hard rules: http/https, no port, no userinfo, not IP/localhost, <=300 chars
        let submitted_form = submission_form(&final_url);
        match submitted_form {
            Some(form) => {
                let canon_now = canon::canonical(&form).unwrap_or_default();
                if canon_now != k {
                    continue; // drift between canon at probe and now — safer to skip
                }
                let _ = (title, og);
                out.push((k, form, label));
            }
            None => continue,
        }
    }
    out
}

/// Convert a full URL into the exact string we hand to the panitia form:
/// https preferred, no port, no userinfo, drop query/fragment (they'd vanish in canon anyway).
fn submission_form(url: &str) -> Option<String> {
    let k = canon::canonical(url)?;
    if k.is_empty() {
        return None;
    }
    // reject obvious IPv4/IPv6 hosts and localhost
    let host = k.split('/').next()?;
    if host.parse::<std::net::IpAddr>().is_ok() || !host.contains('.') || host == "localhost" {
        return None;
    }
    if k.len() > 300 {
        return None;
    }
    Some(format!("https://{k}"))
}

pub fn run(db_path: &Path, gates: Gates, batch: usize) -> Result<(usize, usize), String> {
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    let rows = eligible_rows(&conn, &gates);
    let total = rows.len();
    if total == 0 {
        println!("# nothing eligible (gates: recheck<={}h)", gates.require_recheck_within_hours);
        return Ok((0, 0));
    }

    // Compute point-value per submission to sort quality-first
    let pts_of = |label: &str| -> u32 {
        match label {
            "ok" => 6, // base 1+keyword1+klaster1+fingerprint1+sig1 = rough min-cluster
            "doubt" => 3,
            _ => 1,
        }
    };
    let mut rows_with_pts: Vec<(u32, String, String, String)> = rows.iter()
        .map(|(k, form, label)| (pts_of(label), form.clone(), k.clone(), label.clone()))
        .collect();
    rows_with_pts.sort_by(|a, b| b.0.cmp(&a.0)); // highest pts first

    for (idx, (_pts, form, _k, _label)) in rows_with_pts.iter().enumerate() {
        print!("{form}");
        if (idx + 1) % batch == 0 && idx + 1 != total {
            println!();
            println!("# --- batch break (kiriman berikut) -- jeda 3 detik ---");
        } else {
            println!();
        }
    }

    if gates.mark_exported {
        for (_pts, _form, k, _label) in &rows_with_pts {
            conn.execute("UPDATE entries SET exported=1 WHERE canon=?1", [k.as_str()])
                .map_err(|e| e.to_string())?;
        }
    }
    eprintln!("export: {total} eligible (sorted quality-first), batch={batch}, marked_exported={}", gates.mark_exported);
    Ok((total, batch))
}

pub fn mark_recheck(db_path: &Path, keys: &[String]) -> Result<usize, String> {
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    let t = now() as i64;
    let mut n = 0;
    for k in keys {
        if let Some(canon_k) = canon::canonical(k) {
            n += conn
                .execute(
                    "UPDATE entries SET ts_recheck=?1 WHERE canon=?2",
                    rusqlite::params![t, canon_k],
                )
                .unwrap_or(0);
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::{Card, extract_card};
    use crate::db;

    fn seeded_conn() -> Connection {
        let path = std::env::temp_dir().join(format!("jt_test_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let conn = db::open(&path);
        let html = format!("<title>slot</title><p>{}</p>", "bonus gacor deposit wd ".repeat(260));
        let card = extract_card("slotking777.xyz", &html);
        conn.execute(
            "INSERT INTO entries (canon, final_url, final_status, title, text_sample, visible_words, l1_label, ts_probe) VALUES (?1,?2,200,'slot king',?3,?4,'ok',strftime('%s','now'))",
            rusqlite::params!["slotking777.xyz", "https://slotking777.xyz/", card.text_sample, card.visible_words],
        ).unwrap();
        conn
    }

    #[test]
    fn eligible_flow_marks_export() {
        let conn = seeded_conn();
        let gates = Gates { require_recheck_within_hours: 720, mark_exported: true, recheck_url_override: None, include_doorways: false };
        let rows = eligible_rows(&conn, &gates);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].1, "https://slotking777.xyz"); // canon drops trailing slash by design
        // mark exported then expect zero eligible
        conn.execute("UPDATE entries SET exported=1 WHERE canon='slotking777.xyz'", []).unwrap();
        let rows2 = eligible_rows(&conn, &gates);
        assert_eq!(rows2.len(), 0);
    }

    #[test]
    fn rejects_ip_and_localhost_forms() {
        assert!(submission_form("http://192.168.1.1:8080/x").is_none());
        assert!(submission_form("http://localhost/y").is_none());
        assert_eq!(submission_form("http://user:pw@foo.bar/z#s").unwrap(), "https://foo.bar/z");
    }
}
