# What League laners need, by rank and game moment

Researched 23 December 2026, patch 26.24 (Riot's data files and some sites call the same patch 16.24; it is current, not old).

**Evidence labels.** [DATA] = measured from match data or read from game data. [STUDY] = academic. [OPINION] = coach, guide or one-trick advice. [OLD] = written for an earlier season or undated. Many coaching pages are small commercial sites, some openly or probably AI-assisted; agreement between them is weak evidence. Most page contents were read through a summarising fetch tool, so check exact wording before quoting anyone.

**Rank bands.** Low = Iron to Silver. Mid = Gold to Emerald.

## 1. What do players need at each moment, and how does it change by rank?

### Takeaway
Most useful lane answers are fixed facts about two champions, so they can be shown before the game starts: the one enemy ability to respect, when to fight, and what to buy first. Low ranks need one instruction in plain words; mid ranks can use timing (cooldowns, wave state, the spike that flips the lane). The rank split is mostly inference: no source measured which questions each rank asks.

### Cited Findings

**Champion select and loading screen**
- [OPINION] A widely shared r/summonerschool post argues that fundamentals beat counter-picking in low elo: pick what you are comfortable with. Seen only as a search extract; the page would not load — [Reddit mirror](https://lr.eu.psf.lt/r/summonerschool/comments/1c2ik7b/how_i_climbed_out_of_low_elo_using_only)
- [STUDY] A deep neural network can predict ranked results from each player's experience on the chosen champion, which fits "comfort matters" — [Do et al., arXiv 2108.02799](https://arxiv.org/pdf/2108.02799)
- [DATA] All three example matchups are close at Emerald+: Aatrox wins 49.33% into Darius (5,037 games) — [Matchup Coach](https://matchupcoach.gg/matchup/top/aatrox-vs-darius/); 50.77% into Kennen (979 games, small sample) — [Matchup Coach](https://matchupcoach.gg/matchup/top/aatrox-vs-kennen/), with a separate Lolalytics page showing 49.43% — [Lolalytics](https://lolalytics.com/lol/aatrox/vs/kennen/build/?vslane=top); 51.3% into Yone (3,152 games, patch 16.24) — [ChampionCounter](https://www.championcounter.com/aatrox/vs/yone), with an earlier sample giving Yone 51.03% (6,275 games, July 2026) — [Matchup Coach](https://matchupcoach.gg/matchup/top/yone-vs-aatrox/)

**Levels 1 to 3**
- [DATA] First wave spawns at 0:30, then every 30 s until 14:00. The first cannon is in wave 3 (spawns 1:30), then every third wave until 14:00 — [League Wiki, Minion](https://wiki.leagueoflegends.com/en-us/Minion_(League_of_Legends)). Any guide that says 1:05 for the first wave predates the 2026 season change — [Riot 2026 gameplay preview](https://www.leagueoflegends.com/news/dev/dev-2026-season-one-gameplay-preview/)
- Solo-lane level 2 takes 7 minions: the first wave plus one melee from the second [OLD, undated] — [Mobalytics](https://mobalytics.gg/lol/guides/5-tips-to-have-a-strong-early-game). A 2026 guide gives the same count — [BoostRoom](https://boostroom.com/blog/laning-phase-guide-trading-patterns-level-spikes-and-recall-timings)
- Exception: in February 2026 a trick was reported that gets a top laner level 2 on the first wave by taking a minion mid first. I did not check whether it still works — [Sheep Esports](https://www.sheepesports.com/articles/new-level-two-first-wave-strategy-gives-top-lane-instant-priority/en)
- [OPINION] Whoever clears the first wave faster usually gets level 2 first and earns one aggressive trade; whoever loses the race should step back — [MetaBot trading guide](https://metabot.gg/en/league/guides/laning-phase-trading-fundamentals)
- [OPINION] Do not start a fight inside the enemy wave: about six minions join in. The same page claims minion aggro causes a large share of early deaths below Gold, without data — [MetaBot trading guide](https://metabot.gg/en/league/guides/laning-phase-trading-fundamentals)
- [OPINION] Track one enemy ability per game and start trades only while it is down — [MID.GG trading guide](https://mid.gg/guides/trading-in-lane)

**Level 6 and first item**
- [OPINION] Guides call levels 2, 3 and 6 the main lane spikes — [BoostRoom](https://boostroom.com/blog/laning-phase-guide-trading-patterns-level-spikes-and-recall-timings)
- [OPINION] The favoured side can flip at a known point: Darius is favoured levels 1 to 6, Aatrox from first item — [Matchup Coach](https://matchupcoach.gg/matchup/top/aatrox-vs-darius/)

**Recalls**
- [OPINION] Default: crash the wave into the enemy tower, recall while it dies, return for the next wave. Low health overrides the rule — [MID.GG recall guide](https://mid.gg/guides/recall-timing)

**End of lane**
- [DATA] Side-lane kills between 8:00 and 16:00 are followed by a plate, tower or objective within a minute 67% of the time in Iron and 73% in Challenger. Low ranks convert less often, but the gap is modest and per-rank samples are small — [EloAscend](https://www.eloascend.com/blog/lol-cs-per-minute-by-rank)
- [DATA] In the Aatrox-Yone matchup, one side wins 31.8% of games when 1,000+ gold behind at 15 minutes and 63.6% when ahead (presented as Yone's; the page is slightly ambiguous) — [ChampionCounter](https://www.championcounter.com/aatrox/vs/yone)

### Inferences

**Need-state table.** The questions are my synthesis from the advice above, not survey results. "Before?" = can it be known before the game starts.

| Moment | Question in the player's head | Smallest useful answer | Before? | Low (Iron-Silver) | Mid (Gold-Emerald) |
|---|---|---|---|---|---|
| Champion select | Is this pick bad for me? | Even / hard / easy, one word | Yes, once both picks show | Reassure: most matchups are near 50% | Also show who wins early vs late |
| Champion select | Which runes and summoners? | One page, already set | Yes | Do it for them | One alternative, with a reason |
| Loading screen | What does this champion do to me? | One enemy ability, and the response | Yes | One ability only, no jargon | Add its cooldown at rank 1 |
| Loading screen | Do I fight or farm early? | "Farm until X" or "Fight at X" | Yes | One phrase | Favoured side at 1-3, 6, first item |
| Shop, 0:00 | What do I start with? | Starting item + potion | Yes | One choice | Swap rule, such as Shield into poke |
| Level 1 | Can I walk up? | Yes / no | Yes | Yes / no | Whether to contest the push |
| Level 2 | Who gets it first? | "7th minion = level 2" | The rule yes, the race no | The rule itself | Assumed known; use it to plan the push |
| Levels 1-3 | When do I trade? | "When they miss or use X, go" | The trigger yes, the moment no | One trigger | Trigger plus how long the window lasts |
| Mid-trade | When do I stop? | A visible limit: "3 stacks: leave" | Yes | A number to look at | Same, plus the reset time |
| Level 6 | Who wins the all-in? | "You" / "them" / "even", plus the ult to respect | Yes, as a default | One word + one warning | The condition, such as "only if E is down" |
| First recall | Can I go now? | "Wave crashed + enough for X" | The rule and price yes; wave and gold no | Item and its price | Two price points, with the wave rule |
| First recall | What do I buy? | One component, one fallback | Yes | Exact item + "if short, buy this" | Armour/MR/anti-heal swap |
| Later recalls | What was I building? | Next item only, with parts left | Path yes; owned parts no | Next item | Next item + one situational swap |
| Losing lane | What do I do now? | "Stop trading, take safe CS until X" | Yes | One rule | The point where the lane flips back |
| Lane ending | I won a trade or a kill, now what? | "Hit tower, or crash and recall" | Yes | One rule | Plates vs clean recall |

- Roughly two thirds of these answers are fully fixed once both champions are known. What needs live state: wave position, current gold, cooldown status, and who reached level 2.
- Showing "even" honestly matters: labels such as "hard counter" would overstate gaps of 1 to 2 points.
- Policy risk for live prompts: Riot reviews whether an app dictates player decisions — [Riot developer docs](https://developer.riotgames.com/docs/lol); Overwolf's summary says League apps may not alert players when a power spike hits — [Overwolf compliance guide](https://dev.overwolf.com/ow-native/guides/game-compliance/riot-games). Fixed facts shown before the game are the safer form.

### Gaps
- No survey or dataset found that ranks what Iron-Silver or Gold-Emerald players ask. Reddit was largely unreachable, so there are no player quotes here.
- No measurement found of how long players look at loading-screen information.
- XP needed for level 3 was not confirmed for 2026.

## 2. What are the biggest mistakes per rank band, with numbers?

### Takeaway
Farm separates the bands more clearly than deaths do: laners have about 59 to 65 CS at 10 minutes in Iron-Silver and 66 to 71 in Gold-Emerald, while deaths per game are almost flat (about 6.5 to 7). Claims about recall timing, trading into cooldowns and item errors are coach opinion; I found no per-rank measurement.

### Cited Findings

**CS for laners** [DATA], medians, 1,010 games, Brazil, patch 26.23 — [EloAscend](https://www.eloascend.com/blog/lol-cs-per-minute-by-rank)

| Rank | Games | CS/min | CS at 10 | CS at 15 |
|---|---|---|---|---|
| Iron | 50 | 5.6 | 59 | 90 |
| Bronze | 37 | 5.9 | 59 | 90 |
| Silver | 35 | 6.1 | 65 | 98 |
| Gold | 36 | 6.5 | 66 | 102 |
| Platinum | 35 | 6.8 | 71 | 107 |
| Emerald | 37 | 7.1 | 71 | 110 |
| Challenger | 399 | 7.7 | 76 | 118 |

- Samples are only 35 to 50 games per rank below Master; the source says to treat gaps under 0.2 CS/min as ties.
- [DATA] A larger sample shows the same slope (20,793 games, 15 regions, patches 26.20-26.21; includes supports, so lower): Iron 4.91, Bronze 5.11, Silver 5.38, Gold 5.57, Platinum 5.73, Emerald 5.88 — [SenseOS](https://senseos.gg/guides/league-of-legends/cs-kda-and-game-length-by-rank/)
- [DATA] Top lane only, medians, Japan, patch 26.20: Iron 5.92, Bronze 6.24, Silver 6.60, Gold 7.08, Platinum 7.06, Emerald 7.07. Top-lane farm flattens from Gold up in this sample — [lol2llm](https://lol2llm.com/en/guides/target-stats-by-rank)
- [DATA] One CS is worth about 19 gold early; an extra 1 CS/min over 25 minutes is at least 480 gold — [EloAscend](https://www.eloascend.com/blog/lol-cs-per-minute-by-rank)
- [DATA] Winners out-farm losers more in mid ranks (Emerald 7.4 vs 6.9) than in Iron (5.7 vs 5.6). A link, not proof of cause — [EloAscend](https://www.eloascend.com/blog/lol-cs-per-minute-by-rank)

**Deaths**
- [DATA] Average per player per game: Iron 6.84, Silver 6.83, Gold 6.83, Emerald 6.53, Challenger 5.74 — [SenseOS](https://senseos.gg/guides/league-of-legends/cs-kda-and-game-length-by-rank/)
- [DATA] Medians agree: 7 from Iron to Emerald, 6 from Diamond up — [EloAscend](https://www.eloascend.com/blog/lol-cs-per-minute-by-rank). Japan's medians are lower (5 to 7 for top) with no clear trend by rank — [lol2llm](https://lol2llm.com/en/guides/target-stats-by-rank)
- [DATA] The cost of a death rises: late solo deaths are followed by an enemy objective within a minute 41% of the time in Iron and 56% in Challenger — [EloAscend](https://www.eloascend.com/blog/lol-cs-per-minute-by-rank)
- [OPINION] Rule of thumb: two or more deaths in the first 8 minutes means wave control and matchup knowledge need work — [lol2llm](https://lol2llm.com/en/guides/target-stats-by-rank)

**Trading, recall and waves** (all opinion)
- Low elo: trades at random and takes more damage than dealt — [League Coach Merch](https://www.leaguecoachmerch.com/league-coaching-for-low-elo/)
- Low elo: starts an all-in while their own key ability is down — [BuyBoosting](https://buyboosting.com/blog/low-elo-mistakes-costing-you-wins-league-of-legends/)
- Bronze: poor wave management and random recalls — [Sulfur, top lane fundamentals](https://sulfurgame.com/top-lane-fundamentals-lol)
- Silver to Emerald: pushing every wave without a plan, and recalling while the wave pushes toward you. Gold-Platinum: one guide calls recalling on a badly placed wave the most common macro mistake. Both were seen as search extracts from this group: [Loltheory](https://blog.loltheory.gg/wave-management-league-of-legends/), [LoL Coaching](https://lol-coaching.net/blog/league-of-legends-wave-management)
- General: backing only when low, backing without enough gold for a real purchase, and sitting on gold — [MetaBot recall guide](https://metabot.gg/en/league/guides/when-to-recall-back-timing-economy)

### Inferences
- **Low band, in order:** missed CS, trading without a reason, recalling when forced rather than when ready. The lever is simple triggers.
- **Mid band, in order:** wave state at recall, using the window after an enemy cooldown, and adapting items. The lever is timing. Champion facts are likelier to be known already, but unusual matchups still need them.
- "You die too much" is not a rank-specific message. "Do not lose the wave" is better supported.
- The gap between Silver and Emerald at 10 minutes is only 6 CS, about one wave. Avoid implying that mid ranks farm far better.

### Gaps
- No per-rank data found for deaths before 10 minutes, first recall time, gold at first recall, cooldown discipline or item mistakes.
- No Skill Capped material was retrievable.
- A relevant paper on how ranked tiers affect prediction models was blocked — [ScienceDirect](https://www.sciencedirect.com/science/article/abs/pii/S1875952126000108)

## 3. Concrete cases: Aatrox into Darius, Kennen and Yone

### Takeaway
Each matchup reduces to one ability and one trigger. Darius: miss the pull, punish; never reach 5 bleeds. Kennen: do not half-trade; go all in only when his E is down. Yone: make him use E first, then fight.

### Cited Findings

**Aatrox's own tools** [DATA], last changed 26.19 — [League Wiki, Aatrox](https://wiki.leagueoflegends.com/en-us/Aatrox)
- Q: 14 s cooldown at rank 1, three casts, 0.6 s cast time, 1 s between casts, up to 4 s to recast. Q1 reaches 625, Q2 475, Q3 is a circle of radius 300 centred 200 ahead. The far edge (centre for Q3) is the sweet spot.
- W: 18 s cooldown at rank 1, range 825, pulls back after 1.5 s. E: 9 s at rank 1, dash 75 to 300. R: 120 s at rank 1, lasts 10 s.

**Darius** [DATA], changed in 26.24 (bleed bonus-AD ratio cut from 30% to 25%) — [League Wiki, Darius](https://wiki.leagueoflegends.com/en-us/Darius)
- Passive: up to 5 bleed stacks, 5 s each, refreshed on each hit. At 5 he gains 30 to 230 AD for 5 s and then applies full stacks at once.
- Q: 9 s at rank 1, 0.75 s wind-up. Outer radius 460, inner 240. The inner part deals 35% of the blade's damage. He heals 17% to 51% of missing health depending on targets hit.
- E: 26 s at rank 1 (16 s at rank 5), pull range 535, 0.25 s cast.
- R: 125 true damage at rank 1, up to double at 5 stacks.

Advice:
- [OPINION, one-trick's sheet, 26.24] Dodge the pull and you win the matchup; land Q3; be aggressive after level 3; never let the bleed reach five. Rated hard before and after 6 — [MOBA Trainer](https://www.mobatrainer.com/lol/champions/aatrox/matchup-aatrox-vs-darius-tips)
- [OPINION, 26.15] Side-step the outer Q edge, do not melee-trade at levels 1-3, fight after 6 with R, avoid being pulled into his wave. Aatrox is favoured from first item — [Matchup Coach](https://matchupcoach.gg/matchup/top/aatrox-vs-darius/)
- **Conflict:** one source says be aggressive after level 3, the other says wait for level 6. Both agree on avoiding levels 1-2, dodging E and denying 5 stacks.
- [OPINION] Walk into the Q handle so he takes no heal from it — seen as a search extract from Darius counter guides such as [Boosting Market](https://boostingmarket.com/blogs/lol-how-to-counter-darius/). The wiki's damage numbers support this.
- [OPINION, OLD 15.22] Do not fight in a large wave; avoid early melee fights — [TurboSmurfs](https://turbosmurfs.gg/article/how-to-counter-darius)

**Kennen** [DATA], last changed 26.24 — [League Wiki, Kennen](https://wiki.leagueoflegends.com/en-us/Kennen)
- Passive: 3 marks stun for 1.25 s (0.5 s if stunned again within 6 s). Marks last 6 s.
- Q: range 1050, 7 s at rank 1. W: radius 775, 13 s at rank 1. E: 2 s of speed, 10 s at rank 1. R: radius 550, lasts 3 s, 120 s cooldown.

Advice:
- [OPINION, one-trick's sheet, 26.24] Side-step every Q; commit to a full all-in or sit back and farm; force his escape before you commit — [MOBA Trainer](https://www.mobatrainer.com/lol/champions/aatrox/matchup-aatrox-vs-kennen-tips)
- [OPINION, 26.15] All-in when E is down, burst before the stun. Kennen favoured at 1-2 and 4 through first item, one narrow window at 3, even at two items. Start Doran's Shield; first back toward Hexdrinker — [Matchup Coach](https://matchupcoach.gg/matchup/top/aatrox-vs-kennen/)
- [OPINION, AI-generated page, December 2025] Trade when he uses Q on a minion; leave when marks build up; avoid large waves once he has R — [LaneDiff](https://lanediff.gg/matchups/aatrox-vs-kennen-top)

**Yone** [DATA], last changed 26.21 — [League Wiki, Yone](https://wiki.leagueoflegends.com/en-us/Yone)
- Q: two hits charge a third that dashes and knocks up for 0.75 s; the charge lasts 6 s. W: 14 s early, shield for 1.5 s, doubled on hitting a champion.
- E: 22 s at rank 1, 5 s in spirit form, then he returns to his body and repeats 25% of the damage dealt. R: range 1000, 0.75 s cast, 120 s.

Advice:
- [OPINION, one-trick's sheet, 26.24] Bait E first: it is his engage and his escape. Short trades once the W shield is spent. Never all-in while E is up. Rated medium, even — [MOBA Trainer](https://www.mobatrainer.com/lol/champions/aatrox/matchup-aatrox-vs-yone-tips)
- [OPINION, 16.24] Punish him right after E snaps him back; side-step the charged third Q. Aatrox averages +287 gold at 15 [DATA] — [ChampionCounter](https://www.championcounter.com/aatrox/vs/yone)
- [OPINION, 26.15] Aatrox favoured at 2, Yone at 3, even at 4-6, Yone from first item — [Matchup Coach](https://matchupcoach.gg/matchup/top/yone-vs-aatrox/). This sits awkwardly with the +287 gold figure above.

### Inferences

**Reduced to "when X, do Y"** (my wording, built from the facts above)

| Enemy | One line for low ranks | Added detail for mid ranks |
|---|---|---|
| Darius | **He misses E: go in. 3 bleeds on you: walk away.** | E is down for 26 s at rank 1. Bleeds drop 5 s after his last hit. |
| Darius Q | **He lifts his axe: step into him, or fully out.** | You have 0.75 s. Close range takes 35% damage. |
| Darius, level 6 | **Do not fight with 5 bleeds.** | His ult deals up to double damage at 5 stacks. |
| Kennen | **Farm until he uses E. Then all in.** | E is down for about 10 s early. Do not start with your own E. |
| Kennen marks | **2 marks on you: back off.** | Marks fade after 6 s without a hit. |
| Kennen Q | **Stand behind minions.** | He Qs a minion: 7 s window. |
| Yone | **He uses E: back off. He snaps back: go in.** | Spirit form lasts 5 s, then E is down for the rest of 22 s. |
| Yone Q3 | **Blade charged: stand to the side.** | The charge lasts 6 s, so waiting it out works. |

- "3 bleeds" is a design choice that leaves a margin; sources only say to avoid 5.
- "Stand behind minions" assumes Kennen's Q stops on the first target hit; I did not confirm that on the wiki this session.
- Aatrox's Q1 (625) reaches past Darius's pull (535), so Q1 at maximum range is a low-risk poke. This compares listed ranges only; hitbox measurement can shift it, so test it in game.
- Darius's E usually stays at rank 1 through most of lane, because other abilities are levelled first, so "26 s" is a stable number to print. The levelling order was not checked.
- A reusable card fits all three: **the ability to respect, the trigger to go, the limit to leave, who wins at 6.** All four are known before the game starts.

### Gaps
- MOBA Trainer and Matchup Coach name no accountable author. No high-elo Aatrox player's own guide could be read: the main MOBAFIRE guide (patch 26.4) was blocked — [MOBAFIRE](https://www.mobafire.com/league-of-legends/build/26-4-fundamentals-of-aatrox-season-16-guide-632525)
- No data shows win rate after a specific behaviour, such as dodging the pull.
- All matchup win rates are Emerald+; none were found for Iron-Silver, where results may differ.

## 4. How do players think about gold at recall?

### Takeaway
Advice converges on "recall when the wave is crashed and the gold buys a component", not on one gold number. For an AD bruiser the useful price points are 350, 1,050 to 1,200 and, for defence, 800 to 1,300.

### Cited Findings

**Prices on 16.24** [DATA] — [Riot Data Dragon item file](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/item.json)

| Use | Items and total price |
|---|---|
| Start | Doran's Blade 450, Doran's Shield 450, Doran's Helm 450, Doran's Ring 400, Health Potion 50 |
| Small buys | Control Ward 75, Refillable Potion 150, Boots 300, Cloth Armor 300, Long Sword 350, Ruby Crystal 400, Null-Magic Mantle 400 |
| AD components | Pickaxe 875, Serrated Dirk 1,000, Caulfield's Warhammer 1,050, Phage 1,100, Tiamat 1,200, B. F. Sword 1,300 |
| Defence and anti-heal | Executioner's Calling 800, Bramble Vest 800, Chain Vest 800, Negatron Cloak 850, Hexdrinker 1,300 |
| AP components | Amplifying Tome 400, Hextech Alternator 1,100, Lost Chapter 1,200 |
| Boots | Ionian 900, Swiftness 1,000, Plated Steelcaps 1,200, Mercury's Treads 1,250 |
| Full items | Eclipse 2,900, Black Cleaver 3,000, Sundered Sky 3,100 |

- Parts: Warhammer = Long Sword + Long Sword + Glowing Mote (250). Hexdrinker = Long Sword + Long Sword + Null-Magic Mantle. Eclipse = Warhammer + Pickaxe + Long Sword (same file).
- [OPINION] Breakpoints named by one guide: a sword plus boots at about 650 to 700, first completed component at about 800 to 1,300 — [MetaBot recall guide](https://metabot.gg/en/league/guides/when-to-recall-back-timing-economy)
- [OPINION] Follow the build, not a full gold bar. Check the shop before recalling; if slightly short, farm and crash one more wave — [MID.GG](https://mid.gg/guides/recall-timing)
- [OPINION] "Shopping without a purchase plan" is listed among common recall mistakes — [MID.GG](https://mid.gg/guides/recall-timing)
- [OLD, date and method unverified, seen only as a search extract] Average total gold at first back, including the starting 500: about 1,400 for top laners — appears to come from [Back Timers and Power Spikes, Medium](https://medium.com/@locarys/back-timers-and-power-spikes-df9cf7a75bd1). Do not use as a current benchmark.
- [DATA] Wave value before 14:00 is about 102 gold (3 melee at 20, 3 casters at 14); a cannon adds about 50 — [League Wiki, Minion](https://wiki.leagueoflegends.com/en-us/Minion_(League_of_Legends))
- Matchup-specific first buys [OPINION]: Executioner's Calling (800) into Darius — [Matchup Coach](https://matchupcoach.gg/matchup/top/aatrox-vs-darius/); Hexdrinker or its parts into Kennen — [Matchup Coach](https://matchupcoach.gg/matchup/top/aatrox-vs-kennen/)

### Inferences
- The first six waves hold about 712 gold from minions if nothing is missed (4 x 102 + 2 x 152), before passive gold and kills. A first back around a 1,050 to 1,100 component is therefore plausible but tight for a player missing CS. The fallback buy matters most in low ranks.
- The smallest useful format is a ladder: **"1,050 Warhammer. Short? 350 Long Sword."** Every fallback should be a part of the target, so no gold is wasted.
- Being 100 gold short is about one wave: "one more wave" is a simple, correct answer.
- Low ranks need the item's name, icon and price. Mid ranks also need the swap rule (armour, magic resist, anti-heal).
- Forgetting the build path is best answered by showing only the next item and its parts, not the full six-item build.

### Gaps
- No measured distribution of gold at first recall by rank was found.
- No study or poll found on how often players forget build paths. The need is plausible, not proven.
- Prices come from the live file; whether every listed item suits current Aatrox builds was not checked.

## 5. What do players not read or not use in guides?

### Takeaway
Direct evidence is thin, but the available studies point one way: short, conclusion-first advice works better than explanation, and stats that assume prior knowledge lose new players. I found no data on which guide sections are skipped.

### Cited Findings
- [STUDY] LeagueBot, a voice assistant tested with 33 novice League players: vague coaching-style guidance confused pilot users, so prompts were changed to put one main recommendation first. Players still found long explanations a problem during play. Suggested design: short answers in tense moments, detail in calm ones — [AI-written review of the paper](https://www.themoonlight.io/en/review/leaguebot-a-voice-llm-companion-of-cognitive-and-emotional-support-for-novice-players-in-competitive-games); [paper](https://arxiv.org/pdf/2602.01213) (not read directly)
- [STUDY] In the same work the assistant lowered cognitive challenge (4.58 vs 5.26, p = .002) but did not change win rate or KDA — [review](https://www.themoonlight.io/en/review/leaguebot-a-voice-llm-companion-of-cognitive-and-emotional-support-for-novice-players-in-competitive-games)
- [STUDY] A 2025 study of live companion tools (Mobalytics for League, a tracker for Valorant) rated them high for clarity, information and trust, but lower for helping decisions. Comments said the information may be unclear to new players because it assumes prior knowledge. Read from search extracts; the full text was blocked — [Wang, Dormann, Wallner, ACM](https://dl.acm.org/doi/10.1145/3723498.3723801)
- [OPINION] A Mobalytics review found it overwhelming for new players yet not relevant enough for experienced ones — [Position Is Everything](https://www.positioniseverything.net/mobalytics-launches-updated-gaming-companion-for-league-of-legends/)

### Inferences
- The gap in existing tools is decisions, not data. "49.3% win rate" tells a player nothing to do; "he misses E: go in" does.
- Lead with the instruction and hide the reason one step away. Loading screen and death or recall time are the calm moments for detail.
- Likely low value at a glance for low ranks: win-rate decimals, sample sizes, full six-item builds, long matchup essays, tier lists. This is judgement, not a finding.
- One card cannot serve both bands well: low ranks need fewer words, mid ranks need numbers such as cooldowns.
- Do not promise climbing. The one controlled study found less mental load, not more wins.

### Gaps
- No analytics or survey found on what players skip in guides.
- LeagueBot tested novices (below level 30 or under 20 ranked games), not typical Iron-Silver ranked players.
- Both academic sources need a direct read before being quoted.
