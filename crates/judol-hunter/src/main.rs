mod canon;
mod card;
mod classify;
mod db;
mod export;
mod probe;
mod verify;

use clap::{Parser, Subcommand};
use std::io::{BufRead, Write};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "judol-hunter", version, about = "Judol hunting harness")]
struct Cli {
    #[arg(long, global = true, help = "sqlite db path (default ./data/hunter.db or $JUDOL_DB)")]
    db: Option<PathBuf>,

    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Print canonical key for one entry (panitia dedupe rules)
    Canon { entry: String },
    /// stdin: one entry per line -> stdout unique canonical keys
    Dedupe,
    /// stdin: entries (optionally "entry<TAB>source") -> probe & store cards
    Probe {
        #[arg(long, default_value_t = 200)]
        concurrency: usize,
    },
    /// Score un-probed-neutral entries with L1 lexicon classifier
    Classify,
    /// Ask L2 (OpenAI-compatible) about doubt-zone entries
    Verify {
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Print eligible entries in submission batches; optionally mark exported
    Export {
        #[arg(long, default_value_t = 20)]
        batch: usize,
        #[arg(long, default_value_t = 6)]
        recheck_hours: u64,
        #[arg(long, default_value_t = false)]
        mark: bool,
        #[arg(long, default_value_t = false)]
        fresh_only_override: bool,
    },
    /// Register a recheck timestamp for entries (stdin keys) — freshness proof
    Recheck,
    /// Funnel summary: counts by stage
    Stats,
}

fn read_lines_with_sources() -> Vec<(String, String)> {
    let stdin = std::io::stdin();
    let mut out = Vec::new();
    for line in stdin.lock().lines().map_while(Result::ok) {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        match l.split_once('\t') {
            Some((e, s)) => out.push((e.trim().to_string(), s.trim().to_string())),
            None => out.push((l.to_string(), String::new())),
        }
    }
    out
}

fn db_path(cli_db: &Option<PathBuf>) -> PathBuf {
    cli_db
        .clone()
        .or_else(|| std::env::var("JUDOL_DB").ok().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("./data/hunter.db"))
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let dbp = db_path(&cli.db);

    match cli.cmd {
        Cmd::Canon { entry } => match canon::canonical(&entry) {
            Some(k) => println!("{k}"),
            None => {
                eprintln!("!invalid: {entry}");
                std::process::exit(2);
            }
        },

        Cmd::Dedupe => {
            use std::collections::HashSet;
            let (mut seen, mut uniq, mut dupes, mut invalid) = (HashSet::new(), 0usize, 0usize, 0usize);
            let stdout = std::io::stdout();
            let mut w = std::io::BufWriter::new(stdout.lock());
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                if line.trim().is_empty() {
                    continue;
                }
                match canon::canonical(&line) {
                    Some(k) => {
                        if seen.insert(k.clone()) {
                            writeln!(w, "{k}").ok();
                            uniq += 1;
                        } else {
                            dupes += 1;
                        }
                    }
                    None => invalid += 1,
                }
            }
            eprintln!("dedupe: {uniq} unique, {dupes} dupes, {invalid} invalid");
        }

        Cmd::Probe { concurrency } => {
            let entries = read_lines_with_sources();
            if entries.is_empty() {
                eprintln!("probe: no input on stdin");
                std::process::exit(1);
            }
            let (ok, miss) = probe::run(entries, &dbp, concurrency).await;
            eprintln!("probe: {ok} got-200, {miss} miss -> {dbp:?}");
        }

        Cmd::Classify => match classify::run(&dbp) {
            Ok((ok, doubt, drop)) => eprintln!("classify: {ok} ok / {doubt} doubt / {drop} drop"),
            Err(e) => {
                eprintln!("classify error: {e}");
                std::process::exit(1);
            }
        },

        Cmd::Verify { limit } => match verify::run(&dbp, limit).await {
            Ok(n) => eprintln!("verify: {n} judged"),
            Err(e) => {
                eprintln!("verify error: {e}");
                std::process::exit(1);
            }
        },

        Cmd::Export { batch, recheck_hours, mark, fresh_only_override } => {
            let gates = export::Gates {
                require_recheck_within_hours: if fresh_only_override { recheck_hours.max(8760) } else { recheck_hours },
                mark_exported: mark,
                recheck_url_override: None,
            };
            match export::run(&dbp, gates, batch) {
                Ok((total, _)) => std::process::exit(if total == 0 && !mark { 0 } else { 0 }),
                Err(e) => {
                    eprintln!("export error: {e}");
                    std::process::exit(1);
                }
            }
        }

        Cmd::Recheck => {
            let keys: Vec<String> = std::io::stdin()
                .lock()
                .lines()
                .map_while(Result::ok)
                .filter(|l| !l.trim().is_empty())
                .collect();
            match export::mark_recheck(&dbp, &keys) {
                Ok(n) => eprintln!("recheck: {n} touched"),
                Err(e) => {
                    eprintln!("recheck error: {e}");
                    std::process::exit(1);
                }
            }
        }

        Cmd::Stats => {
            let conn = db::open(&dbp);
            let one = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap_or(0) };
            println!("total={}", one("SELECT COUNT(*) FROM entries"));
            println!("http200={}", one("SELECT COUNT(*) FROM entries WHERE final_status=200"));
            println!("has_card={}", one("SELECT COUNT(*) FROM entries WHERE visible_words>0"));
            println!("l1_ok={}", one("SELECT COUNT(*) FROM entries WHERE l1_label='ok'"));
            println!("l1_doubt={}", one("SELECT COUNT(*) FROM entries WHERE l1_label='doubt'"));
            println!("l1_drop={}", one("SELECT COUNT(*) FROM entries WHERE l1_label='drop'"));
            println!("judged_judol={}", one("SELECT COUNT(*) FROM entries WHERE verdict='judol'"));
            println!("eligible_preview={}",
                one("SELECT COUNT(*) FROM entries WHERE final_status=200 AND exported=0 AND submitted=0 AND visible_words>=10 AND (l1_label='ok' OR (l1_label='doubt' AND verdict='judol' AND verdict_conf>=0.55))"));
        }
    }
}
