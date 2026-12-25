# Scaling lane advice to all champions: market and rules

Checked 23 December 2026. Everything below was read from the page cited unless marked **snippet only**, **secondary**, or **sibling notes** (meaning the claim is in `design/research_notes/What League laners need/`, which already fetched its own source). Search engines were unavailable during this pass (WebSearch returned HTTP 402; DuckDuckGo and Brave blocked the fetcher; Bing returned irrelevant localised results), so this file relies on direct fetches of product and policy pages. Anything I could not reach directly is listed under Gaps, not asserted.

---

## 1. Competitor landscape: what the tools show, how they scale to every champion, and what users complain about

### Takeaway
All seven products are built on the same data spine: population statistics keyed by champion × role × rank band × patch (and often × lane opponent), rendered as builds, skill order, scouting cards and timers. That is how they cover every champion and matchup without writing prose for ~170×170 pairs; natural-language "advice" is thin, generic, or an AI wrapper on top. Seven of the eight target products ship in-game overlays (Facecheck also a dedicated second-screen view); DeepLoL is a Korean match-lookup/AI-score website with no verified companion app. Documented user complaints centre on ads, memory, crashes and unexplained/situational items, not on the core stats being wrong.

### Cited Findings

**What each product actually shows (fetched 23 Dec 2026)**

- **OP.GG Desktop** core (outside game): "LoL patch info & champion tiers", "Match history by mode", "Champion analysis & recommended builds — Compare win, pick and ban rates by region, tier and patch, along with champion matchups. Check each champion's skill order, recommended runes and item builds, too." In-game overlays: **AI Agent Control** ("Talk with the AGENT using voice and easily control your mic and speaker from the overlay. You can also use the Push-to-Talk key to chat with the AGENT only when you want."), **Jungle timers** ("Track jungle monster and Scuttle Crab respawn timers on the minimap. (Herald/Baron excluded)"), **Jungle Path** ("most commonly used jungle path for your selected champion on the minimap"), **Inhibitor timers** ("respawn time of allied and enemy inhibitors after they are destroyed"), **ARAM Health Timers**, **Augment Tier** ("quickly see the tier of augments that fit your current champion"), **Real-time stats** ("compare your current skill level using key metrics based on the lane you selected and the average tier"), **Skill recommendations** ("optimized skill order for champions based on OP.GG stats"), **Item builds** ("most popular item builds for champions based on OP.GG stats"), **Gold & item comparison** ("Compare the total items and gold difference between teams"), **Loading screen** ("recent match details, overall AD/AP ratio for all champions and more"), **Healing item tracker** ("Check the enemy team's healing items and your team's healing reduction items"), **Ward count** ("number of control wards used by your team") — [OP.GG Desktop LoL page](https://op.gg/desktop/en/overlays/lol)
- **Blitz** describes itself as "real-time in-game overlays. Get live stats, imported builds, timers, and performance tracking without leaving the game." Overlays listed: ARAM Mayhem Augments Overlay ("right in your game as your pick augments"), Benchmarking Overlay, ARAM Health Timers Overlay, Recommended Skill Order ("Show which skill to level up in game based on your selected Blitz build"), Item Value Difference Overlay ("Easily evaluate and compare the value of players item inventories"), Minimap Timers ("Know exactly why Jungle Camps, Inhibitors, and Dragon respawn times are in real time"), **Ultimate Timers Overlay** ("Display teammate ultimate timers on their portrait allowing you to always know when they're available"), Arena Augments Overlay ("Easy and direct access to Arena Augment stats as you pick them"), Jungle Pathing Overlay, Loading Screen Scouting ("Get key insights into allies, enemies, champion matchups and more"), Trinket Reminder Overlay ("highlighting your trinket when it's ready to be used") — [Blitz overlays page](https://blitz.gg/lol/overlays)
- **Porofessor.gg** (Overwolf and standalone/Electron; v2.18.5, updated 22 Dec 2026). Before the match: Meta Overview ("counter picks and ban suggestions, and recommended runes that you can import straight into the game"), Scouting, Champion-Specific Stats ("Win rate, matches played, and KDA for each player's current champion"), Ranking Data, Role Specialization, Recent Match History. During the match: "Jungle and Objective Timers", "Team Gold Difference ... in real time", champion-specific stats, "Gold Tracking: Gold earned at @10 and @20 minutes", "CS Insights: Minions killed at @10 and @20 minutes", "Vision Mastery: Wards placed at @10 and @20 minutes", "Kill Participation", "Damage Metrics", "Lane Matchup Analysis: Win rate against the lane opponent". Post-match: "comprehensive post-match analytics ... in intuitive graphs and detailed stats." 17.9M downloads; 4/5 from 323 ratings; "Contains Ads", "Subscription available"; platform: Overwolf Client 3.4 MB + Electron 123.5 MB — [Overwolf app page](https://www.overwolf.com/app/trebonius-porofessor.gg)
- **Mobalytics LoL Overlay** (Overwolf download): "Automatic Overlay — The days of needing a second screen are over! The overlay instantly shows up within your game client when your match begins." "In-depth Player Scouting ... every player and lane matchup with key insights." "Game State Tracking ... live stats that update in real time. We'll even tell you when players hit their power spikes." Feature detail: "Matchup Advice — See power spikes for every role for early/mid/late game and get useful advice for your champion and matchup like ability cooldowns and details"; game state includes "gold spent, gold difference, number of completed items". Page claims "RIOT GAMES COMPLIANT ... in sync with Riot's Terms of Service". Page metadata shows dateModified 12 Apr 2023 — [Mobalytics overlay page](https://mobalytics.gg/lol-overlay/)
- **U.GG app** ("Riot Games Compliant"; "One app, Four Games" for LoL, WoW, Deadlock, Valorant). LoL features: **In-Game Augment Tiers** ("Quickly determine the best augments for your champion"), **Team Gold Difference** ("In-game realized gold difference for lane matchups"), **Live Stat Tracker** ("key in-game metrics by elo, champion, and role"), **Skill Leveling Order** ("in-game dynamic skill order recommendations for all situations"), **In-Game Builds** ("Itemize optimally every time with in-game builds using the best data"), **Champion Select Scouting** ("best picks & counters to team synergies"), **Auto-Import Loadouts** ("tailored by elo, role, and matchup"), **Live Game** ("additional in-game scouting on all players"), **Post-Game Analytics** — [U.GG app page](https://u.gg/app)
- **Facecheck.gg** (Overwolf download; ConvexApps, Inc.). Features: Auto-Import Runes & Builds; Profile and Match History; Metrics Overlay; Jungle Pathing Overlay; Post-Match Breakdown; Minimap Timers Overlay; Champion Statistics; **Champion Insights**; Champion's Tier List; Suggested Picks & Bans; Summoner Insights; **2nd Screen Overlay**; **Champion Combo Videos**; Custom Runes & Builds; Recommended Skill Order. "Downloads 3.15M", rating 4.6; footer "Fully compliant". Visible reviews: "Good site with good runes and builds. Very easy to use and import in game." (31 Jan 2025); "Your tips help me a lot and i really like that you can see every player in detail." (12 Jul 2025); "Been improving my skills, counter picking and champion understanding a lot." (22 Jun 2025) — [Facecheck home](https://facecheck.gg/)
- **DeepLoL** (deeplol.gg) is a Korean-language match lookup site ("롤 전적 검색 - 딥롤 | DEEPLOL.GG"), locale variants for en/ja/vi/de/es/fr/…; meta description says it offers "AI Score" and tier prediction ("티어 예측") through "its own independently developed AI game data analysis model"; keywords name champion matchup/counter lookup, lane counters, win rates, ARAM balance and ARAM augments; page is a JavaScript app (no feature copy beyond meta tags was readable). No overlay, desktop app, or in-game product appears on the site — [DEEPLOL.GG](https://www.deeplol.gg/)
- **iTero** appears on Porofessor's Overwolf page as "An AI-Powered Macro and Drafting Coach" — [Overwolf](https://www.overwolf.com/app/trebonius-porofessor.gg); its own 2025 comparison review positions it as an AI draft/macro coach — [iTero review](https://www.itero.gg/articles/what-is-the-best-league-of-legends-companion-app-in-2025) (author affiliated with iTero, biased).

**How they scale coverage to all champions**

- OP.GG states its build, skill-order, tier and matchup content is computed "by region, tier and patch" and "based on OP.GG stats" — [OP.GG](https://op.gg/desktop/en/overlays/lol).
- U.GG advertises builds "using the best data", "tailored by elo, role, and matchup", and in-game metrics "by elo, champion, and role" — [U.GG](https://u.gg/app).
- Porofessor's per-champion content is numeric ("Win rate, matches played, and KDA", @10/@20 gold/CS/wards, lane-matchup win rate) — [Overwolf](https://www.overwolf.com/app/trebonius-porofessor.gg).
- Blitz's build-based overlays are keyed to "the best data"/selected build (skill order "based on your selected Blitz build", item-value comparison is arithmetic on inventories, timers are event arithmetic) — [Blitz](https://blitz.gg/lol/overlays).
- Mobalytics' "matchup advice" is level-timing ("power spikes for every role for early/mid/late game") plus static "ability cooldowns and details" — [Mobalytics](https://mobalytics.gg/lol-overlay/).
- Facecheck adds short "Champion Insights", "Suggested Picks & Bans" and combo videos alongside its statistical pages — [Facecheck](https://facecheck.gg/).
- The only true per-situation natural-language layer found is OP.GG's voice "AI Agent" (in-overlay voice control) — [OP.GG](https://op.gg/desktop/en/overlays/lol).

**Documented complaints and performance reports**

- iTero's comparative review (author contributes to iTero; treat as biased) reports: iTero 600–700 MB memory, "overwhelming for newcomers, repetitive builds"; Porofessor ~1,000 MB, "errors and 404s, dated design, needs Overwolf"; Blitz 800–1,000 MB with a leak in long sessions, "Ads cover about a quarter of the app screen; situational items not explained"; Mobalytics ~1,400 MB spiking near 2,000 MB, "freezes, growing ads, three shortcuts to reach features, labels unreadable without hovering" — [iTero review](https://www.itero.gg/articles/what-is-the-best-league-of-legends-companion-app-in-2025) (quoted in sibling notes).
- Blitz's Trustpilot is 2.0/5 from 97 reviews, 68% one star (review sites skew angry; many recent reviews concern billing): "intrusive malicious ads, autoplay videos with audio on" and crashes from "memory leaks" (16 May 2024); premium "literally did nothing for me" (8 Oct 2025); the app "randomly opens and closes during a game, closing it in the process" (13 Sep 2022) — [Trustpilot](https://trustpilot.com/review/blitz.gg) (quoted in sibling notes).
- Porofessor's positive review: "it does not consume your pc even a bit" — [Overwolf](https://www.overwolf.com/app/trebonius-porofessor.gg) (in sibling notes).
- Players called ultimate-cooldown tracking "straight up cheating" — [Dot Esports](https://dotesports.com/league-of-legends/news/straight-up-cheating-lol-fans-call-on-riot-to-remove-third-party-apps-ability-to-track-ultimate-cooldowns) (headline only, sibling notes).
- A Blitz gold-difference overlay reportedly outed a disguised Neeko (a live-data feature leaking hidden information) — [Dexerto](https://jamtest.dexerto.com/league-of-legends/popular-league-of-legends-add-on-criticized-for-adding-cheat-feature-players-think-should-be-banned-3142237) (snippet only, sibling notes).

**Advertised features that sit uneasily next to Riot's or Overwolf's rules**

- Blitz still advertises an Ultimate Timers overlay and minimap timers — [Blitz](https://blitz.gg/lol/overlays); Overwolf's Riot compliance guide says "The use of Ultimate timers is strictly forbidden" — [Overwolf compliance](https://dev.overwolf.com/ow-native/guides/game-compliance/riot-games).
- Mobalytics advertises warnings "when players hit their power spikes" and matchup advice listing "ability cooldowns and details" — [Mobalytics](https://mobalytics.gg/lol-overlay/); Overwolf's guide says it is "strictly prohibited to provide: Notifications that alert players when a power spike hits... Tracking of enemy ability cooldowns... enemy summoner spells cooldowns", and "Notifications that dictate player action based on the current game state" — [Overwolf compliance](https://dev.overwolf.com/ow-native/guides/game-compliance/riot-games).
- OP.GG ships inhibitor timers, jungle timers, healing-item and ward trackers, and an AI voice agent — [OP.GG](https://op.gg/desktop/en/overlays/lol); U.GG ships "In-Game Augment Tiers" and dynamic in-game skill order — [U.GG](https://u.gg/app); Blitz ships Arena/ARAM augment overlays — [Blitz](https://blitz.gg/lol/overlays). Riot's LoL Game Policy bans displaying "win rates for Augments or Arena Mode items. This applies to all websites, applications and overlays" — [Riot LoL docs](https://developer.riotgames.com/docs/lol#game-policy). A "tier" is not literally a win rate; I found no Riot ruling on tier-only displays.
- Riot's own DevRel lead, Dec 2026: "it can be frustrating when you see developers or your competitors doing things against Riot's policies with no visible repercussions" — so shipping is not evidence of approval — [Riot DevRel](https://developer.riotgames.com/devrel-update-december-2026.html).

### Inferences
- The industry "scales lane advice to all champions" by not writing advice: it computes builds, skill order, tiers, matchup win rates and benchmark deltas from match data per rank/patch, then layers generic facts (timers, gold diff, item value, scouting cards) on top. Prose-advice at scale exists only as LLM/voice wrappers (OP.GG AI Agent, iTero, DeepLoL's AI score).
- That is also why complaints are about weight, ads and unexplained situational items rather than "wrong stats": the stats are descriptive, and the moment a tool adds prescriptive content (a "next item" or "power spike" prompt) it moves toward the precise zone Riot and Overwolf restrict.
- For a lightweight tool, the market gap is not more live statistics (everyone ships those, and Riot's own shop already shows affordability and gold needed — sibling notes) but *why* this item or this lane plan, pre-decided before the game and readable at a glance. Blitz's documented criticism is exactly that situational items are unexplained (iTero review).
- Facecheck's "2nd Screen Overlay" and Mobalytics' "no second screen needed" marketing show the two delivery models coexist; the second-screen model is viable commercially without an overlay.

### Gaps
- No direct user complaint source was found for OP.GG, U.GG, Facecheck or DeepLoL (search engines unavailable; I did not read app-store reviews or Reddit threads for them). Overwolf's page shows only positive selected reviews for Porofessor/Facecheck.
- DeepLoL: only meta tags were readable; whether it has a desktop/in-game product, and any complaints, are unverified. Its "AI Score" is a site feature, not a verified in-game feature.
- Download counts exist only for Porofessor (17.9M) and Facecheck (3.15M); no market-share figures for OP.GG desktop, Blitz, U.GG app, Mobalytics or DeepLoL were verified.
- No measured frame-rate or memory figures except iTero's self-interested comparison and Trustpilot anecdotes.
- No evidence found that any competitor maintains a hand-authored per-matchup template library; that is an absence of evidence from product pages, not proof.

---

## 2. Riot's rules: what the current texts permit and forbid for in-game information, overlays and advice

### Takeaway
Riot's current texts (Aug 2026 LoL policy, May 2025 general policy, 2013 API Terms, Aug 2018 Legal Jibber Jabber, Feb 2025 support article, Apr 2024 Vanguard FAQ, Sep 2026 memory-access notice) allow overlays that show **static, pre-game-known data** and let a product "highlight decisions ... and give multiple choices", while treating as unapproved anything that **dictates decisions**, supplies **game-session-specific information previously unknown to the player**, removes decisions, or analyses hidden players. A live "next-buy" instruction is nowhere named; a neutral display of visible facts and multiple pre-planned options sits closer to the allowed text, a single generated live command closer to the forbidden text. Memory reading is now blocked by default; official APIs are "the only allowed mechanism for retrieving game data".

### Cited Findings

**A. Riot LoL Game Policy** (linked from [Game Specific policies](https://developer.riotgames.com/policies/game-specific), which shows "LAST UPDATED: AUGUST 21, 2026"; page itself carries no date) — [Riot LoL docs](https://developer.riotgames.com/docs/lol#game-policy)
- Game Integrity: "Products must not use or incorporate information not present in the game client that would give players a competitive edge (e.g., automatically or manually allowing tracking enemy ultimate cooldowns), especially when such data is not already accessible through regular gameplay."
- "Products cannot alter the goal of the game (i.e. Destroy the Nexus)." / "Products cannot create an unfair advantage for players..." / "Products should increase, and not decrease the diversity of game decisions (builds, compositions, characters, decks)."
- "Products should not remove game decisions, but may highlight decisions that are important and give multiple choices to help players make good decisions."
- "Products cannot identify or analyze players who are deliberately hidden by the game."
- Registration: "If your product serves players, you must register it with us regardless of whether or not your product uses official documented APIs." / "You must make sure its description and metadata are kept up to date with the current version of your product."
- Examples of Approved Use Cases for Production Keys: "Game overlays that provide static data that is available prior to the game."
- Examples of Unapproved Use Cases: "Products cannot display win rates for Augments or Arena Mode items. This applies to all websites, applications and overlays." / "Products may not provide any game-session-specific information that would be previously unknown to the player." / "Apps that dictate player decisions." / "Apps that violate the general game policies."
- Also in the same doc, Developer API Policy monetization: "You must have a free tier of access for players, which may include advertising." / "Your content must be transformative if you are charging players for it." / "Your monetization cannot gouge players or be unfair, as decided by Riot."

**B. General Policies** — "LAST UPDATED: MAY 29, 2025" — [developer.riotgames.com/policies/general](https://developer.riotgames.com/policies/general)
- "All products must be registered in, and audited by Riot Games through the Developer Portal" and "Any new features or changes to a product must be audited through the product's page in the Developer Portal."
- "Products cannot create an unfair advantage for players, like a cheating program or giving some players an advantage that others would not otherwise have."
- "Products should increase, and not decrease the diversity of game decisions (builds, compositions, characters, decks)."
- "Products should not remove game decisions, but may highlight decisions that are important and give multiple choices to help players make good decisions."
- "Products cannot feature betting or gambling functionality." / "You must have a free tier of access for players, which may include advertising." / "Your content must be transformative if you are charging players for it" / "Your monetization cannot gouge players or be unfair (yes, we get to decide that)".
- "You may not place advertisements in Riot properties, which include in-game, loading screens, and the Riot Client."
- "Products cannot de-anonymize players who cannot reasonably be identified from visible information."
- "Products should use supported services from Riot Games for data ingestion."
- "Products cannot closely resemble Riot's games or products in style or function."
- Required boilerplate: "[Your product] isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc."

**C. API Terms & Conditions** — "LAST UPDATED: DECEMBER 9, 2013" — [developer.riotgames.com/terms](https://developer.riotgames.com/terms)
- Limited licence: "to access and use the Materials owned by Riot in order to develop and distribute Applications that incorporate, access or use any Game Information, for the purpose of displaying such Game Information to end users of such Applications..."
- Prohibited: "Using the Riot Games API in a manner that disrupts, circumvents, or interferes with any part of the Game; or forges or modifies any data processed or distributed by the Game, such as, but not limited to spyware, adware or malware; or enables or promotes cheating in the Game."
- Prohibited: "Using the Riot Games API to collect any additional information about the Game or Game users that is not provided Game Information or permitted by the Riot Games API."
- Prohibited: "Attempting to modify the Riot Games API or Game in any way." / "Altering, modifying, deleting, or otherwise interfering with or in any manner compromising any content, programming, services and/or features contained on or through the Game."
- Rate: "A Development Key shall not be permitted to make more than ten (10) network calls every ten (10) seconds."
- Termination: rights terminate automatically if "(a) You violate the letter or spirit of any of these API Terms..."
- Riot may "disable or remove from the Game the interoperability with the Riot Games API at any time for any reason."

**D. Legal Jibber Jabber** — "Last Updated: August 2018" — [riotgames.com/en/legal](https://www.riotgames.com/en/legal)
- Free fan projects: "We support players who use our intellectual property ('IP') to create free fan projects for the benefit of the community ('Projects')... we can still shut down any Project at any time if we decide it misinterprets these rules or uses our IP inappropriately."
- Commercial: "You may not create commercial Projects ... without a written license agreement from us. We have only three exceptions." Third exception: "We permit commercial Projects that both (1) comply with our API Terms and API Policies; and (2) use a currently valid Riot API key that we granted to you specifically for your Project."
- "We prohibit the use of our IP in games and apps." / "we do not allow any Projects on the Apple Store or Google Play Store unless they have either a written license agreement from us or a valid Riot API key and comply with our API Terms and Policies."
- "Don't just rip off or add some light commentary to existing content... Please make your own, original contribution to the community."
- "you may not use any of our logos or trademarks anywhere in your Project or on any website, advertising material, video, or other publication" (unless written licence).
- Required notice: "[The title of your Project] was created under Riot Games' 'Legal Jibber Jabber' policy using assets owned by Riot Games. Riot Games does not endorse or sponsor this project."

**E. Riot Player Support, "Third Party Applications"** — by Chipteck, "February 10, 2025 at 4:52 PM" — [support.riotgames.com](https://support.riotgames.com/en-us/riot/events/third-party-applications)
- "No software should compromise game integrity or negatively impact the in-game player experience, from the moment you press 'Play' until you log off."
- "Competitive games work because each player is afforded the same amount of information about the game and other players."
- "We only take issue with applications that impede the competitive nature of our games or violate any of our terms of service or policies. This includes applications that provide a measurable player advantage, such as: Exposing information that's intentionally obfuscated; Taking actions on your behalf (botting or scripting); Drawing conclusions for you during gameplay (ie we want to see you play the game first, then analyze and reflect later!); Altering your field of intelligence (zoomhacks or global ult alerts)."
- "If a third party application is approved and built using the official Riot API, players should rarely have an issue."
- "Because there are so many third parties developing applications, we can't provide a full list of which ones are safe to use. A good guideline to go by is if an application directly impacts game integrity as outlined in our policies or provides an unfair advantage, it's not acceptable."

**F. Live Client Data API documentation** — [Riot LoL docs](https://developer.riotgames.com/docs/lol) (quoted at length in sibling notes)
- "The Live Client Data API provides a method for gathering data during an active game. It includes general information about the game as well player data."
- "The Game Client APIs are served over HTTPS by League of Legends game client and are only available locally for native applications." Self-signed certificate; base `https://127.0.0.1:2999/liveclientdata/`.
- League Client (LCU) API: "This service is not officially supported for use with third party applications." "We provide no guarantees of full documentation, service uptime, or change communication for unsupported services."
- No separate Live Client Data licence text is on the page; the API Terms, General Policies and LoL Game Policy govern it.

**G. Vanguard: what stays working, and Riot's stated philosophy**

- Vanguard FAQ for Third Party Applications (Apr 1, 2024) — [riotgames.com/en/DevRel/vanguard-faq](https://www.riotgames.com/en/DevRel/vanguard-faq):
  - "Overlays and internal tools using the API, game client, and in-game APIs should continue to function. External tools reading memory will no longer work, and you'll need to change methods."
  - "Is it possible to get on an allow list? No - There is absolutely no allow list for Vanguard."
  - "Apps developed using the LCU and in-game APIs are still expected to work. Please note the LCU and in-game APIs are not owned by Developer Relations and we cannot offer support or guarantee updates when using these methods."
- "/dev: Vanguard x LoL" (11 Apr 2024) — [leagueoflegends.com](https://www.leagueoflegends.com/en-us/news/dev/dev-vanguard-x-lol/):
  - "Q: Does Vanguard break 3rd party tools? Developers not using the official APIs will find it difficult to continue exfiltrating information directly from client memory, primarily because that's exactly what cheats do... it is our vast preference that everyone just use the API. If tools choose to read client memory anyway, we make no guarantees that it won't break. In fact, we promise to deliberately break it as often as possible."
  - Philosophy: "improving in League is like learning an instrument, and you get better at it through cold, hard practice... The only things you should need to be competitive are your brain, an ethernet cable, and a backlit input peripheral." / "These things break the meritocracy, reduce satisfaction, and eliminate any competitor's incentive to truly compete. We want the win to be earned, and we want it to mean something to you when it is."
  - On informational cheats: "using only data the game server receives does not currently afford us the granularity necessary to detect 'informational' cheats that do not modify player input—ESPs, FoW leaks, and radar hacks are almost totally undetectable. VALORANT and LoL both rely heavily upon the art of gathering or obscuring information, so cheats like these are very damaging..."
  - On Linux: "the current Lutris-based implementation for League (that uses wine) will not be able to satisfy the Vanguard driver requirements. Linux does not currently afford us sufficient ability to attest boot state or kernel modules..." and "yesterday, there were just over 800 Linux users on League." / "For now, Mac won't have Vanguard".
  - Referenced follow-up reading: "dev-anti-cheat-in-lol-more" (not fetched).

**H. Memory access removed** — Riot Support, "September 29, 2026 at 8:35 PM" — [support.riotgames.com](https://support.riotgames.com/en-us/riot/performance/game-memory-access-removed-for-third-party-apps)
- "Starting October 6, 2026, Riot will begin proactively preventing game memory access by default for all unknown third-party applications, for all titles, including League, TFT, and VALORANT. For known and currently approved tools, we will have an extended grace period until April 2027, after which time, they will need to have switched to the official APIs."
- "advances in AI-assisted reverse engineering have grown the ranks of would-be hackers at an unsustainable pace"
- "moving all remaining 3rd party applications onto the official API as the only allowed mechanism for retrieving game data."
- "Will I get banned for using 3rd party tools after this update? No. This change does not result in bans by itself—it just blocks unauthorized tools from interacting with the game client."

**I. Overwolf's Riot compliance guide** (Overwolf's reading; current 2026; not Riot text) — [dev.overwolf.com](https://dev.overwolf.com/ow-native/guides/game-compliance/riot-games)
- "It is strictly prohibited to provide: Notifications that alert players when a power spike hits (for example, X champion has hit level 6). Notifications that dictate player action based on the current game state (for example, enemy champion is underleveled, go gank top lane). Tracking of enemy ability cooldowns, or facilitating players tracking these with timers. Tracking of enemy summoner spells cooldowns, or facilitating players tracking these with timers."
- "The use of Ultimate timers is strictly forbidden since this may provide an unfair advantage."
- Champion Select anonymity: "All instances of non-party Summoner Names in Champion Select should be replaced with Ally #"; "Riot Games is working to prevent metagaming and queue dodging".
- Brawl and League Classic data: "Riot Games does NOT approve any Brawl related data being aggregated or visible on third-party products/apps"; same for League Classic "in any form".
- TFT: no Legend win rates, Augment win rates or average placements. Valorant: "Spike timers are not allowed to be shown during a live match".
- "If you wish to integrate your app with any of Riot's games, you are required to seek their approval through their 3rd party application process... These guidelines hold even if you do not intend to use the Riot API itself."

**J. The regime is being rewritten** — Riot DevRel, December 2026 — [developer.riotgames.com/devrel-update-december-2026.html](https://developer.riotgames.com/devrel-update-december-2026.html)
- Listed pain point: "Out of Date Policy and Documentation Pages: As things have changed over time, elements of policy, enforcement, and even technical capabilities have changed and our core documentation hasn't kept up."
- "We are currently in conversation with Legal and the various game teams to refresh the policy pages."
- "There is a hefty (4 digit) backlog of API key requests and some have experienced wait times of over 12 months... a severe uptick in vibe-coded apps and bot requests."
- "You'll hear more information about League of Legends: New Dawn in January [2027]. I don't have specifics I am allowed to share yet, but we'll set expectations for what types of changes will be coming to the API after the full reveal."

**Riot's own tools / "no pay-to-win" philosophy**

- Riot's General Policy monetization rules require a free tier for players and bar "unfair" monetization — [General Policies](https://developer.riotgames.com/policies/general); they are the nearest primary text to a fairness/"no pay-to-win" stance that I fetched.
- Riot's own shop is designed as display-then-player-decides: Riot's shop design post (18 Sep 2020) says the shop "displays this info to you but you decide the best strategy in this particular game" — [Riot dev post](https://www.leagueoflegends.com/en-us/news/dev/preseason-item-shop-update/) (quoted in sibling notes; not re-fetched here).
- Riot's own approved overlay category is static pre-game data, not live coaching, and its support article explicitly prefers post-game reflection: "we want to see you play the game first, then analyze and reflect later!" — [Riot Support](https://support.riotgames.com/en-us/riot/events/third-party-applications).

### Inferences
- There is no Riot text that names "next-buy", "item recommendation" or "live coaching". The operative tests are: (1) Is the information already visible to the player or known before the game? (2) Does the product make the decision, or present multiple choices? (3) Is the player getting a push notification telling them to act on the current game state? (4) Is anything read from memory/injected into the game?
- A feature that only displays the player's own visible gold/items/recorded choices + pre-computed prices answers (1) yes, (2) can be made to, (3) can be made to, (4) no — but it stops being clearly safe the moment it re-ranks options live from game state or pushes an alert. Riot only settles the border through product review/audit ("audited ... through the Developer Portal").
- Delivery surface is not the policy line: the rules govern "products", not only overlays; a second screen or separate window changes the technical and anti-cheat surface, not what may be displayed. Overwolf's extra rules apply if distributed via Overwolf.
- "The API is the only allowed mechanism" plus the Oct 2026 block makes memory-reading/injection not just risky but dead as a strategy.

### Gaps
- No Riot text found that defines "dictate" or "drawing conclusions for you during gameplay"; the line between "highlight decisions ... give multiple choices" and "drawing conclusions" is undefined.
- No Riot statement specifically on gold-based next-purchase advice, on second-screen companions, or on LLM-generated live advice.
- No Riot page using the exact phrase "no pay-to-win" was fetched; the policy text on free tier/fair monetization is the primary proxy.
- Live Client Data API has no published refresh rate/rate limit and no explicit terms page; whether Riot regards live-data-driven displays (gold, enemy items) as "game-session-specific information" is unresolved.
- Riot's "Anti-Cheat in LoL" follow-up post and the upcoming New Dawn API changes were not fetched; the 2027 policy refresh could move these lines.
- Overwolf's guide is Overwolf's interpretation and contains stricter rules (e.g., no power-spike notifications, no ultimate timers even for teammates) than Riot's own public text.

---

## 3. Evidence on low/mid-rank players: whether they use in-game advice, when, and distraction

### Takeaway
There is no public telemetry or League-specific experiment on how much in-game overlay advice low/mid-rank players actually use. What exists is (a) vendor popularity signals, (b) indirect design/attention evidence compiled in sibling notes (glance limits, interruption timing, just-in-time teaching), and (c) Riot's own stated preference for pre-game information and post-game reflection. The strongest defensible conclusion is that pre-game (champ select/loading) and pause moments are the safe, evidence-aligned times, and continuous in-game panels carry a distraction cost with no measured payoff.

### Cited Findings
- No League usage telemetry by rank was found. Porofessor (17.9M downloads, 4/5) and Facecheck (3.15M downloads, 4.6) report total downloads and selected reviews, not usage or rank — [Overwolf](https://www.overwolf.com/app/trebonius-porofessor.gg); [Facecheck](https://facecheck.gg/).
- Reviewer-facing evidence that players value pre-game import and post-game review: Facecheck reviews cite "Very easy to use and import in game" and "Your tips help me a lot"; Porofessor markets "Before the match" (runes import, counters, bans) and post-match analytics as headline blocks — [Facecheck](https://facecheck.gg/); [Overwolf](https://www.overwolf.com/app/trebonius-porofessor.gg).
- Riot's stated preference for timing: approved overlay case is "static data that is available prior to the game"; support article prefers "play the game first, then analyze and reflect later!" — [Riot LoL docs](https://developer.riotgames.com/docs/lol#game-policy); [Riot Support](https://support.riotgames.com/en-us/riot/events/third-party-applications).
- Positive reviews for lightweight tools ("it does not consume your pc even a bit") vs. complaints about ads/memory (Blitz Trustpilot 2.0/5; iTero's memory table) show resource load and ads, not lack of features, are the salient user pain — [Overwolf](https://www.overwolf.com/app/trebonius-porofessor.gg); [Trustpilot](https://trustpilot.com/review/blitz.gg); [iTero](https://www.itero.gg/articles/what-is-the-best-league-of-legends-companion-app-in-2025) (all via sibling notes).
- Attention and interruption evidence (sibling notes, with sources): single glance target ≤2 s and ≤12 s total for a task (NHTSA 2013); working memory ~3–4 items; interrupting at the predicted best moment cut annoyance 56% vs worst and 43% vs random (Adamczyk & Bailey, CHI 2004); just-in-time in-context tutorial in a complex game (Foldit) raised levels played +75% vs +25% for an up-front manual, while an added help button in a simpler game cut levels completed 12% (Andersen et al., CHI 2012) — [NHTSA](https://regulations.justia.com/regulations/fedreg/2013/04/26/2013-09883.html); [CHI 2004](https://hci.rwth-aachen.de/materials/conferences/CHI2004/1p271.pdf); [CHI 2012](https://grail.cs.washington.edu/projects/game-abtesting/chi2012/chi2012.pdf) — sibling notes.
- League eye-tracking: 11 experts vs 9 low-skill players; experts scanned wider horizontally and had shorter fixations in the moderate task (p = .007) — [PLOS ONE](https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0288770) (sibling notes).
- Sibling notes explicitly record the gap: "no study found on whether League players recognize ability icons, by rank or familiarity", "No study found on HUD advice changing results in a MOBA", "no usage data on which overlays players ignore or switch off".

### Inferences
- Vendors' headline feature ordering (pre-game setup and import, post-game review) matches where users appear to engage most; in-game overlays are table-stakes marketing rather than proven behaviour change.
- For low/mid-rank players, an always-on panel competes with the exact visual-attention deficit the eye-tracking study measures; delivering guidance at pauses (loading, fountain, death, between recalls) is the defensible default and matches Riot's approved "prior to the game" category.
- Absence of usage data means any claim like "players ignore live tips" or "players want live tips" is unproven; hexlite's own opt-in/telemetry-free design (no telemetry per spec) will have to rely on design evidence, not analytics.

### Gaps
- No rank-sliced adoption or usage data for any tool.
- No study measuring distraction or performance effect of overlays/advice in League or another MOBA.
- No verified Riot rank-distribution figure was gathered for this file (use `laning_needs_by_rank.md` for rank needs).
- Whether low/mid-rank players prefer champ select vs in-game vs post-game advice is not measured anywhere I could access; only vendor marketing and review titles speak to it.

---

## 4. Concrete implications for hexlite

### Takeaway
Current Riot text supports live **reference** (static, pre-game data) and **neutral visible facts** with multiple choices; it does not cleanly support live generated instructions. Injection and memory reading are now blocked by design. A separate window/second screen fed only by official APIs is the lowest-risk live surface, and it would require rewriting three specific lines of the spec: the "nothing runs over the game" principle, the §9 "no in-game features at all" row, and the §7 single-process-in-game target.

### Cited Findings
- Spec currently states: "**Nothing runs over the game.** No overlay. Riot's own shop shows our items; that is the in-game interface." — `docs/SPEC.md` line 22.
- Spec §9 table: "Don't track enemy cooldowns | No in-game features at all"; "**Not planned:** in-game overlay, auto-accept, auto-pick, player lookup, accounts, telemetry, ads." — `docs/SPEC.md` lines 411, 420.
- Spec §7 targets include "hexlite processes in game | 1 | 1", "Tray CPU, idle or in game | 0.000 s over 15 s", "Window memory ... Under 80 MB", and rule 4 "Retry only temporary failures... Never retry during a game." — `docs/SPEC.md` section 7.
- Riot's approved overlay case: "Game overlays that provide static data that is available prior to the game." — [Riot LoL docs](https://developer.riotgames.com/docs/lol#game-policy).
- Riot's decision rule: "Products should not remove game decisions, but may highlight decisions that are important and give multiple choices to help players make good decisions."; unapproved: "Apps that dictate player decisions."; "Products may not provide any game-session-specific information that would be previously unknown to the player." — [Riot LoL docs](https://developer.riotgames.com/docs/lol#game-policy).
- Riot support's specific objection: "Drawing conclusions for you during gameplay (ie we want to see you play the game first, then analyze and reflect later!)" — [Riot Support](https://support.riotgames.com/en-us/riot/events/third-party-applications).
- Overwolf's stricter reading: prohibits "Notifications that dictate player action based on the current game state", power-spike notifications, enemy cooldown tracking, and "The use of Ultimate timers" — [Overwolf compliance](https://dev.overwolf.com/ow-native/guides/game-compliance/riot-games).
- Memory reading is blocked: "Starting October 6, 2026... proactively preventing game memory access by default for all unknown third-party applications"; official APIs are "the only allowed mechanism for retrieving game data"; no bans by themselves — [Riot Support](https://support.riotgames.com/en-us/riot/performance/game-memory-access-removed-for-third-party-apps).
- Vanguard FAQ: "Overlays and internal tools using the API, game client, and in-game APIs should continue to function", "no allow list" — [Vanguard FAQ](https://www.riotgames.com/en/DevRel/vanguard-faq).
- Live Client Data API is local HTTPS (`https://127.0.0.1:2999/liveclientdata/`), documented, for "gathering data during an active game"; LCU is unsupported with no guarantees — [Riot LoL docs](https://developer.riotgames.com/docs/lol).
- Linux: Riot says the Lutris/Wine League implementation "will not be able to satisfy the Vanguard driver requirements" and cited "just over 800 Linux users" (Apr 2024) — [Vanguard x LoL](https://www.leagueoflegends.com/en-us/news/dev/dev-vanguard-x-lol/).
- New features need re-audit: "Any new features or changes to a product must be audited through the product's page in the Developer Portal." — [General Policies](https://developer.riotgames.com/policies/general).
- The rules themselves are being rewritten in 2027, and New Dawn API changes are announced for January 2027 — [DevRel Dec 2026](https://developer.riotgames.com/devrel-update-december-2026.html).

### Inferences

**What is clearly allowed during a live game (reading of current text, not a Riot ruling)**
- Showing static, pre-game-decided content (matchup notes, chosen build/skill order, item plan) in a window or overlay that is registered and audited, with multiple alternatives and no instruction to act.
- Displaying facts already visible to the player from the documented local Live Client Data API (own gold, items, health, level, game clock, team/enemy items, respawn) as facts, not as commands.
- Showing two or three pre-authored options ("If they stack armour → A or B; if not → C") without picking one for the player.

**What is risky or forbidden**
- A single live instruction ("Buy X now", "Go gank top", "Back now") generated from game state: hits "dictate player decisions", "drawing conclusions for you during gameplay", Overwolf's "notifications that dictate player action".
- Push alerts on game state (power spike, enemy underlevelled, ultimate up, "you can afford X" pop-up): Overwolf treats power-spike and dictate notifications as strictly prohibited; Riot's "game-session-specific information previously unknown" clause is adjacent.
- Enemy ability/summoner/ultimate timers, hidden information, re-ranking builds live based on enemy purchases or unseen state: first two explicitly forbidden; the last sits under removing decisions/session-specific information.
- Any memory reading, hooking, DLL injection, or screen-scraping of game state: blocked since 6 Oct 2026 and contrary to "official APIs only".

**Second screen / windowed companion vs overlay vs injection**
- Injection/memory reading: technically blocked, and Vanguard promises to "deliberately break" memory readers; not a viable route.
- Overwolf overlay: sanctioned channel but adds Overwolf's stricter content rules (no power-spike alerts, no ultimate timers, no dictate notifications) and the client/Electron footprint (Porofessor's Overwolf+Electron packages are 3.4 MB + 123.5 MB; sibling/user reports put Porofessor/Mobalytics/Blitz at roughly 0.8–1.4 GB RAM — biased iTero review).
- Separate window / second screen fed only by the documented local Live Client Data API: no drawing over the game, no memory access, no Overwolf dependency, minimal footprint; Facecheck already sells a "2nd Screen Overlay". It does **not** relax content rules — the policies cover "products", not only overlays.
- Windowed mode on one monitor: technically the same separate-window companion; attention cost of alt-tabbing during a game is the main practical downside.

**What the spec's "nothing runs during a game" rule would need to revisit**
1. Principle line 22: replace the blanket ban with a narrower rule, e.g. "no overlay drawn over the game, no memory access or injection; optional separate window fed only by documented local Live Client Data API and pre-game content the player already has; shown on player action or at pauses; never a pushed instruction."
2. §9 table "No in-game features at all": separate the cooldown/hidden-info prohibition from live local facts; keep cooldown/enemy tracking banned.
3. §7 targets: "hexlite processes in game | 1 | 1" would become 2 if a companion window runs; memory target (<80 MB window, <10 MB tray) and idle CPU target would need a measured budget for the live window; rule 4 ("Never retry during a game") stays because live data is local-only and requires no internet.
4. Registration: any live addition is a product change that must go through the Developer Portal audit before release.
5. Policy uncertainty gate: the phrase "drawing conclusions for you during gameplay" makes even a multi-option live recommendation arguable; the only safe way to settle it is a written question through the Developer Portal before building it.
6. Linux: Riot's Vanguard position means a supported live League client on Linux is not available; the Linux build can only be pre-game/web or unsupported.
7. Timing: do not build a live-data dependency before the January 2027 New Dawn API announcement and the 2027 policy refresh.

### Gaps
- No Riot ruling on "gold still needed / next affordable component" shown live from official local data; needs a Developer Portal question.
- No verified figure for Overwolf's runtime memory cost or for Facecheck's/OP.GG's memory; only iTero's biased table and user reviews.
- No data on whether low/mid-rank players would use a second-screen companion vs overlay, or at which exact moments.
- Exact terms of the Live Client Data API (refresh rate, limits) and Riot's classification of live inventory/gold displays remain unpublished.
- The eventual 2027 policy rewrite and New Dawn API changes could supersede every inference above; re-check before release.
