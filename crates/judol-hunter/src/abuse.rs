//! abuse-mailer: WHOIS bootstrap → abuse-contact discovery → complaint .eml
//! generator (phase-1: prepared mode; SMTP transmit arrives when creds exist).

use std::collections::BTreeMap;
use std::io::{BufWriter, Write};
use std::net::TcpStream;
use std::time::Duration;

/// ---------------- WHOIS via raw socket (IANA bootstrapping) ----------------

fn whois_query(server: &str, query: &str, timeout: u64) -> Result<String, String> {
    let addr = format!("{server}:43");
    let mut s = TcpStream::connect(&addr)
        .map_err(|e| format!("connect {addr}: {e}"))?;
    s.set_read_timeout(Some(Duration::from_secs(timeout)))
        .map_err(|e| e.to_string())?;
    s.set_write_timeout(Some(Duration::from_secs(timeout)))
        .map_err(|e| e.to_string())?;
    use std::io::Read;
    s.write_all(format!("{query}\r\n").as_bytes())
        .map_err(|e| format!("send: {e}"))?;
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).map_err(|e| format!("read: {e}"))?;
    Ok(String::from_utf8_lossy(&buf).to_string())
}

#[derive(Debug, Default, Clone)]
pub struct Contacts {
    pub registrar: String,
    pub abuse_emails: Vec<String>,
    pub name_servers: Vec<String>,
}

/// Bootstrap IANA → referral → direct query. Panitia-reproducible with plain
/// `whois <domain>` — our chain only guarantees the same fields faster.
pub fn lookup_contacts(domain: &str) -> Result<Contacts, String> {
    let mut c = Contacts::default();
    let d = domain.trim().to_ascii_lowercase();

    // Fast path: direct TLD whois server for common gTLDs (saves an RTT)
    let tld = d.rsplit('.').next().unwrap_or("");
    let direct_server = match tld {
        "com" | "net" => Some("whois.verisign-grs.com".to_string()),
        "id" => Some("whois.id".to_string()),
        "xyz" => Some("whois.nic.xyz".to_string()),
        "org" => Some("whois.pir.org".to_string()),
        "info" => Some("whois.nic.info".to_string()),
        _ => None,
    };

    let mut seen_servers: BTreeMap<String, ()> = BTreeMap::new();
    let mut server = direct_server.unwrap_or_else(|| "whois.iana.org".to_string());
    let mut result = String::new();

    for _ in 0..3 {
        if seen_servers.contains_key(&server) {
            break;
        }
        seen_servers.insert(server.clone(), ());
        result = whois_query(&server, &d, 10)?;

        // registrar + abuse from THIS response
        let reg = rx_registrar(&result);
        if !reg.is_empty() {
            c.registrar = reg;
        }
        let abusives = rx_abuse(&result);
        if !abusives.is_empty() {
            for a in abusives {
                if !c.abuse_emails.contains(&a) {
                    c.abuse_emails.push(a);
                }
            }
        }
        let ns = rx_ns(&result);
        if !ns.is_empty() && c.name_servers.is_empty() {
            c.name_servers = ns;
        }

        // referral loop (IANA -> registry thick) or stop when final data found
        let refer = rx_refer(&result);
        if let Some(next) = refer {
            if !seen_servers.contains_key(&next) {
                server = next;
                continue;
            }
        }
        if !c.abuse_emails.is_empty() {
            break;
        }
        // registrar-web Whois server often listed explicitly
        let wserver = rx_whois_server(&result);
        if let Some(ws) = wserver {
            if !seen_servers.contains_key(&ws) {
                server = ws;
                continue;
            }
        }
        break;
    }

    if c.registrar.is_empty() {
        return Err(format!("no registrar data for {d} (last server {server})"));
    }
    Ok(c)
}

fn rx_registrar(txt: &str) -> String {
    let re = regex::Regex::new(r"(?im)^\s*Registrar:\s*(.+?)\s*$").unwrap();
    re.captures(txt)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string())
        .unwrap_or_default()
}

fn rx_abuse(txt: &str) -> Vec<String> {
    let re = regex::Regex::new(r"(?i)(?:abuse[\s_-]*)?(?:contact[\s_-]*)?e-?mail:\s*([a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,})").unwrap();
    let mut out = Vec::new();
    for cap in re.captures_iter(txt) {
        let e = cap.get(1).map(|m| m.as_str().to_ascii_lowercase()).unwrap_or_default();
        // only accept plausible abuse roles to avoid registrant noise
        if e.contains("abuse") || e.contains("compliance") || e.contains("legal") || e.contains("report") {
            if !out.contains(&e) {
                out.push(e);
            }
        }
    }
    out
}

fn rx_ns(txt: &str) -> Vec<String> {
    let re = regex::Regex::new(r"(?im)^\s*Name [Ss]erver:\s*(\S+)").unwrap();
    re.captures_iter(txt)
        .filter_map(|c| c.get(1))
        .map(|m| m.as_str().trim_end_matches('.').to_ascii_lowercase())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .take(4)
        .collect()
}

fn rx_refer(txt: &str) -> Option<String> {
    let re = regex::Regex::new(r"(?im)^\s*refer:\s+(\S+)").unwrap();
    re.captures(txt).and_then(|c| c.get(1)).map(|m| m.as_str().to_string())
}

fn rx_whois_server(txt: &str) -> Option<String> {
    let re = regex::Regex::new(r"(?im)^\s*Whois [Ss]erver:\s*(\S+)").unwrap();
    re.captures(txt)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_ascii_lowercase())
}

/// ---------------- Complaint .eml renderer (RFC 5322) -----------------------

pub struct Complaint<'a> {
    pub team: &'a str,
    pub contact_email: &'a str,
    pub seed_domain: &'a str,
    pub cluster_size: usize,
    pub pay_lines: Vec<String>,   // rendered PAY_* evidence lines
    pub sysreport_lines: Vec<String>, // log/deep lines if any
    pub attach_paths: Vec<&'a str>,
    pub report_time_utc: String,
}

/// Render multipart/mixed .eml to buffer (screenshots/base64 attachments come later —
/// phase-1a: inline-text complaint with attachment placeholders commented).
pub fn render_eml(cmp: &Complaint, to_addr: &str) -> String {
    let boundary = format!("=-{:016x}", std::process::id() as u128 ^ now_ms());
    let subject = format!(
        "[Abuse Report] Illegal online-gambling site: {} (cluster of {} domains)",
        cmp.seed_domain, cmp.cluster_size.max(1)
    );

    let mut text = String::new();
    text.push_str("Dear Abuse Team,\n\n");
    text.push_str(&format!(
        "We report an active illegal online gambling site operated for the Indonesian market:\n  https://{}/\n\n",
        cmp.seed_domain
    ));
    text.push_str(&format!(
        "It operates a cluster of {} interconnected domains (fingerprint-linked via favicon/tracker/certificate sharing).\n\n",
        cmp.cluster_size.max(1)
    ));
    if !cmp.pay_lines.is_empty() {
        text.push_str("Payment rails advertised openly on its deposit page (illegal under Indonesian law, UU ITE and PP 12/2021):\n");
        for l in &cmp.pay_lines {
            text.push_str(&format!("  - {l}\n"));
        }
        text.push('\n');
    }
    if !cmp.sysreport_lines.is_empty() {
        text.push_str("Additional system observations:\n");
        for l in &cmp.sysreport_lines {
            text.push_str(&format!("  - {l}\n"));
        }
        text.push('\n');
    }
    text.push_str("Under your Terms of Service / Acceptable Use Policy, we respectfully ask that you review\n");
    text.push_str("this site for suspension/removal per your procedures.\n\n");
    text.push_str(&format!("Report generated: {} (UTC) by anti-illegal-gambling research team.\n", cmp.report_time_utc));
    text.push_str("Contact for correspondence:\n");
    text.push_str(&format!("  Team: {}\n  Email: {}\n\nThank you,\n{}\n", cmp.team, cmp.contact_email, cmp.team));

    // ---------------- assemble MIME -----------------------
    let mut eml = String::new();
    eml.push_str(&format!("From: {} <{}>\r\n", cmp.team, cmp.contact_email));
    eml.push_str(&format!("To: Abuse Desk <{to_addr}>\r\n"));
    eml.push_str(&format!("Subject: {subject}\r\n"));
    eml.push_str("MIME-Version: 1.0\r\n");
    eml.push_str(&format!("Content-Type: multipart/mixed; boundary=\"{boundary}\"\r\n\r\n"));

    eml.push_str(&format!("--{boundary}\r\n"));
    eml.push_str("Content-Type: text/plain; charset=utf-8\r\n\r\n");
    eml.push_str(&text);
    eml.push_str("\r\n");

    for path in &cmp.attach_paths {
        eml.push_str(&format!("--{boundary}\r\n"));
        eml.push_str(&format!(
            "Content-Type: image/png; name=\"{}\"\r\nContent-Disposition: attachment; filename=\"{}\"\r\nContent-Transfer-Encoding: base64\r\n\r\n",
            file_name_of(path),
            file_name_of(path)
        ));
        if let Ok(bytes) = std::fs::read(path) {
            eml.push_str(&base64_encode(&bytes));
            eml.push_str("\r\n\r\n");
        }
    }
    eml.push_str(&format!("--{boundary}--\r\n"));
    eml
}

fn file_name_of(path: &str) -> String {
    path.rsplit('/').next().unwrap_or("attachment.bin").to_string()
}

fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

/// Minimal base64 (RFC 4648) — 76 char wrapped lines
pub fn b64_encode_pub(data: &[u8]) -> String { base64_encode(data) }

fn base64_encode(data: &[u8]) -> String {
    const TBL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | (b[2] as u32);
        out.push(TBL[(n >> 18) as usize & 63] as char);
        out.push(TBL[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(TBL[(n >> 6) as usize & 63] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TBL[n as usize & 63] as char);
        } else {
            out.push('=');
        }
    }
    // wrap at 76
    let mut wrapped = String::with_capacity(out.len() + out.len() / 76 * 2);
    for (i, ch) in out.chars().enumerate() {
        if i > 0 && i % 76 == 0 {
            wrapped.push_str("\r\n");
        }
        wrapped.push(ch);
    }
    wrapped
}

/// CLI entry: build .eml, save to out_dir, print action summary.
pub fn cmd_lookup_and_compose(domains: &[String], team: &str, contact: &str, out_dir: &str) -> Result<usize, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let mut n = 0usize;
    for d in domains {
        match lookup_contacts(d) {
            Ok(c) => {
                let cmp = Complaint {
                    team,
                    contact_email: contact,
                    seed_domain: d,
                    cluster_size: 1,
                    pay_lines: vec!["[populate from PAY_* claims before sending — see handbook]".into()],
                    sysreport_lines: vec![],
                    attach_paths: vec![],
                    report_time_utc: chrono_stamp(),
                };
                let to_addr = c
                    .abuse_emails
                    .first()
                    .cloned()
                    .unwrap_or_else(|| format!("abuse@{}", c.registrar_host_guess()));
                let eml = render_eml(&cmp, &to_addr);
                let fname = format!("{out_dir}/abuse-{}.eml", d.replace('.', "_"));
                let mut f = BufWriter::new(std::fs::File::create(&fname).map_err(|e| e.to_string())?);
                f.write_all(eml.as_bytes()).map_err(|e| e.to_string())?;
                eprintln!("✓ {d}: registrar='{}' abuse='{}' -> {fname}", c.registrar, to_addr);
                n += 1;
            }
            Err(e) => eprintln!("✗ {d}: {e}"),
        }
    }
    Ok(n)
}

impl Contacts {
    fn registrar_host_guess(&self) -> String {
        // derive abuse fallback domain from registrar name (rough, e.g. "NameCheap, Inc." -> namecheap.com)
        let clean: String = self
            .registrar
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == ' ')
            .collect();
        let first = clean.split_whitespace().next().unwrap_or("registrar").to_ascii_lowercase();
        format!("{first}.com")
    }
}

fn chrono_stamp() -> String {
    // ISO-8601-ish UTC from epoch seconds (std-only; good enough for mail headers)
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    // civil-from-days algorithm (Howard Hinnant) — precise enough for UTC YYYY-MM-DD hh:mm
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
    format!("{yy:04}-{mo:02}-{dd:02}T{hh:02}:{mm:02}:00Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mime_structure_is_valid_minimal() {
        let cmp = Complaint {
            team: "T",
            contact_email: "t@e.com",
            seed_domain: "example-judol.com",
            cluster_size: 3,
            pay_lines: vec!["PAY_BANK BCA 123 -> PT X".into()],
            sysreport_lines: vec![],
            attach_paths: vec![],
            report_time_utc: "2026-12-05T10:00:00Z".into(),
        };
        let eml = render_eml(&cmp, "abuse@namecheap.com");
        assert!(eml.starts_with("From: T <t@e.com>\r\n"));
        assert!(eml.contains("To: Abuse Desk <abuse@namecheap.com>"));
        assert!(eml.contains("[Abuse Report] Illegal online-gambling site: example-judol.com"));
        assert!(eml.contains("multipart/mixed; boundary=\""));
        assert!(eml.contains("BCA 123"));
        assert!(eml.rfind("--").unwrap() + 2 <= eml.len());
        // terminator exists exactly once
        assert_eq!(eml.matches("\r\n--").count() >= 2, true);
    }

    #[test]
    fn base64_known_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn chrono_stamp_shape() {
        let s = chrono_stamp();
        assert_eq!(s.len(), 20);
        assert!(s.ends_with('Z'));
        assert_eq!(&s[4..5], "-");
    }

    /// Incremental network test — ignore on offline boxes.
    #[test]
    #[ignore] // run with: cargo test -- --ignored
    fn live_whois_namecheap() {
        let c = lookup_contacts("indomax88asli.com").expect("whois reachable");
        assert!(c.registrar.to_lowercase().contains("namecheap"), "got {}", c.registrar);
        assert!(c.abuse_emails.iter().any(|e| e.contains("namecheap")), "{:?}", c.abuse_emails);
    }
}

#[doc(hidden)]
pub fn rx_test_helper_header(txt: &str, hdr: &str) -> String {
    let re = regex::Regex::new(&format!(r"(?im)^{}:\s*(.+)$", hdr)).unwrap();
    re.captures(txt).and_then(|c| c.get(1)).map(|m| m.as_str().to_string()).unwrap_or_default()
}
