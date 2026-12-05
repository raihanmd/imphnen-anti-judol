//! SQLite persistence: one table `entries`, canonical key = PK.

use rusqlite::Connection;
use std::path::Path;

pub fn open(path: &Path) -> Connection {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let conn = Connection::open(path).expect("open db");
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS entries (
            canon         TEXT PRIMARY KEY,   -- canonical key per panitia rules
            source        TEXT DEFAULT '',    -- hunt provenance (dork query / referrer)
            final_url     TEXT DEFAULT '',
            final_status  INTEGER DEFAULT 0,
            chain         TEXT DEFAULT '[]',  -- redirect chain JSON
            title         TEXT DEFAULT '',
            og_site_name  TEXT DEFAULT '',
            og_image_host TEXT DEFAULT '',
            ext_hosts     TEXT DEFAULT '[]',
            text_sample   TEXT DEFAULT '',
            body_bytes    INTEGER DEFAULT 0,
            visible_words INTEGER DEFAULT 0,
            score_l1      REAL DEFAULT -1,
            l1_label      TEXT DEFAULT '',    -- ok | doubt | drop
            verdict       TEXT DEFAULT '',    -- judol | bukan | ''
            verdict_conf  REAL DEFAULT 0,
            verdict_reason TEXT DEFAULT '',
            cluster       TEXT DEFAULT '',
            raw_head      TEXT DEFAULT '',   -- lowercased raw html head (JS-hidden signals)
            ts_probe      INTEGER DEFAULT 0,
            ts_recheck    INTEGER DEFAULT 0,
            exported      INTEGER DEFAULT 0,
            submitted     INTEGER DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS idx_entries_label ON entries(l1_label);
        CREATE INDEX IF NOT EXISTS idx_entries_verdict ON entries(verdict);

        CREATE TABLE IF NOT EXISTS ref_targets (
            host        TEXT PRIMARY KEY,      -- external host believed to BE the judol lander
            referred_by TEXT DEFAULT '',       -- canon of the ref page that revealed it
            ts          INTEGER DEFAULT 0,
            enqueued    INTEGER DEFAULT 0      -- 1 once pushed through probe
        );
        "#,
    )
    .expect("schema");
    // tolerant migration for pre-existing databases
    conn.execute_batch("ALTER TABLE entries ADD COLUMN pay_blob TEXT DEFAULT '';").ok();
    let has_raw: bool = conn
        .prepare("PRAGMA table_info(entries)")
        .and_then(|mut st| {
            let cols = st
                .query_map([], |r| r.get::<_, String>(1))?
                .filter_map(Result::ok)
                .collect::<Vec<_>>();
            Ok(cols.iter().any(|c| c == "raw_head"))
        })
        .unwrap_or(true);
    if !has_raw {
        conn.execute_batch("ALTER TABLE entries ADD COLUMN raw_head TEXT DEFAULT '';")
            .ok();
    }
    conn
}
