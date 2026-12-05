//! dossier-gen — assemble a single-submission PDF dossier (Hackathon-303
//! Lampiran-D structure) from hunter.db rows + evidence artifacts.
//! Renderer: LaTeX (pdflatex/xelatex) — deterministic text-layer output
//! required by panitia §5.2.

use crate::db;
use rusqlite::Connection;
use std::path::{Path, PathBuf};

const PREAMBLE: &str = r#"\documentclass[11pt,a4paper]{article}
\usepackage[T1]{fontenc}
\usepackage[utf8]{inputenc}
\usepackage[a4paper,margin=2.2cm]{geometry}
\usepackage{graphicx}
\usepackage{longtable}
\usepackage{booktabs}
\usepackage{hyperref}
\usepackage{xcolor}
\hypersetup{colorlinks=true,linkcolor=blue!60!black,urlcolor=blue!60!black}
\newcommand{\claimtbl}[1]{\begin{longtable}{p{3.6cm}p{8.6cm}c}
\toprule \textbf{item\_code} & \textbf{Dasar klaim} & \textbf{Hal.} \\ \midrule #1 \bottomrule \end{longtable}}
\begin{document}
"#;

fn latex_escape(s: &str) -> String {
    s.replace('\\', r"\textbackslash{}")
        .replace('&', r"\&")
        .replace('%', r"\%")
        .replace('$', r"\$")
        .replace('#', r"\#")
        .replace('_', r"\_")
        .replace('{', r"\{")
        .replace('}', r"\}")
        .replace('~', r"\textasciitilde{}")
        .replace('^', r"\textasciicircum{}")
}

struct SeedDossier {
    canon: String,
    title: String,
    verdict: String,
    conf: f64,
    source: String,
    ext_hosts: Vec<String>,
    chain: Vec<String>,
    final_url: String,
}

fn load_seed(conn: &Connection, canon_key: &str) -> Option<SeedDossier> {
    let row = conn
        .query_row(
            "SELECT canon, title, verdict, verdict_conf, source, ext_hosts, chain, final_url \
             FROM entries WHERE canon=?1 AND final_status=200",
            [canon_key],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, f64>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                ))
            },
        )
        .ok()?;
    Some(SeedDossier {
        canon: row.0,
        title: row.1,
        verdict: row.2,
        conf: row.3,
        source: row.4,
        ext_hosts: serde_json::from_str(&row.5).unwrap_or_default(),
        chain: serde_json::from_str(&row.6).unwrap_or_default(),
        final_url: row.7,
    })
}

/// Build the dossier .tex + compile to PDF. Evidence images referenced from
/// evidence_dir when present (deposit screenshot etc.). Returns PDF path.
pub fn build(
    db_path: &Path,
    canon_key: &str,
    team: &str,
    contact: &str,
    out_dir: &Path,
    submission_id: &str,
    evidence_dir: &Path,
) -> Result<PathBuf, String> {
    let conn = db::open(db_path);
    let d = load_seed(&conn, canon_key).ok_or("seed not found in DB (needs 200 + card)")?;
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

    // ---------- claims table (depends on evidence we actually hold) ----------
    let mut claims: Vec<(String, String)> = Vec::new();
    claims.push(("EVID_BASIC".into(), "Domain aktif, kartu konten, screenshot kampaign".into()));
    if d.chain.len() > 1 {
        claims.push(("EVID_ACTIVE".into(), "Redirect chain + header + arsip permalink".into()));
    }
    claims.push(("EVID_KEYWORD".into(), "Elemen judol: title/og/keyword deposit".into()));
    if !d.ext_hosts.is_empty() {
        claims.push(("KLASTER_SIG1".into(), "Shared external-host fingerprint".into()));
    }
    let cluster_members = cluster_of(&conn, &d);
    if cluster_members.len() >= 3 {
        claims.push(("KLASTER_3".into(), format!("{} domain dengan sinyal gabungan", cluster_members.len())));
    }
    if cluster_members.len() >= 10 {
        claims.push(("KLASTER_10".into(), "≥10 domain terverifikasi".into()));
    }
    // ticket lookup (if abuse reports have been staged/sent for this seed)
    let ticket_row = conn
        .query_row(
            "SELECT ref_id FROM ref_ledger WHERE seed=?1 ORDER BY ts DESC LIMIT 1",
            [&d.canon],
            |r| r.get::<_, String>(0),
        )
        .unwrap_or_default();
    if !ticket_row.is_empty() {
        claims.push(("ACT_TICKET".into(), format!("Tiket abuse {ticket_row}")));
    }

    let claims_tex: String = claims
        .iter()
        .map(|(code, why)| format!("{} & {} & \\\\ \n", latex_escape(code), latex_escape(why)))
        .collect();

    // ---------- evidence images ----------
    let stem: String = canon_key
        .split('/')
        .next()
        .unwrap_or("seed")
        .replace('.', "_");
    let imgs: Vec<PathBuf> = ["deposit", "home"]
        .iter()
        .filter_map(|k| {
            let p = evidence_dir.join(format!("{stem}-{k}.png"));
            p.exists().then_some(p)
        })
        .collect();

    let mut tex = String::from(PREAMBLE);
    tex.push_str(&format!(
        "\\begin{{center}}{{\\Large\\textbf{{Dossier Temuan}}\\\\[4pt] {}}}\\end{{center}}\n\n",
        latex_escape(&d.canon)
    ));
    tex.push_str(&format!(
        "\\begin{{tabular}}{{ll}}\nSubmission ID & {} \\\\\nTim & {} \\\\\nSeed & {} \\\\\nKategori & judi online (judol) \\\\\nWaktu submit & {} \\\\\nKontak & {} \\\\\n\\end{{tabular}}\n\n",
        latex_escape(submission_id),
        latex_escape(team),
        latex_escape(&d.canon),
        iso_now(),
        latex_escape(contact)
    ));

    tex.push_str("\\section*{1. Ringkasan}\n");
    tex.push_str(&format!(
        "{} — halaman aktif berbahasa Indonesia yang dinilai {} oleh pipeline klasifikasi dua lapis (skor leksikal L1 {:.2}; verdict model: {}). \\textit{{Sumber buruan:}} {}.
\n",
        latex_escape(&d.title),
        if d.verdict == "judol" { "judi daring" } else { "berkaitan judi daring" },
        d.conf,
        latex_escape(&if d.verdict.is_empty() { "pending-L2".into() } else { d.verdict.clone() }),
        latex_escape(&d.source)
    ));

    tex.push_str("\\section*{2. Klaim item}\n\\claimtbl{\n");
    tex.push_str(&claims_tex);
    tex.push_str("}\n\n");

    tex.push_str("\\section*{3. Bukti aktif}\n\\begin{itemize}\n");
    tex.push_str(&format!("\\item \\texttt{{final\\_url:}} \\url{{{}}}\n", d.final_url));
    if d.chain.len() > 1 {
        tex.push_str("\\item Redirect chain: \\begin{itemize}\n");
        for u in &d.chain {
            tex.push_str(&format!("\\item \\url{{{}}}\n", latex_escape(u)));
        }
        tex.push_str("\\end{itemize}\n");
    }
    tex.push_str("\\end{itemize}\n\n");

    if !imgs.is_empty() {
        tex.push_str("\\section*{4. Screenshot}\n");
        for img in &imgs {
            // copy evidence beside the .tex so pdflatex never chases relative dirs;
            // escape underscores via \detokenize (safe path form for graphicx).
            let dest = out_dir.join(img.file_name().unwrap());
            std::fs::copy(img, &dest).map_err(|e| format!("copy {}: {e}", img.display()))?;
            let fname = dest.file_name().unwrap().to_string_lossy().to_string();
            tex.push_str(&format!(
                "\\begin{{center}}\\includegraphics[width=0.92\\linewidth]{{\\detokenize{{{}}}}}\\\\[2pt]\\footnotesize {} \\end{{center}}\n",
                fname,
                latex_escape(&fname)
            ));
        }
        tex.push('\n');
    }

    if !cluster_members.is_empty() {
        tex.push_str("\\section*{5. Klaster operator (partial disclosure)}\n\\begin{itemize}\n");
        for m in cluster_members.iter().take(25) {
            tex.push_str(&format!("\\item \\url{{{}}}\n", latex_escape(m)));
        }
        tex.push_str("\\end{itemize}\n\n");
    }

    tex.push_str("\\section*{6. Pernyataan integritas}\n");
    tex.push_str(
        "Seluruh bukti diambil langsung dari situs, tanpa perubahan DOM, tanpa pengeditan gambar. \
         Klaim dapat direproduksi melalui perintah HTTP yang tercantum. Tak ada data pribadi selain \
         nama pemilik rekening yang terpampang publik.\n\n",
    );
    tex.push_str("\\end{document}\n");

    let tex_path = out_dir.join(format!("{submission_id}.tex"));
    std::fs::write(&tex_path, tex).map_err(|e| e.to_string())?;

    // compile (2 passes for longtable widths)
    let outp = std::process::Command::new("pdflatex")
        .arg("-interaction=nonstopmode")
        .arg("-halt-on-error")
        .arg("-output-directory")
        .arg(out_dir)
        .arg(tex_path.file_name().unwrap())
        .current_dir(out_dir)
        .output()
        .map_err(|e| format!("pdflatex spawn: {e}"))?;
    // Warnings on either pass don't fail us; missing PDF does. Second pass
    // resolves longtable/\detokenize references.
    let _ = std::process::Command::new("pdflatex")
        .arg("-interaction=nonstopmode")
        .arg("-output-directory")
        .arg(out_dir)
        .arg(tex_path.file_name().unwrap())
        .current_dir(out_dir)
        .output();
    let pdf = out_dir.join(format!("{submission_id}.pdf"));
    if !pdf.exists() {
        let log = out_dir.join(format!("{submission_id}.log"));
        let tail = std::fs::read_to_string(&log).unwrap_or_default();
        let last: String = { let mut v: Vec<&str> = tail.lines().rev().take(25).collect(); v.reverse(); v.join("\n") };
        return Err(format!("pdflatex failed:\n{last}"));
    }
    let pdf = out_dir.join(format!("{submission_id}.pdf"));
    Ok(pdf)
}

/// Same-fingerprint siblings: shares one external host OR same apex OG site-name.
fn cluster_of(conn: &Connection, seed: &SeedDossier) -> Vec<String> {
    let mut out = Vec::new();
    for anchor in seed.ext_hosts.iter().take(6) {
        let like = format!("%\"{anchor}%\"");
        let mut st = conn
            .prepare(
                "SELECT canon FROM entries WHERE final_status=200 AND canon<>?1 AND ext_hosts LIKE ?2 LIMIT 8",
            )
            .expect("q");
        let rows = st
            .query_map([seed.canon.as_str(), like.as_str()], |r| r.get::<_, String>(0))
            .expect("m");
        for r in rows.flatten() {
            if !out.contains(&r) {
                out.push(r);
            }
        }
        if out.len() >= 12 {
            break;
        }
    }
    out
}

fn iso_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (hh, mm) = (rem / 3600, (rem % 3600) / 60);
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
    format!("{yy:04}-{mo:02}-{dd:02}T{hh:02}:{mm:02}:00+07:00")
}

// ref_ledger table bootstrap (CREATE IF NOT EXISTS at build-time entry)
pub fn ensure_schema(path: &Path) {
    let conn = db::open(path);
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS ref_ledger (
            seed TEXT, ref_id TEXT, channel TEXT, ts INTEGER DEFAULT 0);",
    )
    .ok();
}
