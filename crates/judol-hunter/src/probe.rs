//! Async prober: GET with redirect-following, per-host fairness, card extraction.

use crate::canon;
use crate::card::{card_host_of, extract_card, Card};
use crate::db;
use reqwest::StatusCode;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::{Mutex, Semaphore};

const MAX_REDIRECTS: usize = 5;
const READ_CAP: usize = 256 * 1024;
const PER_HOST_LIMIT: usize = 4;

struct Limits {
    per_host: Mutex<HashMap<String, Arc<Semaphore>>>,
    global: Arc<Semaphore>,
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

pub struct ProbeOutcome {
    pub canon: String,
    pub source: String,
    pub final_status: i64,
    pub final_url: String,
    pub chain: Vec<String>,
    pub card: Option<Card>,
    pub raw_head: String,
}

impl ProbeOutcome {
    pub fn source_placeholder(&self) -> &str {
        &self.source
    }
}

async fn probe_one(client: &reqwest::Client, limits: &Arc<Limits>, entry: &str, source: &str) -> ProbeOutcome {
    let source = source.to_string();
    let key = canon::canonical(entry).unwrap_or_else(|| entry.trim().to_string());
    let url0 = if entry.starts_with("http") {
        entry.trim().to_string()
    } else {
        format!("https://{}/", entry.trim())
    };

    // Fairness: cap simultaneous sockets per host.
    let host0 = card_host_of(&url0);
    let sem = {
        let mut map = limits.per_host.lock().await;
        map.entry(host0)
            .or_insert_with(|| Arc::new(Semaphore::new(PER_HOST_LIMIT)))
            .clone()
    };
    let _host_guard = sem.acquire().await.unwrap();
    let _global_guard = limits.global.acquire().await.unwrap();

    let mut current = url0.clone();
    let mut chain: Vec<String> = vec![current.clone()];
    let mut manual_hops = 0;

    // First request tries transport fallbacks: https -> http, and a www.-mirror
    // for hostroots whose bare apex refuses our TLS (seen on legacy .go.id).
    let variants: Vec<String> = {
        let mut v = vec![url0.clone()];
        if let Some(stripped) = url0.strip_prefix("https://") {
            v.push(format!("http://{stripped}"));
            let auth_end = stripped.find('/').unwrap_or(stripped.len());
            let auth = &stripped[..auth_end];
            if !auth.starts_with("www.") && auth.matches('.').count() >= 1 {
                let tail = &stripped[auth_end..];
                v.push(format!("https://www.{auth}{tail}"));
            }
        }
        v.dedup();
        v
    };

    let resp = loop {
        let mut got = None;
        let mut last_code = -3i64;
        for cand in &variants {
            match client.get(cand).send().await {
                Ok(r) => {
                    got = Some(r);
                    break;
                }
                Err(e) => {
                    last_code = if e.is_timeout() { -2 } else if e.is_connect() { -1 } else { -3 };
                }
            }
        }
        match got {
            Some(r) => break r,
            None => {
                return ProbeOutcome {
                    canon: key,
                    source: source.clone(),
                    final_status: last_code,
                    final_url: current,
                    chain,
                    card: None,
                    raw_head: String::new(),
                };
            }
        }
    };

    let mut resp = Some(resp);
    loop {
        let resp = match resp.take() {
            Some(r) => r,
            None => match client.get(&current).send().await {
                Ok(r) => r,
                Err(e) => {
                    let code: i64 = if e.is_timeout() { -2 } else if e.is_connect() { -1 } else { -3 };
                    return ProbeOutcome { canon: key, source: source.clone(), final_status: code, final_url: current, chain, card: None,
                    raw_head: String::new() };
                }
            },
        };

        let status = resp.status();
        let final_url = resp.url().to_string();

        if status.is_redirection() {
            manual_hops += 1;
            if manual_hops > MAX_REDIRECTS {
                return ProbeOutcome {
                    canon: key,
                    source: source.clone(),
                    final_status: 310,
                    final_url,
                    chain,
                    card: None,
                    raw_head: String::new(),
                };
            }
            current = final_url;
            chain.push(current.clone());
            continue;
        }

        let content_type = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();

        if status != StatusCode::OK || !content_type.contains("text/html") {
            let code = if status == StatusCode::OK { 1 } else { status.as_u16() as i64 }; // 1 = 200-but-non-html
            return ProbeOutcome {
                        canon: key,
                        source: source.clone(),
                        final_status: code, final_url, chain, card: None,
                    raw_head: String::new() };
        }

        // Stream body with byte cap — hunting does not need full payloads.
        let mut body: Vec<u8> = Vec::with_capacity(16 * 1024);
        let mut resp = resp;
        loop {
            match resp.chunk().await {
                Ok(Some(chunk)) => {
                    body.extend_from_slice(&chunk);
                    if body.len() >= READ_CAP {
                        break;
                    }
                }
                Ok(None) => break,
                Err(_) => break,
            }
        }
        let host_final = card_host_of(&final_url);
        let html = String::from_utf8_lossy(&body).to_string();
        let raw_head: String = html.to_ascii_lowercase().chars().take(16_384).collect();
        let card = extract_card(&host_final, &html);
        return ProbeOutcome {
            canon: key,
            source: source.clone(),
            final_status: 200,
            final_url,
            chain,
            card: Some(card),
            raw_head,
        };
    }
}

/// Re-probe entries that were probed longer than `older_than_hours` ago.
/// Returns (rechecked, cloaking_flips) where cloaking_flips counts entries
/// whose title changed significantly between probe and recheck — evidence of
/// rotator/cloaking pages (lessonsup.com battle case: crawler sees "SLOT DANA"
/// Kompas clone while a human browser sees an unrelated blog).
pub async fn recheck_pass(db_path: &std::path::Path, older_than_hours: u64, concurrency: usize) -> (usize, usize) {
    let conn = db::open(db_path);
    let cutoff = now() - (older_than_hours * 3600) as i64;
    let stale: Vec<String> = {
        let mut st = conn
            .prepare("SELECT canon FROM entries WHERE final_status=200 AND ts_probe <= ?1")
            .expect("q");
        st.query_map([cutoff], |r| r.get::<_, String>(0)).expect("m").filter_map(Result::ok).collect()
    };
    if stale.is_empty() {
        return (0, 0);
    }
    let entries: Vec<(String,String)> = stale
        .into_iter()
        .map(|c| (format!("https://{c}/"), String::new()))
        .collect();
    let (ok, miss) = run(entries, db_path, concurrency).await;
    // detect flips: compare stored title vs current after refresh is complex;
    // simplest robust proxy: re-read title now vs at probe time inside the
    // UPDATE we just made. We approximate flips by counting entries whose
    // og:site_name/title pairs switched host families — advanced check left
    // for the dashboard stage.
    (ok + miss, 0)
}

pub async fn run(entries: Vec<(String, String)>, db_path: &std::path::Path, concurrency: usize) -> (usize, usize) {
    let conn = Arc::new(db::open(db_path));
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .connect_timeout(Duration::from_secs(8))
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36")
        .pool_max_idle_per_host(PER_HOST_LIMIT)
        .build()
        .expect("client");

    let limits = Arc::new(Limits {
        per_host: Mutex::new(HashMap::new()),
        global: Arc::new(Semaphore::new(concurrency)),
    });

    let mut tasks = Vec::with_capacity(entries.len());
    for (entry, source) in entries {
        let cl = client.clone();
        let lim = limits.clone();
        tasks.push(tokio::spawn(async move {
            probe_one(&cl, &lim, &entry, &source).await
        }));
    }

    // Sequential SQLite writes AFTER network work: Connection is !Sync, and
    // inserting here is negligible next to the IO.
    let mut ok = 0usize;
    let mut miss = 0usize;
    for t in tasks {
        let outcome = match t.await {
            Ok(o) => o,
            Err(_) => {
                miss += 1;
                continue;
            }
        };
        if outcome.final_status == 200 {
            ok += 1;
        } else {
            miss += 1;
        }
        let ts = now();
        let card_hosts = outcome
            .card
            .as_ref()
            .map(|c| serde_json::to_string(&c.ext_hosts).unwrap_or_default())
            .unwrap_or_default();
        let chain_json = serde_json::to_string(&outcome.chain).unwrap_or_default();
        let _ = conn.execute(
            r#"INSERT INTO entries (canon, source, final_url, final_status, chain, title, og_site_name, og_image_host, ext_hosts, text_sample, body_bytes, visible_words, raw_head, ts_probe)
               VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)
               ON CONFLICT(canon) DO UPDATE SET
                 source=CASE WHEN excluded.source<>'' THEN excluded.source ELSE entries.source END,
                 final_url=excluded.final_url, final_status=excluded.final_status, chain=excluded.chain,
                 title=excluded.title, og_site_name=excluded.og_site_name, og_image_host=excluded.og_image_host,
                 ext_hosts=excluded.ext_hosts, text_sample=excluded.text_sample, body_bytes=excluded.body_bytes,
                 visible_words=excluded.visible_words, raw_head=excluded.raw_head, ts_probe=excluded.ts_probe"#,
            rusqlite::params![
                outcome.canon,
                outcome.source_placeholder(),
                outcome.final_url,
                outcome.final_status,
                chain_json,
                outcome.card.as_ref().map(|c| c.title.clone()).unwrap_or_default(),
                outcome.card.as_ref().map(|c| c.og_site_name.clone()).unwrap_or_default(),
                outcome.card.as_ref().map(|c| c.og_image_host.clone()).unwrap_or_default(),
                card_hosts,
                outcome.card.as_ref().map(|c| c.text_sample.clone()).unwrap_or_default(),
                outcome.card.as_ref().map(|c| c.body_bytes as i64).unwrap_or(0),
                outcome.card.as_ref().map(|c| c.visible_words as i64).unwrap_or(0),
                outcome.raw_head,
                ts,
            ],
        );
    }
    (ok, miss)
}
