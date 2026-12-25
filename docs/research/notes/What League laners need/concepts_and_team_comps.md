# Concepts new and low-rank players misread, and team composition as a simple choice

Written 23 Dec 2026. Naming: stats sites call the current patch 16.24, Riot's own notes use 26.x for the same season (26.24).
Labels: **[DATA]** measured; **[RIOT]** Riot statement; **[OPINION]** guide, coach or journalist; **[OLD]** before 2025.
Pages were read through an extraction tool, so re-check any quotation against the page before publishing it. Reddit, Riot's 2018 onboarding post and several other pages could not be opened; anything known only from a search excerpt is marked *(excerpt only)*.

## 1. Which terms confuse new and low-rank players, and what is the evidence?

### Takeaway
There is good evidence that new players are overloaded and that League leaves much unexplained, but I found no study measuring which terms they fail to understand. The best-documented single confusion is AD/AP versus physical/magic damage; for peel, engage, frontline, scaling, win condition and tenacity the evidence is only that many explainers exist.

### Cited Findings

**General overload**
- [RIOT] [OLD, 2018] Riot said it is a mistake to bury new players under too many facts and features before they decide whether to invest in the game *(excerpt only)* — [Riot, /dev: New Player Experience](https://nexus.leagueoflegends.com/en-au/2018/05/dev-new-player-experience)
- [RIOT] [OLD, Sept 2024] "Shopping can be intimidating for newer players, and pretty nuanced even for veterans of the game." — [Riot, Patch 14.19 notes](https://www.leagueoflegends.com/en-us/news/game-updates/patch-14-19-notes/)
- [RIOT] [OLD, 2014] The new-player recommended items page removed trinkets and support items, because vision and map control matter less to a novice *(excerpt only)* — [Riot, Intro Bots, archived](https://archive.runeterra.net/na/riot-official/EJOsnYEO)
- [DATA, Riot internal, no figures published] Playing more Co-op vs. AI games before PvP did not improve a new player's chance of winning *(excerpt only)* — [Riot, /dev: Leveling Up Bots](https://www.leagueoflegends.com/en-gb/news/dev/dev-leveling-up-bots/)
- [STUDY] [OLD] A Utrecht master's thesis compared the tutorial with a skill model built from veteran players' input and found a gap between what new players are expected to know and what the tutorial teaches *(excerpt only)* — [Utrecht University](https://studenttheses.uu.nl/handle/20.500.12932/44258)
- [OPINION, 30 Nov 2026] Beginners must learn last hitting, waves, vision, items, runes and map awareness at once. Bots teach mechanics but not why a wave is frozen or when to give up an objective. The article leans on Reddit threads, cited second-hand — [EarlyGame](https://earlygame.com/news/lol/is-league-becoming-too-difficult-for-new-players-to-get-into)
- [OPINION] [OLD, 2016] New players often cannot tell what killed them, or why it did so much damage — [PC Gamer](https://www.pcgamer.com/addressing-league-of-legends-tutorial-problem/)
- [OPINION] [OLD, 2011] A first-time player wanted more guidance on the item shop, and noted that hard counters are invisible until you die to one — [Game Developer](https://www.gamedeveloper.com/design/league-of-legends-a-first-timer-s-look)

**Specific terms**
- **AD/AP versus damage type.** The wiki warns that some players treat magic damage, ability damage and AP as the same thing, and that prominent streamers do too *(excerpt only)* — [LoL Wiki, Champion statistics](https://wiki.leagueoflegends.com/en-us/Champion_statistics)
- A guide updated 27 Nov 2026 corrects these beliefs [OPINION]: buying AP turns basic attacks magic; AD/AP labels always match damage type; armor helps against true damage; building both resists is a safe default; anti-heal is a kind of resistance — [MetaBot](https://metabot.gg/en/league/guides/ad-vs-ap-damage-types)
- **Armor.** Each point adds 1% effective health against physical damage, with no diminishing returns on effective health (60 armor and 1,000 health = 1,600 physical damage to kill). The displayed reduction grows more slowly, which makes the stat easy to misread — [LoL Wiki, Armor](https://wiki.leagueoflegends.com/en-us/Armor)
- **Penetration.** Lethality is a flat amount and is better against low armor; percent penetration is better against high armor. 40% penetration removes 80 of 200 armor but only 20 of 50 — [LoL Wiki, Armor penetration](https://wiki.leagueoflegends.com/en-us/Armor_penetration)
- **Anti-heal.** It cuts healing and regeneration by 40%, does not stack, and does not affect shields. It does little against out-of-combat healing (Garen, Tahm Kench, Warmog's) — [LoL Wiki, Grievous Wounds](https://wiki.leagueoflegends.com/en-us/Grievous_Wounds)
- [RIOT] [OLD, 2022] Riot addressed the expectation that anti-heal should win the matchup: buying it should not mean you beat a healer who is ahead — [Riot, Quick Gameplay Thoughts 7/29](https://www.leagueoflegends.com/en-us/news/dev/quick-gameplay-thoughts-7-29/)
- **Tenacity.** It shortens most disables but not knock-ups or displacements, drowsy, nearsight, stasis or suppression. Mercury's Treads give 30% — [LoL Wiki, Tenacity, last edited May 2026](https://wiki.leagueoflegends.com/en-us/Tenacity)
- **Peel.** Guides define it as protecting a teammate from the enemy — [Tracker.gg](https://tracker.gg/lol/articles/what-is-peeling-in-league-of-legends) *(excerpt only)*
- **Engage.** A guide describes a standard teamfight team as needing a way to start, damage, and protection — [Hotspawn](https://www.hotspawn.com/guides/how-to-team-fight-in-league-of-legends/) *(excerpt only)*
- **Waves.** Coaches say lower-rank players commonly mismanage waves [OPINION] — [Mobalytics](https://mobalytics.gg/blog/wave-management/) *(excerpt only)*. Pushing a wave and then standing in lane gains nothing [OPINION] — [LoLTheory](https://blog.loltheory.gg/wave-management-league-of-legends/) *(excerpt only)*

### Inferences

Concept table. The plain wording and the decisions are my synthesis from the mechanics above and in section 4, not tested copy.

| Term | Say this instead | Decision it should drive |
|---|---|---|
| AD / AP | "Your champion gets stronger from *this* item colour" | Which half of the shop to ignore. Never ask the player to choose |
| Physical / magic damage | "Most of their damage is physical" (keep the game's colour and icon) | Armor or magic resist, only if buying defence |
| Armor | "Take less from physical attackers: Zed, Jinx" | Boots or a defensive item. Name the enemies |
| Magic resist | "Take less from magic attackers: Ahri, Lux" | Same |
| True damage | "Armor does not stop this. Health does" | Do not answer it with resistances |
| Lethality (flat pen) | "Hits fragile targets harder" | Usually already in an assassin's normal build; no separate advice |
| Percent pen | "They are buying armor. This cuts through it" | Later damage item, once enemies have bought the resistance |
| Anti-heal | "They heal a lot in fights. This cuts it by 40%" | Cheap 800-gold part, only if a teammate has none and you can hit the healer |
| Tenacity | "Stuns on you end sooner" | Boots choice. Do not promise it against knock-ups |
| Frontline | "Someone tough who can stand in front" | Last-pick tiebreak between champions the player already knows |
| Engage | "Someone who can start the fight" | Same. In game: "wait for Leona to go in" |
| Peel | "Stay near Jinx and stop whoever jumps on her" | Positioning, not a pick |
| Scaling | "You get stronger later" / "You are strongest now" | Avoid even fights early, or fight before they catch up |
| Win condition | "Your best chance: keep Jinx alive" | One sentence naming one ally or one action |
| Freeze | "Keep the minions near your tower" | When ahead, or when a gank is likely |
| Slow push / crash | "Push the minions into their tower, *then* go home" | When to recall or roam |

- Terms split into three groups. **Hide:** AD/AP scaling, lethality versus percent pen, stacking rules. **Translate:** armor, magic resist, anti-heal, tenacity, frontline, engage. **Turn into an action:** peel, scaling, win condition, wave states.
- Naming the enemy champion probably beats naming the stat. The player can see Ahri; "AP-heavy" needs two lookups.

### Gaps
- No survey or test of term comprehension by rank was found. Do not claim "most new players do not know X".
- Forum evidence is thin: Reddit was not reachable and searches surfaced no original beginner threads on these terms. No player quotes are given for that reason.
- I could not open the Utrecht thesis or Riot's 2018 post in full.

## 2. How does Riot simplify these choices now, what works, and what do players complain about?

### Takeaway
Riot's pattern is a default suggestion plus a short reason tied to a named enemy, with depth available elsewhere. Complaints focus on suggestions that lag patches, tooltips that hide numbers, and help that cannot be turned off. I found no published measurement of whether recommendations improve results.

### Cited Findings

**In-shop recommendations**
- [RIOT] [OLD, Sept 2020, still the basis of the design] The engine loads likely next items from what you own, then reads the enemy team's in-game stats (damage done, crowd control, healing, resistances and others) and marks items as good against particular enemies. Examples: an anti-armor item against an armor-stacking Malphite, a shield item against a bursty Akali. The final choice stays with the player — [Riot, Item Shop Update](https://www.leagueoflegends.com/en-us/news/dev/preseason-item-shop-update/)
- [RIOT] It uses high-level player data. At launch, staff entered builds by hand until enough data existed — [same post](https://www.leagueoflegends.com/en-us/news/dev/preseason-item-shop-update/)
- Today Recommended is the default shop tab and updates as you and your opponents buy. All Items opens with your champion's class filter, plus stat filters and a Popular view — [LoL Wiki, Shop](https://wiki.leagueoflegends.com/en-us/Shop)
- [OLD, Patch 14.19] Item Queue lets you pin a legendary item and see a gold progress bar. Trying to buy an item you cannot afford buys its parts. There is a reminder if you leave base without buying, and low-health potion highlighting below account level 11 — [Riot, 14.19 notes](https://www.leagueoflegends.com/en-us/news/game-updates/patch-14-19-notes/)

**Champion labels and champion select**
- The client's champion ratings cover damage, toughness, control, mobility and utility (1-3), basic attacks versus abilities, physical or magic damage, and difficulty (1-3). The wiki warns that its table does not always match the client, which still uses the older class system — [LoL Wiki, Ratings](https://wiki.leagueoflegends.com/en-us/List_of_champions/Ratings)
- An ability information window was added to champion select around June 2025 *(excerpt only)* — [bo3.gg](https://bo3.gg/lol/news/a-preview-of-abilities-will-appear-in-the-selection-of-champions)
- **Upcoming:** on 10 Dec 2026 Riot announced that enemy roles will be shown in the last 15 seconds of champion select from Patch 27.1 *(excerpt only)* — [EarlyGame](https://earlygame.com/news/lol/lol-patch-27-1-riot-will-reveal-enemy-roles-during-champion-select)

**What players complain about**
- **Stale suggestions** [OLD, Aug 2023]. Riot's Phreak said over half of Zeri players still built Trinity Force first on day one after a change and concluded "we know players don't read". Commenters replied that the shop still recommended it and that recommendations lag a patch. The lag claim comes from users and is unverified — [RiftFeed](https://riftfeed.gg/lol-patch-notes/lol-phreak-slams-community-about-not-reacting-to-patches)
- **Over-simplified tooltips** [OLD, early 2024]. Riot simplified item tooltips in 14.1, said it went too far, and partly reverted in 14.2 *(excerpt only)* — [ESTNN](https://estnn.com/lol-patch-14-2-item-changes). Players still complained that they could not see what an item granted. A Riot reply said it aims for a balance between new, returning and veteran players — [Dev Tracker](https://devtrackers.gg/leagueoflegends/p/e427bb1b-patch-14-2-reverted-riot-s-changes-to-simplify-tooltips-but-even-after-adding-some-of-them-back-in-it-still-is-disappointingly-useless-on-a-lot-of-items)
- **Help with no off switch** [OLD, Nov 2024]. A thread with over 3,500 upvotes criticised Item Queue for accidental part purchases, unclear behaviour and no disable option. A minority thought it useful for new players — [Mein-MMO](https://mein-mmo.de/en/new-feature-in-lol-aims-to-help-players-but-causes-frustration-especially-because-it-cannot-be-turned-off,1193478)
- **Help inside ranked** [June 2026]. Riot delayed last-hit indicators in ranked after backlash. They stay available, off by default, in Swiftplay, Co-op vs AI and normal draft — [PC Gamer](https://pcgamer.com/games/moba/riot-delays-last-hit-indicators-in-league-of-legends-ranked-mode-after-fan-response-we-want-to-get-more-data-and-feedback/). Riot says they helped new players improve at last hitting *(excerpt only)* — [Sheep Esports](https://www.sheepesports.com/articles/last-hit-assistance-hits-live-servers-in-26-5/en)

### Inferences
- "Good against Malphite" is the most reusable part: item, named enemy, no theory.
- Phreak's Zeri figure suggests players follow defaults and habit more than explanations. The default must therefore be right by itself; the reason is supporting text.
- Three safeguards follow from the complaints: show patch and data freshness, keep exact numbers one step away, and make every hint dismissible.
- Riot trains suggestions on strong players. Whether those builds suit low ranks is an open question, not a proven flaw.

### Gaps
- No Riot figures on use of recommended items by rank, or on resulting win rate.
- I found no champion recommendation feature in champion select. That is absence of evidence, not proof there is none.
- I found no documented tooltip overhaul for 2025-2026, and did not check the live client.

## 3. What actually matters about team composition at low and mid rank?

### Takeaway
Champion familiarity is the largest measured effect: roughly 8 to 13 points between a very new and an experienced pick. Most lane matchups shift the result by a few points or less, and team damage mix mattered only at extremes (under 20% or over 80% physical). All of this is correlational.

### Cited Findings

**Champion familiarity**
- [DATA] [OLD, Sept 2022; 1M+ solo queue games] Under 5k mastery points: 41.5% win rate. 500k+: 54.5%. Going from 2.5k to 7.5k gains almost 8 points; from 75k to 175k gains under one — [iTero, draft analysis](https://www.itero.gg/articles/draft-sq)
- [DATA] [OLD, Apr 2023, patch 13.7; just over 1M ranked games in NA/EUW/KR, around Gold] Under 10k mastery: about 44%. The 50% line is crossed near 12k. 50k-1M: 51.77%; over 1M: 51.73%. About 20% of players were under 10k — [iTero, mastery](https://www.itero.gg/articles/mastery-a-statistical-summary)
- An average game gives about 600 points — [same article](https://www.itero.gg/articles/mastery-a-statistical-summary)
- The effect is largest in jungle and smallest for bot-lane carries. K'Sante, Riven and Ivern suffer most when new — [same article](https://www.itero.gg/articles/mastery-a-statistical-summary)
- [DATA] [OLD, 2023] Qiyana mid is below 45% for newcomers and above 55% once mastered, while Malzahar first-timers lose only about 1% — [iTero, win rates](https://www.itero.gg/articles/how-useful-is-a-champions-win-rate)
- [STUDY] [OLD, 2020 season; 5,000 NA matches, Iron-Diamond] Models using only mastery and player-champion win rate predicted results with about 75% accuracy. The authors say champion skill matters regardless of team composition, but did not measure composition — [Do et al., FDG 2021](https://ar5iv.labs.arxiv.org/html/2108.02799)
- [STUDY] [OLD, 2023, NA] Players who spread games over more play styles had slightly lower solo queue win rates (coefficient -0.0096 over the full 0-1 scale, p<0.001) — [Play style flexibility study](https://ar5iv.labs.arxiv.org/html/2402.05865)

**Champion strength and matchups**
- [DATA] [OLD, 2022] Most champions sit between 46% and 54% — [iTero, draft analysis](https://www.itero.gg/articles/draft-sq)
- [DATA] [Current, 16.24, Bronze] Mel mid across 63 matchups: 42.16% (Fizz) to 60.16% (Miss Fortune), median 49.35%. After adjusting for champion strength, most differences were about -1 to +2 points, with extremes of -5.61 and +12.97. Median sample about 580 games, minimum 103 — [LoLalytics](https://lolalytics.com/lol/mel/counters/?tier=bronze)
- [OPINION from a stats site; millions of Platinum+ games] Lane matchup explains only a small part of performance, and most common team compositions win 45-55%. Its draft model has log loss about 0.68, against 0.693 for guessing — [League PhD](https://leaguephd.com/en/blog/about-us/)

**Team composition**
- [DATA] [OLD, 2022] Teams with 20-80% physical damage perform about average. Win rate drops outside that range, more for teams under 20% physical (nearly all magic) than over 80%. Exact values appear only in a chart — [iTero, draft analysis](https://www.itero.gg/articles/draft-sq)
- [DATA] [OLD, about 2016, professional play] Under 30% physical: 42.5% wins; 45-60%: 56.5%; over 60%: 48%. Over 75% magic: 40% *(excerpt only)* — [ESN](https://esn.gg/league-of-legends/distribution-of-damage-types)
- [DATA] [OLD, 2017] Area-damage teams had the highest win rate in Bronze, Silver and Gold, fading at higher rank. Figures only in charts — [Mobalytics via Red Bull](https://www.redbull.com/us-en/mobalytics-high-level-team-comp-analysis)
- [DATA] [Student project, undated, about 9,600 games] A model using champion names and class counts reached 55% accuracy against a 51% baseline. No significance tests — [Data analysis project](https://cram678.github.io/league-of-legends-data-analysis)

### Inferences

| Signal | Rough size | Confidence |
|---|---|---|
| Very new to the champion vs. familiar | 8-13 points | Medium: large samples, but old and confounded |
| Champion strength in the patch | Up to about ±4 points, usually less | Medium |
| Typical lane matchup | About 0-2 points after adjustment | Low-medium: read from one champion |
| Hard counter | About 5+ points | Low-medium: small samples exaggerate extremes |
| Team damage mix, 20-80% physical | About zero | Medium-low: 2022 |
| Team damage mix, extreme | Negative, size unknown | Low-medium |
| No tank, no engage | Unknown | No usable data found |

- The familiarity curve flattens fast. At about 600 points a game, 12k mastery is about 20 games, so advise "a champion you have played 20 or so times", not "your most-played champion at any cost".
- Counter-picking onto an unfamiliar champion is usually a bad trade: about 8 points lost to gain perhaps 2 to 5. Easy champions such as Malzahar are the exception.
- At 100 games, one standard error of a win rate is 5 points; at 580 games, about 2. Many displayed "counters" are noise, so do not show small-sample matchups as fact.
- The 75% accuracy result should not be read as "mastery decides 75% of games". Player-champion win rate also reflects general skill, and may include the predicted match itself. League PhD's near-random log loss shows how little draft alone predicts.

### Gaps
- No Iron-Silver comparison of mastery, counters and composition within one dataset.
- No reliable win-rate data for "no tank", "no engage" or "heavy crowd control" teams. Common advice on these is coaching opinion.
- No 2025-2026 replication of the mastery or damage-mix findings. Items and mastery have changed since.

## 4. What is the smallest set of comp signals that should change a pick or purchase, and when?

### Takeaway
Five signals are enough: enemy damage type, enemy in-fight healing, enemy stuns, enemies buying resistance, and your own team being nearly all one damage type. Most should change boots, a cheap part or a later item, not the first big item. Published item-timing rules are guide opinion, and I found no win-rate test of them.

### Cited Findings
- Damage taken is multiplied by 100 / (100 + armor) — [LoL Wiki, Armor](https://wiki.leagueoflegends.com/en-us/Armor)
- [OPINION, updated Nov 2026] Buy the resistance matching most of the enemy team. With four physical threats and one mage, buy armor first; if four of five sources are physical, magic resist wastes gold. Get penetration once enemies start buying armor — [MetaBot](https://metabot.gg/en/league/guides/ad-vs-ap-damage-types)
- Anti-heal parts (Executioner's Calling, Oblivion Orb, Bramble Vest) cost 800 gold each — [LoLTheory, updated Aug 2026](https://blog.loltheory.gg/grievous-wounds-lol/)
- [RIOT] [OLD, 2022] Anti-heal was tuned to be optimal against more than two heavy healers doing moderately well, and "was not designed to be purchased against only one heavy healer" — [Riot, 7/29](https://www.leagueoflegends.com/en-us/news/dev/quick-gameplay-thoughts-7-29/)
- **Conflict:** guides are more willing to buy it against one healer. LoLTheory advises early purchase against in-combat healers such as Aatrox, Vladimir or Soraka — [LoLTheory](https://blog.loltheory.gg/grievous-wounds-lol/)
- [OPINION, Mar 2026] Another guide says: buy the part before the first item only against a top healer in your lane when you cannot trade without it; otherwise after the first core item. Buy when enemies heal over about 1,000 health per fight. Skip it if a teammate already applies it, or if you are the main damage source and it would delay core items — [Dodge.gg](https://www.dodge.gg/lol/news/anti-heal-items-2026)
- **Conflict:** Dodge.gg lists boosted 60% and 80% anti-heal. The wiki says all sources have been 40% since 13.3 — [LoL Wiki](https://wiki.leagueoflegends.com/en-us/Grievous_Wounds). An 80% conditional effect appears in the Arena section of the item page — [LoL Wiki, Mortal Reminder](https://wiki.leagueoflegends.com/en-us/Mortal_Reminder). Use 40% for Summoner's Rift
- Mortal Reminder now costs 3,000 gold with 30% armor penetration (26.01); guides quoting 3,300 and 35% are out of date — [LoL Wiki, Mortal Reminder](https://wiki.leagueoflegends.com/en-us/Mortal_Reminder)

### Inferences

**Arithmetic from the wiki formulas (my calculation)**
- At 60 armor, +40 armor cuts physical damage by 20%. If physical is 50% of incoming damage, total damage falls 10%; at 80%, it falls 16%. Damage share matters more than the number of "AD champions".
- 30% armor penetration raises physical damage by about 11% into 50 armor, 18% into 100 and 25% into 200. This is why it is a later item.
- 40% anti-heal against 1,000 healing removes 400 health of healing, but only on targets you have hit recently.
- 30% tenacity turns a 1.5-second stun into 1.05 seconds. It does nothing to a knock-up.

**Proposed rules.** Thresholds are design judgement built on the sources above, and should be tuned with data.

| Signal | Trigger | Boots | First big item | Second | Third or later | Wrong to change when |
|---|---|---|---|---|---|---|
| Enemy damage mostly one type | 4+ of 5 enemies, or the fed enemy and your lane share a type | Yes, main lever | Tanks and some fighters only | Tanks and fighters | Carries: one defensive item with useful damage stats | Split is 3-2 and nobody is ahead; true damage is the problem |
| Heavy healing in fights | 2+ strong healers, or one who is ahead or in your lane | No | Keep it. At most add the 800-gold part first in a losing healer lane | Part here is the usual slot | Finish the item if its stats suit you | A teammate has it; healing is out of combat; they shield, not heal; you cannot reach the healer |
| Many stuns | 3+ reliable stuns, roots or slows aimed at you | Yes, tenacity boots | No | Rarely | Defensive item with tenacity, if normal for you | Disables are mainly knock-ups or suppression; enemy damage is nearly all physical and stuns are few |
| Enemies buying armor or magic resist | 2+ enemies *own* resistance items, or your main target does | No | No | Only if they stack it early | Yes, the standard slot | A tank was merely *picked*; your targets are still fragile |
| Your team nearly all one damage type | 4 allies locked with the same type | n/a | No | No | Penetration becomes more valuable | It forces you onto a champion you do not know |
| No tough ally | 4 allies locked, none tough | n/a | No | A sturdier item only if common on your champion | Same | The player has no comfortable tough pick. Win-rate effect is unproven |

- **First item: almost never change it for team composition.** It is when the champion's core plan comes online, and little is known yet about who is dangerous. Exceptions: tanks choosing armor or magic resist, and an 800-gold part for a lane that cannot otherwise be played.
- **Second item:** adapt for who is actually ahead, not for the draft.
- **Third item onward:** the natural place for penetration, a finished anti-heal item, or one defensive item.
- **Picks:** only two comp signals deserve a mention, "everyone deals the same damage type" and "nobody is tough", and only as a tiebreak among familiar champions.
- Leave out "win condition", "poke versus engage" and synergy scores in pick advice. No evidence found here supports a beginner acting on them.

### Gaps
- No win-rate comparison of adapted versus default items by rank or slot. Raw item win rates would mislead, since later and winning-state purchases are biased.
- No sourced threshold for how much crowd control justifies tenacity boots; "3+" is judgement.
- Anti-heal in low ranks specifically has not been measured in anything I found.

## 5. How should advice be ordered so someone who knows none of the terms still chooses well?

### Takeaway
Give one safe default first, then at most one change with a named reason, then optional detail. Order advice by measured effect: familiar champion, normal build, one adjustment, one action.

### Cited Findings
- Familiarity has the largest measured effect, and gains flatten early — [iTero, draft analysis](https://www.itero.gg/articles/draft-sq); [iTero, mastery](https://www.itero.gg/articles/mastery-a-statistical-summary)
- [RIOT] [OLD, 2020] Riot separates a guided Recommended page from an All Items page for players who craft their own build — [Riot, Item Shop Update](https://www.leagueoflegends.com/en-us/news/dev/preseason-item-shop-update/)
- Removing numbers entirely drew complaints, and Riot partly reversed it — [Dev Tracker](https://devtrackers.gg/leagueoflegends/p/e427bb1b-patch-14-2-reverted-riot-s-changes-to-simplify-tooltips-but-even-after-adding-some-of-them-back-in-it-still-is-disappointingly-useless-on-a-lot-of-items)
- [OPINION] A usable self-check: read the death recap and buy the resistance matching the damage that killed you — [MetaBot](https://metabot.gg/en/league/guides/ad-vs-ap-damage-types) *(excerpt only)*

### Inferences

**Champion select**
1. **Do you know this champion?** Sort the player's own champions first. New ones carry a plain warning: "You are new to this one. Save it for a normal game."
2. **Is it reasonable this patch?** Drop only clear outliers.
3. **Is the lane a real problem?** Speak only for a large, well-sampled matchup: "Fizz is hard for you here. Ahri is safer."
4. **Tiebreak by team:** "Your team has no one tough. Of your champions, Garen fits best."
5. Show one pick and up to two alternatives, each with one reason. Never recommend an unfamiliar champion for steps 3 or 4.

**Items**
1. **Next purchase**, as a picture and gold cost, needing no choice.
2. **At most one change**, phrased as *action, enemy, reason*: "Buy these boots instead: Ahri and Lux do most of their damage with magic."
3. **When to ignore it:** "Skip if a teammate already has anti-heal."
4. **Details on request:** stat name, exact number, sample size, patch.

**If several signals fire,** show only the highest: (1) the fed enemy's damage type, (2) boots choice, (3) anti-heal if nobody has it, (4) penetration once resistance is bought. If none fires, say "Normal build is right this game". That is useful information, and it prevents needless changes.

**In-game plan:** one sentence with a named ally and an action: "Stay near Jinx and stop whoever jumps on her."

**Wording rules**
- Lead with the action and put the term second, if at all: "Take less magic damage (magic resist)". Repeating the pair lets players learn it without a lesson.
- Use champion names instead of categories, and keep the game's own icons and colours.
- Say "usually" when evidence is weak. Do not show precise win-rate gains for composition advice, as none are supported.

### Gaps
- None of this ordering has been tested with players in any source I found. A quick test: show five beginners a screen and ask what they would buy and why.
- I found no study on how many alternatives new League players can handle; "one plus two" is judgement.
- Limits on advice shown during a live game under Riot's third-party rules were not researched here.
