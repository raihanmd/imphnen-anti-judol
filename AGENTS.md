# Repository: imphnen-anti-judol (VPS deployment)

Repositori tooling untuk Hackathon-303 IMPHNEN: perburuan & verifikasi
domain judi online Indonesia via agen AI. **Deployment aktif di VPS di
`~/github/imphnen-anti-judol`.**

## Batasan lingkungan VPS

- **Headless** — tidak ada browser grafis. Jangan mencoba membuka Playwright/
  Chromium kecuali di mesin forensik lokal.
- Prioritas binary Rust (`crates/judol-hunter`) — semua deterministic-work
  lewat situ, bukan via Python/Node scripts.
- SQLite single-writer — jangan jalankan dua proses yang sama-sama menulis
  `data/hunter.db` bersamaan; gunakan shard DB untuk worker paralel lalu
  `merge-shards`.

## Zero-data rule

- Jangan commit `data/hunter.db` (gitignored) — hanya `confirmed_judol.json`
  dan evidence-artifact kecil.
- Jangan pernah commit `.env` (berisi kredensial Netra/Resend/Discord).
- Jangan simpan IP address atau kredensial mentah pada bagian dalam database
  maupun log — handbook melarang (§12).

## Peran

Lihat `.opencode/skills/judol-hunter/SKILL.md` untuk protocol lengkap. Ringkas:
1. VPS = **night-runner** — SearXNG orbit → probe → classify → verify →
   enrich (hunt-rails, exposure-scan, contact-extract pada HTML tersimpan) →
   push digest ke Discord (via Hermes Discord built-in send (main channel)).
2. Workstation = **forensics operator** — browser-flow (register/login/
   deposit) untuk PAY/QRIS evidence, lalu `dossier` PDF + claims.json.

## Checklist setelah modifikasi

- `cargo build --release --manifest-path crates/judol-hunter/Cargo.toml`
- `cargo test --release` (semua hijau)
- `cp crates/judol-hunter/target/release/judol-hunter .opencode/skills/judol-hunter/reference/bin/`
- `git add -A && git commit && git push`
- Update SKILL.md bila menambah subcommand / mengubah semantics — agen-fresh
  mengandalkan skill itu untuk self-serve.
