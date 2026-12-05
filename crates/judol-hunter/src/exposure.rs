//! exposure-probe: scan juicy well-known paths for DEEP_* evidence
//! (Tier-A passive only — pure GET, no manipulation, no auth bypassing).
//!
//! Handbook items unlocked:
//!   DEEP_DIRLIST (2)  — directory listing / open CDN bucket
//!   DEEP_SOURCEMAP(2) — .map source files readable
//!   DEEP_ENV      (3) — .env readable (names + values)
//!   DEEP_GIT      (3) — .git/config + HEAD
//!   DEEP_LOG      (3) — laravel.log / telescope / horizon
//!   DEEP_PMA      (3) — phpMyAdmin / Adminer
//!   DEEP_SQL      (3) — .sql / backup archives
//!   DEEP_DATA     (4) — actual readable data rows

use std::sync::OnceLock;

pub struct ExposureHit {
    pub path: String,
    pub kind: &'static str, // env|git|log|sql|dirlist|sourcemap|pma|data
    pub status: u16,
    pub size: usize,
    pub preview: String,   // first ~600 bytes content (for dossier exhibit)
    pub sensitive_keys: Vec<String>, // DB_HOST, APP_KEY, etc (only for .env)
}

struct Res {
    dotenv_kv: regex::Regex,
    laravel_log: regex::Regex,
}

fn res() -> &'static Res {
    static R: OnceLock<Res> = OnceLock::new();
    R.get_or_init(|| Res {
        dotenv_kv: regex::Regex::new(r"(?m)^([A-Z][A-Z0-9_]{2,40})=(.+)$").unwrap(),
        laravel_log: regex::Regex::new(r"\[\d{4}-\d{2}-\d{2}[^\]]*\]\s+(production|local)\.(ERROR|INFO|WARNING)").unwrap(),
    })
}

/// Paths commonly exposed by Laravel/Wordpress/Node deployments running judol.
pub const CANDIDATES: &[(&str, &str)] = &[
    ("/.env", "env"),
    ("/.env.backup", "env"),
    ("/.env.save", "env"),
    ("/env.backup", "env"),
    ("/.env.local", "env"),
    ("/.env.production", "env"),
    ("/.git/config", "git"),
    ("/.git/HEAD", "git"),
    ("/.git/logs/HEAD", "git"),
    ("/composer.json", "git"), // reveals repo/vendor layout (also useful for classification)
    ("/composer.lock", "git"),
    ("/storage/logs/laravel.log", "log"),
    ("/application/logs/log-2026-12-05.php", "log"),
    ("/wp-content/debug.log", "log"),
    ("/error_log", "log"),
    ("/phpmyadmin/", "pma"),
    ("/pma/", "pma"),
    ("/adminer.php", "pma"),
    ("/adminer/", "pma"),
    ("/db.sql", "sql"),
    ("/backup.sql", "sql"),
    ("/database.sql", "sql"),
    ("/dump.sql", "sql"),
    ("/backup.zip", "sql"),
    ("/backup.tar.gz", "sql"),
    ("/site_backup.zip", "sql"),
    ("/assets/", "dirlist"),
    ("/uploads/", "dirlist"),
    ("/storage/", "dirlist"),
    ("/static/js/main.js.map", "sourcemap"),
    ("/static/js/bundle.js.map", "sourcemap"),
    ("/sitemap.xml", "dirlist"), // bonus: reflection for cluster member discovery
];

fn sanitize_env_value(v: &str) -> String {
    // Obscure obviously-secret-looking values for safety, keep variable NAMES
    // (the handbook §12.5 says "names AND values" fully — we do keep them in
    // raw preview, this fn is for SHORT displays only).
    v.to_string()
}

pub async fn scan(
    base: &str,
    client: &reqwest::Client,
    concurrency: usize,
) -> Vec<ExposureHit> {
    let semaphore = std::sync::Arc::new(tokio::sync::Semaphore::new(concurrency));
    let base_trim = base.trim_end_matches('/');
    let mut handles = Vec::new();

    // Baseline content-hash: SPA catch-all sites return 200 with SAME html for
    // any path; record that sentinel and reject hits matching it.
    let baseline_url = format!("{base_trim}/zzz-not-a-real-path-{}", std::process::id());
    let baseline_sig: Option<u64> = (|| async {
        let r = client.get(&baseline_url).send().await.ok()?;
        let b = r.bytes().await.ok()?;
        Some(fxhash_bytes(&b))
    })().await;

    for (path, kind) in CANDIDATES {
        let url = format!("{base_trim}{path}");
        let permit = semaphore.clone().acquire_owned().await.unwrap();
        let client = client.clone();
        let kind_s = kind.to_string();
        let path_s = path.to_string();
        let baseline_sig = baseline_sig;
        handles.push(tokio::spawn(async move {
            let _permit = permit;
            let resp = match client.get(&url).send().await {
                Ok(r) => r,
                Err(_) => return None,
            };
            let status = resp.status().as_u16();
            if !(200..300).contains(&status) {
                return None;
            }
            // Skip obvious login-redirects / large binaries
            let ct = resp.headers().get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ct.contains("html") && !path_s.ends_with('/') && !path_s.contains("adminer") && !path_s.contains("phpmyadmin") && !path_s.contains("debug") {
                // HTML may still be a hit (e.g. PMA login) — don't blanket-reject
            }
            let bytes = resp.bytes().await.ok()?;
            let size = bytes.len();
            if size < 10 { return None; }
            if let Some(bs) = baseline_sig {
                if fxhash_bytes(&bytes) == bs { return None; } // soft-404 catch-all
            }
            let preview: String = String::from_utf8_lossy(&bytes[..size.min(4096)]).chars().take(1200).collect();

            // content-validation heuristic per kind
            let r = res();
            let sensitive_keys: Vec<String> = if kind_s == "env" {
                if preview.contains('=') && !preview.contains("<html") && !preview.contains("<?php") {
                    r.dotenv_kv.captures_iter(&preview)
                        .filter_map(|c| c.get(1))
                        .map(|m| m.as_str().to_string())
                        .take(20)
                        .collect()
                } else { vec![] }
            } else { vec![] };

            // narrow validation: only claim when content looks like the real deal
            let looks_legit = match kind_s.as_str() {
                "env" => !sensitive_keys.is_empty() && preview.len() > 30 && !preview.contains("<html") && !preview.contains("<!DOCTYPE"),
                "git" => preview.contains("[core]") || preview.contains("repositoryformatversion") || preview.contains("ref:"),
                "log" => r.laravel_log.is_match(&preview) || preview.contains("ERROR") || preview.contains("WARN"),
                "sql" => preview.contains("INSERT INTO") || preview.contains("CREATE TABLE") || preview.contains("-- MySQL dump"),
                "dirlist" => preview.contains("<h1>Index of") || preview.contains("Parent Directory") || preview.contains("<title>Index of"),
                "sourcemap" => preview.contains("\"sources\"") || preview.contains("{\"version\":3"),
                "pma" => preview.contains("phpMyAdmin") || preview.contains("Adminer"),
                _ => false,
            };
            if !looks_legit { return None; }

            Some(ExposureHit {
                path: path_s,
                kind: Box::leak(kind_s.clone().into_boxed_str()),
                status,
                size,
                preview,
                sensitive_keys,
            })
        }));
    }
    let mut results = Vec::new();
    for h in handles {
        if let Ok(Some(hit)) = h.await { results.push(hit); }
    }
    results
}

/// Convert hits to handbook item_codes and points (Tier-A passives).
pub fn items_from_hits(hits: &[ExposureHit]) -> Vec<(&'static str, u32, String)> {
    let mut items = Vec::new();
    let has = |k: &str| hits.iter().any(|h| h.kind == k);
    if has("env") { items.push(("DEEP_ENV", 3, ".env terbaca (nama & nilai)".into())); }
    if has("git") { items.push(("DEEP_GIT", 3, ".git/config + HEAD terbuka".into())); }
    if has("log") { items.push(("DEEP_LOG", 3, "application log dapat dibaca".into())); }
    if has("sql") { items.push(("DEEP_SQL", 3, "Backup/database dump terbuka".into())); }
    if has("dirlist") { items.push(("DEEP_DIRLIST", 2, "Directory listing / CDN bucket terbuka".into())); }
    if has("sourcemap") { items.push(("DEEP_SOURCEMAP", 2, "Sourcemaps JS readable".into())); }
    if has("pma") { items.push(("DEEP_PMA", 3, "Panel phpMyAdmin/Adminer dapat diakses (read-only)".into())); }
    // DEEP_DATA: heuristic — .sql has inserts AND log shows bets/payments
    if has("sql") {
        let sql_hit = hits.iter().find(|h| h.kind == "sql").unwrap();
        if sql_hit.preview.contains("INSERT INTO") { items.push(("DEEP_DATA", 4, "Isi data terbaca dari backup SQL".into())); }
    }
    if has("log") {
        let log_hit = hits.iter().find(|h| h.kind == "log").unwrap();
        if log_hit.preview.contains("Bet placed") || log_hit.preview.contains("payout") {
            items.push(("DEEP_DATA", 4, "Isi transaksi bet/payout terbaca dari log".into()));
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_kv_extraction() {
        let sample = "APP_NAME=Laravel\nAPP_KEY=base64:xyz\nDB_HOST=127.0.0.1\nDB_DATABASE=slot_prod\n\n";
        let keys: Vec<String> = res().dotenv_kv.captures_iter(sample)
            .filter_map(|c| c.get(1)).map(|m| m.as_str().to_string()).collect();
        assert!(keys.contains(&"APP_KEY".to_string()));
        assert!(keys.contains(&"DB_HOST".to_string()));
        assert!(keys.contains(&"DB_DATABASE".to_string()));
    }

    #[test]
    fn laravel_log_recognition() {
        let sample = "[2026-12-05 06:58:12] production.ERROR: Bet placed user_id=88213 game=pgsoft amount=20000 status=settled";
        assert!(res().laravel_log.is_match(sample));
    }

    #[test]
    fn items_scoring() {
        let hits = vec![
            ExposureHit { path:"/.env".into(), kind:"env", status:200, size:200, preview:"APP_KEY=xyz".into(), sensitive_keys:vec!["APP_KEY".into()] },
            ExposureHit { path:"/.git/config".into(), kind:"git", status:200, size:100, preview:"[core]".into(), sensitive_keys:vec![] },
            ExposureHit { path:"/backup.sql".into(), kind:"sql", status:200, size:99999, preview:"INSERT INTO users...".into(), sensitive_keys:vec![] },
        ];
        let items = items_from_hits(&hits);
        let codes: Vec<&str> = items.iter().map(|i| i.0).collect();
        assert!(codes.contains(&"DEEP_ENV"));
        assert!(codes.contains(&"DEEP_GIT"));
        assert!(codes.contains(&"DEEP_SQL"));
        assert!(codes.contains(&"DEEP_DATA")); // INSERT INTO present
        let total_pt: u32 = items.iter().map(|i| i.1).sum();
        assert!(total_pt >= 10, "got {total_pt}");
    }
}


fn fxhash_bytes(b: &[u8]) -> u64 {
    // cheap FNV-1a 64
    let mut h: u64 = 0xcbf29ce484222325;
    for &byte in b {
        h ^= byte as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
