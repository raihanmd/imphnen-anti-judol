//! Kartu konten: extraction of title, og:*, external hosts, visible text.
//! Regex/DOM-lite on purpose: hunt-cards do not need a full DOM engine, and
//! poisoned/AMP pages must still yield a usable card.

use std::collections::BTreeSet;
use std::sync::OnceLock;

pub struct Card {
    pub title: String,
    pub og_site_name: String,
    pub og_title: String,
    pub og_image_host: String,
    pub ext_hosts: Vec<String>,
    pub visible_words: usize,
    pub text_sample: String, // first ~4KB of stripped visible text
    pub body_bytes: usize,
}

struct Res {
    meta: regex::Regex,
    title_tag: regex::Regex,
    script_style: regex::Regex,
    comment: regex::Regex,
    tag: regex::Regex,
    abs_url: regex::Regex,
}

fn res() -> &'static Res {
    static RES: OnceLock<Res> = OnceLock::new();
    RES.get_or_init(|| Res {
        meta: regex::Regex::new(r#"(?i)<meta\b[^>]*>"#).unwrap(),
        title_tag: regex::Regex::new(r"(?is)<title[^>]*>(.*?)</title>").unwrap(),
        script_style: regex::Regex::new(r"(?is)<script\b[^>]*>.*?</script>|<style\b[^>]*>.*?</style>|<noscript\b[^>]*>.*?</noscript>").unwrap(),
        comment: regex::Regex::new(r"(?s)<!--.*?-->").unwrap(),
        tag: regex::Regex::new(r"<[^>]+>").unwrap(),
        abs_url: regex::Regex::new(r#"https?://[a-zA-Z0-9.-]+\.[a-z]{2,}[^\s"'<>)]*"#).unwrap(),
    })
}

fn capture_between<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let i = s.find(open)?;
    let rest = &s[i + open.len()..];
    let j = rest.find(close)?;
    Some(&rest[..j])
}

fn meta_value(html: &str, prop: &str) -> String {
    for m in res().meta.find_iter(html) {
        let tag = m.as_str();
        if tag.contains(prop) {
            if let Some(c) = capture_between(tag, "content=\"", "\"")
                .or_else(|| capture_between(tag, "content='", "'"))
            {
                let dec = basic_unescape(&c);
                if !dec.trim().is_empty() {
                    return dec;
                }
            }
        }
    }
    String::new()
}

/// Strip scripts/styles/comments/tags, collapse whitespace, decode common entities.
pub fn visible_text(html: &str) -> String {
    let r = res();
    let no_comments = r.comment.replace_all(html, "");
    let no_script = r.script_style.replace_all(&no_comments, "");
    let no_tags = r.tag.replace_all(&no_script, " ");
    let decoded = basic_unescape(&no_tags);
    let mut out = String::with_capacity(4096.min(decoded.len()));
    let mut prev_space = true;
    for ch in decoded.chars() {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
        if out.len() > 16_384 {
            break;
        }
    }
    out
}

fn basic_unescape(s: &str) -> String {
    s.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

pub fn host_of(url: &str) -> String {
    let rest = url.split_once("//").map(|(_, r)| r).unwrap_or(url);
    let auth_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    rest[..auth_end]
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
}

/// Convenience alias used by probe (host of an arbitrary URL).
pub fn card_host_of(url: &str) -> String {
    host_of(url)
}


pub fn extract_card(host: &str, html: &str) -> Card {
    let r = res();
    let og_title = meta_value(html, "og:title");
    let title = r
        .title_tag
        .captures(html)
        .and_then(|c| c.get(1))
        .map(|m| basic_unescape(m.as_str().trim()))
        .filter(|t| !t.is_empty())
        .unwrap_or(og_title.clone());

    let og_site_name = meta_value(html, "og:site_name");
    let og_image = meta_value(html, "og:image");
    let og_image_host = if og_image.is_empty() {
        String::new()
    } else {
        host_of(&og_image)
    };

    let text = visible_text(html);
    let visible_words = text.split_whitespace().count();

    // External hosts: absolute URLs whose host is neither ours nor a parent/child of ours.
    let mut ext: BTreeSet<String> = BTreeSet::new();
    for m in r.abs_url.find_iter(html) {
        let h = host_of(m.as_str());
        if h.is_empty()
            || h == host
            || h.ends_with(&format!(".{host}"))
            || host.ends_with(&format!(".{h}"))
        {
            continue;
        }
        ext.insert(h);
        if ext.len() >= 64 {
            break;
        }
    }

    Card {
        title,
        og_site_name,
        og_title,
        og_image_host,
        ext_hosts: ext.into_iter().collect(),
        visible_words,
        text_sample: text.chars().take(4096).collect(),
        body_bytes: html.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_kartu_from_amp_clone() {
        // miniature of the observed pages.dev clone structure
        let html = r#"
        <!doctype html><html amp lang="id"><head>
        <title>GCF REDD+ Results-Based Payments Indonesia</title>
        <meta property="og:site_name" content="SLOTGACOR">
        <meta property="og:image" content="https://sanmarcopads.it/wp/img.jpg">
        <link href="https://fonts.gstatic.com/f.woff2" rel="preload">
        </head><body>
        <script>var tracking=1;</script>
        <a href="https://samberl303.teuku3283.workers.dev/">masuk</a>
        <p>Bonus new member deposit 10rb via QRIS WD cepat maxwin</p>
        </body></html>"#;
        let card = extract_card("redd-kehutanan-go-id.pages.dev", html);
        assert_eq!(card.title, "GCF REDD+ Results-Based Payments Indonesia");
        assert_eq!(card.og_site_name, "SLOTGACOR");
        assert_eq!(card.og_image_host, "sanmarcopads.it");
        assert!(card.ext_hosts.contains(&"samberl303.teuku3283.workers.dev".to_string()));
        assert!(card.visible_words >= 6);
        assert!(card.text_sample.contains("maxwin"));
        assert!(!card.text_sample.contains("var tracking")); // script stripped
    }

    #[test]
    fn entities_decoded_and_meta_fallback() {
        let card = extract_card("x.example", "<title>RTP &amp; Gacor</title><p>a</p>");
        assert!(card.title.contains("RTP") && card.title.contains("Gacor"));
        // no <title>? fall back to og:title
        let card2 = extract_card(
            "y.example",
            "<meta property=\"og:title\" content=\"Judol Fake\"><p>hi</p>",
        );
        assert_eq!(card2.title, "Judol Fake");
    }
}
