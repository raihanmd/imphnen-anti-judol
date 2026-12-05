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
| `dossier <seed> [--team] [--contact] [--out-dir] [--pdf-dir ./data/dossier-pdf] [--evidence-dir]` | LaTeX→PDF dossier, style-mirroring panitia's contoh-submission (see `docs/dossier_template_spec.json` + `dossier_template.rs`). Claims auto-derived from DB evidence (EVID_*, KLASTER_*, PAY_*, ACT_TICKET); every claim backed by embedded artifact; PDF goes to `--pdf-dir`, .tex+sidecars to `--out-dir`. |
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
