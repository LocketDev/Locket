# Showing guidance at a glance, and what live data an app may use

Checked 23 December 2026. "Snippet only" means the claim came from a search summary and the page itself was not read. "Measured" means an HTTP header check made for these notes. No local League client was contacted.

## 1. Live Client Data API: which fields exist, and could an app hide owned items, show the next affordable component and show gold needed?

### Takeaway
Yes, technically. The API gives the local player's exact `currentGold` and every player's item list. Current gold is documented only for the active player. Whether an app *should* turn this into live advice is a policy question (section 2), and the answer there is much less clear.

### Cited Findings
**Access**
- Served over HTTPS by the running game, "only available locally for native applications", with a self-signed certificate. Base: `https://127.0.0.1:2999/liveclientdata/`. — [Riot LoL docs](https://developer.riotgames.com/docs/lol)
- `/allgamedata` returns everything. Riot advises using the smaller endpoints unless you need it all. — [Riot LoL docs](https://developer.riotgames.com/docs/lol)

**Fields, by endpoint** (all from [Riot LoL docs](https://developer.riotgames.com/docs/lol); full example in the [official sample JSON](https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json))

| Endpoint | Whose data | Fields |
|---|---|---|
| `activeplayer` | You only | `currentGold`, `level`, `abilities`, `championStats` (AD, AP, armor, haste, current health, crit and so on), `fullRunes`, Riot ID fields |
| `activeplayerabilities` | You only | Q/W/E/R: `abilityLevel`, `displayName`, `id`. Passive: name and id. No cooldown field is shown |
| `activeplayerrunes` | You only | Full rune page |
| `playerlist` | All players | `championName`, `isBot`, `isDead`, `items`, `level`, `position`, `respawnTimer`, `runes`, `scores`, `skinID`, `summonerSpells`, `team`, Riot ID fields. **No gold field** |
| `playeritems?riotId=` | Any player | `itemID`, `displayName`, `count`, `price`, `slot`, `canUse`, `consumable` |
| `playerscores?riotId=` | Any player | `kills`, `deaths`, `assists`, `creepScore`, `wardScore` |
| `playersummonerspells?riotId=` | Any player | Names of both spells. No cooldowns |
| `playermainrunes?riotId=` | Any player | Keystone and the two rune trees only |
| `gamestats` | Game | `gameMode`, `gameTime`, `mapName`, `mapNumber`, `mapTerrain` |
| `eventdata` | Game | Event list, each with `EventID`, `EventName`, `EventTime` |

- Sample events: GameStart, MinionsSpawning, FirstBrick, TurretKilled, InhibKilled, DragonKill (with type and stolen flag), HeraldKill, BaronKill, ChampionKill, Multikill, Ace. — [Official sample events](https://static.developer.riotgames.com/docs/lol/liveclientdata_events.json)
- A developer asking Riot for a broadcast version says much of this API is "either omitted, rounded up or is only in the context of a single player", and *understands* that Riot is not comfortable providing cooldowns, gold totals and positions. This is a user's reading, not a Riot statement. — [developer-relations issue 216](https://github.com/RiotGames/developer-relations/issues/216)
- The separate League Client (LCU) API "is not officially supported for use with third party applications", with no guarantee of documentation, uptime or change notices. — [Riot LoL docs](https://developer.riotgames.com/docs/lol)

**Competitors already do this**
- Mobalytics advertises a "Gold to Next Item Tracker" (snippet only). — [Mobalytics overlay page](https://mobalytics.gg/lol-overlay/)
- LoLTheory says its "item recommendations actually change during your match as enemies purchase items". — [Overwolf listing](https://overwolf.com/app/LoLTheory.gg-LoLTheory)

### Inferences

| Feature | Inputs | Technically possible? |
|---|---|---|
| Hide items you own | Your `items` (`itemID`, `count`) | Yes. Match by ID, and treat owned components as used up by the parent item |
| Next component you can afford | `currentGold`, owned items, item recipes and prices from Data Dragon | Yes |
| Gold still needed | Same: combine cost plus the price of missing components, minus current gold | Yes |
| React to enemy purchases | Enemy `items` | Yes in data terms. Policy risk is higher |
| Enemy unspent gold | None | No. Summing the prices of their items gives item value, not gold in hand |
| Enemy cooldowns | None | No, and forbidden |

- Count components carefully: two copies of the same component, consumables, trinkets and inventory-slot limits all need handling.
- `gameTime`, `level` and `isDead` are enough to choose *when* to show something, for example while you are dead.

### Gaps
- The docs give no refresh rate and no rate limit.
- The docs do not say whether enemy items or CS are updated while the enemy is out of sight. Third parties often claim a scoreboard-like delay; I found no official confirmation.
- The docs do not say whether `currentGold` is available while spectating.
- The API's behaviour in the coming "League of Legends: New Dawn" is unknown. Riot says details on API changes come after the January 2027 reveal. — [DevRel, December 2026](https://developer.riotgames.com/devrel-update-december-2026.html)

## 2. What does Riot allow and forbid in game?

### Takeaway
Clearly safe: static information known before the game. Clearly forbidden: tracking enemy ultimates, exposing hidden information, acting for the player, dictating decisions. **Live "buy this next" advice from your own gold is ambiguous**: no rule names it, competitors ship it, but Riot's support page objects to apps "drawing conclusions for you during gameplay". Only Riot can settle it, through product review.

### Cited Findings
**A. LoL Game Policy** (page carries no date of its own; the [game-specific index](https://developer.riotgames.com/policies/game-specific) that links to it says "LAST UPDATED: AUGUST 21, 2026"). Source for all quotes: [Riot LoL docs](https://developer.riotgames.com/docs/lol)
- "Products must not use or incorporate information not present in the game client that would give players a competitive edge (e.g., automatically or manually allowing tracking enemy ultimate cooldowns), especially when such data is not already accessible through regular gameplay."
- "Products should not remove game decisions, but may highlight decisions that are important and give multiple choices to help players make good decisions."
- "Products should increase, and not decrease the diversity of game decisions (builds, compositions, characters, decks)."
- "Products cannot identify or analyze players who are deliberately hidden by the game."
- Approved use case: "Game overlays that provide static data that is available prior to the game."
- Unapproved: "Apps that dictate player decisions."
- Unapproved: "Products may not provide any game-session-specific information that would be previously unknown to the player."
- Unapproved: "Products cannot display win rates for Augments or Arena Mode items. This applies to all websites, applications and overlays."
- "If your product serves players, you must register it with us regardless of whether or not your product uses official documented APIs."

**B. General Policies, "LAST UPDATED: MAY 29, 2025"** — [Riot general policies](https://developer.riotgames.com/policies/general)
- "Products cannot create an unfair advantage for players, like a cheating program or giving some players an advantage that others would not otherwise have."
- "You may not place advertisements in Riot properties, which include in-game, loading screens, and the Riot Client."
- "Any new features or changes to a product must be audited through the product's page in the Developer Portal."
- "Products should use supported services from Riot Games for data ingestion."

**C. Player support page, 10 February 2025** — [Third Party Applications](https://support.riotgames.com/en-us/riot/events/third-party-applications)
- Riot takes issue with apps giving "a measurable player advantage, such as":
  - "Exposing information that's intentionally obfuscated"
  - "Taking actions on your behalf (botting or scripting)"
  - "**Drawing conclusions for you during gameplay (ie we want to see you play the game first, then analyze and reflect later!)**"
  - "Altering your field of intelligence (zoomhacks or global ult alerts)"

**D. Overwolf's compliance guide** (Overwolf's reading, undated; not Riot text) — [Overwolf](https://dev.overwolf.com/ow-native/guides/game-compliance/riot-games)
- "Strictly prohibited" for League:
  - "Notifications that alert players when a power spike hits (for example, X champion has hit level 6)."
  - "Notifications that dictate player action based on the current game state (for example, enemy champion is underleveled, go gank top lane)."
  - Tracking, or helping players track, enemy ability or summoner spell cooldowns.
- It also forbids aggregating or showing League Classic and Brawl data.

**E. Vanguard and memory access** — [Riot Support, 29 September 2026](https://support.riotgames.com/en-us/riot/performance/game-memory-access-removed-for-third-party-apps)
- "Starting October 6, 2026, Riot will begin proactively preventing game memory access by default for all unknown third-party applications, for all titles, including League, TFT, and VALORANT."
- "Known and currently approved tools" have until April 2027 to move to official APIs, which become "the only allowed mechanism for retrieving game data".
- On bans: "No. This change does not result in bans by itself—it just blocks unauthorized tools from interacting with the game client."
- Riot does not "promise that any specific application will remain functional".
- Riot's Vanguard developer FAQ says overlays using the API, game client and in-game APIs should keep working (snippet only). — [Vanguard FAQ](https://www.riotgames.com/en/DevRel/vanguard-faq)

**F. The rules are about to change** — [DevRel, December 2026](https://developer.riotgames.com/devrel-update-december-2026.html)
- Riot admits "Out of Date Policy and Documentation Pages" and is refreshing the policies with Legal and game teams in 2027.
- There is a four-digit backlog of key requests, with some waits over 12 months.

**History**
- The ban on ultimate timers, automatic or manual, was reported as effective 13 March 2025 (secondary sources, snippet only). — [bo3.gg](https://bo3.gg/lol/news/riot-games-has-banned-companion-apps-from-tracking-enemy-ultimates-timers)

### Inferences
How specific features sit against the text above. These are my readings, not Riot rulings.

| Feature | Reading | Why |
|---|---|---|
| Matchup tips, builds and skill order fixed before the game, viewable in game | **Allowed** | Matches the approved "static data" case |
| Item set placed in Riot's own shop before the game | **Low risk** | Static, uses the game's own interface, player still chooses |
| Hiding items you already own | **Probably fine, unconfirmed** | Only restates your own inventory |
| "Gold still needed" for an item you chose | **Probably fine, unconfirmed** | Your own visible gold minus a known price. The shop shows it already |
| Highlighting 2 or 3 affordable options from a pre-game plan | **Ambiguous, leaning acceptable** | "May highlight decisions... and give multiple choices" |
| One live instruction, "Buy X now" | **Ambiguous, leaning risky** | "Dictate player decisions"; "drawing conclusions for you during gameplay" |
| Changing the build because of enemy purchases | **Ambiguous, higher risk** | Same, though LoLTheory and Riot's own shop both do it |
| Power-spike or level-6 alert | **Avoid** | Overwolf says prohibited, though Mobalytics marketing mentions power-spike notices |
| Enemy ultimate or summoner timers | **Forbidden** (ultimates by Riot text; summoner spells by Overwolf's guide) | |
| Augment or Arena item win rates | **Forbidden** | Named explicitly |

- A competitor shipping a feature does not prove it is allowed. Riot itself lists uneven enforcement as a known complaint in the December 2026 post.
- Safest design: decide everything before the game, offer at least two choices, and let the player pull it up instead of pushing alerts.
- An ordinary window on a second monitor, or a tab the player opens, avoids drawing over the game but does not avoid the policy. The rules cover "products", not only overlays.

### Gaps
- No Riot text names gold-based purchase advice. This needs a direct question through the Developer Portal.
- I did not find a Riot statement that defines "dictate".
- I could not open Riot's developer support article on Vanguard (blocked by a browser check).

## 3. What do companion apps show, what do players say, and what does the shop already do?

### Takeaway
All the main apps offer the same set: runes and build import, scouting, matchup notes, skill order and timers. Praise is for low effort and trust; documented complaints are about ads, memory use, crashes and paid tiers that add nothing. Riot's shop already shows recommended items, lights up what you can afford and prints the gold needed, so repeating that adds little.

### Cited Findings
**Features by phase** ("not found" means I found no source, not that it is missing)

| App | Champion select | Loading screen | In game |
|---|---|---|---|
| Blitz | Rune import, pick help | Scouting: allies, enemies, matchups | Benchmark overlay, item-value difference, skill order, minimap timers, jungle path |
| Porofessor | Counters, ban ideas, runes, scouting | Not described | Jungle and objective timers, team gold difference, CS and ward tracking, matchup win rate, next-item overlay |
| Mobalytics | Build and rune import, lobby scouting | Not found | Hold Tab plus a key: Q stats, W overview, E matchup, S settings (scale and transparency). Also timers and gold to next item |
| OP.GG | Not found on the page read | Recent matches, team AD/AP split | Item builds, skill order, jungle path and timers, inhibitor timers, control ward count, healing-item tracker, gold and item comparison, voice AI agent |
| U.GG | Scouting, rune and build import by role and matchup | Not found | "Dynamic" skill order, item builds |
| iTero | AI draft coach with reasons | Not found | Level-by-level matchup stats, Baron buff and Nexus tower timers, enemy-aware items |

Sources: [Blitz overlays](https://blitz.gg/lol/overlays) (snippet only), [Porofessor on Overwolf](https://www.overwolf.com/app/trebonius-porofessor.gg), [Mobalytics guide](https://mobalytics.gg/blog/lol-how-to-use-mobalytics-overlay-live-companion/) (snippet only), [OP.GG overlays](https://op.gg/desktop/en/overlays/lol) (it does not label phases, so in-game placement is inferred), [U.GG app](https://u.gg/app) (snippet only), [iTero comparison](https://www.itero.gg/articles/what-is-the-best-league-of-legends-companion-app-in-2025).

**One comparative review.** Its author contributes to iTero and ranks it first, so treat scores as biased. — [iTero, 2025](https://www.itero.gg/articles/what-is-the-best-league-of-legends-companion-app-in-2025)

| App | Memory reported | Main complaints |
|---|---|---|
| iTero | 600 to 700 MB | Overwhelming for newcomers, repetitive builds |
| Porofessor | About 1,000 MB | Errors and 404s, dated design, needs Overwolf |
| Blitz | 800 to 1,000 MB, leak in long sessions | Ads cover about a quarter of the app screen; situational items not explained |
| Mobalytics | About 1,400 MB, spikes near 2,000 MB | Freezes, growing ads, three shortcuts to reach features, labels unreadable without hovering |

**Player complaints**
- Blitz scores 2.0 of 5 on Trustpilot from 97 reviews, 68% one star. Review sites attract angry users, and many recent reviews concern charges, not League. — [Trustpilot](https://trustpilot.com/review/blitz.gg)
  - 16 May 2024: "intrusive malicious ads, autoplay videos with audio on", plus crashes from "memory leaks".
  - 8 October 2025, on premium: it "literally did nothing for me"; same builds and runes as before.
  - 13 September 2022: the app "randomly opens and closes during a game, closing it in the process".
- Players called ultimate tracking "straight up cheating". — [Dot Esports headline](https://dotesports.com/league-of-legends/news/straight-up-cheating-lol-fans-call-on-riot-to-remove-third-party-apps-ability-to-track-ultimate-cooldowns)
- A Blitz gold-difference overlay reportedly exposed a disguised Neeko: a live-data feature that leaked hidden information (snippet only). — [Dexerto](https://jamtest.dexerto.com/league-of-legends/popular-league-of-legends-add-on-criticized-for-adding-cheat-feature-players-think-should-be-banned-3142237)

**Player praise**
- Porofessor, 4 of 5 from 323 ratings, 17.9 million downloads: "it does not consume your pc even a bit". — [Overwolf](https://www.overwolf.com/app/trebonius-porofessor.gg)
- LoLTheory, 4.7 of 5 from only 68 ratings, for changing item advice: "now I can't play without it anymore". The visible complaint is that it stops after the sixth item. — [Overwolf](https://overwolf.com/app/LoLTheory.gg-LoLTheory)

**What Riot's shop already does** — [League wiki, Shop](https://wiki.leagueoflegends.com/en-us/Shop) (community-run)
- Recommended is the default tab. It changes as you and your enemies buy items. Recommended items carry a star.
- Affordable items are lit and others greyed out. The gold still needed is printed under the icon.
- An Item Sets tab appears when you have a set for that champion and map.
- You can queue an item. It replaces the shop button on the HUD and shows a progress circle toward its cost.
- Riot on the design, 18 September 2020: the shop "displays this info to you but you decide the best strategy in this particular game". Icons must be recognizable at small sizes. — [Riot dev post](https://www.leagueoflegends.com/en-us/news/dev/preseason-item-shop-update/)

### Inferences
- An imported item set inherits the shop's own affordability display for free, with no overlay, no live polling and little policy risk.
- The gap to fill is not "what can I afford" but **why this item, and what changes in this matchup**. The comparative review faults Blitz for exactly this: unexplained situational items.
- Lightness is a real selling point: memory use and ads are the best-documented complaints.
- Mobalytics' hold-a-key panel is a good pattern: nothing on screen until asked for. Its flaw is needing several shortcuts.

### Gaps
- I found no usage data on which overlays players ignore or switch off, and no measured frame-rate comparison. Any claim about "what players ignore" would be a guess.
- Reddit threads did not come up in search, so community opinion here is thin and skewed to review sites.
- Clutter complaints appear only in the biased iTero review, not in the player reviews I read.

## 4. What does research say about glanceable guidance and icons?

### Takeaway
Design for one look of under two seconds, three or four things at most, words kept next to unfamiliar icons, and delivery at natural pauses. Most evidence comes from cars, watches and office software; almost none was gathered in League.

### Cited Findings
**Glance time**
- NHTSA (2013, voluntary, for car displays): average single glance of 2 seconds or less, and 12 seconds or less in total for a task. — [Federal Register](https://regulations.justia.com/regulations/fedreg/2013/04/26/2013-09883.html)
- Most smartwatch interactions last under 5 seconds. Bar and donut charts are preferred for quick comparisons (snippet only). — [Microsoft Research](https://www.microsoft.com/en-us/research/?p=500399)
- On watch faces, bars and radial bars beat text for showing part of a whole (snippet only). — [Microsoft Research](https://www.microsoft.com/en-us/research/?p=923346)

**How many items**
- People hold about 3 to 4 simple visual items at once. Some researchers argue for 5 to 7 (snippet only). — [PMC2621445](https://pmc.ncbi.nlm.nih.gov/articles/PMC2621445), [PMC3095706](https://pmc.ncbi.nlm.nih.gov/articles/PMC3095706)

**League eye tracking**
- 11 experts and 9 low-skill players. Experts looked across a wider horizontal area, and had shorter fixations in the moderate task (p = .007) but not the easy one. — [PLOS ONE](https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0288770)

**Icons and labels**
- Novices learning an application did best in the first session with labels only or icon plus label, not icons alone (1999; abstract, snippet only). — [Wiedenbeck](https://scilit.com/publications/69a8ee4f1d6cf726a650945daf8a929a)
- A usability vendor reports 88% correct predictions for labelled icons against 60% for unlabelled ones. Sample not given, so weak evidence. — [UserTesting](https://www.usertesting.com/blog/user-friendly-ui-icons/)
- Nielsen Norman Group (expert guidance, 2014): "Icon labels should be visible at all times." Only a few icons, such as home, print and search, are near universal. — [NN/g](https://www.nngroup.com/articles/icon-usability/)
- Standards ask that 67% (ISO) or 85% (ANSI) of people understand a safety symbol (snippet only). — [Visible Language paper](https://journals.uc.edu/index.php/vl/article/download/5868/4732/7545)
- Making icons more distinct in colour or shape did not improve learning; concrete pictures did (snippet only). — [Graphics Interface 2020](https://graphicsinterface.org/wp-content/uploads/gi2020-12.pdf)

**Timing and interruption**
- Interrupting at the predicted best moment cut annoyance by 56% against the worst moment and 43% against random timing. — [Adamczyk and Bailey, CHI 2004](https://hci.rwth-aachen.de/materials/conferences/CHI2004/1p271.pdf)
- Waiting only a few seconds for a task boundary greatly reduces disruption (snippet only). — [Bailey and Konstan, 2006](https://interruptions.net/literature/Bailey-CHB06_1.pdf)

**Just-in-time teaching in games** (over 45,000 players, three games) — [Andersen et al., CHI 2012](https://grail.cs.washington.edu/projects/game-abtesting/chi2012/chi2012.pdf)

| Tutorial in the complex game (Foldit), against none | Levels played | Time played |
|---|---|---|
| In context | +75% | +29% |
| Up-front manual | +25% | +12% |

- The two simpler games showed no significant engagement gain. In one of them, adding a help button cut levels completed by 12% and play time by 15%.

### Inferences
Usable rules. The numbers are design targets drawn from the evidence above, not proven League values.

1. **One look, one answer.** Aim for under 2 seconds, and about 1 second for anything seen in lane. Game fights are faster than driving, so 2 seconds is a ceiling.
2. **Three items at most** in the glance layer; four is the limit. Everything else goes one step deeper.
3. **Champion and item art may stand alone only if the player already knows it.** For the enemy's kit, always pair the icon with its key letter (Q, W, E, R).
4. **Never invent an abstract icon without a word.** One or two words is enough: "Dodge", "Trade now", "Freeze".
5. **Use shape or bars for quantity**, such as a ring for progress to an item. Use numbers only when the exact figure matters.
6. **Keep each thing in the same place every game** so that finding it becomes automatic.
7. **Do not rely on colour alone.** Add shape or position for colour-blind players.
8. **Show guidance at pauses:** champion select, loading, fountain, death. Never during a trade.
9. **Layer it:** picture and word first, one sentence on hover, full explanation on click or outside the game.
10. **Test it:** show each screen for 2 seconds to five or more people and ask what to do. Aim for the 85% bar.

- Loading screen and champion select are the best times for real teaching. The in-game layer should only remind the player of something already learned.

### Gaps
- No study found on whether League players recognize ability icons, by rank or familiarity.
- No study found on HUD advice changing results in a MOBA.
- Full text of the visual memory, Wiedenbeck and smartwatch papers was not read.

## 5. How can a counter be taught without paragraphs, and are official clips available?

### Takeaway
Short, contextual, cause-then-response demonstrations have the best support. Riot's small ability icons are officially offered to developers. Ability videos are publicly reachable but large, undocumented and not on the list of permitted assets.

### Cited Findings
**Evidence for showing instead of telling**
- ToolClips, tooltips with short text plus video: users completed 7 times as many unfamiliar tasks as with a professional online help system, and were still faster a week later. — [Grossman and Fitzmaurice, CHI 2010](https://research.autodesk.com/app/uploads/2023/03/toolclips-an-investigation-of.pdf_recbnW20cbxDanglq.pdf)
- 102 people identified 79.1% of animated buttons against 69.7% of static ones. Six of the seven significant differences were for complex actions. — [CASCON 1997](https://www.yorku.ca/mack/cascon97.html) (the paper also gives 78.6% against 64.3% in another passage as extracted, so use the size of the gap with care)
- Counter-evidence: in a robot display study, static icons were understood best (snippet only). — [arXiv 2506.16643](https://arxiv.org/abs/2506.16643)

**Riot's own previews**
- Riot's champion pages play a short video per ability. The Darius page links MP4 and WebM files for P, Q, W, E and R. — [Darius page](https://www.leagueoflegends.com/en-us/champions/darius/)
- Wild Rift lets players preview abilities during champion select (snippet only). — [Riot Support](https://support.riotgames.com/en-us/wild-rift/gameplay/champ-select)
- A similar ability window for PC champion select was reported for June 2025. The report traces to a leaker and I could not confirm it. — [bo3.gg](https://bo3.gg/lol/news/a-preview-of-abilities-will-appear-in-the-selection-of-champions)

**Official assets and sizes**

| Asset | Status | Size (measured) |
|---|---|---|
| Ability icon, [example](https://ddragon.leagueoflegends.com/cdn/16.24.1/img/spell/FlashFrost.png) | Data Dragon, documented for developers | 6.1 KB |
| Passive icon, [example](https://ddragon.leagueoflegends.com/cdn/16.24.1/img/passive/Anivia_P.png) | Same | 5.2 KB |
| Item icon, [example](https://ddragon.leagueoflegends.com/cdn/16.24.1/img/item/3078.png) | Same | 6.5 KB |
| Darius Q video, [WebM](https://d28xe8vt774jo5.cloudfront.net/champion-abilities/0122/ability_0122_Q1.webm) / MP4 | Public, undocumented | 3.1 MB / 3.5 MB |
| Darius E video, [WebM](https://d28xe8vt774jo5.cloudfront.net/champion-abilities/0122/ability_0122_E1.webm) / MP4 | Same | 3.6 MB / 4.3 MB |
| Vayne E video, [WebM](https://d28xe8vt774jo5.cloudfront.net/champion-abilities/0067/ability_0067_E1.webm) / MP4 | Same | 1.0 MB / 1.6 MB |
| Yone E video, [WebM](https://d28xe8vt774jo5.cloudfront.net/champion-abilities/0777/ability_0777_E1.webm) / MP4 | Same | 3.3 MB / 4.9 MB |

- The Darius WebM files date from July 2016, so clips may show old visuals or old behaviour (measured, `Last-Modified` header). The champion page now links the same paths under `lol.dyn.riotcdn.net`.
- Data Dragon also includes short written tips against each champion, for example "When Darius's axe grab is on cooldown, he is vulnerable to harassment attacks." — [Darius data](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/champion/Darius.json)

**Permission**
- "Only the following Riot IP assets may be used": the press kit and "Game-Specific static data". — [Riot LoL docs](https://developer.riotgames.com/docs/lol). The general policy names "Data Dragon" and the press kit. — [General policies](https://developer.riotgames.com/policies/general)
- The fan-project policy (August 2018) gives a limited, revocable licence for free community projects, but adds: "We prohibit the use of our IP in games and apps", unless there is a licence or a valid API key with full policy compliance. — [Legal Jibber Jabber](https://www.riotgames.com/en/legal)

### Inferences
- Ability videos are **not clearly permitted**: they are outside the named asset list. Ask Riot before using them, and do not bundle them. One champion's five clips could total roughly 5 to 20 MB, too heavy to load automatically on a slow connection.
- Safe option: official icons plus your own simple drawn animation. Vector shapes weigh a few KB, do not go stale with visuals, and can show *the counter*, which Riot's clips do not. They show the ability being used.
- A pictogram pattern that fits the evidence, in three frames: **threat** (enemy icon with key letter), **response** (an arrow or your own ability icon), **window** (what you may do now). Example for Darius: E icon, "used" mark, sword icon with the word "Trade".
- Loop for 2 to 4 seconds, start on hover or selection, and hold a static last frame that makes sense alone. The mixed evidence on animation means the still image must work first. The duration is a design estimate.
- Data Dragon's enemy tips are a free source of short text, but check them: they may be old.

### Gaps
- No Riot statement found that permits or forbids linking to the ability videos.
- Video length and resolution were not checked, to avoid downloading them.
- No study found that tests pictograms for teaching MOBA counters.
