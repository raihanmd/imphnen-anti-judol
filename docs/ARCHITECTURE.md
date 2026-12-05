# Architecture — Judol Hunter

Hackathon goal: eradicating Indonesian online gambling (judol) sites. Theme:
*"let the AI hunt"* — the AI agent is the harness and the hunter; the Rust
binary is the deterministic muscle.

## Philosophy

- The contest demands self-caught findings → discoveries come from **our own
  field research** (SearXNG metadata tracing, dorks, crawl, CT) — Path B is the
  primary source; community lists (Path A) serve training/calibration only.
- The skill (`SKILL.md`) instructs the agent to delegate deterministic heavy
  lifting to the `judol-hunter` binary.
- IPs are **never** stored or emitted. Persisted data: hostname, path, content
  signals, verdicts.

## Pipeline (6 phases)

```
[1 SEED CURATION]   dual-path → dedupe (canon) → probe gate:
                    Path B (PRIMARY): SearXNG field research — SERP harvesting,
                      snippet mining, hop-chaining, query expansion → candidates
                      (may reach the final bank after the full pipeline)
                    Path A (SECONDARY): community blocklists → training/eval
                      pools only, never direct to the final bank
[2 HUNT]            agent: dork orbit, SearXNG, Common Crawl, Wayback CDX,
                    infected high-authority sites → candidate URLs
[3 PROBE]           binary: async GET, follow ≤5 redirects, 200? → content card
                    (title, og:*, external hosts, visible text, redirect chain, ts)
[4 CLASSIFY]        L1: weighted-lexicon + structural-prior scorer → PASS / DROP / DOUBT
                    L2: LLM (OpenAI-compatible) for the doubt zone only → verdict
[5 EXPORT]          recheck <6 h → batches of 20 links / 3 s → panitia form
[6 CLUSTER]         (optional stretch) template fingerprints, og:site_name,
                    asset hosts → operator map; informational only, not a gate
```

## Eligibility (PASS) — rigid definition

A hostname enters the final bank **only if ALL** hold:

1. Final HTTP status == 200 after redirects (≤5).
2. `content-type: text/html` with ≥1 KB of real body.
3. Complete content card: title + og:* + visible text ≥10 words (landers from
   AMP/JS wrappers are legitimately short; parking pages are filtered by L1).
4. L1 score ≥ high threshold, OR mid score **AND** an L2 verdict of "judol"
   (confidence ≥ 0.55).
5. Re-check passes < 6 hours before submission.
6. Verified never-before-submitted from our bank.

Additionally: **victim hosts** (`.go.id`, `.sch.id`, `.ac.id`, `.mil.id`) are a
separate category — at most `doubt` for investigation, never exported.

## Canonicalization (panitia duplication rules)

Normalization: drop scheme, `www.`, domain casing (**path stays
case-sensitive**), query `?`, fragment `#`, trailing slashes. Path counts and
is case-sensitive. Example: `pages.dev/BETOGEL` ≠ `pages.dev/betogel`.
Golden tests live in `crates/judol-hunter/src/canon.rs` (panitia's TOKOBUDI
cases included).

## Submission rules (panitia FAQ)

- One link/domain per entry; ≤300 chars; http/https; no port; no userinfo; not
  an IP/localhost.
- Batches: 20 links per submission, 3-second spacing → 24 k/h theoretical cap.
- Velocity wins (*first-come gets the point*) → minimize hunt→submit latency
  (<10 min target for premium candidates).
- Opponents' entry board: ignored (availability not guaranteed).

## Binary `judol-hunter` (v0.4 — all shipped)

| Subcommand | Function | Status |
|---|---|---|
| `canon <entry>` | print canonical key | ✅ |
| `dedupe` | stdin lines → unique canonical (seed curation) | ✅ |
| `probe` | async prober → SQLite + content cards | ✅ |
| `classify` | L1 scorer (weighted lexicon + structural priors) → labels | ✅ |
| `verify` | L2 orchestration via OpenAI-compatible endpoint | ✅ |
| `export` | batches of 20 + freshness gating | ✅ |
| `recheck` | stamp liveness timestamps | ✅ |
| `stats` | funnel counters | ✅ |
| `cluster` | fingerprints → clusters JSON | 🔜 optional stretch |

Runtime stack: tokio, reqwest (rustls), rusqlite (bundled), serde, clap, regex.
LLM endpoint: env `JUDOL_LLM_BASE_URL`, `JUDOL_LLM_API_KEY`, `JUDOL_LLM_MODEL`
(operator-supplied; never committed).

## Battle-tested behaviors (from live probes)

- Transport fallback: https → http → www-mirror (some legacy `.go.id` apexes
  refuse direct TLS).
- Domain-resolution failures are real findings (`kemdikbud.go.id` did not
  resolve during testing) — the probe's `-1` is trustworthy.
- Titles are deliberately camouflaged (scientific/news wording on gambling
  landers) → classification never relies on `<title>` alone; `og:site_name`
  and raw-head signals are weighed in.
- Cloudflare wildcard certificates blind CT logs for `*.pages.dev` /
  `*.workers.dev` → combated via SearXNG dorks instead.

## Env & VM target

VM 4 CPU / 8 GB RAM: prober concurrency 200–250, sequential SQLite writes after
network fan-out, headless browser capped at 2 tabs for JS-gated candidates.

## Increment-5 field lesson (2026-12-05)

Exposure-probe on 9 judol apex domains revealed:
- `.env`, `.git`, `backup.sql`, `phpmyadmin` — all guarded (403 / SPA fallback)
- Modern judol stack = Cloudflare + nginx hardening, minimal server leakage
- Passive Tier-A DEEP_* scan yields 0 hits on most modern sites
- Investment priority shifted: fanout-chain mining (sites publish multiple
  mirrors + payment rails on LOGIN-GATED page) + ACT_* abuse tickets, since
  DEEP_* is a nice-to-have, not a reliable points-stream.

The `exposure-scan` subcommand remains available and works on older / mis-
configured stacks; hits validated with baseline-sentinel (anti-SPA-soft-404).
