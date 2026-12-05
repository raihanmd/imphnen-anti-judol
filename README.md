# judol-hunter

AI-assisted hunting and verification harness for Indonesian online-gambling
("judol") domains, built for the **IMPHNEN anti-judol hackathon**.

**Thesis:** the AI agent is the hunter; the Rust binary is the deterministic
muscle. Everything that reaches the final submission bank is provenance-backed,
self-caught, pipeline-verified evidence.

## Repository layout

```
├── crates/judol-hunter/     Rust binary source (single crate, tokio + reqwest + rusqlite)
├── docs/
│   ├── ARCHITECTURE.md      pipeline, eligibility gates, canonicalization rules
│   ├── HUNT_STRATEGY.md     SearXNG-first doctrine, dork playbooks, hop-chaining
│   └── SOURCES.md           dual-path sourcing policy (Path A/B) + provenance table
├── .opencode/skills/judol-hunter/
│   ├── SKILL.md             agent-facing operating protocol
│   └── reference/
│       ├── bin/judol-hunter release build (linux x86_64)
│       └── docs/            mirrors of docs/ (diff-checked)
├── .env.example             environment template
└── data/                    runtime artifacts (DB, candidates) — gitignored
```

## Quick start

```bash
# 1. Build
cargo build --release --manifest-path crates/judol-hunter/Cargo.toml

# 2. Configure environment
cp .env.example .env   # fill JUDOL_LLM_* (OpenAI-compatible) + SEARXNG_URL

# 3. Hunt candidates via SearXNG (metadata mining: SERP + snippet domains)
judol-hunter hunt --query "situs slot gacor link alternatif 2026" --pages 2 | \
  judol-hunter probe --concurrency 8

# (agent-driven extra candidates welcome too; feed one per line: url<TAB>source)
printf 'https://example-post.example/page\tdemo-source' | \
  ./crates/judol-hunter/target/release/judol-hunter probe --concurrency 6

# 4. Score & verify
judol-hunter classify
judol-hunter verify --limit 50

# 5. Export submission batches (20 links, panitia-canonicalized)
judol-hunter export --batch 20 --recheck-hours 6

# 6. Funnel
judol-hunter stats
```

`SEARXNG_URL` points at the operator's live instance
(`https://searxng.manndev.web.id`, JSON verified). Deployment caveats and the
local-docker fallback live in `docs/HUNT_STRATEGY.md`.

## The two-path sourcing doctrine

- **Path B — from-zero field research (primary).** SearXNG JSON metadata mined
  four ways: SERP harvesting, snippet mining (promo text leaks sister domains),
  hop-chaining (probe hit → enqueue its external hosts), query expansion
  (verified-hit vocabulary feeds the next orbit). Feeds the **final bank**.
- **Path A — community blocklists (secondary).** Openly-licensed lists curated
  through our own gate (`dedupe` → probe) for **training / evaluation /
  calibration only**, transparently disclosed to the jury. Never shipped
  directly.

Full policy: [`docs/SOURCES.md`](docs/SOURCES.md).

## Guarantees (invariants)

1. **No IPs stored or emitted** — hostname/path/signals/verdicts only.
2. **Canonical key is law** — panitia duplication rules implemented in
   `canon.rs`, golden-tested (path is case-sensitive: `/BETOGEL` ≠ `/betogel`).
3. **No card, no pass** — every exported entry carries a full content card
   (title, og:*, external hosts, text, raw head).
4. **Victims ≠ enemies** — compromised authoritative hosts (`.go.id` etc.) are
   investigated, never submitted.
5. **Uncertainty goes to L2** — the LLM judges only the doubt zone with card
   context; verdicts carry confidence + reason.

## Battle scars (verified live)

- Gambling landers camouflage `<title>` as scientific/news text — classification
  weighs `og:site_name` and raw HTML head signals accordingly.
- Cloudflare wildcard certs blind CT logs for `*.pages.dev` / `*.workers.dev`;
  dorks cover that namespace instead.
- Legacy `.go.id` apexes sometimes refuse TLS — prober falls back
  https → http → www-mirror.
- Transport-level failures are real findings (a ministry domain genuinely did
  not resolve during testing; status `-1` is trustworthy).

## License / attribution

Project code: TBD before first commit. Data sources credited in
[`docs/SOURCES.md`](docs/SOURCES.md).

## Public dataset

`data/confirmed_judol.json` — curated list of apex-domain judol findings,
each with title + confidence + source-provenance. Maintained by the
`judol-hunter` pipeline (see `docs/` for methodology).
