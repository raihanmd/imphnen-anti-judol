# REPORT — AGENT-1 (pathA, blocklist komunitas 5k)

Tanggal: 2026-12-01
DB: `data/shards/agent1.db` (isolated, main hunter.db tidak disentuh)
Source: `data/shards/pathA_agent1_5k.txt` — 5.000 domain, tag `pathA-agent1`

## Angka Utama

### Babak 1 — Probe (`--concurrency 14`)
- **got-200: 1.203 (24,1%)**
- miss: 3.797 (75,9%)

### Babak 2 — Classify (L1)
- **ok: 532**
- **doubt: 105**
- **drop: 566**
- total = 1.203 ✓ konsisten dengan probe

### Babak 3 — Verify L2 (637 kandidat ok+doubt, 3 run)
- **judged: 636** (dari 637 kandidat)
  - **judol: 597 (93,9%)** — avg confidence 0,948
  - **bukan: 39 (6,1%)** — avg confidence 0,806
- err: 1 (`bbtogel2.com` — LLM 400: "String must not contain null bytes" pada content)

## Funnel

```
5.000 domain blocklist
 └─ probe got-200 ............ 1.203 (24,1%)
     └─ L1 ok+doubt ..........   637 (52,9% dari live)
         └─ L2 verdict judol .   597 (93,9% dari verified)
```

End-to-end: **597/5.000 (11,9%) domain blocklist terkonfirmasi judol aktif**.

## Anomali & Catatan

- Live rate rendah (24,1%) — normal untuk blocklist komunitas: banyak domain expiring/churn dalam hitungan minggu. Bloklist masih valid sebagai recall-sumber, bukan bukti liveness.
- Precision tinggi: 93,9% kandidat L2 = judol — kualitas blocklist komunitas bagus; false-positive rate rendah.
- Samaran domain menarik: `michiganhandandwrist.com` — domain medis AS disamarkan via Shopify sebagai situs togel (deteksi L2 menangkap pola promo deposit/winrate).
- Ada jejak situs serupa non-ID: `785bet76.com` memakai bahasa Portugis (saque PIX, licença Curaçao) — operator ranah judol lintas negara, brand engine sama.
- Bug binary minor (untuk main session, tidak didebug di sini): `verify` crash-ish saat teks halaman mengandung **null bytes** → payload LLM 400. 1/637 terdampak. Verify bersifat inkremental & resumable — run pertama timeout 10 menit tapi progres tersimpan, aman dipecah beberapa run.
- Runtime: probe ±6 menit; classify detik; verify ~25 menit efektif (3 run, limit ≤2500/run sesuai batasan).

## Integritas
- Hanya DB `data/shards/agent1.db` yang dimodifikasi. `serve`, `submit-drain`, `export --mark` tidak dijalankan. Tidak ada commit git.
