# Vuln / attack-chain report: toto-bang.com (SUB-1796523231)

Tanggal: 2026-12-06 (WIB). Mode: read-only + register/login/deposit-flow
(persona natural "Rian Kusuma"), max 3 percobaan/endpoint, reproduksi curl
disertakan.

## 1. Redirect chain 4-hop (ADS_REDIRECT)

```
toto-bang.com  --(301)-->  toto-joa.com
toto-joa.com   (semua CTA DAFTAR/LOGIN) --> wings-of-evolution.totomacau-wajibmenang.online
  (halaman transisi, CTA daftar/login)  --> sukubunga.com/daftarnenek, /loginnenek
sukubunga.com/daftarnenek  --(redirect)-->  nenekmorsaku.tokosepatujambi.online/Register.aspx
```

Reproduksi:

```bash
curl -sSL -A 'Mozilla/5.0 Chrome/131' https://toto-bang.com/ \
  -w 'final=%{url_effective} hops=%{num_redirects}\n'
# final=https://toto-joa.com/ hops=1
curl -sSL -A 'Mozilla/5.0 Chrome/131' https://sukubunga.com/daftarnenek \
  -w 'final=%{url_effective}\n'
# final=https://nenekmorsaku.tokosepatujambi.online/Register.aspx
```

Temuan penting: `nenekmorsaku.tokosepatujambi.online` adalah **seed dossier 01**
(submission SUB-1796523228) — artinya 01 dan 02 adalah operator yang sama
(nenektogel4d), 02 adalah pintu depan parkiran yang menunjuk ke backoffice 01.

## 2. Register tanpa captcha/e-mail verification (panen rails)

Form ASP.NET WebForms (`/Register.aspx`) tidak merender elemen captcha
(referensi `#rg_Captcha` di JS ada tapi elemen tidak dirender server).
Registrasi sukses dengan persona natural; tidak ada verifikasi e-mail.

Reproduksi inti (VIEWSTATE/EVENTVALIDATION harus diambil fresh, kirim
dengan `--data-urlencode` karena viewstate mengandung `+`):

```bash
curl -sS -c jar -b jar https://nenekmorsaku.tokosepatujambi.online/Register.aspx -o reg.html
# ekstrak __VIEWSTATE, __VIEWSTATEGENERATOR, __EVENTVALIDATION lalu:
curl -sS -c jar -b jar -X POST https://nenekmorsaku.tokosepatujambi.online/Register.aspx \
  --data-urlencode "__VIEWSTATE=..." ... \
  --data-urlencode "ctl00$SubContent$rg_username=<user>" \
  --data-urlencode "ctl00$SubContent$rg_password=<pw>" \
  --data-urlencode "ctl00$SubContent$rg_bankname=BRI" \
  --data-urlencode "ctl00$SubContent$rg_bankaccnum=012301098765" \
  --data-urlencode "ctl00$SubContent$rg_bankaccname=Rian Kusuma" \
  --data-urlencode "ctl00$SubContent$rg_telepon=081231975346" \
  --data-urlencode "ctl00$SubContent$btnRegister_Submit=DAFTAR" \
  -w '%{http_code}\n'   # 302 -> /Sub/Sub_Home.aspx
```

## 3. Rails deposit terpapar di area member (tanpa step-up auth)

`/Sub/Sub_Deposit.aspx` (GET sesudah login) memuat SEMUA nomor tujuan pada
DOM (dropdown `ddlGameList`), terlihat penuh saat `select.size` diperbesar
(screenshot `toto-bang_com-deposit-bank.png`):

- BCA `0955214621` a/n **OMAH**
- BNI `2089022267` a/n **RIZKY DARWINA RANGKUTI**
- PULSA `0813-7160-9670` (min Rp15.000)
- BRI/CIMB/DANAMON/MANDIRI: "TRANSFER VIA QRIS" saja

## 4. QRIS dinamis + acquirer sama lintas operator

POST deposit metode `QB` nominal 5000 → halaman respons memuat payload EMVCo
inline via `drawqr('...')`:

```
00020101021226670016COM.NOBUBANK.WWW0118936005031260000145021426092900000752
0303UKE51440014ID.CO.QRIS.WWW0303UKE0215ID10266048353835204581753033605407
5000.005802ID5914SINTA DIGITAL36005GARUT61054411162720108MBQH1AG00619NB1796528640gsNT1Q60703A01
0804POSP991800020001082026120663049D3F
```

- NMID `ID1026604835383`, merchant **SINTA DIGITAL**, GARUT 44111
- Acquirer `COM.NOBUBANK.WWW`, POSP `991800020001` — **identik dengan
  pandora-188z.online (dossier 09: NMID ID1026556635096 "Maria cell" BEKASI)**.
  Dua operator judol berbeda, satu processor/POSP yang sama → titik
  enforcement tunggal yang mematikan dua klaster sekaligus.
- Dossier 01 (nenekmorsaku) belum diuji QRIS-nya; kandidat lanjutan.

## 5. Infra

- 11 penerbitan cert sepanjang rantai 2026-10-09 → 2026-12-04 (certspotter).
- Operator: WA +62 895-6352-03115, Telegram `t.me/nenekkusayang`,
  agent-referrer `bsapp.stableconnects.com/nenek/nenek`.

## 6. Kanal operator tervalidasi

`curl -sSL https://wings-of-evolution...` mengandung
`api.whatsapp.com/send?phone=62895635203115` + `t.me/nenekkusayang`
(kontak operator langsung — berguna untuk atribusi).

## 7. Abuse action

Email v2 (rails nyata) terkirim ke abuse@namecheap.com:
Resend ID `01a24989-7018-7220-892d-d8ccd0729dff` (2026-12-06, batch-09).
Tiket Namecheap ditunggu → ACT_TICKET/ACK.
