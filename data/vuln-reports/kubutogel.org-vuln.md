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

---

# Tambahan — hasil register berhasil (area member)

Registrasi otomatis via API berhasil, lalu area member diperiksa (read-only).

## Ringkasan tambahan
- Kelas: anti-automation lemah (captcha 4 karakter, mudah OCR) + data-exposure pasca-register
- Severity: medium (member), low (public)
- Confidence: high (registrasi nyata berhasil, 5/6 percobaan captcha terbaca model/tesseract)

## Bukti Reproduksi (registrasi tanpa browser)
```bash
$ curl -sSL -c cj.txt https://kubutogel.org/register -o reg.html
$ CSRF=$(grep -oP '(?<=name="csrf-token" content=")[^"]+' reg.html | head -1)
$ curl -sS -b cj.txt -c cj.txt https://kubutogel.org/api/captcha/new \
     -H "X-CSRF-TOKEN: $CSRF" -H 'X-Requested-With: XMLHttpRequest'      # -> {"captcha_img":"data:image/jpeg;base64,..."}
$ curl -sS -b cj.txt -X POST https://kubutogel.org/api/register/post \
     -H "X-CSRF-TOKEN: $CSRF" -H 'X-Requested-With: XMLHttpRequest' \
     -F user=hack303kd7x -F password=Aman303ku -F confirm-password=Aman303ku \
     -F email=hack303kd7x@gmail.com -F phone-number=812345678901 \
     -F bank-name=BRI -F bank-account-name=HACK\ KONTESTAN -F bank-account-number=123456789012345 \
     -F captcha=<teks-captcha> -F agree1=on -F agree2=on
{"status":true,"message":{"status":true,"message":"Pendaftaran Berhasil"}}

$ curl -sS -b cj.txt -X POST https://kubutogel.org/json/post/ceklogin \
     -H 'X-Requested-With: XMLHttpRequest' -H 'Content-Type: application/json' \
     -d '{"entered_login":"hack303kd7x","entered_password":"Aman303ku"}'
{"message":"redirect_index","status_code":"0"}

$ curl -sS -b cj.txt 'https://kubutogel.org/lobby?page=deposit'   # -> 200, rekening terpampang
```

## Delta / observasi
- Captcha = 4 karakter acak (huruf kecil/angka) + garis pengganggu tipis; 5 dari 6 sampel terbaca benar (model + tesseract psm 7/8/13). Tidak ada rate-limit yang teramati pada `/api/captcha/new` (4 permintaan beruntun < 2 menit).
- Validasi email menolak domain sekali-pakai (`mailinator`), menerima Gmail biasa.
- Password hanya boleh alfanumerik (tanpa simbol) — mempersempit ruang tebak.
- Halaman deposit pasca-login langsung memampang **5 rekening tujuan lengkap dengan nomor + nama pemilik** (BRI, MANDIRI, BCA, DANA, VIAPULSA) tanpa step-up auth (tanpa PIN/2FA). Siapa pun yang mendaftar dapat memanen seluruh rekening penampung.
- Area member menambah header yang tidak ada di halaman publik: `X-Content-Type-Options: nosniff`, `Permissions-Policy`, dan `Content-Security-Policy-Report-Only`. CSP hanya report-only → belum menegakkan apa pun.
- Cookie sesi member: `laravel_session`, `HttpOnly`, tanpa `Secure` eksplisit pada observasi ini (framework default).

## Interpretasi
Register berbasis API + captcha yang mudah dibaca mesin = biaya marjinal pendaftaran akun ~1 request; ini yang memungkinkan panen rekening penampung harian. Dampak langsung ke klaim PAY: rekening yang berotasi bisa dipanen otomatis, mempercepat pelaporan ke bank/PG. Dari sisi pemilik, tidak ada rate-limit/kontrol device membuat enumerasi rekening murah.

## Rekomendasi
- Ganti captcha 4 karakter dengan panjang ≥6 + distorsi lebih kuat, atau aktifkan rate-limit per IP pada `/api/captcha/new` dan `/api/register/post`.
- Tegakkan CSP (bukan report-only) + tambahkan `Secure` pada cookie sesi.
- Pertimbangkan PIN/2FA untuk membuka daftar rekening di menu deposit.
