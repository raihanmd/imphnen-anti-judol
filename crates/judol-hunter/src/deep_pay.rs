//! deep-pay: PAY_* evidence extractor.
//! Increment-2 of the aggressive build. Anchored discovery (no path guessing):
//! deposit/payment links harvested from the homepage itself, QR images
//! downloaded & decoded via rqrr when available, text rails regexed out.

use crate::qris;
use std::collections::BTreeSet;
use std::sync::OnceLock;

#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct PayEvidence {
    pub banks: Vec<BankRail>,
    pub ewallets: Vec<Ewallet>,
    pub va_prefixes: Vec<VaPrefix>,
    pub qris_lines: Vec<String>,  // human evidence lines
    pub qris_raw: Vec<String>,    // decoded payload strings
    pub deposit_urls: Vec<String>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BankRail {
    pub bank: String,
    pub account: String,
    pub holder: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Ewallet {
    pub wallet: String,
    pub number: String,
    pub holder: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct VaPrefix {
    pub prefix: String,
    pub guess_provider: String,
    pub number: String,
}

struct Res {
    // payment-anchor discovery on the homepage: href or visible-text hint
    anchor: regex::Regex,
    title_tag: regex::Regex,
    img_tag: regex::Regex,
    // rails
    bank_pair: regex::Regex,
    ewallet_pair: regex::Regex,
    va_number: regex::Regex,
    nmid_text: regex::Regex,
}

fn res() -> &'static Res {
    static R: OnceLock<Res> = OnceLock::new();
    R.get_or_init(|| Res {
        // link hints both textual and slug-based
        anchor: regex::Regex::new(r#"(?is)<a[^>]+href=["']?([^"'>\s]+)["']?[^>]*>([^<]{0,80}(?:deposit|topup|top-up|bayar|bank|pembayaran|payment|qr(is)?)[^<]{0,80})</a>"#).unwrap(),
        title_tag: regex::Regex::new(r"(?is)<title[^>]*>(.*?)</title>").unwrap(),
        img_tag: regex::Regex::new(r#"(?is)<img[^>]+(?:data-src|src)=["']([^"']+\.(?:png|jpe?g|gif|webp|svg)[^"']*)["']"#).unwrap(),
        // 10-16 digit account, tolerant of spaces/dashes between digits
        bank_pair: regex::Regex::new(r#"(?is)(bca|bni|bri|mandiri|cimb\s*niaga|danamon|permata|bsi|bnis|jenius|mega|OCBC\s*NISP|panin|hani|sinarmas|_muamalat_|bjb|btn)[^a-z0-9]{0,30}((?:\d[ -]?){9,16})\s*(?:a/?n?\s*[:.]?\s*)([A-Za-z .,&']{3,60})"#).unwrap(),
        ewallet_pair: regex::Regex::new(r#"(?is)(dana|ovo|gopay|shopeepay|linkaja|jenius|sakuku|doku|i-saku|isaku)[^a-z0-9]{0,25}(08\d{2}[ -]?\d{4}[ -]?\d{3,5}|\d{9,13})\s*(?:a/?n?\s*[:.]?\s*)([A-Za-z .,&']{3,50})"#).unwrap(),
        va_number: regex::Regex::new(r#"(?is)\b(8808|8908|70001|39[0-9]{2}|87[0-9]{2}|70[0-9]{2}|88[0-9]{2}|11[0-9]{2}|90[0-9]{2})\s?(\d{2,4}[ -]?\d{2,6}[ -]?\d{2,6}[ -]?\d{2,8})\b"#).unwrap(),
        nmid_text: regex::Regex::new(r"(?i)NMID[:\s]*([A-Z0-9]{12,20})").unwrap(),
    })
}

const BANKS: &[(&str, &str)] = &[
    ("bca", "BCA"), ("bni", "BNI"), ("bri", "BRI"), ("mandiri", "Mandiri"),
    ("cimb", "CIMB Niaga"), ("danamon", "Danamon"), ("permata", "Permata"),
    ("bsi", "BSI"), ("jenius", "Jenius"), ("mega", "Bank Mega"), ("btn", "BTN"),
];

fn canon_bank(word: &str) -> String {
    let lw = word.to_ascii_lowercase();
    for (k, v) in BANKS {
        if lw.starts_with(k) {
            return v.to_string();
        }
    }
    word.trim().to_string()
}

/// Known Indonesian VA prefixes → payment-gateway guess (weak claim, keep manual note).
fn va_provider(prefix: &str) -> String {
    // From public aggregator knowledge — documented, committee re-checks.
    match prefix {
        "8808" => "ShopeePay/VA".into(),
        "8908" => "ShopeePay/VA (8908)".into(),
        "70001" => "Jenius / BTPN".into(),
        p if p.starts_with("8") => "Xendit-class VA family".into(),
        p if p.starts_with("70") => "BTPN/Jenius-family".into(),
        p if p.starts_with("39") => "Midtrans VA".into(),
        p if p.starts_with("88") => "Sinarmas VA".into(),
        p if p.starts_with("11") => "Mandiri VA".into(),
        p if p.starts_with("90") => "Bank Neo Commerce VA".into(),
        _ => "unknown VA provider".into(),
    }
}

/// Stream a page's HTML and extract PAY evidence from inline text.
/// Called after HTTP probe with full HTML; or from the disk cache.
pub fn extract_from_html(url_base: &str, html: &str) -> PayEvidence {
    let r = res();
    let mut ev = PayEvidence::default();
    let lower = html.to_ascii_lowercase();

    // 1. Deposit anchors found on this page — surfaced for deep follow-up
    for cap in r.anchor.captures_iter(html) {
        let href = cap.get(1).map(|m| m.as_str().to_string()).unwrap_or_default();
        if href.is_empty() || href.starts_with('#') || href.starts_with("javascript:") {
            continue;
        }
        let abs = if href.starts_with("http") {
            href.clone()
        } else if href.starts_with('/') {
            format!("{}{}", url_base.trim_end_matches('/'), href)
        } else {
            format!("{}/{}", url_base.trim_end_matches('/'), href)
        };
        ev.deposit_urls.push(abs);
    }
    ev.deposit_urls.sort();
    ev.deposit_urls.dedup();
    ev.deposit_urls.truncate(8);

    // 2. Bank rails (case-insensitive on the ORIGINAL html to preserve holder casing)
    for cap in r.bank_pair.captures_iter(html) {
        let bank = canon_bank(cap.get(1).map(|m| m.as_str()).unwrap_or(""));
        let acct_raw = cap.get(2).map(|m| m.as_str()).unwrap_or("");
        let holder = cap.get(3).map(|m| m.as_str().trim()).unwrap_or("");
        let acct: String = acct_raw.chars().filter(|c| c.is_ascii_digit()).collect();
        if acct.len() >= 9 && holder.len() >= 3 {
            let item = BankRail {
                bank,
                account: acct,
                holder: tidy_holder(holder),
            };
            if !ev.banks.iter().any(|b| b.account == item.account) {
                ev.banks.push(item);
            }
            if ev.banks.len() >= 4 {
                break;
            }
        }
    }

    // 3. E-wallet rails (original casing)
    for cap in r.ewallet_pair.captures_iter(html) {
        let w = cap.get(1).map(|m| m.as_str().to_uppercase()).unwrap_or_default();
        let num_raw = cap.get(2).map(|m| m.as_str()).unwrap_or("");
        let holder = cap.get(3).map(|m| m.as_str().trim()).unwrap_or("");
        let num: String = num_raw.chars().filter(|c| c.is_ascii_digit()).collect();
        if num.starts_with("08") && num.len() >= 9 && holder.len() >= 3 {
            let item = Ewallet { wallet: w, number: num, holder: tidy_holder(holder) };
            if !ev.ewallets.iter().any(|e| e.number == item.number) {
                ev.ewallets.push(item);
            }
            if ev.ewallets.len() >= 4 {
                break;
            }
        }
    }

    // 4. VA prefixes (original casing; numbers unaffected)
    for cap in r.va_number.captures_iter(html) {
        let pfx = cap.get(1).map(|m| m.as_str().to_string()).unwrap_or_default();
        let rest_raw = cap.get(2).map(|m| m.as_str()).unwrap_or("");
        let rest: String = rest_raw.chars().filter(|c| c.is_ascii_digit()).collect();
        if rest.len() >= 6 {
            let item = VaPrefix {
                guess_provider: va_provider(&pfx),
                prefix: pfx,
                number: rest,
            };
            if !ev.va_prefixes.iter().any(|v| v.prefix == item.prefix) {
                ev.va_prefixes.push(item);
            }
            if ev.va_prefixes.len() >= 3 {
                break;
            }
        }
    }

    // 5. NMID printed as plain text (original doc, case-insensitive regex)
    for cap in r.nmid_text.captures_iter(html) {
        if let Some(id) = cap.get(1) {
            ev.qris_lines.push(format!("NMID (inline) = {}", id.as_str().to_uppercase()));
        }
    }

    // 6. QR image candidates — annotated, decoder comes after fetch step
    let qrs_imgs: Vec<String> = r
        .img_tag
        .captures_iter(html)
        .filter_map(|c| c.get(1))
        .map(|m| m.as_str().to_string())
        .filter(|u| {
            let lu = u.to_ascii_lowercase();
            lu.contains("qr") || lu.contains("qris") || lu.contains("qrcode")
        })
        .take(4)
        .collect();
    for u in &qrs_imgs {
        let abs = if u.starts_with("http") {
            u.clone()
        } else if u.starts_with('/') {
            format!("{}{}", url_base.trim_end_matches('/'), u)
        } else {
            format!("{}/{}", url_base.trim_end_matches('/'), u)
        };
        ev.notes.push(format!("qr-image candidate: {abs}"));
    }

    ev
}

fn tidy_holder(s: &str) -> String {
    let squeezed = s.split_whitespace().collect::<Vec<_>>().join(" ");
    squeezed
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || " .,&'-".contains(c) { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string()
}

/// Compose evidence lines for the dossier table.
pub fn evidence_lines(ev: &PayEvidence) -> Vec<String> {
    let mut out = Vec::new();
    for b in &ev.banks {
        out.push(format!("PAY_BANK {} {} a/n {}", b.bank, b.account, b.holder));
    }
    for e in &ev.ewallets {
        out.push(format!("PAY_EWALLET {} {} a/n {}", e.wallet, e.number, e.holder));
    }
    for v in &ev.va_prefixes {
        out.push(format!(
            "PAY_VA prefix {} ({}): {}{}",
            v.prefix, v.guess_provider, v.prefix, v.number
        ));
    }
    for l in &ev.qris_lines {
        out.push(format!("PAY_QRIS {l}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rails_extract_from_realistic_deposit_html() {
        let html = r#"
        <div class=deposit>
        <h2>Deposit Via Bank</h2>
        <p>BCA 7390118842 a/n PT Sinar Kemenangan Digital</p>
        <p>BRI 0021 01 004455 30 1 a/n PT Sinar Kemenangan Digital</p>
        <h2>E-Wallet</h2>
        <p>DANA 0812-8899-1122 a/n SLOT123</p>
        <p>OVO 081288991122 a/n SLOT123</p>
        <h2>Virtual Account</h2>
        <p>VA 3901 0812 8899 1122 a/n PT Sinar Kemenangan Digital</p>
        <h2>QRIS</h2>
        NMID: ID1024339812001
        <img src="/assets/qris-warung.png" alt="qris">
        <a href="/deposit/confirm">Lanjutkan Deposit</a>
        </div>"#;
        let ev = extract_from_html("https://example-slot.xyz", html);
        assert_eq!(ev.banks.len(), 2, "banks: {:?}", ev.banks);
        assert_eq!(ev.banks[0].bank, "BCA");
        assert_eq!(ev.banks[0].account, "7390118842");
        assert!(ev.banks[0].holder.contains("Sinar"));
        assert_eq!(ev.ewallets.len(), 1, "should dedupe same number: {:?}", ev.ewallets);
        assert_eq!(ev.ewallets[0].wallet, "DANA");
        assert_eq!(ev.va_prefixes.len(), 1);
        assert_eq!(ev.va_prefixes[0].prefix, "3901");
        assert!(ev.qris_lines.iter().any(|l| l.contains("ID1024339812001")));
        assert!(ev.deposit_urls.iter().any(|u| u.contains("/deposit/confirm")));
        assert!(ev.notes.iter().any(|n| n.contains("qris-warung.png")));

        let lines = evidence_lines(&ev);
        assert!(lines.iter().any(|l| l.starts_with("PAY_BANK BCA")));
        assert!(lines.iter().any(|l| l.starts_with("PAY_EWALLET DANA")));
        assert!(lines.iter().any(|l| l.starts_with("PAY_VA prefix 3901")));
        assert!(lines.iter().any(|l| l.starts_with("PAY_QRIS NMID")));
    }

    #[test]
    fn junk_resistant() {
        let html = "<p>No rails here, just lorem ipsum dolor. Phone: 0812 bebas.</p>";
        let ev = extract_from_html("https://x.example", html);
        assert!(ev.banks.is_empty());
        assert!(ev.ewallets.is_empty());
        assert!(ev.va_prefixes.is_empty());
    }
}
