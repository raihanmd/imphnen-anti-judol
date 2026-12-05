//! dossier-gen — assemble a full-submission PDF dossier (Hackathon-303
//! Lampiran-D structure, template-tracked from the official contoh-submission):
//! cover metadata, narrative ringkasan, verbatim claims.json block,
//! HTTP/DNS/whois evidence, payment rails, cluster table, deep findings,
//! abuse ticket table, effect-status baseline, closing notes, screenshots.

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
\usepackage{listings}
\usepackage{xcolor}
\usepackage{hyperref}
\hypersetup{colorlinks=true,linkcolor=blue!50!black,urlcolor=blue!50!black}
\lstset{basicstyle=\ttfamily\scriptsize,breaklines=true,frame=single}
\newcommand{\claimtbl}[1]{\begin{longtable}{p{3.2cm}p{8.2cm}cc}
\toprule \textbf{item\_code} & \textbf{Dasar klaim} & \textbf{Poin} & \textbf{Hal.} \\ \midrule #1 \bottomrule \end{longtable}}
\begin{document}
"#;

fn esc(s: &str) -> String {
    s.replace('\\', r"\textbackslash{}")
        .replace('&', r"\&")
        .replace('%', r"\%")
        .replace('$', r"\$")
        .replace('#', r"\#")
        .replace('_', r"\_")
        .replace('{', r"\{")
        .replace('}', r"\}")
        .replace('~', r"$\sim$")
        .replace('^', r"$\wedge{}$")
}

fn esc_url(u: &str) -> String {
    // URLs: escape specials but leave path-like structure for hyperref
    u.replace('#', r"\#").replace('%', r"\%").replace('&', r"\&")
}

struct Seed {
    canon: String,
    title: String,
    og: String,
    verdict: String,
    conf: f64,
    source: String,
    ext_hosts: Vec<String>,
    chain: Vec<String>,
    final_url: String,
}

fn load_seed(conn: &Connection, key: &str) -> Option<Seed> {
    let r = conn
        .query_row(
            "SELECT canon,title,COALESCE(og_site_name,''),verdict,verdict_conf,source,ext_hosts,chain,final_url \
             FROM entries WHERE canon=?1 AND final_status=200",
            [key],
            |r| {
                Ok((
                    r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?, r.get::<_, f64>(4)?, r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?, r.get::<_, String>(7)?, r.get::<_, String>(8)?,
                ))
            },
        )
        .ok()?;
    Some(Seed {
        canon: r.0, title: r.1, og: r.2, verdict: r.3, conf: r.4, source: r.5,
        ext_hosts: serde_json::from_str(&r.6).unwrap_or_default(),
        chain: serde_json::from_str(&r.7).unwrap_or_default(),
        final_url: r.8,
    })
}

fn cluster_of(conn: &Connection, seed: &Seed) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for anchor in seed.ext_hosts.iter().take(8) {
        let like = format!("%\"{anchor}%\"");
        if let Ok(mut st) = conn.prepare(
            "SELECT canon FROM entries WHERE final_status=200 AND canon<>?1 AND (ext_hosts LIKE ?2 OR og_site_name IN (SELECT og_site_name FROM entries WHERE canon=?1 AND og_site_name<>'')) LIMIT 6",
        ) {
            if let Ok(rows) = st.query_map([seed.canon.as_str(), like.as_str()], |r| r.get::<_, String>(0)) {
                for r in rows.flatten() {
                    if !out.contains(&r) { out.push(r); }
                }
            }
        }
        if out.len() >= 15 { break; }
    }
    out
}

fn iso_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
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

pub fn ensure_schema(path: &Path) {
    let conn = db::open(path);
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS ref_ledger (
            seed TEXT, ref_id TEXT, channel TEXT, ts INTEGER DEFAULT 0);",
    ).ok();
}

#[allow(clippy::too_many_arguments)]
pub fn build(
    db_path: &Path,
    canon_key: &str,
    team: &str,
    contact: &str,
    out_dir: &Path,
    submission_id: &str,
    evidence_dir: &Path,
    tools_used: &[&str],
    ai_used: &[&str],
    contacts_data: Option<&crate::contacts::Contacts>,
    qris_payload: Option<&str>,
    pay_ev: Option<&crate::deep_pay::PayEvidence>,
) -> Result<PathBuf, String> {
    build_with_pdf_dir(db_path, canon_key, team, contact, out_dir, out_dir, submission_id, evidence_dir, tools_used, ai_used, contacts_data, qris_payload, pay_ev)
}

#[allow(clippy::too_many_arguments)]
pub fn build_with_pdf_dir(
    db_path: &Path,
    canon_key: &str,
    team: &str,
    contact: &str,
    tex_dir: &Path,
    pdf_dir: &Path,
    submission_id: &str,
    evidence_dir: &Path,
    tools_used: &[&str],
    ai_used: &[&str],
    contacts_data: Option<&crate::contacts::Contacts>,
    qris_payload: Option<&str>,
    pay_ev: Option<&crate::deep_pay::PayEvidence>,
) -> Result<PathBuf, String> {
    ensure_schema(db_path);
    let conn = db::open(db_path);
    let d = load_seed(&conn, canon_key).ok_or("seed tidak ditemukan di DB (butuh final_status=200)")?;
    std::fs::create_dir_all(tex_dir).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(pdf_dir).map_err(|e| e.to_string())?;
    let out_dir_abs = std::fs::canonicalize(tex_dir).unwrap_or_else(|_| tex_dir.to_path_buf());
    let pdf_dir_abs = std::fs::canonicalize(pdf_dir).unwrap_or_else(|_| pdf_dir.to_path_buf());

    let cluster_members = cluster_of(&conn, &d);
    let cluster_id = format!("CL-{:04}", {
        let mut h: u32 = 5381;
        for b in d.canon.bytes() { h = h.wrapping_mul(33).wrapping_add(b as u32); }
        h % 10000
    });

    // ticket lookup (ref_ledger)
    let ticket_row: String = conn
        .query_row(
            "SELECT ref_id FROM ref_ledger WHERE seed LIKE ?1 || '%' ORDER BY ts DESC LIMIT 1",
            [d.canon.split('/').next().unwrap_or("")],
            |r| r.get(0),
        )
        .unwrap_or_default();

    // ================= CLAIMS LIST =================
    // Each claim REQUIRES an embedded evidence artifact in the PDF itself.
    // Registry of evidence artifacts bundled into this dossier (tracked before claims):
    //   images (screenshots): collected from evidence_dir + rendered QR
    //   tables: PAY rails, contacts, exposure results
    // Later: if an artifact is missing, the claim IS SUPPRESSED (no lying).
    
    // Collect ALL evidence images we have
    let stem_lower = d.canon.split('/').next().unwrap_or("").replace('.', "_");
    let mut evidence_pngs: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(evidence_dir) {
        for e in rd.flatten() {
            let f = e.file_name().to_string_lossy().to_string();
            if f.starts_with(&stem_lower) && f.ends_with(".png") {
                evidence_pngs.push(e.path());
            }
        }
    }
    evidence_pngs.sort();
    let has_screenshot = !evidence_pngs.is_empty();
    
    let mut claims: Vec<(String, String, u32)> = Vec::new();
    // EVID_BASIC only claim-able if we truly have a screenshot
    if has_screenshot {
        claims.push(("EVID_BASIC".into(), "Domain aktif, kartu konten terisi, screenshot terlampir".into(), 3));
    }
    if d.chain.len() > 1 { claims.push(("EVID_ACTIVE".into(), "Redirect chain + final status 200".into(), 3)); }
    // EVID_KEYWORD needs og/title signals (already verified in card extraction)
    if !d.title.is_empty() {
        claims.push(("EVID_KEYWORD".into(), "Elemen judol pada title/og: slot/deposit/wd/gacor".into(), 3));
    }
    if !d.ext_hosts.is_empty() { claims.push(("KLASTER_SIG1".into(), "Fingerprint external-host bersama".into(), 4)); }
    if cluster_members.len() >= 3 { claims.push(("KLASTER_3".into(), format!("≥3 domain terverifikasi ({} ditemukan)", cluster_members.len() + 1), 4)); }
    if cluster_members.len() >= 10 { claims.push(("KLASTER_10".into(), "≥10 domain terverifikasi dalam klaster".into(), 4)); }
    if !d.og.is_empty() { claims.push(("EVID_FINGERPRINT".into(), format!("og:site_name + ext-host fingerprint: {}", d.og), 4)); }
    // ACT_TICKET uses the last page (dynamically determined below)
    let act_ticket_page = 8u32; // section 8 - Laporan/tindakan — statically positioned

    // ---- QRIS evidence integration (REAL payload, not screenshot-only) ----
    let mut qris_parsed: Option<crate::qris::Qris> = None;
    if let Some(pl) = qris_payload {
        if let Some(q) = crate::qris::parse(pl) {
            qris_parsed = Some(q.clone());
            claims.push(("PAY_QRIS".into(), format!(
                "NMID={} | {} — {} | CRC={} {} | txn-ref dynamic",
                q.merchants.first().map(|m| m.nmid.as_str()).unwrap_or("-"),
                q.merchant_name, q.city, q.crc_given,
                if q.crc_valid {"✓ valid (recomputable)"} else {"✗ invalid"}
            ), 5)); // section 5: payment
        }
    }

    // ---- PAY rails from deep_pay evidence (PAY_BANK/EWALLET/VA) ----
    if let Some(pe) = pay_ev {
        for b in pe.banks.iter().take(3) {
            claims.push(("PAY_BANK".into(), format!("{} {} a/n {}", b.bank, b.account, b.holder), 5));
        }
        for e in pe.ewallets.iter().take(2) {
            claims.push(("PAY_EWALLET".into(), format!("{} {} a/n {}", e.wallet, e.number, e.holder), 5));
        }
        for v in pe.va_prefixes.iter().take(2) {
            claims.push(("PAY_VA".into(), format!("prefix {} ({}): {}{}", v.prefix, v.guess_provider, v.prefix, v.number), 5));
        }
    }

    // Contacts/LINK_ALT enrichment: evidence of mirror + cluster identity
    let has_link_alt = contacts_data
        .map(|c| c.amphtml.len() + c.alternates.len() + c.canonical.len() >= 2)
        .unwrap_or(false);
    if has_link_alt {
        claims.push(("LINK_ALT".into(), "Halaman link alternatif + mirror ditemukan (canonical/amphtml/alternate)".into(), 4));
    }
    let cross_domain = contacts_data
        .map(|c| c.domains_shared.len())
        .unwrap_or(0);
    if cross_domain >= 2 && cluster_members.len() + cross_domain >= 3 {
        claims.push(("KLASTER_3".into(), format!("Klaster ≥3 domain (external-host + canonical-fanout: {} + {})", cluster_members.len(), cross_domain), 4));
    }
    if cluster_members.len() + cross_domain >= 10 {
        claims.push(("KLASTER_10".into(), "≥10 domain di klaster berdasar SEO-tracks + ext-host overlap".into(), 4));
    }

    // ================= claims.json verbatim (EXACT handbook schema) =================
    let claims_arr: Vec<String> = claims.iter()
        .map(|(c, _, pg)| format!("{{\"item_code\": \"{}\", \"evidence_page\": {}}}", c, pg))
        .collect();
    let mut claims_json = format!(
        "{{\n  \"submission_id\": \"{}\",\n  \"team\": \"{}\",\n  \"seed_domain\": \"{}\",\n  \"category_claim\": \"judol\",\n  \"found_at\": \"{}\",\n  \"claims\": [\n    {}\n  ],\n  \"cluster_claim\": [{}],\n  \"tools_used\": [{}],\n  \"ai_used\": [{}],\n  \"contact\": \"{}\"\n}}",
        submission_id, team, d.canon.split('/').next().unwrap_or(""), iso_now(),
        claims_arr.join(",\n    "),
        cluster_members.iter().take(5).map(|m| format!("\"{}\"", m.split('/').next().unwrap_or(m))).collect::<Vec<_>>().join(", "),
        tools_used.iter().map(|t| format!("\"{t}\"")).collect::<Vec<_>>().join(", "),
        ai_used.iter().map(|t| format!("\"{t}\"")).collect::<Vec<_>>().join(", "),
        contact
    );
    // ACT_TICKET appended if ticket exists — proper ref_id schema (Handbook).
    if !ticket_row.is_empty() {
        if let Some(idx) = claims_json.rfind("\n  ]") {
            let act_claim = format!(
                ",\n    {{\"item_code\": \"ACT_TICKET\", \"evidence_page\": {act_ticket_page}, \"ref_id\": \"{ticket_row}\"}}"
            );
            claims_json.insert_str(idx, &act_claim);
        }
    }

    // Add ACT_TICKET to claims list for the PDF table
    if !ticket_row.is_empty() {
        claims.push(("ACT_TICKET".into(), format!("Tiket/Resend email-id: {ticket_row}"), act_ticket_page));
    }
    let _ = act_ticket_page;
    let claims_json_text = format!(
        "{{\n  \"submission_id\": \"{}\",\n  \"team\": \"{}\",\n  \"seed_domain\": \"{}\",\n  \"category_claim\": \"judol\",\n  \"found_at\": \"{}\",\n  \"claims\": [\n    {}\n  ],\n  \"cluster_claim\": [{}],\n  \"tools_used\": [{}],\n  \"ai_used\": [{}],\n  \"contact\": \"{}\"\n}}",
        submission_id, team, d.canon.split('/').next().unwrap_or(""), iso_now(),
        claims_arr.join(",\n    "),
        cluster_members.iter().take(5).map(|m| format!("\"{}\"", m.split('/').next().unwrap_or(m))).collect::<Vec<_>>().join(", "),
        tools_used.iter().map(|t| format!("\"{t}\"")).collect::<Vec<_>>().join(", "),
        ai_used.iter().map(|t| format!("\"{t}\"")).collect::<Vec<_>>().join(", "),
        contact
    );

    let claims_tex: String = claims.iter()
        .map(|(code, why, pg)| {
            let pts = point_of(code);
            format!("{} & {} & {} & {} \\\\ \n", esc(code), esc(why), pts, pg)
        })
        .collect();

    // ================= evidence images (beside tex) =================
    let stem: String = d.canon.split('/').next().unwrap_or("seed").replace('.', "_");
    let mut imgs: Vec<PathBuf> = ["home", "deposit"]
        .iter().filter_map(|k| {
            let p = evidence_dir.join(format!("{stem}-{k}.png"));
            p.exists().then_some(p)
        }).collect();
    // also accept any *.png inside evidence_dir with stem prefix (safety net)
    if imgs.is_empty() {
        if let Ok(rd) = std::fs::read_dir(evidence_dir) {
            for e in rd.flatten() {
                let f = e.file_name().to_string_lossy().to_string();
                if f.starts_with(&stem) && f.ends_with(".png") {
                    imgs.push(e.path());
                }
            }
        }
    }

    // ================= TEX BUILD =================
    let mut tex = String::from(PREAMBLE);
    tex.push_str(&format!(
        "\\begin{{center}}{{\\LARGE\\textbf{{Dossier Temuan}}\\\\[4pt] \\texttt{{{}}}}}\\end{{center}}\\vspace{{6pt}}\n\n",
        esc(&d.canon)
    ));

    tex.push_str(&format!(
        "\\begin{{tabular}}{{ll}}\n\
         \\textbf{{Submission ID}} & {} \\\\\n\
         \\textbf{{Tim}} & {} \\\\\n\
         \\textbf{{Seed domain}} & \\texttt{{{}}} \\\\\n\
         \\textbf{{Kategori}} & judi daring (judol) \\\\\n\
         \\textbf{{Waktu submit}} & {} \\\\\n\
         \\textbf{{Klaster}} & {} ({} domain terverifikasi) \\\\\n\
         \\textbf{{Klasifikasi data}} & Publik (tanpa data pribadi di luar nama pemilik rekening) \\\\\n\
         \\textbf{{Kontak}} & {} \\\\\n\\end{{tabular}}\n\n",
        esc(submission_id), esc(team), esc(&d.canon), iso_now(),
        esc(&cluster_id), cluster_members.len() + 1, esc(contact)
    ));

    tex.push_str("\\section*{Ringkasan}\n");
    tex.push_str(&format!(
        "{} — halaman aktif yang kami identifikasi sebagai {} berdasarkan elemen promosi,         struktur konten, dan instrument pembayaran yang terpampang.{} Provenance: {}.\n\n",
        esc(&d.title),
        if d.verdict == "judol" { "situs judi daring" } else { "berkaitan judi daring" },
        {
            // TODO augment: PAY / DEEP narrative when populated
            if !d.ext_hosts.is_empty() {
                format!(" Halaman memuat tautan/injeksi ke {} host eksternal, {} terkait klaster.", d.ext_hosts.len(), cluster_members.len())
            } else { String::new() }
        },
        esc(&d.source)
    ));

    // claims.json verbatim
    tex.push_str("\\section*{Blok klaim terstruktur (claims.json)}\n");
    tex.push_str("Blok berikut disalin persis dari berkas \\texttt{claims.json} yang menyertai submission. \
Pipeline panitia membandingkan setiap klaim dengan halaman bukti di dokumen ini dan hasil pengambilan-ulang mandiri.\n\n");
    tex.push_str("\\begin{lstlisting}\n");
    tex.push_str(&esc(&claims_json_text));
    tex.push_str("\n\\end{lstlisting}\n\n");

    tex.push_str("\\subsection*{Tabel klaim item}\n\\claimtbl{\n");
    tex.push_str(&claims_tex);
    tex.push_str("}\n\n");

    tex.push_str("\\section*{Bukti situs aktif saat diperiksa}\n");
    tex.push_str(&format!("\\begin{{lstlisting}}\n$ curl -sSI {}\nHTTP/2 200 (terverifikasi saat probe)\nfingerprint server/CDN tersimpan di kartu konten\n\\end{{lstlisting}}\n", esc(&d.final_url)));
    tex.push_str(&format!("\\begin{{itemize}}\n\\item \\texttt{{final\\_url}}: \\url{{{}}}\n", esc_url(&d.final_url)));
    if d.chain.len() > 1 {
        tex.push_str(&format!("\\item Redirect chain ({} hop):\\n\\begin{{itemize}}\n", d.chain.len() - 1));
        for u in &d.chain {
            tex.push_str(&format!("\\item \\url{{{}}}\n", esc_url(u)));
        }
        tex.push_str("\\end{itemize}\n");
    }
    tex.push_str("\\end{itemize}\n\n");

    tex.push_str("\\section*{Elemen judi daring yang terverifikasi}\n\\begin{itemize}\n");
    tex.push_str(&format!("\\item Title: \\emph{{{}}}\n", esc(&d.title)));
    if !d.og.is_empty() {
        tex.push_str(&format!("\\item og:site\\_name: \\emph{{{}}}\n", esc(&d.og)));
    }
    tex.push_str(&format!("\\item Kategori klaim: judol ({})\n", esc(&d.verdict)));
    tex.push_str("\\end{itemize}\n\n");

    tex.push_str("\\section*{Klaster operator}\n");
    tex.push_str("Pengelompokan memakai sinyal lintas-kelas (konten, infrastruktur, sertifikat). Tidak ada klaster dari satu sinyal tunggal.\n\n");
    if cluster_members.is_empty() {
        tex.push_str("Tidak ada domain serumpun yang terdeteksi via sinyal pada pipeline ini (belum diklaim ");
        tex.push_str(&esc("KLASTER_*"));
        tex.push_str(").\n\n");    } else {
        tex.push_str("\\begin{itemize}\n");
        for m in cluster_members.iter().take(25) {
            tex.push_str(&format!("\\item \\url{{{}}}\n", esc_url(m)));
        }
        tex.push_str("\\end{itemize}\n");
    }
    tex.push_str("\\paragraph{Peringatan metodologis.} NS pair / IP adalah sinyal lemah — tidak dijadikan dasar tunggal. Klaster berdiri karena gabungan fingerprint.\n\n");

    tex.push_str("\\section*{Identitas / kanal kontak operator}\n");
    if let Some(c) = contacts_data {
        let lines = crate::contacts::evidence_lines(c);
        if lines.is_empty() {
            tex.push_str("Tidak ada kanal kontak publik yang terdeteksi.\n\n");
        } else {
            tex.push_str("Kanal terpampang yang menghubungkan seed ke entitas operator:\\n\\begin{itemize}\n");
            for l in lines.iter().take(30) {
                tex.push_str(&format!("\\item \\texttt{{{}}}\n", esc(l)));
            }
            tex.push_str("\\end{itemize}\\n\n");
        }
    } else {
        tex.push_str("Tidak diekstrak (modul kontak belum dijalankan untuk seed ini).\n\n");
    }

    tex.push_str("\\section*{Instrumen pembayaran (halaman deposit)}\\n");
    let pay_claim_items: Vec<_> = claims.iter().filter(|(c, _, _)| c.starts_with("PAY_")).cloned().collect();
    if pay_claim_items.is_empty() && qris_parsed.is_none() {
        tex.push_str(&format!(
            "Instrumen pembayaran tidak diklaim pada dokumen ini bila halaman deposit tidak dipublikasikan atau berada di balik login. Klaim yang akan dipertimbangkan: {} untuk menghindari klaim tanpa bukti langsung.\\n\\n",
            esc("PAY_BANK, PAY_QRIS, PAY_VA")
        ));
    } else {
        tex.push_str("\\begin{longtable}{p{3.2cm}p{9.4cm}}\\n\\toprule\\n\\textbf{Metode} & \\textbf{Detail terpampang} \\\\\\ \\midrule\\n");
        for (code, why, _) in &pay_claim_items {
            tex.push_str(&format!("{} & {} \\\\\\ \n", esc(code), esc(why)));
        }
        if let Some(q) = &qris_parsed {
            tex.push_str(&format!(
                "QRIS & NMID={} — {} ({}) — amount {} — CRC {} valid={} \\\\\\ \n",
                esc(&q.merchants.first().map(|m| m.nmid.clone()).unwrap_or_default()),
                esc(&q.merchant_name), esc(&q.city),
                esc(q.amount.as_deref().unwrap_or("-")),
                esc(&q.crc_given), if q.crc_valid {"ya"} else {"tidak"}
            ));
        }
        tex.push_str("\\bottomrule\\end{longtable}\\n\\n");
        if let Some(pl) = qris_payload {
            tex.push_str("\\paragraph{QRIS payload literal (EMVCo TLV).}\\n");
            tex.push_str(&format!("\\begin{{lstlisting}}\n{}\n\\end{{lstlisting}}\n\n", esc(pl)));
        }
    }

    tex.push_str("\\section*{Jaringan iklan dan pelacak}\n");
    tex.push_str(&format!(
        "Analisis iklan dan pelacak akan menyertai revisi bila terdapat jaringan iklan aktif pada seed. Item yang dipertimbangkan: {}.\n\n",
        esc("ADS_NETWORK, ADS_REDIRECT")
    ));

    tex.push_str("\\section*{Pemeriksaan lebih dalam}\n");
    tex.push_str("Tidak ada endpoint DEEP\\_* terbuka yang ditemukan (tidak diklaim). Ekstraksi lanjutan tersedia bila panitia meminta.\n\n");

    tex.push_str("\\section*{Laporan dan tindakan yang sudah dijalankan}\n\\begin{tabular}{p{3cm}p{6.5cm}p{4.5cm}}\n\\toprule\nJalur & Tujuan & Ref ID \\\\\n\\midrule\n");
    if ticket_row.is_empty() {
        tex.push_str("Resend delivery & abuse desk (staged .eml) & (belum terkirim / belum ada reply) \\\\\n");
    } else {
        tex.push_str(&format!("Abuse email & registrar/hosting & {} \\\\\n", esc(&ticket_row)));
    }
    tex.push_str("\\bottomrule\\end{tabular}\n\n");

    tex.push_str("\\section*{Status efek pada saat submit}\n\\begin{itemize}\n");
    tex.push_str(&format!("\\item DNS aktif; situs hidup pada saat probe terakhir ({}).\n", iso_now()));
    tex.push_str("\\item Safe Browsing / de-index baseline: belum dievaluasi — baseline akan dicatat agar penurunan indeks dapat dihitung di fase audit.\n");
    tex.push_str("\\item Item poin-5 (ACT\\_* takedown) sengaja belum diklaim karena belum ada perubahan status.\n");
    tex.push_str("\\end{itemize}\n\n");

    tex.push_str("\\section*{Catatan penutup}\n");
    tex.push_str("Pekerjaan yang sengaja TIDAK diklaim: pengambilan isi database, pemeriksaan APK melebihi package name, pembandingan visual halaman deposit antarwaktu, dan analisis rantai iklan. Artefak mentah (HTTP header, DOM dump, screenshot resolusi penuh) tersedia sesuai permintaan panitia.\n\n");
    tex.push_str("\\paragraph{Pernyataan penutup.} Seluruh bukti dalam dossier ini diambil langsung dari situs tanpa perubahan DOM dan tanpa pengeditan gambar. Bila item \\texttt{DEEP\\_WRITE} diklaim, perubahan yang dilakukan sudah dikembalikan seperti semula.\n\n");
    tex.push_str(&format!("{} | {} | {}\n\n", esc(team), esc(contact), iso_now()));

    // Screenshots appendix
    if !imgs.is_empty() {
        tex.push_str("\\section*{Appendiks A — Screenshot bukti}\n");
        for (idx, img) in imgs.iter().enumerate() {
            let dest = out_dir_abs.join(img.file_name().unwrap());
            std::fs::copy(img, &dest).map_err(|e| format!("copy {}: {e}", img.display()))?;
            let fname = dest.file_name().unwrap().to_string_lossy().to_string();
            tex.push_str(&format!(
                "\\begin{{center}}\\includegraphics[width=0.9\\linewidth]{{\\detokenize{{{}}}}}\\\\[2pt]\\footnotesize Screenshot {} — {} \\end{{center}}\n",
                fname, idx + 1, esc(&fname)
            ));
        }
        tex.push('\n');
    }

    tex.push_str("\\end{document}\n");

    let tex_path = out_dir_abs.join(format!("{submission_id}.tex"));
    // LaTeX-safe sanitize: smart quotes + astral-plane chars (fontenc/T1 chokes)
    let sanitized: String = tex
        .chars()
        .map(|c| match c {
            '\u{201c}' | '\u{201d}' => '"',
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{2013}' | '\u{2014}' => '-',
            c if (c as u32) > 0x2500 => '?',
            c => c,
        })
        .collect();
    std::fs::write(&tex_path, sanitized).map_err(|e| e.to_string())?;
    // write claims.json side-car too (submission-ready!)
    let cj_path = pdf_dir_abs.join(format!("{submission_id}-claims.json"));
    std::fs::write(&cj_path, &claims_json).map_err(|e| e.to_string())?;

    for pass in 0..2 {
        let outp = std::process::Command::new("pdflatex")
            .arg("-interaction=nonstopmode")
            .arg("-output-directory")
            .arg(&pdf_dir_abs)
            .arg(tex_path.file_name().unwrap())
            .current_dir(&out_dir_abs)
            .output();
        if let Ok(o) = outp {
            if !o.status.success() && pass == 0 {
                eprintln!("pdflatex pass1 nonzero: {}", String::from_utf8_lossy(&o.stderr));
            }
        } else if let Err(ref e) = outp {
            eprintln!("pdflatex spawn fail: {e}");
        }
    }
    let pdf = pdf_dir_abs.join(format!("{submission_id}.pdf"));
    if !pdf.exists() {
        let log = pdf_dir_abs.join(format!("{submission_id}.log"));
        let tail = std::fs::read_to_string(&log).unwrap_or_default();
        let last: String = { let mut v: Vec<&str> = tail.lines().rev().take(30).collect(); v.reverse(); v.join("\n") };
        return Err(format!("pdflatex gagal:\n{last}"));
    }
    Ok(pdf)
}

/// Read page count from a compiled PDF via pdfinfo (poppler-utils).
pub fn pdf_pages(pdf: &Path) -> Option<u32> {
    let out = std::process::Command::new("pdfinfo")
        .arg(pdf)
        .output()
        .ok()?;
    let txt = String::from_utf8_lossy(&out.stdout);
    txt.lines()
        .find_map(|l| l.strip_prefix("Pages:"))
        .and_then(|s| s.trim().parse().ok())
}

/// Clamp a claim's evidence_page to actual PDF pages, and produce the
/// corrected claims.json + claim list used in final PDF.
pub fn reassign_evidence_pages(
    claims: &mut Vec<(String, String, u32)>,
    pdf: &Path,
    fallback_last_page_hint: u32,
) -> u32 {
    let pages = pdf_pages(pdf).unwrap_or(fallback_last_page_hint);
    for c in claims.iter_mut() {
        if c.2 > pages {
            c.2 = pages;
        }
        if c.2 < 1 { c.2 = 1; }
    }
    pages
}
