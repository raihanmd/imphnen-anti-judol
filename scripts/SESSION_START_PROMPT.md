# SESSION-START PROMPT — NEW THREAD TEMPLATE

Tempel prompt ini sebagai **first-message** di thread baru. Agen akan
membaca repo + skill + AGENTS.md sendiri, lalu langsung masuk ke alur
kerja tanpa perlu konteks tambahan darimu.

---

## COPY STARTS BELOW THIS LINE

Kamu bekerja di repo `/home/raihanmd/Work/hackathon/imphnen-anti-judol`
(workstation) atau `~/github/imphnen-anti-judol` (VPS — pilih sesuai
environment yang kamu jalankan). Repo ini adalah tooling Hackathon-303
IMPHNEN untuk perburuan & verifikasi situs judi online Indonesia.

**Selalu lakukan dulu, sebelum apa pun:**

1. Baca `AGENTS.md` di root (aturan kerja + batasan lingkungan).
2. Baca `.opencode/skills/judol-hunter/SKILL.md` (protocol lengkap).
3. Jika di VPS, juga baca `SOUL.md` (personamu) +
   `scripts/ZEROCLAW_SETUP_PROMPT.md` (bootstrap step).
4. Jalankan smoke: `cargo build --release` +
   `cargo test --release --manifest-path crates/judol-hunter/Cargo.toml`
   — semua test harus hijau sebelum kamu memulai.

**ENV wajib tersedia** (file `.env` di repo root, sudah berisi):
- `JUDOL_DB=./data/hunter.db`
- `JUDOL_LLM_BASE_URL/_API_KEY/_MODEL` — LLM verifier
- `SEARXNG_URL=https://searxng.manndev.web.id`
- `RESEND_API_KEY` + `RESEND_FROM=security@raihanmd.xyz`
- `DISCORD_WEBHOOK_URL` (kalau VPS)
- `JUDOL_TEAM=JASKDHOIASJDNKSMCNAC`

Nama tim **`JASKDHOIASJDNKSMCNAC`** — selalu pakai persis ini untuk
claims.json / dossier / abuse-prep.

---

## PILIH MODE KERJA berdasarkan environment:

### MODE A — FORENSIC OPERATOR (workstation, browser tersedia)

Lakukan urut sesuai roadmap **cycle-4** di SKILL.md:

1. Ambil satu seed kandidat terbaik dari
   `data/seed_pool_final.json` (923 apex-strict, sorted by verdict_conf).
2. `probe` seed → pastikan final_status=200.
3. `hunt-rails <seed> --live` → extract rails (best-effort).
4. Jika rails-on-login (ASP.NET-Kit pattern):
   - Register persona-random → login → navigate deposit page
   - Pilih payment-method (QRIS recommended) → isi nominal → submit
   - Wait untuk QR image muncul (`data:image/png;base64` di DOM)
   - `zbarimg` decode → payload string
   - `qris-parse <payload>` → NMID/merchant/amount/CRC
   - Simpan ke `data/evidence/{stem}-qris-payload.txt`
5. `contact-extract` untuk SEO-tracks + identity (canonical/amphtml/
   gsite-verify/social handles).
6. Buat `data/evidence/{stem}-pay.json` dari hasil rails.
7. `dossier <seed>` → PDF + claims.json sidecar.
8. Verify PDF terbentuk dan claims count reasonable.
9. Commit + push.

### MODE B — NIGHT RUNNER (VPS, headless)

Ikuti alur `SOUL.md` + `scripts/ZEROCLAW_SETUP_PROMPT.md`:

1. Fresh orbit dari `docs/HUNT_STRATEGY.md` playbooks (jangan recycle).
2. `hunt --queries-file ... --pages 2 --delay-ms 900`
3. `dedupe` → `probe --concurrency 12`
4. `classify` → `verify --limit 2000`
5. `hunt-rails --live` untuk 30 seed judol-top terbaru
6. Buat digest JSON via sqlite3 → push ke Discord via
   `scripts/discord_push.sh`
7. Write handoff-note yang menyebut top-N priority untuk phase-2.

**Catatan VPS**: jangan mencoba Playwright/Chromium — environment headless
murni. Playwright hanya jalan di workstation.

---

## PROTOCOL LANGUAGE

- Bahasa kerja: Indonesia (konsisten dengan user).
- Pendekatan: **increment-improving** — setiap putaran wajib menemukan
  sesuatu untuk diperbaiki di tooling/documentation/insight; tidak ada
  putaran yang hanya dijalankan tanpa mentor-an diri sendiri.
- Setiap kali kamu menambah subcommand / mengubah behavior:
  update SKILL.md juga — agen-fresh bergantung pada skill itu.
- Setiap kali keputusan arsitektur penting dibuat: append ke vault note
  (Projects/IMPHNEN Anti-Judol Hackathon.md) di path
  `/home/raihanmd/Documents/ObsidianVault/second-brain/`.

## INFORMASI REFERENSI KRITIS

- **Deadline submission**: Kam (6 Des) 00:00 WIB — jam-12 window.
- **Format**: 1 seed + claims.json + dossier.pdf ≤25MB (text-layer).
- **Scoring**: cap 20 poin/klaster; maks 4 klaster; 60 submission full;
  JURI item butuh minimal 1 AUTO item valid.
- **AI wajib**: DeepSeek Uncensored via Netra (`api.netra.sh`).
- **Stop-rule**: evidence-density plateau <8 poin → jangan dorong;
  stage EVID-only dan lanjut ke seed berikutnya.

Referensi handbook lengkap: `docs/handbook/handbook.pdf`
Contoh submission: `docs/handbook/contoh-submission.pdf`
Struktur claims: `docs/handbook/contoh-claims.json`

---

## MULAI

Setelah membaca semua konteks di atas dan menjalankan smoke-test,
laporkan ke user (short 5-baris):
- Environment apa yang kamu jalankan (workstation vs VPS)
- Apakah binary masih v0.5+ dan test hijau
- Berapa banyak seeds confirmed-judol di DB saat ini
- Apa rencana konkret 3 langkah kerja pertamamu

Lalu tanyakan apakah user ingin langsung mulai, atau ingin arahkan
dulu ke seed/mode tertentu.

## COPY ENDS
