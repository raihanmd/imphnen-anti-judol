//! tgminer: Telegram public-channel SSR miner + linktree-style fanout.
//!
//! Recon-validated (2026-12-01): t.me/s/<slug> serves full HTML guest-side,
//! link-alternative aggregator pages (link1mjudi.com family) leak a whole
//! operator domain-set (TLD cousins) on one page. Both feed the standard
//! pipeline via candidate lines. Zero auth, zero anti-bot friction observed.

use crate::canon;
use std::collections::BTreeSet;
use std::io::{BufWriter, Write};
use std::time::Duration;

const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36";

/// Link-hosts whose pages are the VALUE (their outbound links are the prize),
/// plus URL shorteners that need passive resolution notes.
const PLATFORM_SKIP: &[&str] = &[
    "telegram.org", "telegram.me", "t.me", "core.telegram.org", "telegram.blog",
    "twitter.com", "x.com", "facebook.com", "instagram.com", "youtube.com",
    "tiktok.com", "google.com", "apple.com", "schema.org", "w3.org",
    "bit.ly", "tinyurl.com", "cutt.ly", "shorturl.at", "s.id", "tr.ee",
    "lynk.id", "taplink.cc", "linktr.ee", "heylink.me", "bio.link", "tiny.cc",
];

const DOMAIN_RE_SRC: &str = r#"(?:https?://)?([a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+)(?:/|:|\)|\"|'|>| |$)"#;

fn txclient() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(UA)
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .expect("txclient")
}

/// Extract naked domains from arbitrary text, skipping platform/aggregate hosts.
fn harvest_hosts(text: &str, out: &mut BTreeSet<String>) {
    let re = regex::Regex::new(DOMAIN_RE_SRC).unwrap();
    let lower = text.to_ascii_lowercase();
    for cap in re.captures_iter(&lower) {
        let h = cap.get(1).map(|m| m.as_str().to_string()).unwrap_or_default();
        if h.len() < 4 {
            continue;
        }
        // decimal-number guard: "0.073" style fragments from JS/minified text
        if h.split('.').all(|p| p.parse::<u64>().is_ok()) {
            continue;
        }
        // TLD sanity: alphabetic only, 2-24 chars ("1.5x" junk)
        let tld = h.rsplit('.').next().unwrap_or("");
        let tld_ok = !tld.is_empty() && tld.len() <= 24 && tld.chars().all(|c| c.is_ascii_alphabetic());
        if !tld_ok {
            continue;
        }
        // JS/identifier junk guard ("body.dark", "this.href", "e.matches" src-scrapes)
        const JS_WORDS: &[&str] = &["body","this","dark","matches","href","window","document","div","span","src","data","proto","node","r#type","new","array","null","true","false","undefined","function","return","widget","extension"];
        let labels: Vec<&str> = h.split('.').collect();
        let english_hits = labels.iter().filter(|l| JS_WORDS.contains(&**l)).count();
        if english_hits > 0 && labels.len() < 3 {
            continue;
        }
        // Media/CDN infra (telegram file hosts etc)
        const INFRA: &[&str] = &["telesco.pe","telegram.messenger","core.telegram","jsdelivr.net","unpkg.com","cdnjs.cloudflare.com"];
        if INFRA.iter().any(|x| h == *x || h.ends_with(&format!(".{x}"))) {
            continue;
        }
        let tld = h.rsplit('.').next().unwrap_or("");
        if matches!(
            tld,
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "css" | "js" | "woff" | "ico" | "mp4"
        ) {
            continue;
        }
        if PLATFORM_SKIP.iter().any(|p| h == *p || h.ends_with(&format!(".{p}"))) {
            continue;
        }
        out.insert(h);
    }
}

struct PageHarvest {
    hosts: BTreeSet<String>,
    /// Channel-slug links (t.me/<slug>) discovered inside the page — frontier for next hops.
    next_slugs: BTreeSet<String>,
    /// Shortener/aggregate URLs (informational; logged not resolved tonight)
    shorteners: BTreeSet<String>,
}

fn parse_telegram_ssr(html: &str) -> PageHarvest {
    let mut out = PageHarvest {
        hosts: BTreeSet::new(),
        next_slugs: BTreeSet::new(),
        shorteners: BTreeSet::new(),
    };
    // telegram message bodies: strip tag soup but keep hrefs/texts
    harvest_hosts(html, &mut out.hosts);

    let slug_re = regex::Regex::new(r#"(?:t\.me|telegram\.me)/(?:s/)?(@?[A-Za-z0-9_]{4,32})"#).unwrap();
    let short_re =
        regex::Regex::new(r#"https?://(bit\.ly|tinyurl\.com|cutt\.ly|s\.id|tr\.ee|heylink\.me)/[A-Za-z0-9_/-]+"#)
            .unwrap();
    for cap in slug_re.captures_iter(html) {
        let slug = cap.get(1).map(|m| m.as_str().trim_start_matches('@').to_string()).unwrap_or_default();
        if slug.len() >= 4 {
            out.next_slugs.insert(slug);
        }
    }
    for m in short_re.find_iter(html) {
        out.shorteners.insert(m.as_str().to_string());
    }
    out
}

/// Aggregate-family fanout: an operator's aggregator page reveals TLD cousins
/// sharing the SAME brand-prefix (1mjudi.cc / .co / .live / .online).
/// Heuristic: harvest hosts, then emit brand-prefix siblings seen in hrefs.
fn harvest_aggregate(html: &str, out: &mut BTreeSet<String>) {
    harvest_hosts(html, out);
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub async fn run(slugs: Vec<String>, hops: usize, emit_slugs: bool) -> Result<(usize, usize), String> {
    let client = txclient();
    let stdout = std::io::stdout();
    let mut w = BufWriter::new(stdout.lock());
    let mut seen_slugs: BTreeSet<String> = slugs.iter().cloned().collect();
    let mut frontier = slugs;
    let mut candidates = 0usize;
    let mut pages = 0usize;

    for depth in 0..=hops {
        if frontier.is_empty() {
            break;
        }
        let mut next_frontier: Vec<String> = Vec::new();
        for slug in &frontier {
            let url = format!("https://t.me/s/{}", slug);
            let resp = match client.get(&url).send().await {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("!fetch [{}]: {e}", slug);
                    continue;
                }
            };
            let status = resp.status();
            if !status.is_success() {
                eprintln!("!http [{slug}] {status}");
                continue;
            }
            let html = match resp.text().await {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("!body [{slug}]: {e}");
                    continue;
                }
            };
            pages += 1;
            let harvest = parse_telegram_ssr(&html);
            for h in &harvest.hosts {
                let key = canon::canonical(&format!("https://{h}/")).unwrap_or_default();
                if key.is_empty() {
                    continue;
                }
                let _ = writeln!(w, "https://{h}/\ttgminer:d{depth}:{slug}");
                candidates += 1;
            }
            for agg_short in harvest.shorteners.iter().take(4) {
                let _ = writeln!(w, "{agg_short}\ttgminer-short:d{depth}:{slug}");
                candidates += 1;
            }

            // Frontier growth only on permitted depths
            if depth < hops && emit_slugs {
                for ns in &harvest.next_slugs {
                    if seen_slugs.insert(ns.clone()) {
                        next_frontier.push(ns.clone());
                    }
                }
            }
        }
        if !next_frontier.is_empty() {
            eprintln!("tgminer depth {depth}: {} pages, frontier +{}", pages, next_frontier.len());
        }
        frontier = next_frontier;
        tokio::time::sleep(Duration::from_millis(900)).await;
    }
    let _ = w.flush();
    Ok((candidates, pages))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telegram_html_harvest() {
        let html = r#"
        <div class="tgme_widget_message_text">Deposit via dana di
        <a href="https://sensationalslot77.vip/">sini</a> atau
        <a href="https://bandar Colt-88.NET/wd">link2</a>
        gabung grup: <a href="https://t.me/slotsultan_bot">grup</a>
        alt <a href="https://bit.ly/3xyz">mirror</a>
        logo.site is just an img ref https://cdn.telegram.org/img/logo_share.png</div>"#;
        let h = parse_telegram_ssr(html);
        assert!(h.hosts.contains("sensationalslot77.vip"));
        assert!(h.hosts.contains("bandarcolt-88.net") || h.hosts.contains("colt-88.net"),
            "hyphenated domain: {:?}", h.hosts);
        assert!(h.next_slugs.contains("slotsultan_bot"));
        assert!(h.shorteners.iter().any(|s| s.starts_with("https://bit.ly/")));
        assert!(!h.hosts.contains("cdn.telegram.org"));
        assert!(!h.hosts.iter().any(|x| x.ends_with(".png")));
    }

    #[test]
    fn decimals_not_hosts() {
        let mut out = BTreeSet::new();
        harvest_hosts("odds 0.073 dan 1.5x payout minimum bet 0.888 micro", &mut out);
        assert!(!out.contains("0.073"));
        assert!(!out.contains("0.888"));
        assert!(out.is_empty(), "got {out:?}"); // 1.5x filtered by tld-sanity
    }

    #[test]
    fn aggregate_fanout_same_brand() {
        let html = r#"
        <a href="https://1mjudi.cc/RFA02A13716">alt1</a>
        <a href="https://1mjudi.co/login">login</a>
        <a href="https://1mjudi.live/RFA02A13716">alt2</a>
        <a href="https://1mjudi.online/x">alt3</a>"#;
        let mut out = BTreeSet::new();
        harvest_aggregate(html, &mut out);
        assert!(out.contains("1mjudi.cc"));
        assert!(out.contains("1mjudi.co"));
        assert!(out.contains("1mjudi.live"));
        assert!(out.contains("1mjudi.online"));
    }
}
