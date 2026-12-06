# Vuln Report — kubutogel.org

## Ringkasan
- Kelas: info-disclosure / security misconfiguration (header & MIME)
- Severity: low–medium
- Confidence: high (reproduksi 3/3 identik; GET dengan browser-UA)
- Endpoint: `GET /`, `HEAD /`, `GET /js/custom/new-captcha.js`, `GET /robots.txt`, `GET /?ref=`, `GET /?url=`

## Bukti Reproduksi
```bash
$ curl -sSI -A 'Mozilla/5.0 Chrome/131' https://kubutogel.org/
HTTP/2 403                       # HEAD diblok bot-management Cloudflare
server: cloudflare
x-frame-options: SAMEORIGIN
referrer-policy: same-origin
set-cookie: __cf_bm=...; HttpOnly; SameSite=None; Partitioned; Secure

$ curl -sS -o /dev/null -w '%{http_code} %{size_download}\n' -A 'Mozilla/5.0 Chrome/131' https://kubutogel.org/
200 116301                       # GET normal berhasil (403 hanya pada HEAD/UA pendek)

$ curl -sSI -A 'Mozilla/5.0 Chrome/131' https://kubutogel.org/js/custom/new-captcha.js
HTTP/2 200
content-type: text/html          # .js dikirim sebagai text/html
```

## Delta
- `GET /?ref=https://evil.tld/pwned` ×3 → code=200 size=116301, `redirect_url` kosong (tak ada open redirect)
- `GET /?url=https://evil.tld/pwned` ×3 → code=200, `redirect_url` kosong
- `HEAD /` → 403; `GET /` → 200 (selisih metode, deterministik) — bukan downtime, murni bot-management
- `exposure-scan` (32 path: /.env /.git /log /pma /sql /admin …) → 0 hit

## Interpretasi
1. Tidak ada CSP, tidak ada `Strict-Transport-Security`, tidak ada `X-Content-Type-Options`. `X-Frame-Options: SAMEORIGIN` + `Referrer-Policy: same-origin` ada, cookie sesi sudah `HttpOnly; Secure; SameSite=None` → baseline cookie hygiene baik, tapi pertahanan header tidak lengkap.
2. Aset `.js` dilayani `Content-Type: text/html` tanpa `nosniff`. Browser masih mengeksekusi karena tidak ada `nosniff`; begitu `nosniff` diaktifkan tanpa memperbaiki MIME, seluruh JS situs patah. Ini alasan mengapa pemilik cenderung membiarkannya.
3. `robots.txt` membuka daftar route SPA (`/rules-game`, `/history/number`, `/dream-book`, `/referral`, `/support`) — memudahkan enumerasi, tanpa data sensitif.
4. Permukaan injeksi nihil: halaman SPA, query-string diabaikan (respons byte-identik 3/3). Satu-satunya input server-side adalah form register/login (captcha + password), tidak diuji lebih jauh karena read-only.
5. Catatan reproduksi: HEAD dengan UA pendek dibalas 403 oleh Cloudflare. Panitia harus memakai `GET` + UA browser agar hasil sama.

## Rekomendasi
- Tambahkan `Strict-Transport-Security`, `Content-Security-Policy` (minimal `default-src 'self'`), dan `X-Content-Type-Options: nosniff` **setelah** memperbaiki MIME aset.
- Sajikan aset dengan `Content-Type` yang benar (`application/javascript`, `text/css`).
- Konsistenkan perilaku HEAD vs GET agar monitoring tidak salah alarm.

## Lampiran
- `data/vuln-reports/kubutogel.org-raw.log` (header + robots)
- `data/evidence/kubutogel_org-raw.html` (DOM 116.300 byte)
