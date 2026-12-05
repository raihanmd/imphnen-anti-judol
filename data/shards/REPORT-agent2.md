# REPORT — AGENT-2 (Shard pathA_agent2_5k.txt)

- Tanggal: 2026-12-01
- DB: `data/shards/agent2.db` (isolated; hunter.db utama & agent1.db tidak disentuh)
- Binary: judol-hunter v0.5, pipeline probe → classify → verify (--limit 5000, 1 run penuh + 1 partial-run rerun)

## Angka Utama

### Babak 1 — Probe
- Input: 5.000 domain (blocklist komunitas, source `pathA-agent2`)
- got-200: **1.212** (24,2%)
- miss: **3.788** (75,8%)

### Babak 2 — Classify (L1 lexicon)
- ok: **544**
- doubt: **114**
- drop: **554**
- (total ter-probe 200: 1.212 = 544+114+554 ✓)

### Babak 3 — Verify L2 (ok + doubt = 658)
- judged total di DB: **658** (594 dari run final + 64 dari run awal yang timeout-terputus)
- Breakdown verdict:

| verdict | count |
|---------|-------|
| judol | 618 |
| bukan | 40 |
| (kosong) | 4.342 |

- Confidence: ≥0.9 = 565 · 0.7–0.9 = 85 · <0.7 = 8

### Cross-tab L1 vs L2
| L1 | judol | bukan |
|----|-------|-------|
| ok (544) | 517 | 27 |
| doubt (114) | 101 | 13 |

## Funnel

```
5.000 input
 └─ 1.212 got-200 (24,2%)  /  3.788 miss
     └─ L1: 544 ok (44,9% dari 200) · 114 doubt (9,4%) · 554 drop (45,7%)
         └─ L2 verify 658 → 618 judol (94,0%) · 40 bukan (6,0%)
             └─ 618 judol terkonfirmasi siap-submit (= 12,4% dari shard)
```

## Anomali & Catatan (max 5)

1. **Hit rate rendah (24,2%)** — mayoritas domain blocklist komunitas sudah mati/DNS gagal; wajar untuk list historis, tapi artinya yield per-domain rendah.
2. **Precision L1 bagus**: dari 544 "ok", 95,0% dikonfirmasi judol oleh L2; hanya 27 false-positive (umumnya affiliate/review kasino legal berbahasa Inggris: Kanada, Australia, US).
3. **Doubt zone efektif**: 88,6% dari 114 doubt ternyata judol — L2 berhasil menyelamatkan kandidat yang lemah secara leksikon (mis. situs judol menyamar jadi toko Shopify/Etsy/LAZISMU/Samsung template injection).
4. **Pola hiding menonjol**: banyak judol kampanye menyamar sebagai situs legit (olxsales.com, lazismukotamagelang.org, centrodeportivodelicias.com injeksi SEO) — L1 saja pasti kelewat sebagian.
5. **Operational note**: `verify` pertama timeout karena foreground shell cap 120 dtk; di-rerun sebagai background tanpa duplikasi kerja berarti (verdict di-upsert per-entry). Verify throughput ±0,5–1 entri/dtk → 658 entri ≈ 20 menit.

## Batasan
- Tidak menjalankan serve / submit-drain / export --mark (sesuai instruksi).
- Tidak ada commit git; hanya report ini.
- Tidak ada bug binary ditemukan.
