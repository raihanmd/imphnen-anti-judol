//! L1: deterministic keyword+signal scorer → ok / doubt / drop.
//! Deliberately lexical-first (cheap, auditable); statistical training comes
//! as a bolt-on later. Domain-legit guards prevent false positives on
//! .go.id/.sch.id victims, which are labelled `victim` not `enemy`.

use rusqlite::Connection;
use std::path::Path;

const HI: f64 = 0.62;
const MID_LO: f64 = 0.38;

/// Weighted signals. Tuned on the REDD battle-case + seed pool inspection.
const WORD_HITS: &[(&str, f64)] = &[
    ("slot", 2.0),
    ("gacor", 3.0),
    ("maxwin", 3.0),
    ("scatter", 2.0),
    ("bonanza", 1.5),
    ("togel", 3.0),
    ("judi", 2.5),
    ("casino", 1.5),
    ("jackpot", 1.5),
    ("rtp", 2.0),
    ("withdraw", 1.0),
    ("deposit", 1.0),
    ("bandar", 2.5),
    ("pg soft", 2.0),
    ("pragmatic", 1.5),
    ("mahjong ways", 2.0),
    ("zeus", 0.8),
    ("login", 0.5),
    ("daftar", 0.5),
    ("bonus new member", 2.5),
    ("wd", 0.6),
    ("toto", 1.5),     // rupiahtoto / mawartoto family
    ("live draw", 2.0),
    ("sdy", 1.5),
    ("sgp", 1.2),
    ("hk ", 0.8),
];

const HOST_HINTS: &[&str] = &["slot", "judi", "togel", "gacor", "bet", "casino", "maxwin", "game"];

const OFFICIAL_SUFFIXES: &[&str] = &[".go.id", ".sch.id", ".ac.id", ".mil.id"];

/// Structural prior: free hosting platforms are overwhelmingly abused as
/// cloaked landers (battle evidence: pages.dev clone, workers.dev TikTok
/// wrapper). Legit Indonesian brands rarely ship landing pages here.
const FREE_HOST_SUFFIXES: &[&str] = &[
    ".pages.dev", ".workers.dev", ".vercel.app", ".netlify.app", ".lify.app",
    ".weebly.com", ".blogspot.com", ".web.app", ".firebaseapp.com",
];
const FREE_HOST_BONUS: f64 = 2.5;

/// Mega-publishers/platforms whose EDITORIAL pages legitimately discuss
/// gambling topics (news, tag galleries, app stores, review sites). Lexical
/// hits there prove nothing — route to the doubt zone for L2 judgment.
const EDITORIAL_HOSTS: &[&str] = &[
    "bbc.com", "cnn.com", "detik.com", "kompas.com", "deviantart.com",
    "apps.apple.com", "play.google.com", "reddit.com", "medium.com",
    "gamesreviews.com", "quora.com", "trustpilot.com", "tirto.id",
    "tempo.co", "idntimes.com", "popbela.com", "smartprix.com",
];

/// Social noise words that shouldn't tip legit gov/school news pages.
const NEGATIVE_CONTEXT: &[&str] = &["berita", "universitas", "dinas ", "kementerian", "sekolah", "akreditasi"];

fn score_part(text_lower: &str) -> f64 {
    let mut s = 0.0f64;
    for (w, wt) in WORD_HITS {
        let occurrences = text_lower.matches(w).count() as f64;
        if occurrences > 0.0 {
            s += wt * occurrences.sqrt().min(3.0); // diminishing returns per word
        }
    }
    s
}

pub fn score(kanon: &str, title: &str, og_site: &str, text: &str, _host_of_page: &str, raw_head: &str) -> (f64, &'static str) {
    let canon_lower = kanon.to_ascii_lowercase();
    let title_lower = title.to_ascii_lowercase();
    let og_lower = og_site.to_ascii_lowercase();
    let text_lower = text.to_ascii_lowercase();
    let is_official = OFFICIAL_SUFFIXES.iter().any(|sfx| canon_lower.ends_with(sfx));

    // Enemy hint on the domain name itself
    let host_hint = HOST_HINTS.iter().any(|h| {
        canon_lower.rsplit('.').next().unwrap_or("").contains(h)
            || HOST_HINTS.iter().any(|h2| canon_lower.split('.').next().unwrap_or("").contains(h2)) && canon_lower.contains(h)
    });

    let body_score = score_part(&text_lower);
    // JS-hidden signals (workers.dev pattern): raw lowercased head weighs half.
    let raw_score = if raw_head.is_empty() { 0.0 } else { score_part(raw_head) * 0.5 };
    let host_prior = if FREE_HOST_SUFFIXES.iter().any(|sfx| canon_lower.ends_with(sfx)) {
        FREE_HOST_BONUS
    } else {
        0.0
    };
    let title_score = score_part(&title_lower) * 1.8;
    let og_score = score_part(&og_lower) * 1.5;

    // cloaking tells (observed in the wild):
    // 1) og:site_name screaming gambling while the title plays innocent
    let camo_delta = score_part(&og_lower) + 3.0 - score_part(&title_lower); // og loud vs title mute
    let mut s = body_score + title_score + og_score + raw_score + host_prior + if host_hint { 3.0 } else { 0.0 };

    // Camouflage signal: commerce/promo words in the body but zero gambling terms in title
    if camo_delta > 2.0 && body_score > 4.0 {
        s += 2.0;
    }

    // Official-site victim pages carry contextual negatives; dampen but do not erase
    if is_official {
        let neg = if NEGATIVE_CONTEXT.iter().any(|n| text_lower.contains(n)) { 1.5 } else { 0.0 };
        s -= neg;
        s *= 0.8;
    }

    // Length normalisation → squashed to 0..1
    let norm = s / (8.0 + s); // saturating
    let mut label = if norm >= HI {
        "ok"
    } else if norm >= MID_LO {
        "doubt"
    } else {
        "drop"
    };

    // ---- EDITORIAL GUARD -----------------------------------------------
    // Publisher pages discussing gambling topics deserve human-grade scrutiny
    // (L2), not lexical auto-pass.
    if EDITORIAL_HOSTS.iter().any(|h| canon_lower == *h || canon_lower.starts_with(&format!("{h}/"))) {
        label = "doubt";
        return (norm, label);
    }

    // ---- VICTIM GUARD -------------------------------------------------
    // .go.id/.sch.id/.ac.id are CATEGORIES OF THEIR OWN. Query-string
    // infections vanish under panitia canonicalization, so a bare official
    // homepage must never reach export. An official host only MAY be promoted
    // to "doubt" (never "ok") when the infection lives on a real path segment.
    if is_official {
        let path = kanon.split_once('/').map(|(_, p)| p.to_ascii_lowercase()).unwrap_or_default();
        let path_hit = HOST_HINTS.iter().any(|h| path.contains(h)) || WORD_HITS.iter().any(|(w, _)| path.contains(w));
        label = if path_hit && norm >= MID_LO {
            "doubt" // korban tersusupi pada path: lanjut ke L2 manual, BUKAN bandar
        } else {
            "drop"
        };
    }
    (norm, label)
}

pub fn run(db_path: &Path) -> Result<(usize, usize, usize), String> {
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT canon, title, og_site_name, text_sample, COALESCE(raw_head,'') FROM entries WHERE final_status=200 AND l1_label='' ORDER BY canon",
        )
        .map_err(|e| e.to_string())?;

    let rows: Vec<(String, String, String, String, String)> = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .filter_map(std::result::Result::ok)
        .collect();

    let (mut ok, mut doubt, mut drop) = (0, 0, 0);
    for (canon_key, title, og, text, raw) in rows {
        let host = host_from_canon(&canon_key);
        let (sc, label) = score(&canon_key, &title, &og, &text, &host, &raw);
        conn.execute(
            "UPDATE entries SET score_l1=?1, l1_label=?2 WHERE canon=?3",
            rusqlite::params![sc, label, canon_key],
        )
        .map_err(|e| e.to_string())?;
        match label {
            "ok" => ok += 1,
            "doubt" => doubt += 1,
            _ => drop += 1,
        }
    }
    Ok((ok, doubt, drop))
}

fn host_from_canon(k: &str) -> String {
    k.split('/').next().unwrap_or(k).to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn js_wrapped_freehost_lands_doubt_via_structural_prior() {
        // battle-case: TikTok-wrapper on workers.dev, near-zero gambling words
        let (s3, l3) = score(
            "rupiahtoto-landing.bandlelun.workers.dev",
            "RUPIAHTOTO x MAWARTOTO: peran kebiasaan berolahraga",
            "",
            "LOGIN DAFTAR Ketuk untuk dengar suara Remix Subscribe",
            "h",
            "login daftar rut 88 toto live draw",
        );
        assert!(l3 == "ok" || l3 == "doubt", "prior should rescue: {s3} {l3}");
    }

    use super::*;

    #[test]
    fn casino_worker_scores_ok() {
        // text observed in battle-case: body promo loud, title academic
        let t = "Rp BETOGEL bandar togel deposit 10rb via dana gacor maxwin scatter lucky neko withdraw 3 detik";
        let (s, l) = score("samberl303.teuku3283.workers.dev", "Peran kebiasaan berolahraga dalam membentuk kebiasaan", "", t, "samberl303.teuku3283.workers.dev", "");
        assert!(s > 0.6 && l == "ok", "got {s} {l}");
        // same words hidden inside raw html (JS-only case)
        let (s2, l2) = score("samberl303.teuku3283.workers.dev", "Peran kebiasaan berolahraga", "", "", "h", &t.to_lowercase());
        assert!(s2 >= MID_LO, "raw must lift out of drop: {s2}");
    }

    #[test]
    fn gov_news_stays_drop_even_if_word_zsus() {
        let t = "Kementerian Kehutanan menandatangani nota kesepahaman mengenai pengelolaan hutan lestari bersama mitra pembangunan daerah";
        let (_, l) = score("redd.kehutanan.go.id", "GCF REDD+ Results-Based Payments", "", t, "redd.kehutanan.go.id", "");
        assert_eq!(l, "drop");
        // victim with infection on PATH (not query): doubts, never ok
        let (_, lv) = score("redd.kehutanan.go.id/slot", "GCF REDD+", "", "bonus gacor deposit", "h", "");
        assert_eq!(lv, "doubt");
        // victim with QUERY-only infection: always drop (query dies in canon)
        let (_, lq) = score("redd.kehutanan.go.id", "BETOGEL | GCF", "", "bandar togel gacor maxwin", "h", "bandar togel gacor maxwin");
        assert_eq!(lq, "drop");
    }
}
