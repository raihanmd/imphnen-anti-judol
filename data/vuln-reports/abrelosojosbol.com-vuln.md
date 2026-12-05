# Vuln Report — abrelosojosbol.com

## Ringkasan
- Kelas: info-disclosure (robots/sitemap template + origin fingerprint) — permukaan injeksi nihil
- Severity: low
- Confidence: high (reproduksi 3/3 identik)
- Endpoint: `GET /robots.txt`, `GET /sitemap.xml`, `GET /admin|/panel|/wp-admin|/administrator`, `GET /?ref=`, `GET /?q=`

## Bukti Reproduksi
```bash
$ curl -sSI https://abrelosojosbol.com/
HTTP/2 200
server: cloudflare
last-modified: Thu, 26 Nov 2026 02:26:15 GMT
cf-cache-status: DYNAMIC

$ curl -sS https://abrelosojosbol.com/robots.txt
User-agent: *
Allow: /
Disallow: /admin
Disallow: /panel
Disallow: /wp-admin
Disallow: /administrator

Sitemap: https://abrelosojosbol.com/sitemap.xml

$ curl -sS https://abrelosojosbol.com/sitemap.xml | head -8
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
  <url><loc>https://abrelosojosbol.com/</loc><lastmod>2026-11-18</lastmod></url>
  <url><loc>https://abrelosojosbol.com/abre-los-ojos-el-deporte-no-tiene-genero</loc>...

$ curl -sS https://abrelosojosbol.com/admin
<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01//EN" ...>
<title>404 Not Found</title>
```

## Delta
- Baseline `GET /`: code=200 size=563876 time≈0.21s
- `GET /?ref=https://evil.tld/pwned`: 3/3 code=200 size=563876, `redirect_url` kosong → tidak ada open redirect
- `GET /?q=<script>alert(1)</script>`: 3/3 code=200 size=563876, 0 kemunculan payload di raw HTML → tidak ada refleksi (halaman statis, parameter diabaikan)
- `GET /admin` `/panel` `/wp-admin` `/administrator`: 4/4 code=404 (Apache default page)
- Reproduksi: 3/3 identical untuk tiap uji

## Interpretasi
1. `robots.txt` mengiklankan panel `/admin /panel /wp-admin /administrator` yang seluruhnya 404 — sisa template dari generasi situs sebelumnya (pola SEO-farm: satu template dipakai ulang lintas domain). Tidak membocorkan panel aktif, tapi menandai domain ini pernah/berencana memakai CMS lain.
2. Halaman 404 adalah HTML default Apache (`<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01//EN">`) di balik Cloudflare → origin Apache terekspos lewat body, bukan header. Fingerprint origin, bukan kerentanan langsung.
3. `sitemap.xml` masih memuat artikel NGO Spanyol ("abre los ojos en tu colegio…") sementara root domain menyajikan landing slot NAGAZEUS88 → bukti domain repurposing (domain lama kedaluwarsa/diambil alih), berguna untuk klaim klaster/timeline.
4. Permukaan injeksi (SQLi/XSS/redirect) nihil: situs satu-halaman statis, semua query-string diabaikan (size identik byte-per-byte pada 3 percobaan). Tidak ada form login/deposit di apex.
5. `exposure-scan` 32 path: 0 hit (`/env`, `/.git`, `/log`, `/pma`, `/sql` tertutup) — tidak ada DEEP_* untuk diklaim (dan DEEP_* memang tidak diterima imphnen.dev).

## Rekomendasi
- Tidak ada perbaikan teknis yang mengubah risiko (situs statis).
- Untuk dossier: pakai temuan (3) sebagai bukti domain-repurposing; jangan klaim DEEP_*.

## Lampiran
- `data/vuln-reports/abrelosojosbol.com-raw.log` (header, robots, sitemap, 3× redirect, 3× XSS raw)
- `data/evidence/abrelosojosbol_com-raw.html` (DOM 563.750 byte)
