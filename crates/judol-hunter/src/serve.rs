//! serve: zero-dependency HTTP dashboard over hunter.db.
//! Surfaces entries whose FINAL verdict is judol (verdict path), grouped
//! with funnel numbers and freshness states.

use rusqlite::Connection;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;

const CSS: &str = r#"
:root{--bg:#0d1117;--panel:#161b22;--fg:#e6edf3;--mut:#8b949e;--ok:#3fb950;--wrn:#d29922;--bad:#f85149;--acc:#58a6ff;--bd:#30363d}
*{box-sizing:border-box;margin:0;padding:0}
body{background:var(--bg);color:var(--fg);font:14px/1.5 -apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,sans-serif;padding:24px}
h1{font-size:20px;margin-bottom:4px} .sub{color:var(--mut);font-size:12px;margin-bottom:20px}
.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:12px;margin-bottom:24px}
.card{background:var(--panel);border:1px solid var(--bd);border-radius:8px;padding:14px}
.card .num{font-size:26px;font-weight:700;color:var(--acc)}
.card .lbl{font-size:11px;text-transform:uppercase;letter-spacing:.06em;color:var(--mut)}
.card.ok .num{color:var(--ok)} .card.wrn .num{color:var(--wrn)} .card.bad .num{color:var(--bad)}
h2{font-size:15px;margin:20px 0 10px;color:var(--mut);text-transform:uppercase;letter-spacing:.06em}
table{width:100%;border-collapse:collapse;background:var(--panel);border:1px solid var(--bd);border-radius:8px;overflow:hidden}
th{font-size:11px;text-transform:uppercase;letter-spacing:.05em;color:var(--mut);text-align:left;padding:10px 12px;border-bottom:1px solid var(--bd);background:#1c2129}
td{padding:9px 12px;border-bottom:1px solid #21262d;font-size:13px}
tr:last-child td{border-bottom:none} tr:hover td{background:#1c2129}
a{color:var(--acc);text-decoration:none} a:hover{text-decoration:underline}
.conf{font-weight:600;color:var(--ok)} .why{color:var(--mut);font-size:12px;max-width:520px}
.tag{display:inline-block;padding:2px 8px;border-radius:9999px;font-size:11px;font-weight:600}
.tag.j{background:#0f2d18;color:var(--ok)} .tag.f{background:#2d1a0f;color:var(--wrn)}
.bar{height:8px;background:#21262d;border-radius:4px;overflow:hidden;margin-top:6px}
.bar>i{display:block;height:100%;background:var(--acc)}
.meta{color:var(--mut);font-size:12px;margin-top:8px}
@media(max-width:640px){body{padding:12px}.why{max-width:none}}
"#;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn page(body: String) -> String {
    format!(
        "<!doctype html><html lang=id><head><meta charset=utf-8>\
<meta name=viewport content=\"width=device-width,initial-scale=1\">\
<title>Judol Hunter — Dashboard</title><style>{CSS}</style></head>\
<body><h1>🏹 Judol Hunter</h1>\
<p class=sub>final-verdict bank · served from hunter.db</p>{body}</body></html>"
    )
}

pub fn run(db_path: &Path, addr: &str) -> Result<(), String> {
    let listener = TcpListener::bind(addr).map_err(|e| format!("bind {addr}: {e}"))?;
    eprintln!("dashboard: http://{addr}");
    for stream in listener.incoming() {
        let mut stream = match stream {
            Ok(s) => s,
            Err(_) => continue,
        };
        let mut buf = [0u8; 2048];
        let _ = stream.read(&mut buf);
        let req = String::from_utf8_lossy(&buf);
        let path = req.split_whitespace().nth(1).unwrap_or("/");
        let path = path.split('?').next().unwrap_or("/");

        let body = match path {
            "/" | "/index.html" => render_home(db_path),
            "/judol" => render_judol(db_path),
            "/doorways" => render_doorways(db_path),
            "/freshness" => render_freshness(db_path),
            _ => "<p>404</p>".to_string(),
        };
        let html = page(body);
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            html.len(),
            html
        );
        let _ = stream.write_all(resp.as_bytes());
        let _ = stream.flush();
    }
    Ok(())
}

struct Counts {
    total: i64,
    http200: i64,
    ok: i64,
    doubt: i64,
    drop: i64,
    judol: i64,
    bukan: i64,
    doorways: i64,
    eligible: i64,
    submitted: i64,
}

fn counts(conn: &Connection) -> Counts {
    let q = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap_or(0) };
    Counts {
        total: q("SELECT COUNT(*) FROM entries"),
        http200: q("SELECT COUNT(*) FROM entries WHERE final_status=200"),
        ok: q("SELECT COUNT(*) FROM entries WHERE l1_label='ok'"),
        doubt: q("SELECT COUNT(*) FROM entries WHERE l1_label='doubt'"),
        drop: q("SELECT COUNT(*) FROM entries WHERE l1_label='drop'"),
        judol: q("SELECT COUNT(*) FROM entries WHERE verdict='judol'"),
        bukan: q("SELECT COUNT(*) FROM entries WHERE verdict='bukan'"),
        doorways: q(
            "SELECT COUNT(*) FROM entries e WHERE e.l1_label='ok' AND e.verdict='' AND EXISTS (SELECT 1 FROM entries j WHERE j.verdict='judol' AND e.ext_hosts LIKE '%' || substr(j.canon,1,instr(j.canon||'/','/')-1) || '%')",
        ),
        eligible: q(
            "SELECT COUNT(*) FROM entries WHERE final_status=200 AND exported=0 AND submitted=0 AND visible_words>=10 AND (l1_label='ok' OR (l1_label='doubt' AND verdict='judol' AND verdict_conf>=0.55))",
        ),
        submitted: q("SELECT COUNT(*) FROM entries WHERE submitted=1"),
    }
}

/// 3-card single-truth strip: Accepted = FINAL verdict judol (conf>=0.55).
fn macro_cards(accepted: i64, queued: i64, submitted: i64) -> String {
    format!(
        "<div class=grid>
<div class=card ok><div class=num>{accepted}</div><div class=lbl>Confirmed judol (final verdict)</div></div>
<div class=card><div class=num>{queued}</div><div class=lbl>Queued for confirmation</div></div>
<div class=card><div class=num>{submitted}</div><div class=lbl>Submitted</div></div>
</div>"
    )
}

fn accepted_table(db_path: &Path) -> String {
    render_judol_inner(db_path)
}

fn funnel_cards(c: &Counts) -> String {
    format!(
        "<div class=grid>
<div class=card><div class=num>{}</div><div class=lbl>Total probed</div></div>
<div class=card><div class=num>{}</div><div class=lbl>Alive (200)</div></div>
<div class=card ok><div class=num>{}</div><div class=lbl>L1 OK</div></div>
<div class=card wrn><div class=num>{}</div><div class=lbl>Doubt</div></div>
<div class=card bad><div class=num>{}</div><div class=lbl>Drop</div></div>
<div class=card ok><div class=num>{}</div><div class=lbl>Verdict judol</div></div>
<div class=card><div class=num>{}</div><div class=lbl>Doorway pages</div></div>
<div class=card><div class=num>{}</div><div class=lbl>Eligible queue</div></div>
<div class=card><div class=num>{}</div><div class=lbl>Submitted</div></div>
</div>",
        c.total, c.http200, c.ok, c.doubt, c.drop, c.judol, c.doorways, c.eligible, c.submitted
    )
}

fn render_home(db_path: &Path) -> String {
    // SINGLE TRUTH: Accepted = verdict='judol' AND verdict_conf>=0.55.
    // L1-ok/doubt WITHOUT final verdict = "Queued for confirmation".
    let conn = Connection::open(db_path).expect("db");
    let accepted = conn
        .query_row(
            "SELECT COUNT(*) FROM entries WHERE verdict='judol' AND verdict_conf>=0.55",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0);
    let queued = conn
        .query_row(
            "SELECT COUNT(*) FROM entries WHERE final_status=200 AND verdict='' AND l1_label IN ('ok','doubt')",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0);
    let submitted = conn
        .query_row("SELECT COUNT(*) FROM entries WHERE submitted=1", [], |r| r.get::<_, i64>(0))
        .unwrap_or(0);
    macro_cards(accepted, queued, submitted)
        + &accepted_table(db_path)
        + "<p class=meta>routes: <a href=\"/doorways\">doorway inventory</a> · <a href=\"/freshness\">freshness</a></p>"
}

fn render_judol(db_path: &Path) -> String {
    render_judol_inner(db_path)
}

fn render_judol_inner(db_path: &Path) -> String {
    let conn = Connection::open(db_path).expect("db");
    let mut st = conn
        .prepare(
            "SELECT canon, title, verdict_conf, verdict_reason, visible_words, ts_probe, source FROM entries \
             WHERE verdict='judol' ORDER BY verdict_conf DESC, score_l1 DESC",
        )
        .expect("q");
    let mut rows = String::new();
    let mapped = st
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, f64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, String>(6)?,
            ))
        })
        .expect("m");
    for (k, title, conf, why, words, ts, src) in mapped.filter_map(Result::ok) {
        rows.push_str(&format!(
            "<tr><td><a href=\"https://{k}\" target=_blank rel=noopener>{k}</a><br><span class=why>{}</span></td>\
<td><span class=conf>{conf:.2}</span><br><span class=why>{words} kata</span></td>\
<td class=why>{why}</td><td class=why>{}</td></tr>",
            esc(&title),
            esc(&src),
        ));
        let _ = ts;
    }
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM entries WHERE verdict='judol'", [], |r| r.get(0))
        .unwrap_or(0);
    format!(
        "<div class=grid><div class=card ok><div class=num>{n}</div><div class=lbl>Final verdict: judol</div></div></div>
<table><tr><th>Entry</th><th>Confidence</th><th>Alasan L2</th><th>Sumber buruan</th></tr>{rows}</table>
<p class=meta><a href=\"/\">← home</a></p>")
}

fn render_doorways(db_path: &Path) -> String {
    let conn = Connection::open(db_path).expect("db");
    let c = counts(&conn);
    let mut st = conn
        .prepare(
            "SELECT canon, title, ext_hosts FROM entries e \
             WHERE e.l1_label='ok' AND e.verdict='' AND EXISTS (SELECT 1 FROM entries j WHERE j.verdict='judol' AND e.ext_hosts LIKE '%' || substr(j.canon,1,instr(j.canon||'/','/')-1) || '%') \
             ORDER BY score_l1 DESC LIMIT 300",
        )
        .expect("q");
    let mut rows = String::new();
    let mapped = st
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
        })
        .expect("m");
    for (k, title, ext) in mapped.filter_map(Result::ok) {
        let tops: Vec<String> = serde_json::from_str::<Vec<String>>(&ext)
            .unwrap_or_default()
            .into_iter()
            .take(3)
            .collect();
        rows.push_str(&format!(
            "<tr><td><a href=\"https://{k}\" target=_blank rel=noopener>{k}</a><br><span class=why>{}</span></td><td class=why>{}</td></tr>",
            esc(&title),
            esc(&tops.join(", "))
        ));
    }
    format!(
        "<div class=grid><div class=card wrn><div class=num>{}</div><div class=lbl>Calon doorway (menautkan host judol-final)</div></div></div>
<p class=why style=\"margin-bottom:10px\">Gate baru: <code>export --include-doorways</code> untuk menyertakan ini sebagai entri — default TIDAK disertakan karena lander lebih kuat nilainya.</p>
<table><tr><th>Doorway</th><th>Menunjuk ke</th></tr>{rows}</table>
<p class=meta><a href=\"/\">← funnel</a></p>",
        c.doorways
    )
}

fn render_freshness(db_path: &Path) -> String {
    let conn = Connection::open(db_path).expect("db");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let fresh = conn
        .query_row(
            "SELECT COUNT(*) FROM entries WHERE final_status=200 AND MAX(ts_probe,ts_recheck)>=?1-21600",
            [now],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0);
    let stale = conn
        .query_row(
            "SELECT COUNT(*) FROM entries WHERE final_status=200 AND MAX(ts_probe,ts_recheck)<?1-21600",
            [now],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0);
    let tot = fresh + stale;
    let pct = if tot > 0 { fresh * 100 / tot } else { 0 };
    format!(
        "<div class=grid>
<div class=card ok><div class=num>{fresh}</div><div class=lbl>Fresh (&lt;6 jam)</div></div>
<div class=card wrn><div class=num>{stale}</div><div class=lbl>Needs recheck</div></div>
</div>
<div class=card>Freshness ratio<div class=bar><i style=\"width:{pct}%\"></i></div><p class=meta>{pct}% masih segar</p></div>
<p class=meta><a href=\"/\">← funnel</a></p>"
    )
}
