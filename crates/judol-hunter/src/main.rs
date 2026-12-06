mod ai_narrate;
mod canon;
mod abuse;
mod abuse_send;
mod card;
mod classify;
mod contacts;
mod db;
mod dossier;
mod dossier_template;
mod inbound;
mod deep_pay;
mod exposure;
mod export;
mod hunt;
mod probe;
mod qris;
mod tgminer;
mod merge_shards;
mod serve;
mod submit;
mod verify;

use clap::{Parser, Subcommand};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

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
        #[arg(long, default_value_t = false)]
        include_doorways: bool,
    },
    /// AI narrative: LLM reads evidence-card → prose for dossier sections
    AiNarrate {
        seed: String,
    },
    /// Register a recheck timestamp for entries (stdin keys) — freshness proof
    Recheck,
    /// Telegram public-channel SSR miner + linktree fanout -> candidate lines
    TgMine {
        /// @slug or slug (repeatable)
        #[arg(long, num_args = 1..)]
        slugs: Vec<String>,
        /// Slug-follow depth (0 = direct channel only)
        #[arg(long, default_value_t = 0)]
        hops: usize,
        #[arg(long, default_value_t = true)]
        emit_slugs: bool,
    },
    /// SearXNG hunt: query -> candidate lines (url<TAB>source)
    Hunt {
        #[arg(long)]
        query: Option<String>,
        #[arg(long)]
        queries_file: Option<PathBuf>,
        #[arg(long, default_value_t = 1)]
        pages: usize,
        #[arg(long, default_value = "id")]
        language: String,
        #[arg(long, default_value_t = 800)]
        delay_ms: u64,
    },
    /// Funnel summary: counts by stage
    Stats,
    /// Drain eligible bank into paced batches via a FormDriver (dry-run today)
    SubmitDrain {
        #[arg(long, default_value_t = 1)]
        batches: usize,
    },
    /// WHOIS abuse-contact lookup + complaint .eml generator (prepared mode)
    AbusePrep {
        #[arg(long, num_args = 1..)]
        domains: Vec<String>,
        #[arg(long, default_value = "JASKDHOIASJDNKSMCNAC")]
        team: String,
        #[arg(long, default_value = "security@raihanmd.xyz")]
        contact: String,
        #[arg(long, default_value = "./data/abuse_out")]
        out_dir: String,
    },
    /// Transmit staged .eml complaints via Resend (RESEND_API_KEY/RESEND_FROM env)
    AbuseSend {
        #[arg(long, default_value = "./data/abuse_out")]
        dir: String,
        #[arg(long, default_value_t = false)]
        dry: bool,
    },
    /// Union shard DBs into the master DB (canon key identity; master wins)
    MergeShards {
        #[arg(long, num_args = 1..)]
        shards: Vec<PathBuf>,
    },
    /// Emit un-enqueued ref_targets as probe-ready lines and mark them enqueued
    SyncTargets,
    /// Build dossier PDF (LaTeX) for one seed
    Dossier {
        seed: String,
        #[arg(long, default_value = "JASKDHOIASJDNKSMCNAC")]
        team: String,
        #[arg(long, default_value = "security@raihanmd.xyz")]
        contact: String,
        #[arg(long, default_value = "./data/dossier")]
        out_dir: String,
        #[arg(long, default_value = "./data/dossier-pdf")]
        pdf_dir: String,
        #[arg(long)]
        submission_id: Option<String>,
        #[arg(long, default_value = "./data/evidence")]
        evidence_dir: String,
        #[arg(long, default_value_t = false)]
        narrate: bool,
    },
    /// Receive Resend inbound-webhook payloads (ACT ticket auto-capture)
    InboundHook {
        #[arg(long, default_value = "0.0.0.0:8799")]
        addr: String,
    },
    /// DEEP_* exposure scan: scan common exposed paths for evidence (GET-only)
    ExposureScan {
        seed: String,
        #[arg(long, default_value_t = 10)]
        concurrency: usize,
    },
    /// Hunt rails for a seed: DB-cached text OR live GET; persist claim JSON
    HuntRails {
        seed: String,
        #[arg(long, default_value_t = false)]
        live: bool,
    },
    /// Extract contact/identity rails (WA/TG/IG/FB/phones/APK) — stdin HTML
    ContactExtract {
        #[arg(long)]
        base: String,
    },
    /// Extract PAY_* rails from a fetched HTML (stdin) — deep-pay extractor
    PayExtract {
        #[arg(long)]
        base: String,
    },
    /// Parse a pasted QRIS EMVCo payload (debug/verification aid)
    QrisParse { payload: String },
    /// Serve the zero-dependency dashboard over the DB
    Serve {
        #[arg(long, default_value = "127.0.0.1:8787")]
        addr: String,
    },
}

fn read_lines_with_sources() -> Vec<(String, String)> {
    let stdin = std::io::stdin();
    let mut out = Vec::new();
    for line in stdin.lock().lines().map_while(Result::ok) {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') { continue; }
        match l.split_once('\t') {
            Some((e, s)) => out.push((e.trim().to_string(), s.trim().to_string())),
            None => out.push((l.to_string(), String::new())),
        }
    }
    out
}

fn chrono_now_compact() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}

fn dedupe_flow() {
    use std::collections::HashSet;
    let (mut seen, mut uniq, mut dupes, mut invalid) = (HashSet::new(), 0usize, 0usize, 0usize);
    let stdout = std::io::stdout();
    let mut w = std::io::BufWriter::new(stdout.lock());
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        if line.trim().is_empty() { continue; }
        match canon::canonical(&line) {
            Some(k) => { if seen.insert(k.clone()) { writeln!(w, "{k}").ok(); uniq += 1; } else { dupes += 1; } }
            None => invalid += 1,
        }
    }
    eprintln!("dedupe: {uniq} unique, {dupes} dupes, {invalid} invalid");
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
            None => { eprintln!("!invalid: {entry}"); std::process::exit(2); }
        },

        Cmd::Dedupe => dedupe_flow(),

        Cmd::Probe { concurrency } => {
            let entries = read_lines_with_sources();
            if entries.is_empty() { eprintln!("probe: no input on stdin"); std::process::exit(1); }
            let (ok, miss) = probe::run(entries, &dbp, concurrency).await;
            eprintln!("probe: {ok} got-200, {miss} miss -> {dbp:?}");
        }

        Cmd::Classify => match classify::run(&dbp) {
            Ok((ok, doubt, drop)) => eprintln!("classify: {ok} ok / {doubt} doubt / {drop} drop"),
            Err(e) => { eprintln!("classify error: {e}"); std::process::exit(1); }
        },

        Cmd::Verify { limit } => match verify::run(&dbp, limit).await {
            Ok(n) => eprintln!("verify: {n} judged"),
            Err(e) => { eprintln!("verify error: {e}"); std::process::exit(1); }
        },

        Cmd::Export { batch, recheck_hours, mark, fresh_only_override, include_doorways } => {
            let gates = export::Gates {
                require_recheck_within_hours: if fresh_only_override { recheck_hours.max(8760) } else { recheck_hours },
                mark_exported: mark,
                recheck_url_override: None,
                include_doorways,
            };
            match export::run(&dbp, gates, batch) {
                Ok(_) => {}
                Err(e) => { eprintln!("export error: {e}"); std::process::exit(1); }
            }
        }

        Cmd::Recheck => {
            let keys: Vec<String> = std::io::stdin().lock().lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()).collect();
            match export::mark_recheck(&dbp, &keys) {
                Ok(n) => eprintln!("recheck: {n} touched"),
                Err(e) => { eprintln!("recheck error: {e}"); std::process::exit(1); }
            }
        }

        Cmd::Hunt { query, queries_file, pages, language, delay_ms } => {
            let mut queries: Vec<String> = Vec::new();
            if let Some(q) = query { queries.push(q); }
            if let Some(f) = queries_file {
                let content = std::fs::read_to_string(&f).unwrap_or_default();
                for line in content.lines() {
                    let l = line.trim();
                    if !l.is_empty() && !l.starts_with('#') { queries.push(l.to_string()); }
                }
            }
            if queries.is_empty() { eprintln!("hunt: need --query or --queries-file"); std::process::exit(1); }
            match hunt::run(queries, pages, &language, delay_ms).await {
                Ok(sum) => eprintln!("hunt done: {} queries, {}/{} candidates/results", sum.queries, sum.candidates, sum.results_seen),
                Err(e) => { eprintln!("hunt error: {e}"); std::process::exit(1); }
            }
        }

        Cmd::TgMine { slugs, hops, emit_slugs } => {
            let clean: Vec<String> = slugs.iter().map(|s| s.trim().trim_start_matches('@').trim_start_matches("https://t.me/s/").to_string()).filter(|s| !s.is_empty()).collect();
            if clean.is_empty() { eprintln!("tgmine: need --slugs ..."); std::process::exit(1); }
            match tgminer::run(clean, hops, emit_slugs).await {
                Ok((cands, pages)) => eprintln!("tgmine: {cands} candidates from {pages} pages (hops={hops})"),
                Err(e) => { eprintln!("tgmine error: {e}"); std::process::exit(1); }
            }
        }

        Cmd::AbuseSend { dir, dry } => match abuse_send::run(&dir, dry).await {
            Ok(n) => eprintln!("abuse-send: {n} processed from {dir} (dry={dry})"),
            Err(e) => { eprintln!("abuse-send error: {e}"); std::process::exit(1); }
        },

        Cmd::AbusePrep { domains, team, contact, out_dir } => {
            if domains.is_empty() {
                eprintln!("abuse-prep: need --domains a.com b.net ...");
                std::process::exit(1);
            }
            match abuse::cmd_lookup_and_compose(&domains, &team, &contact, &out_dir) {
                Ok(n) => eprintln!("abuse-prep: {n} complaints staged in {out_dir} (review before SMTP send)"),
                Err(e) => { eprintln!("abuse-prep error: {e}"); std::process::exit(1); }
            }
        }

        Cmd::ExposureScan { seed, concurrency } => {
            let host = canon::canonical(&seed).unwrap_or_else(|| seed.clone());
            let host = host.split('/').next().unwrap_or(&host).to_string();
            let base = if seed.starts_with("http") { seed.clone() } else { format!("https://{host}") };
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(12))
                .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36")
                .redirect(reqwest::redirect::Policy::limited(5))
                .build().expect("client");
            eprintln!("exposure-scan [{host}] — {} candidate paths (passive GET only)", exposure::CANDIDATES.len());
            let hits = exposure::scan(&base, &client, concurrency).await;
            let items = exposure::items_from_hits(&hits);
            println!("{{\"host\":\"{host}\",\"hits\":[");
            for (i, h) in hits.iter().enumerate() {
                let comma = if i+1<hits.len() {","} else {""};
                println!("  {{\"path\":\"{}\",\"kind\":\"{}\",\"status\":{},\"size\":{},\"keys\":{}}}{}",
                    h.path, h.kind, h.status, h.size,
                    serde_json::to_string(&h.sensitive_keys).unwrap_or_default(), comma);
            }
            println!("],\"items\":[");
            for (i, (code, pt, why)) in items.iter().enumerate() {
                let comma = if i+1<items.len() {","} else {""};
                println!("  {{\"item_code\":\"{}\",\"points\":{},\"why\":\"{}\"}}{}", code, pt, why.replace('"',"'"), comma);
            }
            println!("]}}");
            eprintln!("exposure-scan done: {} hits, {} claims worth {} pts", hits.len(), items.len(), items.iter().map(|i| i.1).sum::<u32>());
        }

        Cmd::HuntRails { seed, live } => {
            let canon_seed = canon::canonical(&seed).unwrap_or_else(|| seed.clone());
            let mut html = String::new();
            if live {
                // live-fetch via curl subprocess honoring UA
                let ua = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36";
                let url = if seed.starts_with("http") { seed.clone() } else { format!("https://{}/", seed) };
                let o = std::process::Command::new("curl")
                    .args(["-sL","--max-time","20","-H",&format!("User-Agent: {ua}"),&url])
                    .output();
                if let Ok(o) = o {
                    html = String::from_utf8_lossy(&o.stdout).to_string();
                }
            } else {
                // fetch cached card text from DB
                let conn = db::open(&dbp);
                if let Ok(txt) = conn.query_row(
                    "SELECT text_sample FROM entries WHERE canon=?1",[canon_seed.as_str()], |r| r.get::<_,String>(0)
                ) { html = txt; }
            }
            if html.trim().is_empty() {
                eprintln!("hunt-rails: no html (live={} / cached={})", live, !live);
                std::process::exit(1);
            }
            let ev = deep_pay::extract_from_html(&format!("https://{}/", canon_seed), &html);
            println!("{}", serde_json::to_string_pretty(&ev).unwrap_or_default());
            // persist as pay_blob column-side JSON for dossier lookup
            let conn = db::open(&dbp);
            conn.execute_batch("ALTER TABLE entries ADD COLUMN pay_blob TEXT DEFAULT '';").ok();
            conn.execute(
                "UPDATE entries SET pay_blob=?1 WHERE canon=?2",
                rusqlite::params![serde_json::to_string(&ev).unwrap_or_default(), canon_seed],
            ).ok();
            eprintln!("hunt-rails: persisted to entries.pay_blob");
        }

        Cmd::AiNarrate { seed } => {
            let canon_seed = canon::canonical(&seed).unwrap_or_else(|| seed.clone());
            match ai_narrate::generate(Path::new(&dbp), &canon_seed, Path::new("./data/dossier")).await {
                Ok(fp) => eprintln!("ai-narrate: narrative written → {}", fp),
                Err(e) => { eprintln!("ai-narrate error: {e}"); std::process::exit(1); }
            }
        }

        Cmd::ContactExtract { base } => {
            use std::io::Read;
            let mut html = String::new();
            std::io::stdin().read_to_string(&mut html).expect("stdin html");
            let host = contacts::extract(&html, &base);
            println!("{}", serde_json::to_string_pretty(&host).unwrap_or_default());
            eprintln!("--- contact evidence lines:");
            for l in contacts::evidence_lines(&host) { eprintln!("{l}"); }
        }

        Cmd::PayExtract { base } => {
            use std::io::Read;
            let mut html = String::new();
            std::io::stdin().read_to_string(&mut html).expect("stdin html");
            let ev = deep_pay::extract_from_html(&base, &html);
            println!("{}", serde_json::to_string_pretty(&ev).unwrap_or_default());
            eprintln!("--- evidence lines:");
            for l in deep_pay::evidence_lines(&ev) {
                eprintln!("{l}");
            }
        }

        Cmd::QrisParse { payload } => match qris::parse(&payload) {
            Some(q) => {
                println!("{}", serde_json::to_string_pretty(&q).unwrap_or_default());
                println!("{}", q.evidence_line());
            }
            None => {
                eprintln!("!not a parsable QRIS payload");
                std::process::exit(2);
            }
        },

        Cmd::SyncTargets => {
            let conn = rusqlite::Connection::open(&dbp).expect("db open");
            let rows: Vec<(String, String)> = {
                let mut st = conn
                    .prepare("SELECT host, referred_by FROM ref_targets WHERE enqueued=0 ORDER BY ts DESC LIMIT 500")
                    .expect("prepare");
                st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                    .expect("query_map")
                    .filter_map(Result::ok)
                    .collect()
            };
            let n = rows.len();
            for (host, referrer) in &rows {
                println!("https://{host}/\tref-hop:{referrer}");
                let _ = conn.execute("UPDATE ref_targets SET enqueued=1 WHERE host=?1", [host]);
            }
            eprintln!("sync-targets: {n} hosts emitted");
        }

        Cmd::MergeShards { shards } => {
            if shards.is_empty() {
                eprintln!("merge-shards: need --shards a.db b.db ...");
                std::process::exit(1);
            }
            let refs: Vec<&std::path::Path> = shards.iter().map(|p| p.as_path()).collect();
            match merge_shards::run(&dbp, &refs) {
                Ok(sum) => eprintln!("merge: {} new rows from {} shards -> {:?}", sum.total_new, sum.shards_merged, dbp),
                Err(e) => { eprintln!("merge error: {e}"); std::process::exit(1); }
            }
        }

        Cmd::Dossier { seed, team, contact, out_dir, pdf_dir, submission_id, evidence_dir, narrate } => {
            dossier::ensure_schema(&dbp);
            let sid = submission_id.unwrap_or_else(|| format!("SUB-{}", chrono_now_compact()));
            let tools_used: Vec<&str> = vec!["judol-hunter (Rust, static+browser pipeline)", "curl", "crt.sh", "searxng (dork engine)", "chromium --dump-dom"];
            let ai_str = std::env::var("JUDOL_AI_USED")
                .unwrap_or_else(|_| "deepseek/deepseek-v4.1-flash:uncensored via Netra (api.netraruntime.com) — narrative dossier, keyword orbit, klasifikasi halaman, ekstraksi medan pembayaran".into());
            let ai_used: Vec<&str> = vec![ai_str.as_str()];
            // contact extraction — needs RAW HTML (with <link> tags), so live-fetch
            // from the DB cached final_url. Falls back to cached text_sample when
            // the network is unavailable.
            let contacts_data = {
                let conn = db::open(&dbp);
                let canon_seed = canon::canonical(&seed).unwrap_or_else(|| seed.clone());
                let final_url: String = conn
                    .query_row("SELECT final_url FROM entries WHERE canon=?1", [canon_seed.as_str()], |r| r.get(0))
                    .unwrap_or_default();
                let host_root = canon_seed.split('/').next().unwrap_or("").to_string();
                let mut html = String::new();
                if !final_url.is_empty() {
                    if let Ok(o) = std::process::Command::new("curl")
                        .args(["-sL","--max-time","20","-H","User-Agent: Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36", &final_url])
                        .output()
                    {
                        html = String::from_utf8_lossy(&o.stdout).to_string();
                    }
                }
                if html.is_empty() {
                    let cached = conn.query_row("SELECT text_sample FROM entries WHERE canon=?1", [canon_seed.as_str()], |r| r.get::<_, String>(0)).unwrap_or_default();
                    if !cached.is_empty() { Some(contacts::extract(&cached, &host_root)) } else { None }
                } else {
                    Some(contacts::extract(&html, &host_root))
                }
            };
            // QRIS + PAY evidence — load from disk evidence dir (produced by browser-capture flow)
            let stem = canon::canonical(&seed).unwrap_or_else(|| seed.clone());
            let stem = stem.split('/').next().unwrap_or("").replace('.', "_");
            let qris_pl_path = Path::new(&evidence_dir).join(format!("{stem}-qris-payload.txt"));
            let qris_payload = std::fs::read_to_string(&qris_pl_path).ok().map(|s| s.trim().to_string());
            let qris_ref = qris_payload.as_deref();
            let pay_json_path = Path::new(&evidence_dir).join(format!("{stem}-pay.json"));
            let pay_ev = std::fs::read_to_string(&pay_json_path).ok()
                .and_then(|s| serde_json::from_str::<crate::deep_pay::PayEvidence>(&s).ok());
            let pay_ref = pay_ev.as_ref();
            if narrate {
                eprintln!("ai-narrate: generating narrative for {} ...", seed);
                if let Ok(fp) = ai_narrate::generate(Path::new(&dbp), &canon::canonical(&seed).unwrap_or_else(|| seed.clone()), Path::new(&out_dir)).await {
                    eprintln!("ai-narrate: {}", fp);
                }
            }
            match dossier::build_with_pdf_dir(&dbp, &seed, &team, &contact, Path::new(&out_dir), Path::new(&pdf_dir), &sid, Path::new(&evidence_dir), &tools_used, &ai_used, contacts_data.as_ref(), qris_ref, pay_ref) {
                Ok(pdf) => eprintln!("dossier: {} built", pdf.display()),
                Err(e) => { eprintln!("dossier error: {e}"); std::process::exit(1); }
            }
        }

        Cmd::InboundHook { addr } => {
            eprintln!("inbound-hook listening on {addr} — forward Resend receiving-webhook here");
            // Minimal handler reuses serve's TCP loop; POST /inbound with JSON {from,to,text}
            // persistence path: parse ticket and stash into ref_ledger
            inbound::listen(&dbp, &addr);
        }

        Cmd::Serve { addr } => {
            if let Err(e) = serve::run(&dbp, &addr) {
                eprintln!("serve error: {e}");
                std::process::exit(1);
            }
        }

        Cmd::SubmitDrain { batches } => {
            struct DryRun;
            impl submit::FormDriver for DryRun {
                async fn submit_batch(&self, b: &submit::Batch) -> Result<Vec<Result<(), String>>, String> {
                    Ok(b.entries.iter().map(|_| Ok(())).collect())
                }
            }
            match submit::drain(&dbp, &DryRun, submit::BatchWindow::default(), batches).await {
                Ok((ok, fail)) => eprintln!("submit-drain(dry): {ok} ok / {fail} fail — portal driver TODO after Burp trace"),
                Err(e) => { eprintln!("submit-drain error: {e}"); std::process::exit(1); }
            }
        }

        Cmd::Hunt { query, queries_file, pages, language, delay_ms } => {
            let mut queries: Vec<String> = Vec::new();
            if let Some(q) = query {
                queries.push(q);
            }
            if let Some(f) = queries_file {
                let content = std::fs::read_to_string(&f).unwrap_or_default();
                for line in content.lines() {
                    let l = line.trim();
                    if !l.is_empty() && !l.starts_with('#') {
                        queries.push(l.to_string());
                    }
                }
            }
            if queries.is_empty() {
                eprintln!("hunt: need --query or --queries-file");
                std::process::exit(1);
            }
            match hunt::run(queries, pages, &language, delay_ms).await {
                Ok(sum) => eprintln!(
                    "hunt done: {} queries, {}/{} candidates/results",
                    sum.queries, sum.candidates, sum.results_seen
                ),
                Err(e) => {
                    eprintln!("hunt error: {e}");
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
