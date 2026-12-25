# Show laners one picture, one action

Low and mid rank laners need a small answer at each pause in the game: which champion they already play well, which enemy ability to respect, and what to buy next. Most of this is fixed once both champions are known, so a light app can prepare it before the game, which is also the use Riot most clearly approves. Show a picture, one or two words, and a champion's name instead of a stat. For Darius, that means his E icon, a "missed" mark, and "Go in". Remove what the player has already bought, print the gold beside the item, and never make them decode "AP" or "team comp". The biggest measured factor in a good pick is knowing the champion, worth roughly 8 to 13 win-rate points in older data. No source tested these screens on League players, so the layouts are our proposal and need a quick trial.

**How to read the labels.** **[Measured]** is match data, game data or a study. **[Guide]** is coach or guide opinion. **[Ours]** is the researchers' synthesis. **[Riot]** is Riot's text. Most pages were read through an extraction tool, so check the wording before quoting them.

## Each moment needs one answer

The choices in this table are **[Ours]**. Prices and cooldowns are **[Measured]**, from [Riot's 16.24 item file](https://ddragon.leagueoflegends.com/cdn/16.24.1/data/en_US/item.json) and the [League Wiki](https://wiki.leagueoflegends.com/en-us/Darius).

| Moment | Show this one thing | Example | Leave out |
|---|---|---|---|
| **Choosing** | A champion you know, plus up to two others | "Garen. You know him." | Tier lists, synergy scores, win-rate decimals |
| **Loading** | The one enemy ability to respect | Darius **E** → missed → **Go in** | His other abilities, long matchup notes |
| **Early lane** | The same card, from memory; no new prompt | "3 bleeds: leave" | Alerts, timers, anything mid-fight |
| **First recall and shop** | One item with its price, and a cheaper part of it | Warhammer **1,050**. Short? Long Sword **350** | The full six-item build |
| **Later recalls** | The next item only | Next item, with its parts below | Anything already bought; more than one swap |

Low and mid ranks can share the card. Mid ranks get one extra number, such as "E: 26 s at rank 1". That split is **[Ours]**; no source measured what each rank asks.

Farm is a safer theme than "you die too much". **[Measured]** Laners had a median of 59 CS at 10 minutes in Iron, 66 in Gold and 71 in Emerald, while median deaths stayed at 7 from Iron to Emerald. Each rank had only 35 to 50 games ([EloAscend](https://www.eloascend.com/blog/lol-cs-per-minute-by-rank)).

## Five problems, five things to show

### Darius's E: show what to do when it misses

**[Measured]** The pull reaches 535 units and has a **26-second cooldown at rank 1**. His ultimate does up to double damage at five bleeds ([Wiki](https://wiki.leagueoflegends.com/en-us/Darius)). **[Guide]** Dodge the pull, then punish, and never reach five bleeds ([MOBA Trainer](https://www.mobatrainer.com/lol/champions/aatrox/matchup-aatrox-vs-darius-tips)). Guides disagree on whether Aatrox should turn aggressive after level 3 or wait for level 6 ([Matchup Coach](https://matchupcoach.gg/matchup/top/aatrox-vs-darius/)), so do not print a firm level.

**[Ours]** Draw three frames:

| Threat | What happens | You |
|---|---|---|
| Darius **E** icon | Hook misses | Sword: **Go in** |

A second line covers the limit: **3 bleeds → leave**. Three is our safety margin; the sources only warn about five. The same pattern works for other champions: ability, trigger, limit.

Use Riot's small ability icons and our own simple drawing. Riot's Darius clips weigh 3 MB or more each, some files date from 2016, and they are not on Riot's list of permitted assets ([Riot](https://developer.riotgames.com/docs/lol)). They also show the ability, not the answer to it.

### Bought boots: there is no reason to show them

**[Ours]** An owned item answers a question the player no longer has. Drop it and move the next item into its place. Its only remaining use is lowering the price of what it builds into.

There is a catch. The app must read the player's items during the game to know what they own. Riot's local game API does provide owned items and current gold ([Riot](https://developer.riotgames.com/docs/lol)), but hexlite's own rules say nothing runs during a game. Within that limit, **order the item set by moment**: Start, First recall, Boots, Next. The player then moves past old steps, though hexlite cannot hide them.

### Gold costs: print the price where the choice is

Nobody should have to remember a price. Riot's shop already lights up affordable items and prints the gold still needed ([Wiki](https://wiki.leagueoflegends.com/en-us/Shop)). **[Ours]** An item set placed there should get this for free, with no overlay.

The app only needs to add the target and the fallback. The fallback should always be **a part of the target**, so no gold is wasted. A full early wave is worth about 102 gold ([Wiki](https://wiki.leagueoflegends.com/en-us/Minion_(League_of_Legends))), so "100 short" means "one more wave" for someone who hits every minion.

### AP: never ask the player to know it

**[Ours]** For their own champion, show only items that suit it. AP never comes up. For defence, name the enemies:

| Instead of | Show |
|---|---|
| "Enemy is AP-heavy, build MR" | Ahri + Lux → boots → **Take less magic damage** |
| "Buy armor" | Zed + Jinx → boots → **Take less physical damage** |
| "Need Grievous Wounds" | Soraka → item → **Cuts healing 40%** |

Keep the game's icon and add the real term in small text, so the player learns it by repetition. Do not go icon-only: usability experts advise labels that are always visible ([NN/g](https://www.nngroup.com/articles/icon-usability/)).

We found no test of how many players misunderstand AP. The need is plausible, not proven.

### Team comps: familiar champion first, team second

**[Measured, 2022–2023]** Win rate was **41.5% under 5,000 mastery points and 54.5% above 500,000** ([iTero](https://www.itero.gg/articles/draft-sq)). A second sample crossed 50% near 12,000 points, about 20 games ([iTero](https://www.itero.gg/articles/mastery-a-statistical-summary)). These are links, not proof of cause.

Team damage mix made little difference between 20% and 80% physical ([iTero](https://www.itero.gg/articles/draft-sq)). We found no usable data on lacking a tank or engage.

**[Ours]** So sort by champions the player knows. Use the team only to break ties: "Your team has no one tough. Of yours, Garen fits." Never push an unfamiliar counterpick.

For purchases, keep the normal first item and show **at most one change**, usually boots. If nothing stands out, say "Normal build is right". Anti-heal needs restraint: Riot said in 2022 it was not designed to be bought against only one heavy healer ([Riot](https://www.leagueoflegends.com/en-us/news/dev/quick-gameplay-thoughts-7-29/)), while some guides buy it sooner ([LoLTheory](https://blog.loltheory.gg/grievous-wounds-lol/)).

## Riot clearly allows the pre-game version

Quotes come from Riot's [League policy](https://developer.riotgames.com/docs/lol) unless linked otherwise. The verdicts on specific features are our reading, not rulings.

| Verdict | Feature | Basis |
|---|---|---|
| **Allowed** | Matchup card, build and prices fixed before the game | "Static data that is available prior to the game" is an approved use |
| **Low risk** | Item set in Riot's shop | Static, and the player still chooses |
| **Ambiguous, probably fine** | Hiding owned items; gold still needed | Restates the player's own information, but no rule names it |
| **Ambiguous, riskier** | Live "Buy X now"; changing the build as enemies buy | Riot rejects apps that "dictate player decisions" and objects to "drawing conclusions for you during gameplay" ([Support](https://support.riotgames.com/en-us/riot/events/third-party-applications)) |
| **Avoid** | Level 6 or power-spike alerts | [Overwolf's guide](https://dev.overwolf.com/ow-native/guides/game-compliance/riot-games) says prohibited; this is not Riot's text |
| **Forbidden** | Enemy ultimate timers; hidden players; augment and Arena item win rates | Named by Riot. Overwolf extends the timer ban to all enemy abilities and summoner spells |

Printing "26 s" on a pre-game card is static data. Counting it down in game is tracking.

One tension matters for the design. Riot wants apps to "give multiple choices", while a beginner needs one answer. **Highlight one default and keep one or two alternatives visible but quiet.** Other apps ship live item advice, but that does not prove it is allowed. Riot also requires registration for products that serve players, and says it will refresh its policies in 2027 ([Riot, December 2026](https://developer.riotgames.com/devrel-update-december-2026.html)).

## Short and well-timed beats complete

**[Measured, outside League]** Help shown in context raised levels played by 75% in one complex game, against 25% for an up-front manual; two simpler games gained nothing significant ([CHI 2012](https://grail.cs.washington.edu/projects/game-abtesting/chi2012/chi2012.pdf)). Interrupting at the best moment caused 56% less annoyance than at the worst ([CHI 2004](https://hci.rwth-aachen.de/materials/conferences/CHI2004/1p271.pdf)). US car-display guidance caps an average glance at 2 seconds ([NHTSA](https://regulations.justia.com/regulations/fedreg/2013/04/26/2013-09883.html)).

**[Ours]** That gives four working rules:

- One look, under 2 seconds.
- Three things at most.
- The same place every game.
- The reason on hover, never by default.

Do not promise wins. A small study of a voice assistant with 33 novice League players found lower mental load but no change in win rate. We know it only through an [AI-written review](https://www.themoonlight.io/en/review/leaguebot-a-voice-llm-companion-of-cognitive-and-emotional-support-for-novice-players-in-competitive-games).

## Conclusion

hexlite's limit of running nothing in game costs less than it seems. The player can learn the card while waiting, and Riot's shop can handle live gold. The one real loss is hiding bought items. That is worth a direct question to Riot before anyone builds it or relaxes the rule.

Test before porting to Rust. Show each screen to five people for 2 seconds and ask, "What would you do?" If they describe the picture instead of naming the action, the screen is still telling, not showing.
