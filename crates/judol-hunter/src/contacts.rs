//! contacts: extract identity / contact rails (WhatsApp, Telegram, IG,
//! Facebook, TikTok, phone, email, livechat SDK) from fetched HTML — one more
//! evidence axis tying domains to real operators.

use std::collections::BTreeSet;
use std::sync::OnceLock;

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Contacts {
    pub whatsapp: Vec<String>,      // wa.me/<number> / api.whatsapp links
    pub telegram: Vec<String>,      // t.me/<slug>
    pub instagram: Vec<String>,     // instagram.com/<handle>
    pub facebook: Vec<String>,      // fb links/page names
    pub tiktok: Vec<String>,
    pub phones: Vec<String>,        // raw indonesian mobile numbers in text
    pub emails: Vec<String>,
    pub livechat_widgets: Vec<String>, // zendesk/tawk/tp/chatrocket fingerprint
    pub domains_shared: BTreeSet<String>, // sibling-fanout targets
    pub apk_links: Vec<String>,         // android app distribution
    pub canonical: Vec<String>,          // <link rel=canonical> → operator-origin site
    pub amphtml: Vec<String>,            // <link rel=amphtml> → AMP clones
    pub alternates: Vec<String>,         // <link rel=alternate> → mirrors/i18n
    pub google_verification: Vec<String>, // site-verification tokens (operator-tracking across domains!)
    pub meta_keywords: Vec<String>,      // meta keywords stuffing signature
}

struct Res {
    wa: regex::Regex,
    tg: regex::Regex,
    ig: regex::Regex,
    fb: regex::Regex,
    tt: regex::Regex,
    phone: regex::Regex,
    email: regex::Regex,
    livechat: regex::Regex,
    apk: regex::Regex,
    href: regex::Regex,
    canonical: regex::Regex,
    amphtml: regex::Regex,
    alternate: regex::Regex,
    gs_verify: regex::Regex,
    keywords: regex::Regex,
}

fn res() -> &'static Res {
    static R: OnceLock<Res> = OnceLock::new();
    R.get_or_init(|| Res {
        wa: regex::Regex::new(r#"(?:https?:)?//(?:api\.whatsapp\.com/send\?phone=|wa\.me/|chat\.whatsapp\.com/invite/|whatsapp:)\+?([0-9]{8,16}|[A-Za-z0-9_-]{8,40})"#).unwrap(),
        tg: regex::Regex::new(r#"(?:https?:)?//(?:t\.me|telegram\.me)/([A-Za-z0-9_]{4,32})"#).unwrap(),
        ig: regex::Regex::new(r#"(?:https?:)?//(?:www\.)?instagram\.com/(?:p/)?([A-Za-z0-9_.]{3,40})/?["'#?]"#).unwrap(),
        fb: regex::Regex::new(r#"(?:https?:)?//(?:www\.|m\.)?facebook\.com/(?:profile\.php\?id=)?([A-Za-z0-9_.-]{3,50})"#).unwrap(),
        tt: regex::Regex::new(r#"(?:https?:)?//(?:www\.)?tiktok\.com/@([A-Za-z0-9_.]{2,32})"#).unwrap(),
        phone: regex::Regex::new(r#"\b(?:08|628|62)\d{2}[\s-]?\d{3,4}[\s-]?\d{3,5}\b"#).unwrap(),
        email: regex::Regex::new(r#"\b([a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,12})\b"#).unwrap(),
        livechat: regex::Regex::new(r#"(zendesk|zdassets|tawk\.to|crisp\.chat|livechatinc|intercom\.io|tidio|chatfuel|watzap|wablas|fonnte)"#).unwrap(),
        apk: regex::Regex::new(r#"href=["']([^"']+\.apk[^"']{0,60})["']"#).unwrap(),
        href: regex::Regex::new(r#"href=["']([^"']+)["']"#).unwrap(),
        canonical: regex::Regex::new(r#"(?i)<link[^>]+rel=["']canonical["'][^>]+href=["']([^"']{5,200})["']"#).unwrap(),
        amphtml: regex::Regex::new(r#"(?i)<link[^>]+rel=["']amphtml["'][^>]+href=["']([^"']{5,200})["']"#).unwrap(),
        alternate: regex::Regex::new(r#"(?i)<link[^>]+rel=["']alternate["'][^>]+href=["']([^"']{5,200})["']"#).unwrap(),
        gs_verify: regex::Regex::new(r#"(?i)<meta[^>]+name=["']google-site-verification["'][^>]+content=["']([^"']{5,200})["']"#).unwrap(),
        keywords: regex::Regex::new(r#"(?i)<meta[^>]+name=["']keywords["'][^>]+content=["']([^"']{5,400})["']"#).unwrap(),
    })
}

fn normalize_phone(raw: &str) -> String {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.starts_with("628") && digits.len() >= 11 { format!("0{}", &digits[2..]) }
    else if digits.starts_with("62") && digits.len() >= 10 { format!("0{}", &digits[2..]) }
    else { digits }
}

pub fn extract(html: &str, base_host: &str) -> Contacts {
    let r = res();
    let mut c = Contacts::default();

    for m in r.wa.captures_iter(html) {
        if let Some(num) = m.get(1) {
            let n = num.as_str().to_string();
            // differentiate invite-links from direct numbers
            let entry = if n.chars().all(|ch| ch.is_ascii_digit()) {
                format!("wa.me/{}", normalize_phone(&n))
            } else { format!("chat.whatsapp.com/{n}") };
            if !c.whatsapp.contains(&entry) { c.whatsapp.push(entry); }
        }
    }
    for m in r.tg.captures_iter(html) {
        let slug = format!("t.me/{}", m.get(1).map(|x| x.as_str()).unwrap_or(""));
        if !slug.ends_with("/s") && !c.telegram.contains(&slug) { c.telegram.push(slug); }
    }
    for m in r.ig.captures_iter(html) {
        let h = format!("instagram.com/{}", m.get(1).map(|x| x.as_str()).unwrap_or(""));
        if !h.ends_with("instagram.com/") && !c.instagram.contains(&h) { c.instagram.push(h); }
    }
    for m in r.fb.captures_iter(html) {
        let v = m.get(1).map(|x| x.as_str()).unwrap_or("");
        if v.len() > 3 && v != "sharer" && v != "dialog" && !v.starts_with("plugin"){
            let f = format!("facebook.com/{v}");
            if !c.facebook.contains(&f) { c.facebook.push(f); }
        }
    }
    for m in r.tt.captures_iter(html) {
        let t = format!("tiktok.com/@{}", m.get(1).map(|x| x.as_str()).unwrap_or(""));
        if !c.tiktok.contains(&t) { c.tiktok.push(t); }
    }
    // raw phone printed in body (deposit/CS text)
    let text_only = {
        // naive strip tags
        let mut s = String::with_capacity(html.len());
        let mut inside = false;
        for ch in html.chars() {
            match ch { '<' => inside = true, '>' => inside = false, _ if !inside => s.push(ch), _=>{} }
        }
        s
    };
    for m in r.phone.captures_iter(&text_only) {
        let p = normalize_phone(m.get(0).map(|x| x.as_str()).unwrap_or(""));
        if p.len() >= 10 && p.starts_with("08") && !c.phones.contains(&p) { c.phones.push(p); }
        if c.phones.len() >= 6 { break; }
    }
    for m in r.email.captures_iter(&text_only.to_lowercase()) {
        let e = m.get(1).map(|x| x.as_str().to_string()).unwrap_or_default();
        if e.contains(base_host) || e.ends_with(".id") || e.ends_with(".com") {
            if !c.emails.contains(&e) { c.emails.push(e); }
        }
        if c.emails.len() >= 5 { break; }
    }
    for m in r.livechat.captures_iter(html) {
        let svc = m.get(1).map(|x| x.as_str().to_string()).unwrap_or_default();
        if !c.livechat_widgets.contains(&svc) { c.livechat_widgets.push(svc); }
    }
    for m in r.apk.captures_iter(html) {
        let mut u = m.get(1).map(|x| x.as_str().to_string()).unwrap_or_default();
        if u.starts_with('/') { u = format!("https://{base_host}{u}"); }
        if !u.starts_with("http") { continue; }
        if !c.apk_links.contains(&u) { c.apk_links.push(u); }
    }
    // SEO Tracks: canonical/amphtml/alternate reveal CLUSTER-together domains.
    for cap in r.canonical.captures_iter(html) {
        let u = cap.get(1).map(|x| x.as_str().to_string()).unwrap_or_default();
        if !u.is_empty() && !c.canonical.contains(&u) { c.canonical.push(u); }
    }
    for cap in r.amphtml.captures_iter(html) {
        let u = cap.get(1).map(|x| x.as_str().to_string()).unwrap_or_default();
        if !u.is_empty() && !c.amphtml.contains(&u) { c.amphtml.push(u); }
    }
    for cap in r.alternate.captures_iter(html) {
        let u = cap.get(1).or_else(|| cap.get(2)).map(|x| x.as_str().to_string()).unwrap_or_default();
        if !u.is_empty() && !c.alternates.contains(&u) && !c.amphtml.contains(&u) {
            c.alternates.push(u);
        }
    }
    for cap in r.gs_verify.captures_iter(html) {
        let t = cap.get(1).map(|x| x.as_str().to_string()).unwrap_or_default();
        if !t.is_empty() && !c.google_verification.contains(&t) { c.google_verification.push(t); }
    }
    for cap in r.keywords.captures_iter(html) {
        let t = cap.get(1).map(|x| x.as_str().to_string()).unwrap_or_default();
        if !t.is_empty() { c.meta_keywords.push(t); }
    }
    // Cross-domain sibling fanout: external same-brand hrefs (excluding platform CDNs)
    for m in r.href.captures_iter(html) {
        let u = m.get(1).map(|x| x.as_str()).unwrap_or("");
        if !u.starts_with("http") || !u.contains('.') { continue; }
        let host: String = u.split("//").nth(1).unwrap_or("").split('/').next().unwrap_or("").to_lowercase();
        if host.len() < 4 || host == base_host || host.ends_with(base_host) { continue; }
        if ["googleapis.com","gstatic.com","cloudflare.com","jsdelivr.net","cdnjs.cloudflare.com","ampproject.org","facebook.net","w3.org","schema.org","youtube.com","blogspot.com"].iter().any(|cd| host.ends_with(cd)) { continue; }
        if host.split('.').last().map(|t| ["com","net","org","xyz","vip","site","info","online","io","my.id","web.id","id","cc","app","live"].contains(&t)).unwrap_or(false) {
            c.domains_shared.insert(host);
        }
        if c.domains_shared.len() >= 30 { break; }
    }
    c
}

/// Human lines for the dossier §"Identity/Contact".
pub fn evidence_lines(c: &Contacts) -> Vec<String> {
    let mut out = Vec::new();
    for w in &c.whatsapp { out.push(format!("WHATSAPP {w}")); }
    for t in &c.telegram { out.push(format!("TELEGRAM {t}")); }
    for i in &c.instagram { out.push(format!("INSTAGRAM {i}")); }
    for f in &c.facebook { out.push(format!("FACEBOOK {f}")); }
    for t in &c.tiktok { out.push(format!("TIKTOK {t}")); }
    for p in &c.phones { out.push(format!("PHONE {p}")); }
    for e in &c.emails { out.push(format!("EMAIL {e}")); }
    for l in &c.livechat_widgets { out.push(format!("LIVECHAT-SDK {l}")); }
    for a in &c.apk_links { out.push(format!("APK {a}")); }
    for u in &c.canonical { out.push(format!("CANONICAL {u}")); }
    for u in &c.amphtml { out.push(format!("AMPHTML {u}")); }
    for u in &c.alternates { out.push(format!("ALTERNATE {u}")); }
    for t in &c.google_verification { out.push(format!("GSITE-VERIFY {t}")); }
    for k in c.meta_keywords.iter().take(2) { out.push(format!("META-KEYWORDS {k}")); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
    <html><head><title>NenekTogel</title></head><body>
    <a href="https://wa.me/628975338464">WA CS</a>
    <a href="https://api.whatsapp.com/send?phone=6281234567890">alt WA</a>
    <a href="https://t.me/nenekhoki88">TG channel</a>
    <a href="https://t.me/nenekkusayang">TG backup</a>
    <a href="https://instagram.com/nenektogel4d.official/">IG</a>
    <a href="https://www.facebook.com/nenektogelfanpage/">FB page</a>
    <a href="https://tiktok.com/@nenektogelofficial">TT</a>
    <a href="https://bsapp.stableconnects.com/nenek/nenek_1_52.apk">download APK</a>
    <p>Hubungi CS kami di 0852-1234-5678 atau email support@nenektogel4d.com</p>
    <script src="https://static.zdassets.com/kr_loader.js"></script>
    <a href="https://kubutogel.org/">partner mirror</a>
    </body></html>"#;

    #[test]
    fn all_channels_extracted() {
        let c = extract(SAMPLE, "nenekmorsaku.tokosepatujambi.online");
        assert!(c.whatsapp.iter().any(|w| w.contains("8975338464") || w.contains("81234567890")), "wa: {:?}", c.whatsapp);
        assert!(c.telegram.iter().any(|t| t.contains("nenekhoki88")));
        assert!(c.telegram.iter().any(|t| t.contains("nenekkusayang")));
        assert!(c.instagram.iter().any(|i| i.contains("nenektogel4d")));
        assert!(c.facebook.iter().any(|f| f.contains("nenektogelfanpage")));
        assert!(c.tiktok.iter().any(|t| t.contains("nenektogelofficial")));
        assert!(c.apk_links.iter().any(|a| a.ends_with(".apk")));
        assert!(c.emails.iter().any(|e| e.contains("nenektogel4d.com")));
        assert!(c.livechat_widgets.iter().any(|l| l.contains("zdassets") || l.to_lowercase().contains("zendesk")));
        assert!(c.domains_shared.iter().any(|d| d.contains("kubutogel")));
        let lines = evidence_lines(&c);
        assert!(lines.iter().any(|l| l.starts_with("WHATSAPP ")));
        assert!(lines.iter().any(|l| l.starts_with("TELEGRAM ")));
        assert!(lines.iter().any(|l| l.starts_with("APK ")));
    }

    #[test]
    fn seo_tracks_extracted() {
        let sample = r#"
        <link rel="canonical" href="https://nenektogel4d-1.com/" />
        <link rel="amphtml" href="https://amp.nenektogel4ddhb2.com/" />
        <link rel="alternate" href="https://nenektogel4d-1.com/" media="only screen and (max-width: 640px)">
        <meta name="google-site-verification" content="0TIp49X5ypSiEicOmGOYisXPXUhIk-lY40LK64bLR_Q" />
        <meta name="keywords" content="nenektogel4d, nenektogel, login nenektogel4d" />
        "#;
        let c = extract(sample, "nenekmorsaku.tokosepatujambi.online");
        assert!(c.canonical.iter().any(|u| u.contains("nenektogel4d-1.com")));
        assert!(c.amphtml.iter().any(|u| u.contains("nenektogel4ddhb2.com")));
        assert!(c.alternates.iter().any(|u| u.contains("nenektogel4d-1.com") || u.contains("nenektogel4ddhb2.com")), "alts: {:?}", c.alternates);
        assert!(c.google_verification.iter().any(|t| t.starts_with("0TIp49X5")));
        assert!(c.meta_keywords.iter().any(|k| k.contains("nenektogel")));
        let lines = evidence_lines(&c);
        assert!(lines.iter().any(|l| l.starts_with("CANONICAL ")));
        assert!(lines.iter().any(|l| l.starts_with("GSITE-VERIFY ")));
    }

    #[test]
    fn phone_normalizer() {
        assert_eq!(normalize_phone("628975338464"), "08975338464");
        assert_eq!(normalize_phone("62 812-3456-789"), "08123456789");
        assert_eq!(normalize_phone("08123456789"), "08123456789");
    }
}
