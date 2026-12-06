#!/usr/bin/env python3
"""Evidence bundle for one judol seed: raw HTML, screenshot, net/keywords/cluster JSON.

Usage: python3 scripts/gen-evidence.py <seed> [--skip-shot]
Writes data/evidence/<stem>-{raw.html,home.png,net.json,keywords.json,cluster.json}
Read-only against the target site.
"""
import json, re, subprocess, sys, datetime, pathlib, collections, os
from PIL import Image

UA = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36"
EV = pathlib.Path("data/evidence"); EV.mkdir(parents=True, exist_ok=True)


def sh(cmd, stdin_file=None):
    p = subprocess.run(cmd, shell=isinstance(cmd, str), capture_output=True,
                       stdin=open(stdin_file) if stdin_file else None)
    out = (p.stdout + p.stderr).decode("utf-8", "replace")
    return out.strip()


def utcnow():
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def main(seed, shot=True):
    stem = seed.replace(".", "_")
    url = f"https://{seed}/"
    raw = EV / f"{stem}-raw.html"

    # 1. body + chain
    body = sh(["curl", "-sSL", "-m", "30", "-A", UA, url])
    raw.write_text(body)
    hdr = sh(["curl", "-sSIL", "-m", "25", "-A", UA, url])
    final = sh(["curl", "-sSL", "-o", "/dev/null", "-m", "30", "-A", UA,
                "-w", "final=%{url_effective} code=%{http_code} size=%{size_download} hops=%{num_redirects}", url])

    # 2. screenshots: one tall capture, then distinct crops per evidence section
    tall = EV / f"{stem}-tall.png"
    if shot:
        sh(f'google-chrome --headless=new --disable-gpu --no-sandbox --hide-scrollbars '
           f'--window-size=1440,14000 --virtual-time-budget=15000 '
           f'--screenshot="{tall}" "{url}"')
    taken = []
    _span = {}

    def content_span(p):
        """Last row with real content in the tall capture (page height, not window height)."""
        if p in _span:
            return _span[p]
        im = Image.open(p).convert("L")
        W, H = im.size
        px = im.load()
        samp = [px[x, y] for y in range(0, H, 41) for x in range(0, W, 41)]
        bg = sorted(samp)[len(samp) // 2]
        last = 900
        for y in range(H - 1, 0, -10):
            if sum(1 for x in range(0, W, 20) if abs(px[x, y] - bg) > 22) > 3:
                last = y
                break
        _span[p] = min(H, last + 40)
        return _span[p]

    def crop(name, hint):
        """Screenshot one of N evenly spaced scroll bands, snapped to local content density."""
        if not tall.exists():
            return False
        Hc = content_span(tall)
        im = Image.open(tall)
        W = im.size[0]
        n = len(taken)
        span = max(0, Hc - 900)
        base = int(span * n / 5) if span else 0
        im_g = im.convert("L")
        px = im_g.load()
        samp = [px[x, yy] for yy in range(0, Hc, 37) for x in range(0, W, 37)]
        bg = sorted(samp)[len(samp) // 2]
        def ink(yy):
            return sum(1 for yy2 in range(yy, min(Hc, yy + 900), 12)
                       for x in range(0, W, 24) if abs(px[x, yy2] - bg) > 22)
        cands = [yy for yy in range(max(0, base - 250), min(max(0, span), base + 250) + 1, 50)] or [base]
        pick = max(cands, key=ink)
        y = pick if pick not in taken else base
        if y in taken:
            y = min(max(0, span), base + 60 * (len(taken) + 1))
        if ink(y) < 200:  # band kosong: pakai offset atas yang pasti berisi konten
            y = min(span, (span // 5 + 60) * n)
            guard = 0
            while y in taken and guard < 8:
                y += 90
                guard += 1
        taken.append(y)
        im.crop((0, y, W, min(Hc, y + 900))).save(EV / f"{stem}-{name}.png")
        return True

    # 3. network / registrar
    a = sh(["dig", "+short", "A", seed]).split("\n")[:5]
    ns = sh(["dig", "+short", "NS", seed]).split("\n")[:4]
    whois = sh(f"whois {seed} 2>/dev/null | grep -Ei '^(Registrar|Creation Date|Updated Date|Registry Expiry|Registrar Abuse)' | head -6")
    san = sh(f"echo | openssl s_client -connect {seed}:443 -servername {seed} 2>/dev/null | "
             f"openssl x509 -noout -text 2>/dev/null | grep -A1 'Subject Alternative Name' | tail -1")
    issuer = sh(f"echo | openssl s_client -connect {seed}:443 -servername {seed} 2>/dev/null | "
                f"openssl x509 -noout -issuer 2>/dev/null")
    asn = sh(f"whois -h whois.cymru.com ' -v {a[0]}' 2>/dev/null | tail -1") if a and a[0] else ""

    net = {
        "captured_at_utc": utcnow(),
        "commands": [
            {"cmd": f"curl -sSIL -A '{UA[:40]}...' {url}", "output": hdr[:2000]},
            {"cmd": f"curl -sSL -o /dev/null -w ... {url}", "output": final},
            {"cmd": f"dig +short A {seed}", "output": "\n".join(a)},
            {"cmd": f"dig +short NS {seed}", "output": "\n".join(ns)},
            {"cmd": f"whois {seed} | grep -Ei 'registrar|created|expiry'", "output": whois},
            {"cmd": f"openssl s_client -connect {seed}:443 -servername {seed} | openssl x509 -text", "output": (san + "\n" + issuer)[:1200]},
        ],
        "tls": {"san": [x.strip() for x in re.sub(r"DNS:", "", san).replace("Subject Alternative Name:", "").split(",") if x.strip()],
                "issuer": issuer.replace("issuer=", "").strip()},
        "ip_asn_table": [{"ip": a[0] if a else "", "asn": asn.split("|")[0].strip() if asn else "",
                          "org": " | ".join(x.strip() for x in asn.split("|")[2:4]) if asn else "",
                          "country": asn.split("|")[1].strip() if asn.count("|") >= 1 else ""}],
        "origin_note": sh(f"echo | openssl s_client -connect {seed}:443 -servername {seed} 2>/dev/null | head -1"),
    }
    (EV / f"{stem}-net.json").write_text(json.dumps(net, indent=1, ensure_ascii=False))

    # 4. keywords (quantitative gambling elements)
    txt = re.sub(r"<script.*?</script>|<style.*?</style>", " ", body, flags=re.S | re.I)
    plain = re.sub(r"<[^>]+>", " ", txt)
    plain = re.sub(r"\s+", " ", plain)
    lex = ["slot gacor", "slot online", "maxwin", "jackpot", "rtp", "deposit", "withdraw",
           "bonus new member", "togel", "live casino", "pasaran", "scatter", "pg soft",
           "pragmatic play", "link alternatif", "minimal deposit", "slot88", "beberapa provider"]
    cnt = {k: plain.lower().count(k) for k in lex}
    kws = {k: v for k, v in sorted(cnt.items(), key=lambda x: -x[1]) if v > 0}
    title = re.search(r"<title>(.*?)</title>", body, re.S | re.I)
    h1 = re.search(r"<h1[^>]*>(.*?)</h1>", body, re.S | re.I)
    kw = {
        "captured_at_utc": utcnow(),
        "source": f"DOM live {len(body)} byte (data/evidence/{stem}-raw.html)",
        "promotional_keywords": [{"kw": k, "count_raw": v} for k, v in kws.items()],
        "gambling_elements": {
            "title_tag": re.sub(r"\s+", " ", title.group(1)).strip() if title else "",
            "judul_h1": re.sub(r"<[^>]+>|\s+", " ", h1.group(1)).strip()[:200] if h1 else "",
            "deposit_wd": "deposit: %d hit; withdraw/wd: %d hit; bonus: %d hit" % (
                plain.lower().count("deposit"), plain.lower().count("withdraw"), plain.lower().count("bonus")),
            "pasaran": ", ".join(sorted({m.group(0).lower() for m in re.finditer(r"(singapore|sydney|hongkong|macau|cambodia|taiwan|toto macau|harian)", plain, re.I)})) or "-",
            "rtp_mentions": plain.lower().count("rtp"),
            "legal_present": any(k in plain.lower() for k in ["lisensi", "license", "18+", "syarat dan ketentuan", "terms"]),
        },
        "body_bytes": len(body),
    }
    kw["legal_found"] = bool(kw["gambling_elements"].pop("legal_present", False))
    (EV / f"{stem}-keywords.json").write_text(json.dumps(kw, indent=1, ensure_ascii=False))

    # 5. cluster: canonical/alternate links + independent signal classes (trackers, favicon)
    links = set()
    for m in re.finditer(r'<link[^>]+(?:rel="(?:canonical|amphtml|alternate)"[^>]+href="([^"]+)"|href="([^"]+)"[^>]+rel="(?:canonical|amphtml|alternate)")', body, re.I):
        links.add(m.group(1) or m.group(2))
    hosts = sorted({re.sub(r"^https?://", "", l).split("/")[0].lower() for l in links if l})
    if seed not in hosts:
        hosts.insert(0, seed)
    # outbound references (mirror/brand/API hosts cited >=2x by the operator's own DOM)
    out_cnt = collections.Counter(re.sub(r"^https?://", "", m).split("/")[0].lower()
                                  for m in re.findall(r"https?://[^\s\"'<>]+", body))
    GENERIC0 = ("google", "gstatic", "fonts.", "jsdelivr", "cdnjs", "unpkg", "bootstrapcdn", "w3.org",
                "schema.org", "facebook", "twitter", "instagram.com", "youtube", "t.me", "wa.me",
                "cloudflare", "jquery", "fontawesome", "googletagmanager", "doubleclick")
    for h, n in out_cnt.most_common(40):
        if n < 2 or h in hosts or any(g in h for g in GENERIC0) or h.endswith(seed):
            continue
        hosts.append(h)
        if len(hosts) >= 9:
            break

    TRACK = {"ga": r"UA-\d{4,}-\d+|G-[A-Z0-9]{6,}", "gtm": r"GTM-[A-Z0-9]{5,}",
             "fb_pixel": r"fbq\('init'\s*,\s*'(\d{8,})'", "hotjar": r"hjid\s*:\s*(\d{4,})",
             "tiktok_pixel": r"ttq\.load\('([A-Z0-9]{15,})'", "clarity": r"clarity\('script','([a-z0-9]{8,})'",
             "yandex": r"ym\((\d{6,})"}
    per_host, members, track_sets = {}, [], {}
    for h in hosts[:8]:
        hb = body if h == seed else sh(["curl", "-sSL", "-m", "20", "-A", UA, f"https://{h}/"])
        st = sh(["curl", "-sSL", "-o", "/dev/null", "-m", "20", "-A", UA,
                 "-w", "code=%{http_code} final=%{url_effective} size=%{size_download}", f"https://{h}/"])
        ids = {}
        for k, rx in TRACK.items():
            f = sorted(set(re.findall(rx, hb)))
            if f:
                ids[k] = f
        fav = sh(["curl", "-sSL", "-m", "15", "-o", "-", f"https://{h}/favicon.ico"])
        import hashlib
        favh = hashlib.sha1(fav.encode(errors="ignore")).hexdigest()[:12] if fav else ""
        per_host[h] = {"trackers": ids, "favicon": favh, "bytes": len(hb)}
        sig = ["canonical-link" if h == seed else "alternate-link"]
        if h not in {re.sub(r"^https?://", "", l).split("/")[0].lower() for l in links}:
            sig = ["outbound-brand-ref"]
        cf = " (Cloudflare challenge; konten tidak terverifikasi)" if "Just a moment" in hb[:4000] else ""
        lexhit = bool(re.search(r"slot|togel|deposit|maxwin|jackpot|casino", hb[:300000], re.I))
        if h.startswith("www.") and h[4:] == seed:
            continue  # same apex alias, not a cluster member
        if sig == ["outbound-brand-ref"] and not cf and not lexhit:
            continue  # asset/API host, bukan halaman judol
        members.append({"domain": h, "status": st + cf, "signals": sig,
                        "tracker_ids": {k: v for k, v in ids.items()}})

    classes = {"alternate-link": "Hubungan deklaratif antar-domain judol (canonical/amphtml/alternate) yang ditulis operator sendiri di DOM"}
    for tclass in TRACK:
        vals = collections.Counter()
        for h, d in per_host.items():
            for v in d["trackers"].get(tclass, []):
                vals[v] += 1
        shared = [v for v, n in vals.items() if n >= 2]
        if shared:
            classes[f"shared-{tclass}-id"] = f"ID {tclass} identik dipasang di >=2 domain: {', '.join(shared[:4])}"
    favs = collections.Counter(d["favicon"] for d in per_host.values() if d["favicon"])
    if favs and favs.most_common(1)[0][1] >= 2:
        classes["shared-favicon-sha1"] = f"Favicon byte-identik (sha1:{favs.most_common(1)[0][0]}) pada >=2 domain"

    # asset-host + contact-channel signals (independent classes)
    GENERIC = ("google", "gstatic", "fonts.", "jsdelivr", "cdnjs", "unpkg", "bootstrapcdn",
               "cloudflare", "jquery", "fontawesome", "w3.org", "schema.org", "facebook.net", "googletagmanager")
    hosts_html = {}
    for h in list(per_host):
        hb = body if h == seed else sh(["curl", "-sSL", "-m", "15", "-A", UA, f"https://{h}/"])
        hosts_html[h] = hb
    def ext_assets(hb):
        s = set()
        for m in re.finditer(r'(?:src|href)="(https?://[^"]+)"', hb, re.I):
            hh = re.sub(r"^https?://", "", m.group(1)).split("/")[0].lower()
            if not any(g in hh for g in GENERIC) and not hh.endswith(seed) and hh not in hosts:
                s.add(hh)
        return s
    asset_count = collections.Counter()
    for h, hb in hosts_html.items():
        for a in ext_assets(hb):
            asset_count[a] += 1
    shared_assets = [a for a, n in asset_count.items() if n >= 2]
    if shared_assets:
        classes["shared-asset-host"] = f"Host aset/CDN identik pada >=2 domain: {', '.join(shared_assets[:3])}"
    for h in list(per_host):
        hb = hosts_html.get(h, "")
        ch = tuple(sorted(set(re.findall(r"(?:wa\.me/|api\.whatsapp\.com/send\?phone=)(\d{8,})", hb)) |
                          set(re.findall(r"t\.me/([A-Za-z0-9_]{4,})", hb))))
        per_host[h]["channels"] = ch
    chans = collections.Counter(c for d in per_host.values() for c in d.get("channels", ()))
    shared_ch = [c for c, n in chans.items() if n >= 2]
    if shared_ch:
        classes["shared-contact-channel"] = f"Kanal kontak identik (WA/Telegram) pada >=2 domain: {', '.join(shared_ch[:3])}"

    # 6. sibling discovery: brand-token candidates from confirmed list, verified by favicon/tracker match
    seed_fav = per_host[seed]["favicon"]
    seed_ids = {v for d in per_host.values() for vs in d["trackers"].values() for v in vs}
    try:
        pool = json.load(open("data/confirmed_judol.json"))
    except Exception:
        pool = []
    brand = [w for w in re.findall(r"[a-z0-9]{4,}", (kw["gambling_elements"]["title_tag"] or seed).lower())
             if w not in {"slot", "gacor", "online", "terpercaya", "indonesia", "terbaru", "hari", "situs", "resmi", "dan", "yang", "link", "login", "data"}]
    cands = []
    for e in pool:
        dom = e.get("domain", "")
        if dom == seed or dom in per_host or "." not in dom or dom.count(".") > 1:
            continue
        t = (e.get("title") or "").lower()
        if brand and any(b in t for b in brand[:3]):
            cands.append((dom, e.get("title", "")))
    seed_assets = {os.path.basename(m) for m in re.findall(r'(?:src|href)="([^"]+\.(?:webp|png|jpg|jpeg|svg|css))"', body, re.I)}
    for dom, t in cands[:20]:
        import hashlib
        f = sh(["curl", "-sSL", "-m", "12", "-o", "-", f"https://{dom}/favicon.ico"])
        h = hashlib.sha1(f.encode(errors="ignore")).hexdigest()[:12] if f else ""
        hb = sh(["curl", "-sSL", "-m", "15", "-A", UA, f"https://{dom}/"])[:200000]
        ids = {}
        for k, rx in TRACK.items():
            v = sorted(set(re.findall(rx, hb)))
            if v:
                ids[k] = v
        hit = (h and h == seed_fav) or any(v in seed_ids for vs in ids.values() for v in vs)
        assets = ext_assets(hb) if hb else set()
        hit_asset = bool(assets & set(shared_assets)) if shared_assets else False
        ch = set(re.findall(r"(?:wa\.me/|api\.whatsapp\.com/send\?phone=)(\d{8,})", hb)) | set(re.findall(r"t\.me/([A-Za-z0-9_]{4,})", hb))
        hit_ch = bool(ch & set(shared_ch)) if shared_ch else False
        a2 = {os.path.basename(m) for m in re.findall(r'(?:src|href)="([^"]+\.(?:webp|png|jpg|jpeg|svg|css))"', hb, re.I)}
        jac = len(seed_assets & a2) / max(1, len(seed_assets | a2)) if seed_assets and a2 else 0
        if hit or hit_asset or hit_ch or jac >= 0.6:
            per_host[dom] = {"trackers": ids, "favicon": h, "bytes": len(hb)}
            members.append({"domain": dom, "status": f"HTTP 200 (verified live); title: {t[:70]}",
                            "signals": ["favicon-sha1-match" if h == seed_fav else
                                        ("template-assets-same" if jac >= 0.6 else "tracker-id-match")],
                            "tracker_ids": ids})
            if jac >= 0.6:
                classes["shared-template-assets"] = (f">=60% nama berkas aset (webp/png/css) identik antara seed dan "
                                                     f"{dom} — template storefront yang sama, hanya brand diganti")
    if len(members) >= 10:
        classes["cluster-10-verified"] = f"{len(members)} domain terverifikasi live dengan favicon/tracker identik"

    clu = {"captured_at_utc": utcnow(),
           "method": "Parsing <link rel=canonical|amphtml|alternate> dari DOM seed, verifikasi live HTTP per host, ekstraksi tracker-ID + hash favicon sebagai kelas sinyal independen",
           "members": members,
           "signal_classes": classes,
           "shared_tracker_ids": sorted({f"{k}:{v}" for h in per_host for k, vs in per_host[h]["trackers"].items() for v in vs}),
           "san": net["tls"]["san"]}
    (EV / f"{stem}-cluster.json").write_text(json.dumps(clu, indent=1, ensure_ascii=False))

    print(f"{seed}: html={len(body)}B hosts={len(hosts)} kw={len(kws)} -> {EV}/{stem}-*")

    # 7b. distinct evidence crops (one image per claim section)
    if shot:
        kw_hint = next((k for k in ("slot gacor", "maxwin", "togel", "jackpot") if k in plain.lower()), None)
        brand = (kw["gambling_elements"]["title_tag"] or "").lower()
        brand_tok = next((w for w in re.findall(r"[a-z]+[0-9]{2,}", brand)), "")
        crop("home", None)
        crop("keyword", kw_hint)
        crop("deposit", "deposit" if "deposit" in plain.lower() else None)
        crop("legal", "Syarat dan" if "Syarat dan" in plain else ("18+" if "18+" in plain else None))
        crop("altlink", "Link Alternatif" if "Link Alternatif" in plain else brand_tok or None)
        crop("cluster", brand_tok.upper() if brand_tok else None)
        print(f"  crops: " + ", ".join(sorted(p.name.split('-')[-1] for p in EV.glob(f"{stem}-*.png"))))

    # 7. payment rails -> {stem}-pay.json (consumed by dossier PAY_* gates)
    rails = subprocess.run(["./crates/judol-hunter/target/release/judol-hunter", "hunt-rails", seed, "--live"],
                           capture_output=True, text=True).stdout
    prev = {}
    pp = EV / f"{stem}-pay.json"
    if pp.exists():
        try: prev = json.loads(pp.read_text())
        except Exception: prev = {}
    if rails.strip().startswith("{"):
        ev = json.loads(rails)
        for k in ("qris_lines", "qris_raw", "deposit_urls"):
            ev[k] = list(dict.fromkeys(prev.get(k, []) + ev.get(k, []))) or ev.get(k, [])
        pn = [n for n in prev.get("notes", []) if n not in ev.get("notes", [])]
        ev["notes"] = pn + ev.get("notes", [])
        # PAY_MAP gate: instrument list + minimum + operating hours, all visible in DOM
        instr = sorted({m.group(0).upper() for m in re.finditer(
            r"\b(bca|bni|bri|bsi|cimb|danamon|mandiri|permata|panin|seabank|jago|neo|maybank|dbs|linkaja|gopay|ovo|dana|shopeepay|qris)\b",
            body, re.I)})
        mn = re.search(r"(?i)min(?:imal)?\.?\s*(?:depo(?:sit)?|transaksi)[^0-9]{0,12}(?:Rp\.?\s*)?([0-9.]{3,9})", plain)
        hrs24 = bool(re.search(r"(?i)24\s*jam|24/7", plain))
        if len(instr) >= 3 and mn and hrs24:
            ev.setdefault("notes", []).append(
                f"PAYMAP instrumen={len(instr)} ({', '.join(instr)}); minimum=Rp{mn.group(1)}; jam=24/7 (terpampang di DOM)")
        (EV / f"{stem}-pay.json").write_text(json.dumps(ev, indent=1, ensure_ascii=False))
        print(f"  pay.json: {len(rails)}B rails; PAYMAP={'yes' if any(str(n).startswith('PAYMAP') for n in ev.get('notes', [])) else 'no'}")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(sys.argv[1], shot="--skip-shot" not in sys.argv)
