# Data for guessing enemy lane assignments in LoL champion select

## Which sources list RARE lanes too (including very low-play lanes), and what are their access/terms/size?

### Takeaway
Meraki Analytics' public `championrates.json` is the clearest machine-readable lane-rate source (27.9 KB, patch 16.3 observed 2026-12-25) but it appears to omit rare lanes by reporting `playRate: 0` for non-played roles; Lolalytics publicly shows non-primary lane percentages (e.g., Aatrox top 83.2%, jungle 13.9%, middle 0.2%, bottom 0.8% on its Patch 16.24 page, observed 2026-12-25), but no documented public API/terms allowing automated use were found. U.GG/League of Graphs were Cloudflare-blocked during this check, so rare-lane completeness and automation terms could not be confirmed directly.

### Cited Findings
- Meraki Analytics champion-rates file is hosted as JSON at `https://cdn.merakianalytics.com/riot/lol/resources/latest/en-US/championrates.json` (27,853 bytes fetched 2026-12-25) and contains `{"data": {<championId>: {TOP/JUNGLE/MIDDLE/BOTTOM/UTILITY: {playRate: ...}}}, "patch": "16.3"}`; many roles are `0` (example: Aatrox `"TOP": {"playRate": 0.961}, "JUNGLE":{"playRate":0}, "MIDDLE":{"playRate":0}, "BOTTOM":{"playRate":0}, "UTILITY":{"playRate":0}` in the same file) — [Meraki championrates.json](https://cdn.merakianalytics.com/riot/lol/resources/latest/en-US/championrates.json).
- Meraki's `lolstaticdata` repo describes itself as "Accurate League of Legends static data for champions and items" and states the generated data is served from the Meraki CDN (`.../champions.json`, `.../items.json`); the repository is MIT-licensed (code license shown on GitHub page) — [meraki-analytics/lolstaticdata](https://github.com/meraki-analytics/lolstaticdata).
- Lolalytics homepage/title indicated current patch "Patch 16.24" (fetched 2026-12-25) — [Lolalytics homepage](https://lolalytics.com/).
- Lolalytics Aatrox build page (Patch 16.24 context from site) exposes lane distribution including small lanes in page-embedded data: `83.2,13.9,0.2,0.8,{"top":"288","jungle":"289","middle":"18t","bottom":"28a","support":"28b"}` and renders lane percentages (Top 83.2%, etc.), indicating rare/off-role lanes can appear as non-zero percentages rather than being hidden — [Lolalytics Aatrox build](https://lolalytics.com/lol/aatrox/build/).
- Lolalytics `robots.txt` (fetched 2026-12-25) contains "Content Signals" language reserving rights for search/AI-input/AI-train/use and broad bot-specific rules; it is not an explicit automated-data license grant — [Lolalytics robots.txt](https://lolalytics.com/robots.txt).
- U.GG Terms of Service (last updated May 25th, 2018, page fetched 2026-12-25) are generic site terms; they do not explicitly grant automated scraping/API access for lane-rate data, and include non-disclosure/proprietary language — [U.GG Terms of Service](https://u.gg/terms-of-service).
- U.GG `robots.txt` (fetched 2026-12-25) also includes "Content Signals" reservations for search/ai-input/ai-train/use — [U.GG robots.txt](https://u.gg/robots.txt).
- League of Graphs `robots.txt` (fetched 2026-12-25) disallows paths including `/api/*`, `/summoner/*`, `/match/*`, etc., while allowing some ad/crawler bots — [League of Graphs robots.txt](https://www.leagueofgraphs.com/robots.txt).
- OP.GG `robots.txt` (fetched 2026-12-25) allows broad crawling for Googlebot/Bingbot with query restrictions and lists sitemaps including `sitemap-champion-positions.xml` (indicates champion-position pages exist) — [OP.GG robots.txt](https://www.op.gg/robots.txt).
- DeepLoL site is publicly accessible (title "롤 전적 검색 - 딥롤 | DEEPLOL.GG", fetched 2026-12-25) and robots allows crawling (`Allow: /`) with sitemap — [DeepLoL](https://deeplol.gg/), [DeepLoL robots.txt](https://deeplol.gg/robots.txt).
- CommunityDragon is a public community project/site (fetched 2026-12-25) but no champion lane-rate dataset endpoint was identified during this check — [CommunityDragon](https://www.communitydragon.org/).

### Inferences
- For "rare lane" coverage, Lolalytics is more promising than Meraki's `championrates.json` because Lolalytics displays sub-1% lanes (0.2%/0.8% observed) while Meraki's file shows 0 for many non-primary lanes; Meraki may be rounding/filtering to zero.
- OP.GG/LoG/U.GG likely have lane distribution data (OP.GG MCP already used by project context; OP.GG sitemap names champion positions), but automated-use permission is unclear from robots/ToS alone and may require explicit terms review or permission.

### Gaps
- U.GG exact lane-rate page/endpoint format and whether it lists very rare lanes (e.g., 0.5%) could not be verified because `u.gg` pages were Cloudflare-blocked to scripted fetches (403 "Just a moment..." observed 2026-12-25).
- League of Graphs lane-rate page/endpoint and rare-lane completeness could not be verified due to Cloudflare block (403 observed 2026-12-25); terms page also returned 403.
- DeepLoL: no verified public endpoint/page showing per-champion lane percentages including rare lanes was extracted (site content is dynamic/JS-heavy).
- CommunityDragon: no confirmed lane-rate file equivalent to Meraki championrates was found.
- No explicit, current automated-access license/permission text for Lolalytics/U.GG/LoG/DeepLoL data was found; robots/ToS are indicative but not definitive legal clearance.

## Which open datasets of ranked matches give each player's champion AND real position (and metadata like pick order/bans)?

### Takeaway
The obvious public Kaggle datasets found are old/small for this use and mostly lack real lane/role labels or pick-order: Paololol (184,070 ranked solo games, 2014 onward per description, ~729 MB, license "Other specified in description") and Datasnaek (50,000 EUW ranked games, ~9.3 MB, CC0, no position field described) do not clearly provide per-player real position. No recent Hugging Face/Zenodo/GitHub ranked-match dataset with champion+real position+pick order was confirmed from quick public index checks.

### Cited Findings
- Kaggle dataset `paololol/league-of-legends-ranked-matches`: subtitle "180000 ranked games of League of Legends starting from 2014"; size 729,424,058 bytes; license "Other (specified in description)"; description states "Data about 184070 League of Legends ranked solo games..." with content "Matches, Player and team stats, Bans"; description also notes data came from SQL DB export, "All data belongs ultimately to Riot Games..." and removal on request — [Kaggle dataset page](https://www.kaggle.com/datasets/paololol/league-of-legends-ranked-matches), [Kaggle API view (metadata)](https://www.kaggle.com/api/v1/datasets/view/paololol/league-of-legends-ranked-matches).
- Kaggle dataset `datasnaek/league-of-legends`: subtitle "Details from over 50,000 ranked games of LoL"; size 9,348,028 bytes; license "CC0: Public Domain"; description lists fields including game ID, creation time, duration, season ID, winner, first objectives, champions and summoner spells for each team, objective counts, and 5 bans per team; collected via Riot Games API (EUW ranked games) — [Kaggle dataset page](https://www.kaggle.com/datasets/datasnaek/league-of-legends), [Kaggle API view (metadata)](https://www.kaggle.com/api/v1/datasets/view/datasnaek/league-of-legends).
- Kaggle dataset `bobbyscience/league-of-legends-diamond-ranked-games-10-min`: ~10k ranked solo queue games (Diamond I to Master), 1,446,502 bytes, CC0, first 10-minute stats with `gameId` and `blueWins`; description focuses on 10-min aggregate features, not per-player real lane assignment records — [Kaggle dataset page](https://www.kaggle.com/datasets/bobbyscience/league-of-legends-diamond-ranked-games-10-min), [Kaggle API view (metadata)](https://www.kaggle.com/api/v1/datasets/view/bobbyscience/league-of-legends-diamond-ranked-games-10-min).
- Hugging Face dataset search API for "league-of-legends" (fetched 2026-12-25) returned mostly unrelated image/voice/character datasets (no ranked match position dataset visible in first results) — [Hugging Face datasets search API](https://huggingface.co/api/datasets?search=league-of-legends&limit=10).
- Riot Match-V5 (official schema mirror) includes per-participant `teamPosition` and `individualPosition` fields (both computed by game server; descriptions indicate different "most likely position played" interpretations) and `championId/championName`, which means Riot-sourced match data can contain real/derived position labels — [Riot Match-V5 schema mirror (Mingwei Samuel)](https://www.mingweisamuel.com/riotapi-schema/openapi-3.0.0.json), [Riot API methods page](https://developer.riotgames.com/apis#match-v5).

### Inferences
- Among the checked public datasets, none is a good modern substitute for "champion + real position + pick/ban order" ranked-match training data: they are either old, lack position labels, or are aggregate/feature datasets.
- A self-collected Match-V5 dataset is the most direct way to get champion + `teamPosition`/`individualPosition` + bans/pickTurn, but collection is constrained by Riot API access/rate limits and terms.

### Gaps
- No confirmed Kaggle/HF/Zenodo/GitHub dataset (recent, ranked solo queue, per-player champion+real position+pick order) was found in this quick pass; this is not proof none exists.
- Paololol file schemas/columns were not fully inspected (did not download files; Kaggle metadata endpoint did not expose column list here), so "no position" is based on description, not full schema confirmation.
- Zenodo and GitHub Releases were not exhaustively searched because web search was unavailable and direct dataset URLs were not known; no confirmed candidate was inspected.

## Does Riot's Match-V5 API give pick order of a ranked game, and what are key/rate-limit/distribution constraints?

### Takeaway
Match-V5 exposes bans with `pickTurn` and per-participant computed positions (`teamPosition`, `individualPosition`), but the schema does not expose an explicit champion-select pick-order field for selected champions; participant arrays/IDs are not documented as draft pick order. A development key (24h, 20 req/s and 100 req/2 min) or personal key (same low rate, for private/small products) can collect some training data slowly, but production/public use needs registration/approval and compliance with Riot terms/policies.

### Cited Findings
- Match-V5 endpoints (schema) include: `GET /lol/match/v5/matches/by-puuid/{puuid}/ids` (with `startTime`, `endTime`, `queue`, `type`, `start`, `count` up to 100), `GET /lol/match/v5/matches/{matchId}`, and `GET /lol/match/v5/matches/{matchId}/timeline` — [Riot Match-V5 schema mirror](https://www.mingweisamuel.com/riotapi-schema/openapi-3.0.0.json).
- Match-V5 `InfoDto` includes `participants`, `teams`, `queueId`, `gameVersion`, `gameStartTimestamp`, `tournamentCode`, etc. (no draft pick-order field shown) — [Riot Match-V5 schema mirror](https://www.mingweisamuel.com/riotapi-schema/openapi-3.0.0.json).
- Match-V5 `ParticipantDto` includes `participantId`, `championId/championName`, `teamId`, `teamPosition`, `individualPosition`, `lane`, `role`; descriptions state `teamPosition` and `individualPosition` are computed by the game server as likely positions played (different constraint assumptions) — [Riot Match-V5 schema mirror](https://www.mingweisamuel.com/riotapi-schema/openapi-3.0.0.json).
- Match-V5 `TeamDto` includes `bans`; `BanDto` includes `championId` and `pickTurn` — [Riot Match-V5 schema mirror](https://www.mingweisamuel.com/riotapi-schema/openapi-3.0.0.json).
- Riot Developer Portal docs (fetched 2026-12-25) state: development API keys are temporary, for tinkering/prototyping, and "deactivate every 24 hours" — [Riot Developer Portal docs](https://developer.riotgames.com/docs/portal).
- Same Riot portal docs state personal API key rate limits: "20 requests every 1 second" and "100 requests every 2 minutes" (enforced per region), for products intended for developer/small private community; no tournaments API access; not for public consumption — [Riot Developer Portal docs](https://developer.riotgames.com/docs/portal).
- Same Riot portal docs state production API key starting rate limit: "500 requests every 10 seconds" and "30,000 requests every 10 minutes" (per region), intended for public products after registration/approval — [Riot Developer Portal docs](https://developer.riotgames.com/docs/portal).
- Riot General Policies (last updated May 29, 2025) require products to be registered/audited, follow security practices (no sharing account info, one product per production key, use SSL/HTTPS, do not include API key in code/binaries), and prohibit unfair advantages / alternatives to official skill ranking systems; they also require legal boilerplate and compliance — [Riot General Policies](https://developer.riotgames.com/policies/general).
- Riot API Terms (last updated December 9, 2013, page fetched 2026-12-25) grant a limited license to access/use Materials to develop/distribute Applications incorporating Game Information for displaying Game Information to end users or purposes set out in specs/materials; also include restrictions (no resale/license/charging for access to Game Information without prior written approval, no transferring keys, usage limits, etc.) — [Riot API Terms](https://developer.riotgames.com/terms).

### Inferences
- Match-V5 can support supervised data for lane assignment (champion + `teamPosition`/`individualPosition` + team + bans.pickTurn) but not full champ-select pick sequence for picks (only ban turn is explicit).
- A personal/development key is technically enough for small/slow offline collection (thousands of matches over time) but not suitable for public products; development-key 24h expiry adds operational friction.

### Gaps
- Whether `metadata.participants` order or `participantId` ordering corresponds to champ-select pick order is not documented in the inspected Match-V5 schema/docs; no source confirming pick-order semantics was found.
- Riot terms/policies do not explicitly state "training an ML model is allowed/disallowed" in the pages inspected; compliance for model training/distribution of derived model weights or aggregated stats remains a legal interpretation gap and may require Riot developer support clarification.
- Exact current rate-limit policy nuances (per-method/service limits beyond the documented app limits) were not fully enumerated from Riot's live rate-limit tables.

## How much do champion lane rates change between patches, ranks, and regions?

### Takeaway
Direct quantitative "rate drift" numbers were not found in a citable public study during this check. Available evidence shows lane rates are patch- and context-specific in practice (Meraki publishes per-patch championrates; Lolalytics labels data by patch; Match-V5 includes patch/gameVersion and queue/rank context is queryable/segmentable), and flex/off-role play exists (non-zero off-role percentages on Lolalytics example).

### Cited Findings
- Meraki `championrates.json` includes a top-level `patch` value (`"patch":"16.3"` observed 2026-12-25) and per-champion per-lane play rates — [Meraki championrates.json](https://cdn.merakianalytics.com/riot/lol/resources/latest/en-US/championrates.json).
- DDragon versions endpoint lists patch versions up to `16.24.1` (fetched 2026-12-25), indicating frequent patch cadence across seasons — [DDragon versions](https://ddragon.leagueoflegends.com/api/versions.json).
- Lolalytics displays "Patch 16.24" on homepage/tier list (fetched 2026-12-25), indicating lane/meta stats are presented per patch — [Lolalytics homepage](https://lolalytics.com/), [Lolalytics tier list](https://lolalytics.com/lol/tierlist/).
- Lolalytics Aatrox page shows non-primary lanes with non-zero rates (Top 83.2%, Jungle 13.9%, Middle 0.2%, Bottom 0.8% observed 2026-12-25), demonstrating measurable off-role/flex usage for at least one champion — [Lolalytics Aatrox build](https://lolalytics.com/lol/aatrox/build/).
- Riot Match-V5 `InfoDto.gameVersion` "can be used to determine the patch a game was played on" and `queueId` is included; match IDs endpoint supports queue filtering — [Riot Match-V5 schema mirror](https://www.mingweisamuel.com/riotapi-schema/openapi-3.0.0.json).

### Inferences
- Lane-rate priors should be treated as patch-sensitive and likely rank/region-sensitive; at minimum, model features/training data should carry patch (`gameVersion`) and queue/region metadata.
- Flex/off-role picks are common enough to matter (example: 13.9% off-primary lane for Aatrox on Lolalytics), so a lane guesser should not be binary primary-role only.

### Gaps
- No citable numeric estimate was found for "how much lane rates change between patches/ranks/regions" (e.g., average absolute % shift per patch).
- No reliable public statistic was found for autofill frequency or "fill" role rates in solo queue.
- No reliable public statistic was found for how often players play off-role by rank/region in ranked solo queue (beyond isolated per-champion page examples).

## Is there any source on which roles pick early or late in solo queue (post pick-order swap)?

### Takeaway
No authoritative public dataset/source was found in this pass that quantifies which roles pick early/late in current solo queue after Riot's pick-order swap changes. Match-V5 exposes ban `pickTurn` but not champion pick order.

### Cited Findings
- Match-V5 `BanDto` includes `pickTurn` (ban order available) — [Riot Match-V5 schema mirror](https://www.mingweisamuel.com/riotapi-schema/openapi-3.0.0.json).
- Match-V5 participant/match schemas inspected contain no explicit champion-pick-order field (fields include `participantId`, team/positions/champion, but no `pickTurn`/pick order for picks) — [Riot Match-V5 schema mirror](https://www.mingweisamuel.com/riotapi-schema/openapi-3.0.0.json).
- Riot Developer Portal docs page used for API overview/policies was accessible (fetched 2026-12-25), but no pick-order metric/source for solo queue roles was found there — [Riot Developer Portal docs](https://developer.riotgames.com/docs/portal).

### Inferences
- If champ-select pick order is needed for training labels/features, it likely must come from live client champ-select data capture (where available) rather than Match-V5 post-game match objects.

### Gaps
- No source found quantifying early/late pick tendencies by role in solo queue (current season/post swap).
- No source found confirming whether any third-party site publishes aggregated "pick position by role" stats from live champ select.
- Live Client Data API / champ-select endpoint capabilities were not investigated in this pass (and may be local-only/runtime-specific), so feasibility remains unknown. 

## Notes on method/constraints
- Research performed by reading public pages/schemas/APIs only; no datasets downloaded. Access date for fetched sources: 2026-12-25.
- Web search tool returned HTTP 402 errors during this run, so coverage relied on direct source fetches and known endpoints; some candidate sources (Zenodo/GitHub datasets) may be missing.
- No accounts were created and no project/user identifiers were included in requests. No repository files were modified except this notes file.