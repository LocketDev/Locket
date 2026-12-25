# Ready-made, machine-readable matchup/versus tip sources (LoL)

## OP.GG MCP: which tools return matchup tips/text, how good/common are tips, and what do repo license/terms say about app use?

### Takeaway
OP.GG's public MCP server exposes one matchup-specific text-tip tool (`lol_get_lane_matchup_guide`) that returns a single `opponent_champion_tip` string plus matchup/build stats; the MCP repo code is MIT-licensed, but OP.GG's service/content Terms of Use (2026-09-14) prohibit scraping/data-mining/automated collection and do not grant app reuse rights for OP.GG content.

### Cited Findings
- The OP.GG MCP README (fetched 2026-12-24) lists endpoint `https://mcp-api.op.gg/mcp` (Streamable HTTP) and LoL tools including `lol_get_lane_matchup_guide` ("Get lane matchup guide for a specific lane") and `lol_list_champion_details` ("Get ability, tip, lore, and stat metadata for up to 10 champions"). — [OP.GG MCP README](https://raw.githubusercontent.com/opgginc/opgg-mcp/main/README.md)
- A live `tools/list` call to `https://mcp-api.op.gg/mcp` (checked 2026-12-24) showed `lol_get_lane_matchup_guide` description: "Provides lane matchup guidance for your champion versus a named opponent, including position-specific tips, runes, and item timings." Inputs: `lang`, `position` (`top|mid|jungle|adc|support|none`), `my_champion`, `opponent_champion`. No `desired_output_fields` parameter. — [OP.GG MCP endpoint (live tool list)](https://mcp-api.op.gg/mcp)
- The same live tool list (checked 2026-12-24) showed `lol_get_champion_analysis` returns counter/synergy/build/stats fields (including `strong_counters`/`weak_counters`) but no matchup tip text field; `lol_list_champion_details` returns `ally_tips[]` and `enemy_tips[]` (champion-level tips/lore/stats), not per-matchup text. — [OP.GG MCP endpoint (live tool list)](https://mcp-api.op.gg/mcp)
- Live `tools/call` example (checked 2026-12-24), `lol_get_lane_matchup_guide` for `AATROX` vs `DARIUS`, `top`, `en_US`, returned `opponent_champion_tip`: "Do not get pulled by Darius's (E). Purchase Plated Steelcaps first to manage your distance properly. Try to engage him whenever your abilities come off cooldown." (also returned matchup/build/rune/spell stats). — [OP.GG MCP endpoint (live call)](https://mcp-api.op.gg/mcp)
- Live `tools/call` example (checked 2026-12-24), `lol_get_lane_matchup_guide` for `ZED` vs `AHRI`, `mid`, `en_US`, returned `opponent_champion_tip`: "Be careful of being hit with Ahri's (E). Contest lane with [W]-[Q] when (E) is on cooldown. After reaching level 6, use [R] to nuke Ahri before she has a chance to escape with (R). However, Ahri can counter kill with her (E) after you use [R] so make sure her (E) is on cooldown before going in." — [OP.GG MCP endpoint (live call)](https://mcp-api.op.gg/mcp)
- The MCP GitHub repository license is MIT (`Copyright (c) 2012 OP.GG`, permission to use/copy/modify/distribute/sublicense/sell software). — [opgginc/opgg-mcp LICENSE](https://raw.githubusercontent.com/opgginc/opgg-mcp/main/LICENSE)
- OP.GG Terms of Use (page states "Last Updated: 2026-09-14", fetched 2026-12-24) prohibit: "scraping or data mining while using the Sites or Services;" "blocking, overwriting, modifying and copying of any contents of the Sites;" "performing any actions that may impair the operability of the Sites’ infrastructure..."; and "use automated scripts to collect information..." It also states "No Site Content may be modified, copied, distributed..." without prior written permission, except user's own legally posted User Content. — [OP.GG Terms of Use](https://op.gg/policies/agreement)
- The same OP.GG Terms describe Services as providing "players’ game history... meta data and game tips..." provided by publishers (Riot/PUBG/Supercell/Blizzard) to users; they do not mention the MCP endpoint or a developer API reuse license. — [OP.GG Terms of Use](https://op.gg/policies/agreement)

### Inferences
- `lol_get_lane_matchup_guide` is the only MCP tool observed with a natural-language matchup tip (`opponent_champion_tip`); other LoL tools observed expose stats/counters/details, not per-matchup advice text.
- The observed tips are short (1-3 sentences), lane/matchup-specific, and directly actionable, but my sample was only 2 matchups; I cannot estimate coverage percentage across all matchup/lane combinations.
- MIT covers the MCP client/proxy code in the repo, not OP.GG's hosted data/content; OP.GG ToS language is restrictive for automated collection/copying of site/service content, so app reuse of tip content is not clearly permitted by terms I could find.

### Gaps
- No documented OP.GG MCP data license/attribution terms for tip text were found on the repo README/LICENSE or OP.GG ToS page; I could not confirm whether OP.GG grants permission for third-party app reuse of `opponent_champion_tip` content.
- I did not measure tip coverage/commonness across many champions/lanes (only 2 live calls). A coverage estimate would require systematic sampling.
- I could not confirm how tips are generated/sourced (human-written vs generated) from public docs.

## Data Dragon allytips/enemytips in champion JSON: still present in current patches, coverage, and freshness (checked >=8 champs incl. Zed, Darius, Ahri, Aatrox, post-2021)?

### Takeaway
Data Dragon champion JSONs still contain `allytips` and `enemytips` fields in the latest patch (16.24.1, checked 2026-12-24), but they are champion-level generic tips (not matchup-specific) and quality/completeness is inconsistent for newer/post-2021 champions.

### Cited Findings
- Data Dragon versions endpoint (fetched 2026-12-24) lists `16.24.1` as the latest version. — [Data Dragon versions.json](https://ddragon.leagueoflegends.com/api/versions.json)
- Zed (`id 238`, patch 16.24.1, fetched 2026-12-24) has `allytips` (3) and `enemytips` (3). Examples: allytip "Saving energy and spell cooldowns until you use your ultimate will maximize Death Mark's damage."; enemytip "Zed receives bonus effect from Attack Damage items he purchases, so Armor is super effective against him." — [Zed.json 16.24.1](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Zed.json)
- Darius (`id 122`, 16.24.1) has `allytips` (3) and `enemytips` (2). Example: "Decimate is a powerful harassment ability. Strike an enemy from maximum range for the greatest effect." — [Darius.json 16.24.1](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Darius.json)
- Ahri (`id 103`, 16.24.1) has `allytips` (3) and `enemytips` (2). Example: "Use Charm to set up your combos, it will make landing Orb of Deception and Fox-Fire dramatically easier." — [Ahri.json 16.24.1](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Ahri.json)
- Aatrox (`id 266`, 16.24.1) has `allytips` (3) and `enemytips` (3). Example: "Aatrox's attacks are very telegraphed, so use the time to dodge the hit zones." — [Aatrox.json 16.24.1](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Aatrox.json)
- Naafiri (`id 950`, released 2023, post-2021; 16.24.1) has `allytips` (1) and `enemytips` (0). The sole allytip is lore-like/placeholder: "Across the sands of Shurima, a chorus of howls rings out..." (same as lore text). — [Naafiri.json 16.24.1](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Naafiri.json)
- Smolder (`id 901`, released 2024, post-2021; 16.24.1) has `allytips` (3) and `enemytips` (4). Example: "Smolder has a vulnerable early game. Focus on passive stacking and staying alive to become a strong dragon later!" — [Smolder.json 16.24.1](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Smolder.json)
- Briar (`id 233`, released 2023, post-2021; 16.24.1) has `allytips` (0) and `enemytips` (0). — [Briar.json 16.24.1](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Briar.json)
- Hwei (`id 910`, released 2023, post-2021; 16.24.1) has `allytips` (2) and `enemytips` (3), but tips are flavor/non-actionable (allytips: "Calm down, breathe, and focus."; "Each stroke requires precision and intention."). — [Hwei.json 16.24.1](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Hwei.json)

### Inferences
- The fields still exist in current Data Dragon champion payloads (16.24.1) for all 8 sampled champions.
- Coverage/quality is not uniform: older champions sampled had normal gameplay tips; post-2021 sampled champs included missing (Briar), placeholder/lore-misplaced (Naafiri), flavor-only (Hwei), and normal (Smolder).
- These are per-champion tips, not per-matchup (`A vs B`) tips, so they cannot directly fill a matchup-note database.

### Gaps
- I did not count allytips/enemytips coverage across all ~170+ champions; only 8 champions were checked.
- I did not verify historical freshness/change cadence (when each tip text was last meaningfully updated) beyond current 16.24.1 presence.
- Riot's reuse/licensing terms for Data Dragon content were not re-checked in this pass (existing report already discussed Riot/OP.GG data constraints; not re-verified here).

## Are there matchup-tips datasets on GitHub, Kaggle, or Hugging Face? Licence and age?

### Takeaway
I found no obvious ready-made matchup-tip text dataset on Hugging Face via API search and no GitHub repository match via GitHub API for a narrow "league of legends matchup tips dataset" query (checked 2026-12-24); evidence is limited by search method and not exhaustive.

### Cited Findings
- GitHub repository search API query `league of legends matchup tips dataset` (fetched 2026-12-24) returned `total_count: 0`, `items: []`. — [GitHub API search repositories](https://api.github.com/search/repositories?q=league+of+legends+matchup+tips+dataset&sort=stars&per_page=10)
- Hugging Face datasets API search `league of legends matchup tips` (fetched 2026-12-24) returned an empty JSON array `[]`. — [Hugging Face datasets API search](https://huggingface.co/api/datasets?search=league+of+legends+matchup+tips&limit=10)
- Web search tool attempts for broader discovery failed in this environment with HTTP 402 errors (checked 2026-12-24), limiting discovery. — [websearch tool error (local run)](https://opencode.ai)

### Inferences
- There may be small/unlabeled repos or datasets not surfaced by these exact queries/APIs, but I did not find a clearly named, ready-made matchup-tip dataset in the quick primary-source API checks.

### Gaps
- No Kaggle dataset-page check succeeded (no direct API/search result gathered). 
- GitHub/HF checks used narrow queries; different keywords (e.g., "counter tips", "champion matchup advice") might surface results.
- Because no dataset candidate was identified, I could not evaluate dataset license/age.

## Does the League of Legends Wiki (or another CC-licensed wiki) have strategy/counter tips, and may an app reuse them?

### Takeaway
The LoL Wiki has champion strategy pages with tips/countering advice and is CC BY-SA 3.0 for wiki creative work (excluding Riot IP), but strategy pages are explicitly archived/retired and may be outdated; reuse is possible only under CC BY-SA/share-alike and attribution requirements and with care around Riot-owned material.

### Cited Findings
- LoL Wiki copyright page (fetched 2026-12-24) states: "The League of Legends Wiki ... uses the CC-BY-SA 3.0 license. This license is applied to all creative work added to the wiki with the exception of Riot Games' Intellectual Property..." It also describes share/adapt (including commercial) allowed with attribution and share-alike obligations. — [LoL Wiki: Copyrights](https://wiki.leagueoflegends.com/en-us/League_of_Legends_Wiki:Copyrights)
- The same page gives attribution options (link to article(s), link to stable online copy with equivalent credit, or list of authors) and example attribution text. — [LoL Wiki: Copyrights](https://wiki.leagueoflegends.com/en-us/League_of_Legends_Wiki:Copyrights)
- `Zed/Strategy` page (fetched 2026-12-24) shows a prominent notice: "Strategy is highly subjective and may become outdated without any notice... the League of Legends Wiki has decided to retire strategy pages..." and "This page continues to exist for archive purposes." The page metadata shows "last edited on 16 December 2024". — [Zed/Strategy (LoL Wiki)](https://wiki.leagueoflegends.com/en-us/Zed/Strategy)
- `Zed/Strategy` contains "Tips", "Tricks", and "Countering" sections with gameplay advice (example: "Zed receives bonus effect from Attack Damage items he purchases, so Armor is super effective against him." / "After Zed uses his Living Shadow... he is at his most vulnerable..."). These are champion-specific, not structured matchup rows. — [Zed/Strategy (LoL Wiki)](https://wiki.leagueoflegends.com/en-us/Zed/Strategy)

### Inferences
- LoL Wiki strategy content is human-readable and partially reusable under CC BY-SA 3.0, but it is not a clean machine-readable matchup dataset and is not maintained as active strategy guidance (archived notice).
- For a public app, reuse would require CC BY-SA compliance (attribution + share-alike for adapted material) and separate caution for Riot IP embedded/quoted in pages.

### Gaps
- I did not survey how many champions still have substantive strategy/counter sections or how stale they are overall.
- I did not find a structured API/export specifically for "strategy/counter tips" text (wiki has MediaWiki APIs generally, but no tip-specific dump was verified).
- I did not identify another CC-licensed LoL matchup-tip wiki with ready-made structured data.

## Do U.GG, Mobalytics, CounterStats, Lolalytics, Blitz, or Porofessor offer an official API or permit reuse of their tips? (terms)

### Takeaway
No official public tip-reuse API was confirmed for these services from pages I could access. Porofessor explicitly forbids automated scraping/queries without written permission; OP.GG (context) also forbids scraping/automated collection in ToS. U.GG/Blitz terms fetched were generic and did not grant reuse; Mobalytics/CounterStats/Lolalytics terms could not be retrieved due to 403/404/access issues, so permission is unconfirmed.

### Cited Findings
- U.GG Terms of Service (fetched 2026-12-24; page states "Last Updated on May 25th, 2018") contains general account/content/non-disclosure/disclaimer terms but no statement granting API access or permission to reuse site tips/content; it also says "By using U.GG, you agree to not discuss or share our proprietary ideas, inventions, and features..." — [U.GG Terms of Service](https://u.gg/terms-of-service)
- Porofessor Terms of Use (fetched 2026-12-24; page states "Last updated: October 17th, 2017") explicitly states: "Automated queries (including screen and database scraping, spiders, robots, crawlers and any other automated activity with the purpose of obtaining information from the Service) are strictly prohibited..." except with express written permission from porofessor.gg owner (limited search-engine exception). — [Porofessor Terms of Use](https://porofessor.gg/terms-of-use)
- CounterStats is shown in Porofessor's footer as part of the same M.O.B.A. Network site family (link to `counterstats.net` visible), but I could not fetch a CounterStats terms page (`/terms-of-use` returned 404 on fetch attempt 2026-12-24). — [Porofessor footer / CounterStats link](https://porofessor.gg/terms-of-use)
- Blitz Terms of Service (fetched 2026-12-24; "Last Updated: 05 August, 2022") include license restrictions (no decompile/reverse engineer/copy/redistribute/mirror etc.) and general service terms; no public API or permission to reuse tips/content was found in the fetched text. — [Blitz Terms of Service](https://blitz.gg/legal/terms-of-service)
- Mobalytics terms pages I attempted (`https://mobalytics.gg/terms-of-service`, `https://mobalytics.gg/terms-of-use`) returned HTTP 403 on fetch (2026-12-24), so I could not verify their terms text. — [Mobalytics terms URL (403 on fetch)](https://mobalytics.gg/terms-of-service)
- Lolalytics homepage was accessible (fetched 2026-12-24) and shows analytics/counters/build content; a `/terms` URL attempt returned 404 and no terms link was visible in the footer (privacy link was visible). I could not confirm a terms page permitting reuse. — [Lolalytics homepage](https://lolalytics.com/)
- OP.GG Terms of Use (fetched 2026-12-24, "Last Updated: 2026-09-14") prohibit scraping/data mining/automated scripts and copying Site Content without prior written permission. — [OP.GG Terms of Use](https://op.gg/policies/agreement)

### Inferences
- Among sites with directly verifiable terms, Porofessor (and by explicit OP.GG terms, OP.GG site content/service) clearly disallow automated extraction/reuse without permission; no checked site exposed a public "matchup tips API for third-party apps" permission.
- For Mobalytics/CounterStats/Lolalytics, absence of a fetched permissive term is not evidence of permission; status is unverified.

### Gaps
- Could not retrieve Mobalytics ToS text (403) or a Lolalytics terms page (404/no visible terms link). Could not retrieve CounterStats terms page.
- I did not find or verify any official developer API docs for U.GG/Mobalytics/CounterStats/Lolalytics/Blitz/Porofessor specifically for matchup-tip text.
- I did not attempt logged-in access, paid plans, or direct permission requests (out of scope / disallowed by constraints).
