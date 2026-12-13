# Mirlow search and discovery

## Audit on 13 December 2026

The public site at https://mirlow.vercel.app/ returned HTTP 200 with the same 118,148-byte homepage for OAI-SearchBot, Googlebot, Bingbot and PerplexityBot user-agent strings. These probes cannot establish how the host treats verified crawler IP addresses. The wildcard robots rule allowed all paths. The live sitemap contained 32 URLs. Search results included the English guides index and Portuguese homepage. Only Search Console and Bing Webmaster Tools can provide property-level coverage.

The local app version moved to 1.16.0 during development. The latest published GitHub release checked was [1.15.1](https://github.com/franciscogfsm/Mirlow/releases/tag/v1.15.1). Its Windows installer was 27,608,310 bytes and matched the website SHA-256. The Linux package was 22,003,104 bytes. The live download redirected to the x64 installer. A pending local redirect targeted a dedicated web installer absent from that release. The release generator now records both byte counts and whether it generated a dedicated installer. Confirm assets are uploaded before promoting the corresponding website. Keep Windows-only capture and unreleased features distinct from Linux support.

## Before deployment

Run `npm run build:web`, `node scripts/check-web.mjs` and `node scripts/check-events.mjs` from the repository root. The static check targets the production origin and validates generated HTML, robots, reciprocal language URLs, JSON-LD parsing and internal page links. The 48 sitemap entries cover 24 pages per language. The maintainer stats page stays outside the sitemap with noindex. The GitHub Pages mirror uses production canonicals.

The [latency lab](https://github.com/franciscogfsm/Mirlow/blob/v1.15.1/scripts/latency-lab/lab.py) uses 400 samples by default. Set LAB_SAMPLES to 300 for the historical comparison. No original raw data was available in the release tree. Keep the hardware, profile, sample count, percentiles and audio offset together when publishing future results.

## After deployment

- Check both installer destinations and file hashes against the GitHub release. Check the static homepage and guide URLs from the sitemap with real browser and crawler requests.
- In Vercel runtime logs filter by `mirlow.metric` and count lines per label over a fixed period. Arrival labels cover chatgpt, perplexity, gemini, copilot and claude. Click labels cover windows and linux. These are independent event totals. Shared assets can also be downloaded directly. GitHub download counts include repeat requests. Avoid using either measure as an installation count.
- Test an arrival using a fresh navigation with `?utm_source=chatgpt.com`. Confirm a single POST to /api/events with body `arrival.chatgpt` and HTTP 204. A Windows click should send `click.windows`. Check that GPC or DNT suppresses both. The client runs only in production Vercel builds. The endpoint stores no identity or raw referring URL in application events. Hosting logs can retain network metadata. Log retention depends on the hosting plan. Missing referrers, blocked requests, bots and spoofed tags affect counts. Google and Bing organic search cannot reliably distinguish AI answers.
- Submit the canonical sitemap in Search Console and Bing Webmaster Tools. For [IndexNow](https://www.indexnow.org/documentation), run `node scripts/indexnow.mjs / /pt/` with the actual changed paths. The default is a local dry run. Add `--submit` after publication to verify the public key and live canonical pages before sending. The key is public proof of hosting. Acceptance does not guarantee indexing.
- Compare equal 28-day periods for indexed pages, search impressions, organic clicks, AI arrivals and website installer clicks. Keep English and Portuguese search performance separate using URL filters. The optional llms.txt lists sources for readers. Search inclusion and citations remain engine decisions.

Vendor references for the comparisons are linked on each page. Recheck them when updating a release, especially plan limits. The OBS guide links to the official audio documentation. No third-party performance tests or ratings are claimed.
