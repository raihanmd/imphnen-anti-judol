---
name: judol-hunter
description: >
  Hunting & verification of Indonesian online-gambling domains (judol) for the
  IMPHNEN anti-judol hackathon. The agent hunts candidates (SearXNG, dorks,
  crawls, CT logs) and executes probing, classification, and submission export
  via the Rust binary `judol-hunter`. Use when: hunting gambling domains,
  verifying candidate batches, preparing or exporting submission entries.
---

# Judol Hunter Protocol

The agent is the hunter; the Rust binary is the deterministic muscle. Every
entry in the final results bank must pass probe + classification — externally
sourced domains never enter the final bank directly, because the contest
deliverable is evidence of our own hunting (jury-assessed).

## TEAM (fixed identity — do not invent)

`JASKDHOIASJDNKSMCNAC`

Use this exact team name for `abuse-prep --team`, `dossier --team`, claims.json
`"team"` field, and abuse-mail correspondent lines. It is the registered
hackathon identity; re-typing variants breaks ledger correlation.

## ENV

- `JUDOL_DB` — SQLite path, default `./data/hunter.db`
- `JUDOL_LLM_BASE_URL`, `JUDOL_LLM_API_KEY`, `JUDOL_LLM_MODEL` —
  OpenAI-compatible endpoint for the L2 verifier
- `SEARXNG_URL` — live SearXNG instance (JSON verified open, 2026-11-28)

## Binary `judol-hunter`

Reference build: `reference/bin/judol-hunter` — path relative to this skill's
directory (build v0.4, 2026-11-26, linux x86_64). Rebuild from repo root:
`cargo build --release` in `crates/judol-hunter`, then copy the binary into
`reference/bin/`.

| Subcommand | Function |
|---|---|
| `canon <entry>` | canonical key per panitia deduplication rules |
| `dedupe` | stdin (1 entry/line) → unique canonical keys on stdout, dup-count on stderr |
| `hunt [--query Q | --queries-file F] [--pages N] [--language id] [--delay-ms 800]` | SearXNG metadata miner → candidate lines (`url<TAB>source`), SERP + snippet-mined sister domains, denoised (platforms/files drop-listed) |
| `probe [--concurrency N]` | stdin candidates → async GET → content cards → DB |
| `classify` | L1 score (weighted lexicon + structural priors) → label ok/doubt/drop |
| `verify [--limit N]` | send doubt-zone entries to the L2 LLM → verdicts stored in DB |
| `export [--batch 20] [--recheck-hours 6] [--mark] [--fresh-only-override] [--include-doorways]` | print eligible entries in batches; `--mark` flags them exported; `--fresh-only-override` widens the freshness gate to ~1 year (testing/dry-run); `--include-doorways` admits intermediate pages that merely link to confirmed judol landers (default: excluded, lander is the stronger entry) |
| `serve [--addr 127.0.0.1:8787]` | zero-dependency HTML dashboard: funnel, final-verdict-judol list (L2 reasons + source trail), doorway inventory, freshness ratio |
| `dossier <seed> [--team T] [--contact E] [--out-dir DIR] [--evidence-dir DIR]` | LaTeX→PDF dossier (Hackathon-303 Lampiran-D): claims table auto-derived from DB evidence (EVID_*, KLASTER_*, ACT_TICKET), screenshots auto-copied from evidence-dir; needs pdflatex installed |
| `abuse-send [--dir DIR] [--dry]` | transmit staged .eml complaints via Resend API (env RESEND_API_KEY + RESEND_FROM); writes .receipt.txt (email-id) + sent-ledger.csv per send; email-id = interim ref until provider replies with real ticket |
| `inbound-hook [--addr IP:PORT]` | tiny HTTP receiver for Resend **Receiving** webhook (inbound abuse-desk replies); parses ticket refs, correlates to seed by subject-line, persists to `ref_ledger` table → feeds ACT_TICKET claims automatically |
| `pay-extract --base URL` (stdin HTML) | PAY_BANK/EWALLET/VA/QRIS-note extraction from rendered HTML; VAT prefix → provider guess; QR image candidates annotated |
| `exposure-scan <seed> [--concurrency N]` | DEEP_* claim engine: passive GET over ~28 known-exposed paths (/.env, /.git/config, /storage/logs/laravel.log, /phpmyadmin/, backups, sourcemaps, dirlist); baseline-sentinel discards SPA soft-404s; emits item_codes + points (see ARCHITECTURE note on real-world yield) |
| `hunt-rails <seed> [--live]` | PAY rails hunt from cached card text or live GET; persists `entries.pay_blob` for dossier integration |
| `qris-parse <payload>` | (also accepts EMVCo string piped; decode NMID, merchant, amount, CRC validity) |
| `qris-parse <payload>` | parse EMVCo TLV QRIS payload → NMID, merchant, city, amount, CRC-valid flag (PAY_QRIS evidence core — committee can re-verify CRC) |
| `abuse-prep --domains D... [--team T] [--contact E] [--out-dir DIR]` | WHOIS-bootstrap (IANA→registry→registrar, raw socket 43) → discover registrar + abuse emails → render RFC-5322 `.eml` complaint per domain (PREPARED mode: review files, SMTP transmit = later increment) |
| `merge-shards --shards A.db B.db` | union isolated agent DBs into master (canon key identity; master rows win on conflict) |
| `sync-targets` | emit `ref_targets` (external judol hosts revealed by victim pages) as probe-ready candidates and mark them enqueued |
| `recheck` | stdin keys → stamps `ts_recheck` (proof of liveness) |
| `stats` | funnel summary: total / 200 / cards / labels / verdicts / eligible |

Architecture details: `reference/docs/ARCHITECTURE.md`.

## `probe` input/output contract

Stdin: one candidate per line, format `url<TAB>source`. Blank lines and lines
starting with `#` are skipped. Scheme-less URLs become `https://`. **The
separator must be TAB, never a space** — a space yields an invalid URL
(status `-3`).

`final_status` codes: `200` HTML success; `1` success but non-HTML; `310`
too many redirects; `-1` DNS/connect failure; `-2` timeout; `-3` other.

## Workflow

### 1. Seed curation (initial + daily refresh)

Two input paths converge on the same gate; neither skips dedupe + probe:

- **Path B — from-zero field research (primary).** Mine SearXNG JSON metadata
  four ways: SERP harvesting (each result's `parsed_url` host is a candidate),
  snippet mining (promotion text carries naked sister domains — regex-extract
  domain tokens from `title`/`content`, not just the result URL), hop-chaining
  (probe a hit, queue its content card's external hosts as next-round
  candidates), and query expansion (vocabulary of verified hits feeds the next
  dork orbit). Every candidate keeps provenance: query + engine + result URL.
- **Path A — community blocklists (secondary).** Download sources listed in
  `reference/docs/SOURCES.md`, then curate:

```
cat *.txt | judol-hunter dedupe > pool_seed.txt
```

Path A is training/evaluation/calibration material only, disclosed to the
judges — it never enters the final results bank directly. Path B discoveries,
after passing the full pipeline, are the final bank. Details in
`reference/docs/SOURCES.md`.

### 2. Hunt

Full strategy and query playbook: `reference/docs/HUNT_STRATEGY.md`.
Essentials: the hunt module queries the live SearXNG (`SEARXNG_URL`, e.g.
`$SEARXNG_URL/search?q=...&format=json`) — the designated main engine with
rotating downstream engines. **If the instance errors or throttles, fall back
to whatever search surface works and note the substitution in the source annotation.** Broad dork and keyword-orbit
variation including typos and colloquial blends. CT logs are useful only for
custom domains (Cloudflare wildcard certs are invisible to them). Common Crawl
for link graphs. Targets are NOT limited to `.go.id` — parasites nest on any
high-authority host.

Record every candidate with its `source` (dork query / referring page) in
`data/candidates/YYYY-MM-DD-*.txt`. Source trails feed the jury report.

### 2b. Apex-only discipline (subdomain anti-farming)

Handbook §9.1-12 + FAQ 13.6: submitting multiple subdomains of one operator
is [KOREKSI] (farming) — only the FIRST seed earns full points; other
subdomains earn only confirmation credit. Therefore:

- Seeds entering `probe` must be **eTLD+1 apex domains** (e.g.
  `slot123.xyz`, and `slot123.co.id`-style second-level aware for .id).
- The dedupe step collapses subdomain variants; if an apex and its
  subdomain both survive, the APEX one wins (prefer apex in exports).
- Cluster member lists inside dossiers MAY contain subdomains (they are
  evidence-of-operation, not separate submissions) — quoting panitia:
  *"Subdomain sudah dikelompokkan ke domain terdaftar, tidak dihitung
  berkali-kali."*
- `data/seed_candidates_apex.json` is the pre-curated apex-only pool.

### 3. Probe & classify

Feed candidates to `probe`, then `classify`. Content cards (title, og:*,
external hosts, text, raw head) land in the DB automatically. Official hosts
(`.go.id`/`.sch.id`/`.ac.id`/`.mil.id`) are categorized as victims: at most
label `doubt` for investigation, never exported.

### 4. Verify (doubt zone)

`verify` sends only the doubt zone to the LLM, with the content card as prompt.
Judol pages frequently disguise their titles as scientific/news text, so the
reviewer focuses on body copy, promo language, and asset hosts. Verdicts with
confidence and reason are stored in the DB.

### 4b. Payment & abuse evidence (PAY_QRIS / ACT_TICKET path)

`qris.rs` decodes QRIS payloads (EMVCo TLV) deterministically — NMID, merchant
name, city, dynamic amount, and a **CRC16 the committee can recompute**. This
is the strongest PAY evidence class: not a screenshot reading, a math check.
Feed decoded payloads into the dossier evidence table verbatim.

`abuse-prep` performs WHOIS bootstrap (IANA → registry → registrar) via raw
socket 43, auto-discovers the registrar abuse mailbox, and stages an RFC-5322
complaint `.eml` per seed domain under `--out-dir`. Flow:

1. Stage: `judol-hunter abuse-prep --domains <seeds> --team <TIM> --contact <email>`
2. **Populate the `pay_lines` section** inside each `.eml` with real PAY_*
   evidence from the DB before sending (placeholder marked in file).
3. Send: `judol-hunter abuse-send --dir <out_dir>` (env `RESEND_API_KEY`,
   `RESEND_FROM`). Receipts (Resend email-id) land as `.receipt.txt` +
   `sent-ledger.csv`. The **Resend email-id is the interim ACT_TICKET ref**
   until the provider's auto-reply supplies a real ticket number.
4. Replies: point Resend **Receiving** webhook (inbound) at
   `inbound-hook --addr 0.0.0.0:8799`; matching replies auto-fill
   `ref_ledger` with (seed, ticket). Graduation path: `ACT_TICKET` →
   `ACT_ACK` (manual acknowledgement reply) → `ACT_NXDOMAIN`
   (cron `probe` until DNS dies → 5-pointer).

Aggressiveness policy: findings and abuse-flow aggression yes; destructive
attacks no (handbook [DQ] rules on fabricated tickets/DOM edits). `DEEP_WRITE`
requires before/after + restoration — protocol first, if ever.

### 5. Export & submit

`export` emits entries passing every gate: final 200 HTML, complete content
card, L1 ok (or doubt with L2 verdict `judol` at confidence ≥ 0.55), recheck
within the required window, not yet submitted, not a victim host, and conforming
to panitia formatting (https, no port/userinfo/IP/localhost, ≤ 300 chars).
Canonical keys always come from the binary — never hand-built. Submit in
batches of 20 links spaced 3 seconds apart, then mark `submitted` in the DB.

### 6. Report

Funnel numbers (candidates → alive → passed → submitted), overlap with
`pool_eval`, operator-cluster examples, and the source trail per finding.

## Invariants

1. IPs are never stored or emitted.
2. The canonical key from `canon` is the sole basis for deduplication.
3. No entry passes without a content card.
4. Victim hosts (go/sch/ac/mil) and operator domains are different categories;
   victims are never exported.
5. Any level of uncertainty falls to the L2 zone, never subjective guessing.
