---
name: judol-hunter
description: >
  Hunting & verification of Indonesian online-gambling domains (judol) for the
  IMPHNEN Hackathon-303. Two-agent model: (a) VPS night-runner collects raw
  candidate + rail data and pushes findings to Discord via ZeroClaw;
  (b) workstation forensics operator (with browser) deep-dives promising seeds
  and generates submission dossiers. Trigger when: hunting gambling domains,
  verifying candidate batches, extracting PAY/QRIS evidence, generating
  dossiers, preparing submission packs.
---

# Judol Hunter Protocol

Two-phase hunting model:

- **Phase 1 — NIGHT RUNNER (VPS / headless).** No browser assumption. Cast
  wide: SearXNG dork orbits, Common-Crawl tails, WHOIS touch, rails probes on
  cached HTML. Output = candidate enrichment + contact/SEO tracks + pay_blob
  best-effort. Ship findings to Discord (via ZeroClaw) as compact report.
- **Phase 2 — FORENSICS OPERATOR (workstation w/ browser).** Take the top N
  enriched seeds; drive the login-flow (register → deposit page) to capture
  QRIS images and rails; generate dossier PDF + claims.json pair.

**The DB (hunter.db) is shared working state.** Push cleaned apex-only
confirmed-judol entries to `data/confirmed_judol.json` at each cycle — it is
version-controlled; the raw sqlite is not.

## TEAM (fixed — do not invent)

`JASKDHOIASJDNKSMCNAC`

Use for claims.json `"team"`, dossier cover, abuse-mail correspondence.

## ENV

- `JUDOL_DB` — SQLite path (default `./data/hunter.db`)
- `JUDOL_LLM_BASE_URL` / `JUDOL_LLM_API_KEY` / `JUDOL_LLM_MODEL` —
  OpenAI-compatible verifier (Netra in prod; any compat works for dev)
- `SEARXNG_URL` — SearXNG instance for dork hunting
- `RESEND_API_KEY` / `RESEND_FROM` — abuse-report email transport
- `
## Binary `judol-hunter`

Reference build: `reference/bin/judol-hunter` (linux x86_64). Rebuild:
`cargo build --release` in `crates/judol-hunter`, copy to reference/bin/.

### Subcommand groups

**Data & curation**
| `canon <e>` | canonical key (panitia dedup rules) |
| `dedupe` | stdin → unique canonical, dup-count stderr |
| `merge-shards --shards A.db B.db` | union agent DBs into master |
| `stats` | funnel counters |

**Hunt**
| `hunt --queries-file F [--pages N] [--language id] [--delay-ms D]` | SearXNG dork orbit → candidates `url<TAB>source` |
| `tg-mine --slugs @a @b [--hops N]` | Telegram public-channel SSR + linktree fanout |

**Verify & classify**
| `probe [--concurrency N]` | stdin candidates → HTTP → content cards |
| `classify` | L1 lexicon scorer → ok/doubt/drop |
| `verify [--limit N]` | L2 LLM on ok+doubt (do not skip if verdict='') |

**Evidence extraction**
| `pay-extract --base URL` (stdin HTML) | PAY_BANK/EWALLET/VA/QRIS-note rails |
| `contact-extract --base URL` (stdin HTML) | WA/TG/IG/FB/TT/phone/email/APK/livechat + SEO-tracks (canonical/amphtml/alternate/gsite-verify/keywords) |
| `exposure-scan <seed>` | passive GET over ~28 known paths (env/git/log/sql/pma/sourcemap) with baseline-sentinel to discard SPA soft-404s |
| `hunt-rails <seed> [--live]` | rails from cached card or live GET; persists `entries.pay_blob` |
| `qris-parse <payload>` | EMVCo TLV decode → NMID/merchant/city/amount/CRC validity |

**Action & output**
| `abuse-prep --domains D... [--team T] [--contact E] [--out-dir DIR]` | WHOIS-bootstrap abuse contact + .eml complaint staging |
| `abuse-send [--dir DIR] [--dry]` | Resend dispatch (returns email-id interim ref) |
| `inbound-hook [--addr IP:PORT]` | receive Resend Receiving webhook → ticket → `ref_ledger` |
| `ai-narrate <seed>` | LLM reads evidence-card from DB → generates narrative paragraphs (Ringkasan/Klaster-insight/Payment-analysis/Closing-observation). Output: `data/dossier/<stem>-narrative.json`. Use before `dossier --narrate` for auto-injection. Results cached to avoid repeated LLM calls.
| `dossier <seed> [--narrate] [--team] [--contact] [--out-dir] [--pdf-dir ./data/dossier-pdf] [--evidence-dir]` | LaTeX→PDF dossier, style-mirroring panitia's contoh-submission (see `docs/dossier_template_spec.json` + `dossier_template.rs`). Claims auto-derived from DB evidence (EVID_*, KLASTER_*, PAY_*, ACT_TICKET); every claim backed by embedded artifact; unsupported claims suppressed. Reads optional agent-verified artifacts `data/evidence/{stem}-net.json` (curl/dig/whois verbatim log + IP/ASN + TLS SAN + urlscan status), `{stem}-keywords.json` (quantitative gambling elements), `{stem}-cluster.json` (live-verified members + signal classes + shared tracker IDs). claims.json item_codes deduped per handbook; `evidence_page` resolved from the COMPILED PDF via iterative convergence (portal-valid). PDF goes to `--pdf-dir`, .tex+sidecars to `--out-dir`. CAUTION: concurrent dossier runs share out-dir/pdf-dir — race on pdflatex aux files possible; serialize or give each worker distinct dirs. |
| (Parallel dossier workers) | 2+ delegates allowed — pass each a distinct seed + `data/evidence/{stem}-*` set to populate from cached HTML. They return `{stem}.pdf` into `data/dossier-pdf/`. |
| `export [--batch 20] [--recheck-hours 6] [--mark] [--fresh-only-override]` | submission batches |
| `recheck` | stdin keys → refresh `ts_recheck` |
| `serve [--addr]` | HTML dashboard |
| `sync-targets` | drain `ref_targets` (victim-page-derived) as probe-ready candidates |

## contracts

`probe` stdin: `url<TAB>source`; blank/# skipped; scheme-less→https; TAB only.
Final-status codes: 200 ok; 1 non-html; 310 too-many-redirects; -1 dns/connect; -2 timeout; -3 other.

## Phase 1 — NIGHT RUNNER (VPS)

Objective: maximum volume of *clean, enriched candidates*, not full dossiers.

Loop:

1. `hunt --queries-file <fresh> --pages 2 --delay-ms 900 > cands.txt`
   - Fresh queries per run (see `reference/docs/HUNT_STRATEGY.md` playbooks);
     do not recycle previous rounds.
2. `dedupe < cands.txt | probe --concurrency 12`
3. `classify` → `verify --limit 2000` (drain ok+doubt)
4. For every `verdict='judol' AND final_status=200` seed:
   - `hunt-rails <seed> --live` (best-effort, tolerant of 403/challenge)
   - (optional) `exposure-scan <seed>` if stack looks old (Laravel fingerprints)
5. Export enriched digest:
   ```bash
   sqlite3 -json "$JUDOL_DB" "SELECT canon,title,verdict_conf,source FROM entries WHERE verdict='judol' AND final_status=200 ORDER BY verdict_conf DESC LIMIT 50"
   ```
   → pipe to Discord (ZeroClaw) as message + JSON attachment. Sleep, repeat.

**Do NOT** attempt browser-session or dossier work on VPS — Playwright is
heavy and needs human-in-the-loop anyway. Park the seed list and let phase-2
do the forensics.

## Phase 2 — FORENSICS OPERATOR (workstation / browser)

Objective: turn promising seeds into cap-20 dossiers.

For each high-yield seed:

1. Fetch live HTML → `contact-extract` → harvest canonical/amphtml/alternate
   (LINK_ALT evidence), gsite-verify token, social/CS handles.
2. If rails behind login (ASP.NET-Kit pattern — see the Register→Sub_Deposit
   flow guide in `scripts/browser_session_flow.md`):
   - Register persona-random (no OTP on most judol kits), login,
   - Navigate Sub_Deposit.aspx, select payment method + nominal,
   - On QRIS: screenshot the data-URI PNG, crop, `zbarimg` decode,
   - `qris-parse <payload>` → NMID/merchant/amount/CRC,
   - Write `data/evidence/{stem}-qris-payload.txt` + `-pay.json` (deep_pay
     schema with banks/ewallets arrays pulled from the dropdown labels).
3. `dossier <seed> --team "$JUDOL_TEAM" --contact "$EMAIL"` — LaTeX→PDF +
   claims.json. Verify PDF compiled, claims match evidence, page-count sane.
4. Iterate: if PAY_* empty, revisit with browser flow; if rails were found,
   always re-run dossier (it auto-injects from evidence files).

## Submission day

- 60 max full-score per team; 5-minute spacing; 20 link / 3-second batches;
  `evidence_page` integers must match PDF physical pages.
- Priority order: cap-20 potential dossiers first; EVID-only as filler.
- Re-check freshness `<6h` before submit; `export --batch 20 --mark` to
  produce paste-ready chunks; submit then mark in DB.

## Invariants

1. IPs never stored/emitted.
2. Canonical key is the sole dedup authority.
3. No entry without a content card.
4. Victims (go/sch/ac/mil) — never exported; admins' `ref_targets` chained as
   candidates via `sync-targets`.
5. Uncertainty → L2, never gut feel.
6. Apex-only for seeds (subdomains are evidence-clusters, not submissions).
7. Never fabricate tickets/screenshots/dom-edits ([DQ]/[KOREKSI] §9).
8. `DEEP_WRITE` = only sanctioned write; must restore; proof before/after.

## Failure lessons baked-in (read once, save debugging)

- Cloudflare-challenge pages serve 200 with "Just a moment" → detect and
  divert to browser-flow; do not treat as 200-content.
- `text_sample` in DB is tag-stripped — for contacts/SEO tracks always
  re-fetch live HTML.
- pdflatex needs 2 passes for longtables + `\detokenize`d file paths; treat
  warnings as non-fatal, only absence-of-PDF is failure.
- Underscores in LaTeX string literals → escape via `esc()`; never raw
  `\_`/`\*`/`\-` in Rust string constants (unknown-escape compile error).
- Relative `--out-dir` + pdflatex `-output-directory` interplay → always
  canonicalize `out_dir` to absolute before invoking pdflatex.
- QR evidence: crop image tightly around barcode before `zbarimg`; keep both
  viewport screenshot (for visual proof) and payload txt (for forensic proof).

## CONTEX.md overrides (imphnen.dev rules — priority over handbook PDF)

`CONTEXT.md` di repo root memuat klarifikasi oficial yang menimpa
handbook-pdf di beberapa hal. Yang berdampak ke tooling:

1. **DEEP_* TIDAK DITERIMA** di imphnen.dev (§-removal). Pipeline kita
   tetap punya `exposure-scan` untuk investigative-insight, tapi jangan
   dimasukkan ke `claims.json` submission (lost-points). Klaim submission
   = EVID/KLASTER/LINK_ALT/PAY/ADS/LEGAL/ACT_* saja.
2. **Netra endpoint** = `https://api.netraruntime.com/v1`
   (bukan `api.netra.sh`) — update env `JUDOL_LLM_BASE_URL`.
3. **claims.json MAX 64KB** — jaga agar tidak bloat dengan base64; simpan
   preview di dossier-pdf, bukan raw binary.
4. **1 item_code = 1 klaim saja** — sebelumnya allow-duplicate (contoh
   PAY_BANK × 2 untuk 2 bank berbeda) adalah INVALID di imphnen.dev.
   Aggregate into single `PAY_BANK` with multi-account narrative.
5. **`cluster_claim` max 200 domain**.
6. **`evidence_page` int HARUS match actual PDF page number** (bounded by
   actual PDF page-count; sanity-check with `pdf_pages()` helper).
7. **Poin-5 (ACT_*) requires** minimal 1 klaim poin 1–4 in submission.
8. **found_at max 24 jam sebelum submit** — set `found_at` = 6 Des 00:10+
   band, wajib match timezone +07:00.

## Evidence-density directive (user-issued)

Mula-mula mindset: **quality-first per-seed, bukan spray-and-pray.**

- Setiap dossier target ≥8 claims yang BUKAN filler.
- Evidence harus **embedded dalam PDF** — bukan "tersedia on-request".
  Kalau ada bukti yang tak dimuat, klaimnya harus disuppress.
- **Visual evidence wajib**: minimal 2 screenshots (home + deposit) +
  QRIS payload-cropped + DNS/WHOIS tables + payment-rails narrative.
- Real-person identifiers (nama pemilik rekening, atas-nama e-wallet,
  NMID-owner) adalah **primary evidence** — promotional copy secondary.
- **QRIS > Bank-transfer > E-wallet > VA-prefix** in evidence strength:
  VA prefix indikasi (bukan bukti langsung ke pelaku); QRIS + bank
  transfer punya person-name yang bisa dicross-check via bank.
- Point §7/§8 "ads"/"deep" **JANGAN ditulis kalau kosong** — tidak ada
  palugada. Empty section lebih baik daripada defensive-narrative.

## Xendit-payment-gateway escalation (special)

Untuk judol yang riding on Xendit VA rails (prefix 8750/8908/3968/dll):
- VA = indirect — bukti ke pelaku tidak langsung, tapi mengikat ke
  submerchant ID milik Xendit.
- Template abuse-mail tambahan untuk Xendit Trust & Safety tersedia di
  `docs/golden_dossier_template.tex` §6b. Xendit wajib KYC-verify
  merchant, sehingga report menambah probability-of-suspension.
- Kalau ada QRIS-NMID dari decode (mis. `ID1026605086853`) — cantumkan
  sebagai identitas tambahan di email-Xendit agar KYC bisa di-cross-ref.

## §9 ACT_TICKET honesty (wait-for-ticket directive)

- Section §7 "Laporan dan tindakan" — **jangan di-render kalau
  `ref_ledger` kosong**. Space kosong lebih jujur daripada placeholder.
- ACT_TICKET claim masuk `claims[]` HANYA setelah provider auto-reply
  mencantumkan nomor tiket riil (ter-capture via `inbound-hook` atau
  manual lookup).
- Hand-book §13.7 melarang klaim tanpa bukti-langsung.

## Screenshot quality directive

Minimal screenshot-set per dossier:

1. **Homepage** — viewport 1440×900, URL-bar visible, OS-clock visible
2. **Deposit page** — full-page (post-login kalau perlu)
3. **QRIS decoded payload** — cropped tight to barcode
4. **Evidence-trail** (DNS/WHOIS output) — render dari `lstlisting`

Screenshot harus memenuhi EVID_BASIC checklist panitia: bar URL +
timestamp OS visible, tanpa edit-content. Zoom-in on rails details
jika diperlukan tapi full-viewport sebagai contextual-anchor.

## Golden-dossier template status

`docs/golden_dossier_template.tex` (= `SUB-NENEKMORSAKU-HQ-001.tex` flagship) adalah **canonical standard** — replace template-lama yang masih ada placeholder/inclusion-category. — hasil
reverse-engineer dari `docs/template_reference.pdf` (contoh-submission
panitia), kemudian di-overhaul oleh 3 sub-agents parallel untuk:
(a) §3 real-DNS/WHOIS embedding (bukan placeholder)
(b) Drop §7-ads/§8-deep jika kosong (user-directive)
(c) §6 payment: QRIS/Bank-transfer primary, VA downgraded + Xendit annex

Semua dossiers regenerasi mengikuti struktur golden-template ini.

## Dossier numbering & dedupe (pdf-dir)

`data/dossier-pdf/` menyimpan output dengan format:

```
NN-<submission-id>.pdf
NN-<submission-id>-claims.json
```

- **NN = nomor per SEED (01, 02, 03, ...)** — bukan per build. Re-run seed yang
  sama akan **memakai nomor lama** dan **menghapus artefak build sebelumnya**
  (satu nomor = satu seed, no duplicates).
- Seed baru mendapat nomor = max(existing)+1.
- Setelah setiap build: `.aux/.log/.out/.tex` auto-dihapus — folder hanya
  berisi `.pdf` + `-claims.json` (+ folder assets bila ada).
- Cek cepat: `ls data/dossier-pdf/` → 01..N siap di-review satu per satu.

## Bukti bergambar (WAJIB — pelajaran dari penilaian panitia)

Penolakan nyata dari panitia:
- "Tidak dapat poin: halaman bukti tidak memuat screenshot atau gambar. **Bukti wajib bergambar**."
- "bukti di halaman yang dirujuk **belum mendukung** item ini (bukti ditemukan di halaman X)."

Maka aturan produksi dossier:

1. **Setiap halaman yang dirujuk claim WAJIB memuat ≥1 gambar** (screenshot).
   Generator sudah menempelkan gambar inline di: §Bukti aktif, §Elemen judi,
   §Klaster, §Identitas/LINK_ALT, §Pembayaran. Masing-masing diawali
   `\clearpage` supaya heading+gambar tidak terpisah halaman.
2. **evidence_page harus halaman yang benar-benar memuat bukti** — resolusi
   otomatis via marker `%%PG_*%%` dari PDF terkompilasi (jangan hardcode).
3. Tiap section menyebut eksplisit: `Item didukung: ...` agar penilai AI
   memetakan halaman → item_code.
4. Cek cepat sebelum submit:
   ```bash
   pdfimages -list NN-*.pdf        # pastikan ada gambar di tiap halaman klaim
   ```
   Atau pakai validator: semua claim pages ∈ image pages (tanpa kecuali).
5. File screenshot harus dinamai `<stem>-home.png` / `<stem>-deposit.png`
   (`stem` = domain dengan titik → underscore) di `data/evidence/`.

## PAY_* butuh NILAI, bukan logo (pelajaran seed 06)

`PAY_BANK` / `PAY_EWALLET` / `PAY_QRIS` yang sah = **nomor rekening / nomor e-wallet /
NMID yang benar-benar terpampang**, bukan sekadar logo bank di footer. Logo saja
biasanya ditolak karena tidak ada nilai yang bisa diverifikasi.

Urutan capture yang terbukti (seed `ossapcon2026.com` → operator BOS288):

1. Seed → `amp-*.pages.dev` → `tugasmomoyakin.click/pisang-N` → Cloudflare →
   portal asli (`link03.bos288i.lol`). Catat rantai ini; itu bahan `LINK_ALT` +
   `KLASTER_*`.
2. Cloudflare `Just a moment` tidak lolos di `chromium --headless`; pakai
   **headful chromium di Xvfb** (`xvfb-run -a google-chrome --remote-debugging-port=9222`).
3. Registrasi (`#registerForm1`): `user_name`, `password`, `password_confirm`,
   `mobile_no` (acak, jangan pakai nomor yang sama dua kali), `acc_name` **huruf
   saja**, `acc_no` acak (nomor yang sama ditolak), `method=Bank`,
   `select[name=bank_name]=BCA`, centang semua checkbox T&C, captcha 4 digit
   diisi manual (OCR tidak reliabel — simpan crop besar, baca mata).
4. Login (`#loginForm`: `#UserName`, `#pwd--login`) → `/welcome` → klik `Deposit`
   → `/account/deposit`.
5. Isi Nominal (minimal BOS288 Rp 20.000; di bawah itu QRIS tidak ter-render),
   klik `TAMPILKAN QRIS`, lalu **crop QR dari screenshot** (`zbarimg --raw`) →
   payload EMVCo → `judol-hunter qris-parse` → NMID + merchant + kota.
6. Simpan: `<stem>-deposit.png` (panel deposit + QR + nominal/status),
   `<stem>-qris-payload.txt`, `<stem>-pay.json`, `<stem>-cluster.json`.

Kombinasi yang paling efisien menuju cap 20: `PAY_QRIS` (8) + `PAY_BANK` (8) +
`LINK_ALT` (2) + `EVID_BASIC` (1) + `EVID_KEYWORD` (1) = 20 tepat.

## Persona registrasi — jangan bocorkan identitas hunter

Saat mengisi form daftar/login di situs sasaran, pakai **persona orang biasa**:
`acc_name` seperti "San Maran", username seperti `sanmaran25` (bukan
`hunter123`/`attacker`), nomor HP/acc_no acak. Nama hunter di screenshot
mengurangi kredibilitas bukti dan bisa memicu blokir akun + takedown lebih awal
sebelum bukti selesai dikumpulkan.

## Label ai_used & klaster Nenektogel4d

- `ai_used` WAJIB menulis model + provider Netra, mis.
  `deepseek/deepseek-v4.1-flash:uncensored via Netra (api.netraruntime.com) — narrative dossier, keyword orbit, klasifikasi halaman, ekstraksi medan pembayaran`.
  Jangan tulis "via 9router" atau nama model routing internal.
- Benih sekeluarga Nenektogel4D (nenekmorsaku.tokosepatujambi.online, macau97.org,
  link-vip.totomacau-jaminmenang.online → sukubunga.com) memakai form deposit
  nenektogel4d: dropdown `QRIS, BCA 0955214621 a/n OMAH, BNI 2089022267 a/n
  RIZKY DARWINA RANGKUTI, ..., PULSA 0813-7160-9670`. Artifact sudah ada di
  `data/evidence/nenektogel4d-hq/` (rails-dropdown.json, qris-payload.txt,
  deposit-page-1080.png) — tinggal copy ke `<stem>-*` seed terkait.

## Lembar bukti per item (jawaban atas "bukti ditemukan di halaman N")

Penyebab penolakan berulang: evidence_page menunjuk halaman AWAL section,
sementara isi buktinya (tabel rails, timeline, daftar tracker) jatuh di
halaman BERIKUTNYA. Panitia menilai per halaman.

Solusi permanen di generator: setiap item_code mendapat **lembar bukti
sendiri** (section "Lembar bukti item <CODE>", `\clearpage`):
- gambar bukti (home/keyword/cluster/altlink/deposit/legal/ticket sesuai item),
- "Item:" + "Dasar klaim:" (nilai persis),
- tabel NMID/merchant untuk PAY_QRIS,
- daftar pixel/tracker untuk ADS_*.

`evidence_page` di claims.json resolve ke halaman lembar tersebut via pencocokan
teks-alphanumeric ("lembarbuktiitem<code>"). Validator: claim page wajib
memuat gambar DAN heading lembar bukti item yang sama.
