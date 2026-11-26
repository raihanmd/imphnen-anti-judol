# Sources & Governance

**Project rule:** the final submission bank contains **only** domains caught by
our own pipeline. Community repositories are one input among two — the primary
input is field research of our own. Both feed the same curation gate:

- **Path A — community seeds (secondary):** published blocklists → training /
  evaluation / calibration only. Never flows into the final bank directly.
- **Path B — from-zero field research (primary):** SearXNG-mediated metadata
  tracing that discovers real judol infrastructure on the live web, with zero
  reliance on anyone's published lists. Discoveries here flow into the final
  bank after passing the full pipeline (probe → classify → export).

Transparent for the judges: Path A is disclosed as training/calibration
material; Path B is the deliverable evidence of hunting ability.

## Curation through our own tooling

Both paths converge on the same mandatory gate:

```
Path A (downloads)  ─┐
                     ├→ judol-hunter dedupe (panitia canon) → probe → curate → pools / final bank
Path B (field hunt) ─┘
```

## Path B — from-zero field research (primary source)

SearXNG returns rich JSON metadata per result: `url`, `title`, `content`
(snippet), `engine`, `publishedDate`, `parsed_url`. We mine it four ways:

1. **SERP harvesting.** Dork orbits (see HUNT_STRATEGY.md) against SearXNG;
   every organic result's `parsed_url` host becomes a probe candidate. Aggregated
   engines (Google/Bing/DDG/Brave/Mojeek) give cross-engine coverage no single
   list can match.
2. **Snippet mining.** Judol promotion snippets typically carry naked domains
   ("daftar sekarang di [brand]-slot[xx].com ...") — regex-extract every
   domain-looking token from `title` + `content` fields, including the ones
   that are NOT the result URL itself. Snippets advertise sister domains of
   the same operator: one SERP hit can yield 3–10 new candidates.
3. **Deep tracing / hop-chaining.** For promising hits, probe the result URL,
   extract the content card's external hosts, then queue THOSE as next-round
   candidates. This walks the injected-chain pattern end to end
   (authoritative victim → clone on pages.dev → lander on workers.dev → …),
   the same shape proven in the REDD battle case — but discovered purely from
   SERP metadata, with no prior knowledge of the victim.
4. **Query expansion loop.** Autocomplete/related-search terms and title
   vocabulary of verified hits feed back into the dork orbit; each verified
   enemy enriches the lexicon and brand list, widening the next sweep.

Candidate provenance stays mandatory: every Path B candidate records the exact
query + engine + result URL that produced it (`url<TAB>source` into `probe`),
which doubles as jury evidence.

## Path A — community seeds (training / eval only)

Measured 2026-11-26 via direct fetches:

| Source | Curated size | Notes |
|---|---|---|
| alsyundawy/TrustPositif → gambling_indonesia_domainonly.txt | 1,574,784 | quasi-mirror of TrustPositif |
| alsyundawy/TrustPositif → gambling_indonesia_001..004 | 3,088,683 raw | heavy noise/dead |
| ezysense.com/domains | 342,614 (updated 2026-07-28) | plain text, fresh |
| alsyundawy/TrustPositif → gambling-onlydomains.txt | 698,503 | |
| alsyundawy/TrustPositif → alsyundawy_gambling_v2.txt | 340,559 | |
| evozifans/judolguard-blocklists | 20,231 | aggregator |
| uun-aja/judol-blocklist | ~2,000 | small |
| arfshl/anti-gambling-domains | 555 + 433 | hygienic (PyFunceble-filtered) |
| mwhd96/BlockListJudol | 76 | skipped |
| mashurimansur/pihole-judol-blocklist | aggregate | pulls global: ACMA AU, RA-Apps, hostsVN |
| adam4wan/Adlist-Pihole-Indonesia | mixed | local, mixed categories |
| akbxr/dns | mixed | sources: OISD, ABPIndo, Hagezi, TrustPositif |

## Live-hunt sources (productive)

- **SearXNG metadata tracing** (primary from Path B above): SERP harvesting,
  snippet mining, hop-chaining, query expansion — see the Path B section.
- **Dork engines** (during Path B sweeps, and as SearXNG fallback): any
  surface — SearXNG self-host once deployed, DDG/Bing otherwise, treg/exa via
  harness. Layered alternatives because engines throttle. The AI orbits its
  own queries (typos, `"slot depo 5k"`, `site:pages.dev inurl:"-go-id"`, ...).
- **Common Crawl / Wayback CDX**: link graphs + injection diffs on
  authoritative hosts.
- **CT logs** (crt.sh): effective only for custom domains; `*.pages.dev` /
  `*.workers.dev` use wildcard certs → blind spot (proven during recon).
  Fallback for Cloudflare namespaces: dorks.

## Licensing & attribution

All sources above are openly licensed (BSD/MIT/list variants). Credit appears
in the final report + this table. Nothing is copied directly into submissions.
