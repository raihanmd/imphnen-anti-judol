# Hunt Strategy v2 — "SearXNG-first, target-agnostic"

Doctrine context: this document is the operating manual for **Path B —
from-zero field research**, the primary input path (see SOURCES.md for the
Path A/B split).

## Principles (revision 2026-11-26)

1. **Do not lock onto `.go.id`.** Parasites nest on ANY high-authority host
   (news, universities, agencies, aged forums, communities). A victim =
   *authoritative host carrying out-of-context links*; `.go.id`/`.sch.id` are
   merely examples.
2. **SearXNG = the abstraction layer for all search engines.** Self-host on the
   VM (docker searxng, port 8888, `format=json`). Advantages:
   - One endpoint aggregates Google/Bing/DDG/Brave/Mojeek/etc.
   - Downstream engines can be swapped/rotated without touching hunter code.
   - Public instances commonly disable JSON or rate-limit → self-hosting is
     mandatory. Until deployment is confirmed live, hunt via any working
     surface and annotate the substitution.
3. **Enemy discovery is multi-path** (not only via victims):
   - Direct SearXNG dorks (`site:pages.dev`, `inurl:slot-`, AI keyword orbits)
   - CT logs for custom domains (`crt.sh`); wildcard `.pages.dev`/`.workers.dev`
     certs are invisible to CT (proven during recon) → combat with dorks.
   - Common Crawl: link graphs of authoritative sites (all of them, no TLD
     filter).
4. **Victims ≠ enemies.** The victim path yields *insight* and cluster seeds,
   never submission entries. Export contains only enemies (operator/lander
   domains).

## SearXNG runtime

Operator's live instance (2026-11-28, JSON verified open):
`SEARXNG_URL=https://searxng.manndev.web.id` (from `.env`). Binary `hunt` reads
this env var; per-request knobs: `--pages` (pageno), `--language` (default
`id`), `--delay-ms` (courtesy spacing, default 800).

Observed engines on the instance: `google cse`, `duckduckgo`. Engine selection/
rotation stays a runtime concern (instance `settings.yml`), not binary code.

Local fallback recipe, if the remote instance ever throttles:

```bash
docker run -d --name searxng -p 8888:8080 \
  -e SEARXNG_BASE_URL=http://localhost:8888/ searxng/searxng
# If format=json returns 403, whitelist JSON first:
#   settings.yml → search: formats: [html, csv, rss, json]  (then restart)
```

## Query playbooks (starters; the AI may orbit freely beyond these)

- `site:pages.dev "slot"` / `inurl:-go-id site:pages.dev`
- `"link alternatif" (togel|slot) 2026`
- `"(deposit|wd) 10rb" (qris|dana|ovo)`
- `"situs gacor" -facebook -tiktok filetype:html`
- brand-orbit: `<brand> login`, `<brand> hebat`, `<brand> resmi`
- typo-orbit: `sl0t`, `g4cor`, `judiqq`, `p0ker`

## Full pipeline

```
[SearXNG] ─┐
[CT]      ─┼─► candidate URLs/domains ─► probe ─► card ─► L1 ─► L2(doubt) ─► export
[CCrawl]  ─┘                                                         │
                       authoritative victims ◄───────────────────────┘ (insight path, NEVER export)
```
