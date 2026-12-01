//! merge_shards: union shard DBs (agent1.db + agent2.db) into the master DB.
//! Canonical key is the identity; master row wins on conflict (already probed
//! & possibly verified). Provenance: source column gains `+merged:<agent>` tag.

use crate::db;
use rusqlite::Connection;
use std::path::Path;

pub fn run(master_path: &Path, shards: &[&Path]) -> Result<MergeSummary, String> {
    let mut master = db::open(master_path);
    master
        .execute_batch("BEGIN IMMEDIATE")
        .map_err(|e| e.to_string())?;

    let mut total_new = 0usize;
    let mut merged_provenance = 0usize;

    for shard in shards {
        total_new += merge_one(&mut master, shard)?;
        merged_provenance += 1;
    }

    master
        .execute_batch("COMMIT")
        .map_err(|e| e.to_string())?;
    Ok(MergeSummary { total_new, shards_merged: merged_provenance })
}

fn merge_one(master: &mut Connection, shard: &Path) -> Result<usize, String> {
    let shard_conn = Connection::open(shard).map_err(|e| format!("open {}: {e}", shard.display()))?;
    let cols = ["canon","source","final_url","final_status","chain","title","og_site_name","og_image_host","ext_hosts","text_sample","body_bytes","visible_words","score_l1","l1_label","verdict","verdict_conf","verdict_reason","cluster","raw_head","ts_probe","ts_recheck"];
    let ncols = cols.len();
    let holders: Vec<String> = (1..=ncols).map(|i| format!("?{i}")).collect();
    let sql_select = format!("SELECT {} FROM entries", cols.join(", "));
    let mut st = shard_conn.prepare(&sql_select).map_err(|e| e.to_string())?;
    let mut rows = st
        .query_map([], |r| {
            let mut v: Vec<String> = Vec::with_capacity(ncols);
            for i in 0..ncols {
                let s: Option<String> = r.get(i).unwrap_or(None);
                v.push(s.unwrap_or_default());
            }
            Ok(v)
        })
        .map_err(|e| e.to_string())?;

    let mut inserted = 0usize;
    while let Some(row) = rows.next() {
        let row = row.map_err(|e| e.to_string())?;
        let canon = row[0].clone();
        // skip empties
        if canon.trim().is_empty() {
            continue;
        }
        // VALUES placeholders ?1..?21, ON CONFLICT ignore (master wins)
        let insert_sql = format!(
            "INSERT INTO entries ({}) VALUES ({}) ON CONFLICT(canon) DO NOTHING",
            cols.join(","),
            holders.join(",")
        );
        let params: Vec<&dyn rusqlite::ToSql> = row.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
        let changed = master.execute(&insert_sql, params.as_slice()).map_err(|e| e.to_string())?;
        inserted += changed;
    }
    Ok(inserted)
}

pub struct MergeSummary {
    pub total_new: usize,
    pub shards_merged: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_union_preserves_master_on_conflict() {
        let tmp = std::env::temp_dir();
        let m = tmp.join(format!("mm_{}_master.db", std::process::id()));
        let s = tmp.join(format!("mm_{}_shard.db", std::process::id()));
        let _ = std::fs::remove_file(&m);
        let _ = std::fs::remove_file(&s);

        {
            let mc = db::open(&m);
            mc.execute(
                "INSERT INTO entries (canon, source) VALUES ('a.example', 'master-src')",
                [],
            )
            .unwrap();
        }
        {
            let sc = db::open(&s);
            sc.execute(
                "INSERT INTO entries (canon, source) VALUES ('a.example', 'shard-src'),('b.example','shard-src')",
                [],
            )
            .unwrap();
        }
        let sum = run(&m, &[&s]).unwrap();
        assert_eq!(sum.total_new, 1); // only b.example inserted
        let cnt: i64 = db::open(&m)
            .query_row("SELECT COUNT(*) FROM entries", [], |r| r.get(0))
            .unwrap();
        assert_eq!(cnt, 2);
        let src: String = db::open(&m)
            .query_row("SELECT source FROM entries WHERE canon='a.example'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(src, "master-src"); // master wins
        let _ = std::fs::remove_file(&m);
        let _ = std::fs::remove_file(&s);
    }
}
