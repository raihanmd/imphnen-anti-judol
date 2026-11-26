//! Canonical entry key — mirrors panitia duplication rules EXACTLY.
//!
//! Discarded when comparing entries:
//!   http / https scheme, leading `www.`, uppercase letters in the DOMAIN,
//!   query after `?`, fragment after `#`, trailing slashes.
//! Preserved: path (case-sensitive!).
//!
//! Defensive extras (entries violating these are rejected upstream, but we
//! tolerate them on input rather than producing weird keys): userinfo and
//! port are stripped; bare domains are accepted and normalized.

pub fn canonical(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }

    // 1. Cut fragment, then query (before parsing, they only trail).
    let (mut rest, _) = cut_at(s, '#');
    let (rest_q, _) = cut_at(rest, '?');
    rest = rest_q;

    // 2. Scheme: http:// or https:// required, else accept bare and imply https.
    let body = if let Some(b) = rest.strip_prefix("http://").or_else(|| rest.strip_prefix("https://")) {
        b
    } else {
        // Bare host/path form: tokobudi.id, tokobudi.id/produk
        rest
    };

    // 3. Authority = up to first '/'.
    let end = body.find('/').unwrap_or(body.len());
    let (authority_raw, path_raw) = body.split_at(end);

    // 4. Defensive: drop userinfo (everything up to last '@'), then port.
    let auth_no_user = match authority_raw.rfind('@') {
        Some(i) => &authority_raw[i + 1..],
        None => authority_raw,
    };
    let authority = match auth_no_user.rfind(':') {
        Some(i) => &auth_no_user[..i], // only valid when :port — ports are numeric; malformed ":" edge tolerated
        None => auth_no_user,
    };

    // 5. Lowercase domain, strip leading www.
    let host = authority.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    if host.is_empty() || !host.contains('.') {
        return None; // requires dotted domain (rejects localhost-ish junk too)
    }

    // 6. Path: keep case-sensitive, strip trailing slashes (all of them).
    let path = path_raw.trim_end_matches('/');
    let path = if path.is_empty() { "" } else { path };

    Some(format!("{host}{path}"))
}

fn cut_at<'a>(s: &'a str, c: char) -> (&'a str, Option<&'a str>) {
    match s.find(c) {
        Some(i) => (&s[..i], Some(&s[i + 1..])),
        None => (s, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Golden cases straight from the panitia FAQ (TOKOBUDI examples).
    #[test]
    fn tokobudi_golden() {
        // explicit asserts, clearer:
        assert_eq!(canonical("https://www.TokoBudi.id/").unwrap(), "tokobudi.id");
        assert_eq!(canonical("tokobudi.id").unwrap(), "tokobudi.id");
        assert_eq!(canonical("http://TOKOBUDI.id/?utm=ig#promo").unwrap(), "tokobudi.id");

        // path preserved, case-sensitive
        assert_eq!(canonical("tokobudi.id/produk").unwrap(), "tokobudi.id/produk");
        assert_eq!(canonical("https://tokobudi.id/PRODUK").unwrap(), "tokobudi.id/PRODUK");
        assert_ne!(canonical("tokobudi.id/produk").unwrap(), canonical("tokobudi.id/Produk").unwrap());

        // subdomain is a distinct entry
        assert_eq!(canonical("blog.tokobudi.id").unwrap(), "blog.tokobudi.id");
        assert_ne!(canonical("blog.tokobudi.id").unwrap(), canonical("tokobudi.id").unwrap());

        // trailing slash collapses
        assert_eq!(canonical("tokobudi.id/produk/").unwrap(), "tokobudi.id/produk");
    }

    /// Real battle case from the REDD chain: path case matters (two entries!)
    #[test]
    fn redd_case_path_case_sensitive() {
        let upper = canonical("https://redd-kehutanan-go-id.pages.dev/BETOGEL").unwrap();
        let lower = canonical("https://redd-kehutanan-go-id.pages.dev/betogel").unwrap();
        assert_eq!(upper, "redd-kehutanan-go-id.pages.dev/BETOGEL");
        assert_ne!(upper, lower);

        // fragment/query/trailing-slash all collapse to same key
        assert_eq!(
            canonical("https://redd-kehutanan-go-id.pages.dev/BETOGEL/?utm=x#top").unwrap(),
            upper
        );
    }

    #[test]
    fn defects_and_edges() {
        // localhost / bare host rejected
        assert!(canonical("localhost").is_none());
        assert!(canonical("").is_none());

        // port & userinfo stripped defensively
        assert_eq!(canonical("http://tokobudi.id:8080/produk").unwrap(), "tokobudi.id/produk");
        assert_eq!(canonical("https://user:pass@tokobudi.id").unwrap(), "tokobudi.id");

        // uppercase subdomain lowercased
        assert_eq!(canonical("Blog.TokoBudi.id").unwrap(), "blog.tokobudi.id");

        // keep inner double slashes as-is (panitia gives no rule; keep faithful)
        assert_eq!(canonical("tokobudi.id//a//b").unwrap(), "tokobudi.id//a//b");
    }
}
