//! QRIS EMVCo TLV parser + CRC16-CCITT validation.
//!
//! Payment evidence without guesswork: a decoded QRIS payload is a
//! deterministic, auditable artifact — NMID, merchant name, city, amount
//! (dynamic), and CRC all become claim data the committee can re-verify.

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct MerchantAccount {
    pub gui: String,      // "ID.CO.QRIS.WWW"
    pub nmid: String,     // 15-digit ID...
    pub criteria: String, // UMI (merchant kecil) / UMU (user-to-user) / '' 
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Qris {
    pub version: String,        // tag 00 "01"
    pub poi_method: String,     // tag 01: 11=static, 12=dynamic
    pub merchants: Vec<MerchantAccount>, // tags 26..51 nested
    pub country: String,        // 58
    pub currency: String,       // 53 ("360" = IDR)
    pub amount: Option<String>, // 54 (present on dynamic)
    pub merchant_name: String,  // 59
    pub city: String,           // 60
    pub crc_given: String,      // 63
    pub crc_valid: bool,
    pub additional: Vec<(String, String)>, // leftovers (62 nested etc.)
}

fn crc16_ccitt(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            if crc & 0x8000 != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Parse raw TLV body (without 63 CRC) into (tag, value) pairs.
fn tlv_iter(buf: &str) -> Vec<(String, String)> {
    let b = buf.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + 4 <= b.len() {
        let tag = std::str::from_utf8(&b[i..i + 2]).ok().unwrap_or("").to_string();
        let len_str = std::str::from_utf8(&b[i + 2..i + 4]).ok().unwrap_or("");
        let len: usize = match len_str.parse() {
            Ok(l) => l,
            Err(_) => break,
        };
        let start = i + 4;
        let end = start + len;
        if end > b.len() {
            break;
        }
        let val = std::str::from_utf8(&b[start..end]).ok().unwrap_or("").to_string();
        out.push((tag, val));
        i = end;
    }
    out
}

/// Validate CRC: recomputed over everything up to and including "63" + "04".
pub fn validate_crc(full: &str) -> (String, bool) {
    let idx = full.rfind("6304");
    match idx {
        Some(i) => {
            let body = &full[..i + 4];
            let given = &full[i + 4..];
            let g = if given.len() >= 4 { &given[..4] } else { given };
            let calc = format!("{:04X}", crc16_ccitt(body.as_bytes()));
            (g.to_string(), calc.eq_ignore_ascii_case(g))
        }
        None => (String::new(), false),
    }
}

pub fn parse(payload: &str) -> Option<Qris> {
    let p: String = payload.trim().to_string(); // keep inner spaces: TLV lengths count them
    if p.len() < 20 {
        return None;
    }
    let pairs = tlv_iter(&p);
    if pairs.is_empty() {
        return None;
    }
    let mut q = Qris::default();
    for (tag, val) in &pairs {
        match tag.as_str() {
            "00" => q.version = val.clone(),
            "01" => q.poi_method = val.clone(),
            "58" => q.country = val.clone(),
            "53" => q.currency = val.clone(),
            "54" => q.amount = Some(val.clone()),
            "59" => q.merchant_name = val.clone(),
            "60" => q.city = val.clone(),
            t if (26..=51).map(|n| n.to_string()).any(|n| n == t) => {
                // nested merchant-account template
                let nested = tlv_iter(val);
                let get = |want: &str| nested.iter().find(|(k, _)| k == want).map(|(_, v)| v.clone());
                let gui = get("00").unwrap_or_default();
                // Domestic QRIS nests NMID at "01" (some regions use "02")
                let nmid = get("01").or_else(|| get("02")).unwrap_or_default();
                if nmid.starts_with("ID") || gui.starts_with("ID.") {
                    q.merchants.push(MerchantAccount {
                        gui,
                        nmid,
                        criteria: get("03").unwrap_or_default(),
                    });
                } else if !gui.is_empty() {
                    // foreign scheme (GoPay/Shopee old emv) — keep as additional
                    q.additional.push((format!("{t}.00"), gui));
                }
            }
            "63" => { /* handled by validate_crc */ }
            other => q.additional.push((other.to_string(), val.clone())),
        }
    }
    let (given, ok) = validate_crc(&p);
    q.crc_given = given;
    q.crc_valid = ok;
    Some(q)
}

impl Qris {
    pub fn is_static(&self) -> bool {
        self.poi_method == "11"
    }
    /// Human line for the dossier evidence table.
    pub fn evidence_line(&self) -> String {
        let m = self.merchants.first();
        format!(
            "QRIS {} | NMID={} | {} — {} | CRC:{}{}",
            if self.is_static() { "STATIS" } else { "DINAMIS" },
            m.map(|x| x.nmid.as_str()).unwrap_or("-"),
            self.merchant_name,
            self.city,
            self.crc_given,
            if self.crc_valid { "✓" } else { "✗" }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Authoritative synthetic static QRIS built by TLV rules (CRC-valid)
    const STATIC: &str = "00020101021126440014ID.CO.QRIS.WWW0115ID10243398120010303UMI5204581253033605802ID5913WARUNG MAKMAK6007JAKARTA610512340630461DF";
    /// Authoritative dynamic variant, CRC computed by the same TLV builder.
    const DYNAMIC: &str = "00020101021226440014ID.CO.QRIS.WWW0115ID10243398120010303UMU5204581253033605405500005802ID5913WARUNG MAKMAK6007JAKARTA6304D47B";

    #[test]
    fn parses_static_payload_with_crc() {
        let q = parse(STATIC).expect("parses");
        assert_eq!(q.version, "01");
        assert!(q.is_static());
        assert_eq!(q.currency, "360");
        assert_eq!(q.country, "ID");
        assert!(q.merchant_name.contains("WARUNG"));
        let m = q.merchants.first().expect("domestic merchant present");
        assert!(m.gui.starts_with("ID.CO.QRIS"));
        assert!(m.nmid.starts_with("ID10"), "nmid={}", m.nmid);
        assert!(q.crc_valid, "crc must recompute ok; got {}", q.crc_given);
        assert!(q.evidence_line().contains("NMID="));
    }

    #[test]
    fn dynamic_has_amount() {
        let q = parse(DYNAMIC).expect("parses dynamic");
        assert!(!q.is_static());
        assert_eq!(q.amount.as_deref(), Some("50000"));
        assert!(q.crc_valid, "crc ok");
        assert_eq!(q.merchants.first().map(|m| m.criteria.as_str()), Some("UMU"));
    }

    #[test]
    fn rejects_non_numeric_decimal_host_style_junk() {
        assert!(parse("this is not a qris payload at all").is_none());
        assert!(parse("").is_none());
    }
}
