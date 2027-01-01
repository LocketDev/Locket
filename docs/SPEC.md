# Locket spec

What Locket does and why, as of 26 December 2026. Everything here is built unless it says otherwise. Section 2 lists what isn't.
How a screen looks: `./x.cmd snap <scene>` (names in `src/ui/demo.rs`) or `design/ui.html`. What was done when: `git log`.

## 1. What it is

**Locket answers three questions in champ select, on a weak laptop with slow internet:**

1. Who should I pick into this?
2. How do I build and play it into this enemy?
3. Can I trust that number?

Then it puts the answer into League, and keeps the few facts you need on League's own screen while you play.
It's for a player with a small champion pool, on a low-end machine, in any lane. Free, without ads or a browser engine.

### Principles

- **The answer first.** One line you can read in two seconds, with details on hover.
- **Every win rate shows its game count.** Too few games means no verdict, not a confident wrong one.
- **Yours first.** Suggestions start from your champions and your games. Two players in the same draft should see different ones.
- **Highlight, don't dictate.** Show the choices around a decision; never pick, ban or act without the player's press (section 9). The one exception is accepting a match, for players who turn that on (F11).
- **Never touch what's yours.** Only pages and item sets that start with `locket` are replaced, and not if you edited them. What Blitz left behind, rune pages and item sets named `Blitz: …`, is deleted at import: it's for another champion. A Blitz page you select in champ select stays. A set without a single item that still has League's own name for a new one, in any language, is deleted too: it shows for every champion, and the shop can open on it.
- **Instant.** Champ select never waits for OP.GG if Locket has seen the champion before.
- **Over the game it's quiet:** a few thin marks in the gaps League leaves, and nothing in a fight (F16).

## 2. Not built, and turned down

**Later, if it proves worth it:**

- **Patch day:** a new matchup table is thin. Blend in last patch's at a lower weight until it fills up. First check on a patch day whether OP.GG's table already covers more than one patch.
- **A measured strength curve** instead of the hand-made one (F17). Published win rates by game length won't do: early strength makes games short. Riot's match timelines would, with an approved
  production key: about 104,000 matches for one curve per champion, roughly 1.2 hours of requests. MachineLoLing's curves need his permission.
- Matchups for your own rank, if OP.GG ever offers them (F13).

**Turned down, don't propose again:** "Safe early / Better late" labels on the first screen, typing your own matchup notes, a post-game screen, an "offline mode",
real ability footage or abilities drawn by us, augment win rates, timers on enemy abilities or spells, live fight or buy commands, picking or banning by itself, accounts, telemetry, ads.

**Nobody has checked yet:** a good player hasn't looked at the 173 champion cards, the answers made from them (F8), the strength table (F17) or the combos (F18). What needs a real game is in `docs/PIPELINE.md`.

## 3. The experience

### Before queue

The tray gets your **pool** ready: the champions you play, each with your lane. It goes by the games you really played and by champion mastery.
A game counts for half after a month, and your top champion's mastery for two and a half games of today, so one odd game doesn't push a main aside and three do. ARAM, the Practice Tool and custom games aren't counted.

- **Fetched ahead:** builds for the top ten that are a day old, from an older patch or missing, with a matchup guide each, and guides against four common enemies for the
  first three. One at a time, only between games. It stops for champ select, a game or an error, then rests for half an hour.
- **Your own say:** the star on a champion you look up adds it to yours in that lane, or takes it off, until you press it again. Added ones come right after your favourite, all show on the first screen, and they're fetched ahead like the rest.
- **Your lane:** when League assigns none, the one you usually play that champion in, else OP.GG's most popular one. Your games count beside how often it's played in each lane (OP.GG's lane list, else counted games): its main lane counts as 1.2 recent games, so one stray game can't move a champion and two can. A lane at least a sixth of its main gets its own place in your pool from the first game, any other from the second.
- The first screen is yours: your icon, level and rank, the champion you play most in the skin you last wore, or else the newest one you own for it, with your mastery and last seven games, then your other champions with one card each, who beats you and your last games: five, or up to ten where the window has room. In a full screen who beats you stands beside the games. Until somebody has beaten you twice, whom your champion does worst against stands there. Before there are games it shows them too, and in a full screen the best champions of a lane too. Press a champion to look it up; nothing is imported.
- **A champion you look up** stands alone, its art over half the window: when it's strong, how much it wins in that lane and how much you do, your mastery, and its abilities. Below that its runes, items, skills and combos (F18), then whom it does best and worst against. Press one of those to see that lane face to face; there a press on the enemy's name opens them. Rows that name an enemy, such as who beats you, open the matchup straight away.
- **Finding one:** a letter typed on any screen but Settings starts the search, and players' short names work too (MF, TF, J4). A typed name opens the lane you play the champion in, else its main one; a lane tab opens that lane. Typing `#` (`Name#Tag`, up to 24 characters, with paste supported) switches Search to looking up a player through the running League client on Enter — without `#`, champion search stays instant and League is never asked. If no champion fits, a row offers to add `#tag`. No recent searched players are kept. Draft, build and game go on meanwhile.
- **Back** (Esc, the arrow or the mouse's back button) returns to the screen before as it was left: what was typed, the drawer, how far down. A new screen starts at its top.
- **Back to game:** while your game runs, every other page is a sheet over it, under a strip of the game's own art, with both faces in it. A press anywhere on the strip lets the sheet down, and the game is as you left it, however many pages you went through. Under the mouse the sheet gives way a little. Without a game there's no strip. Where each face is comes from `tools/faces.js`: run it for a new champion.

### Banning and picking

Your champion stands alone at the top, with how likely you win with it: this screen is about whom you pick. Below are both teams (F12), your champions and the build.

- **Ban:** two or three with a reason (F9), and what your team wants to play.
- **No enemy laner yet:** your pool by how safe each is as a blind pick, and whom it fears (F6). If a safer one of yours exists, it says so. The moment: someone offers to swap pick order.
- **Not clear yet:** the likeliest enemy has the outline, each one's chance is on hover, and one press says who it is (F5).
- **One number for each champion:** how often it wins into the enemy laner, over the number of games. While the laner is unclear, how likely you win with it.
- **Everyone else for your role** is in a drawer at the foot of the window, which shows the best three while it's shut. Press it and low rows of faces slide up, each with its number, the best first; press again or Esc and it goes back. In a full screen they are a third column, always open. The moment: yours are banned or all lose to this enemy.
- **Declare, ban and lock in** from here, in ranked and draft. There's one button at the top, only while it's your turn, and it can only do what League waits for: grey and a speech bubble declares, red bans, white and a padlock locks in.
  - Declaring is one press, as it can be changed. A ban and a lock-in ask once more and name the champion; for a ban their art goes dark. Cancel stands where the first press was, so a double click or Enter twice ends there. The question goes after 5 seconds, on Esc, and whenever anything about it changes. Whatever has just appeared takes no press for 0.4 seconds.
  - Champ select is read again right before anything is sent. When League refuses: "League said no. Do it there".
  - **You can't:** a champion that's banned, taken, or not yours to pick has no button, nor has a ban of one a teammate shows, which League refuses too. The words say which.
  - **You're warned:** before banning one you declared or one a teammate is about to ban, and before picking one a teammate shows.
  - **Someone you wanted is gone:** "Ahri is banned" or "is taken" in red under the top until you show another, and the next best is at the top. The same when the one you were about to ban is.
- **A press on any champion here** puts it at the top while it's your turn. Otherwise, or when it's there already, it opens it, into the enemy laner once that's known; a ban opens your main into them. The draft goes on under it, and hovering another champion in League or locking in brings the draft back. Without a choice made here, the top of this screen is the one you hover in League. Settings close when champ select starts.
- Picked and banned champions disappear from both lists.

### Locked in

- The build is imported: the way you chose last time for this champion and lane, else the popular one. Choosing another re-imports straight away.
- You stand alone at the top, in the skin you picked, until the enemy laner is clear; then they step in beside you, with the verdict, the curve (F17) and what to do (F8). Locking in lights your art and runs along the runes. Both take under a second and never happen when Windows asks for less motion.
- If they appear after you lock in, verdict and items update. **Your runes never change by themselves.**

### In game: marks beside League's own HUD

The window stays behind the game with the build and the lane, for a second screen or a look with Alt+Tab, in efficiency mode.

- **Enemy scouting in the window:** while in game, the five enemies of the running game are read from the client's own session, with their visible Riot IDs, ranks and form. The enemy shown in the hero has a small glass pill under their champion (`[crest] Name ›`); a press opens their player page. When streamer mode hides a name (or for a bot), the pill says "Name hidden" and opens nothing; a searched player is never linked to a hidden enemy. The five faces stand at the right end of "Buy in order": hovering tells name, rank, form and one fact (never cooldowns), a press shows that enemy in the hero without changing your build or marks, your real laner keeps a small lane badge, and while another enemy is viewed an "In my lane" button makes them your laner (Esc returns to your own). Pressing an enemy's face on the player page switches to their page.
- **Player page:** shared between live opponents and Search (`Name#Tag`). Read in memory from the local League client (custom and bot games filtered out; Swiftplay listed without entering averages), never saved to disk or logged. At the top their champion's art, the five enemies to switch between, their icon, name and rank, and in the middle **how they play their lane**: a headline and four sliders with their champion's face on them. Top: farms or fights, stays back or pushes up, joins fights or splits alone, hard or easy to gank. Jungle: farms or ganks, ganks bot or top, own jungle or invades, skips or fights for dragon. Mid: farms or fights, stays back or pushes up, stays in lane or roams, dragon. Bot: farms or fights, stays back or pushes up, hard or easy to catch, stays bot or moves mid. Support: stays bot or roams, quiet or fights early, few or many wards, dragon.
- **Searching while League is closed** asks OP.GG for that name: rank, season champions and up to 20 games, as last refreshed there. It has no timelines, so "Open League to see how they play" stands in place of the sliders, with the servers under it to look elsewhere; opening League fills them in by itself. The server is the one their tag names (`#EUW`, `#KR1`), then the one League was last set to. An account with nothing on it counts as not found there. Only a name the player typed is ever sent, never someone from a game, and it isn't saved.
- **What the sliders say** comes from League's timelines of their last 12 games on the Rift, asked for when the page opens; who they are is there first. The middle is whoever stood in the same lane against them in those same games, as League gives no usual. Lanes are read from where everyone stood, because League's own word for them is mostly wrong. With fewer than three games in the live lane it shows the lane they do play and says so. The headline is the two sliders furthest out (at least 15 of 100).
- Below: the **champions they play**, the current one first, where a press leaves only its games, and their **last games** under one line of headings. The three numbers suit the lane: damage, gold and CS a minute; vision instead of gold for a jungler; damage, vision and control wards for a support. Smaller windows keep only the last of the three, the items and K/D/A.

A few marks stand in the gaps of League's HUD, each where your eyes already go.

| Moment | Your question | What you see, and where |
|---|---|---|
| Loading screen | Who are these people? | On every card above League's name: rank with its crest, and one thing about them ("Only plays Zed", "Lost last 4"), or how much they win |
| Loading screen | What does my opponent do to me? | On their card, with the icons of the abilities: "Hold (E) until (W) is used" |
| The lane | Can I fight? | At the top left, under the place where League shows a unit you clicked: the curve, with a dot at your level, and "Careful until level 12". In a lane that never turns: "Even all lane", "Strong all lane" or "Careful all lane". Gone after the last turn, and after 14:00 |
| Any time | How much gold until I go back? | On the upper edge of League's inventory: the next item of the build, or the part of it to buy first, with the gold still missing in white and without a coin, so that it isn't taken for the gold you have, then "READY" in a brighter frame |
| About to shop: the gold is there, or you're dead | Did I forget wards? | Beside the next item, behind a line, one picture: a better trinket, else a control ward |
| Holding Tab | Who heals too much? | Under the minions of each enemy who heals a lot: the item against healing that suits you, until you have one |
| Holding Tab | Am I behind? | Under your own minions: "+9" against your usual by this time, from 5 away |
| Holding Tab | Who's ahead? | Between the two sides: a line towards whoever has more gold in items, as long as the lead, for each lane and the team. Blue is yours, red is theirs |
| Any time | What's next to take? | On a small plate under League's kills and your own score, always in this order: an inhibitor that's down, the Baron's pit (grubs and herald before him), the dragon's pit, the next cannon wave. Each by its picture, with "3m", then seconds in the last minute, then "UP" in gold. A running Baron or Elder buff takes its pit's place, blue if it's yours and red if it's theirs |
| In the shop | What next? | League's own shop shows our item set |

- **Left out:** runes, which skill to level (League lights it itself), the verdict and win rates. Nothing is left to decide with them.
- **Never over the game:** enemy cooldowns or ultimates, "buy now" or "fight now", power-spike alerts, guesses about where a wave or the jungler is, names, ads, sounds.
- **The enemy laner comes from the running game** when champ select didn't show one, as in a custom game or against bots: the one in your lane, or the only enemy there is. The window and the marks then get the matchup, and the runes stay as they are.
- **Opened or restarted during a game,** Locket shows that game's plan. Without one it asks League which champion and lane you play and makes it. It keeps the game while League's client restarts, for as long as the game's own window is open.
- **Settings** open from the build too, in a draft and in a game.
- **The window opens by itself** when League starts and in champ select, unless that's off in Settings. Closed while League is open, it stays in the tray until champ select or the next time League starts.
- Locket opened again comes to the front; the one that opens by itself in champ select leaves the keyboard to League.

## 4. Features

### F1. Instant builds, even when OP.GG is slow

- Saved data shows at once, is refreshed in the background, and the screen changes only if it did.
- Data older than a day, or from an older patch, says so: "Build saved 2 days ago, patch 16.23".
- Every ranked champion's usual build and win rates come ahead, once a day in one small file from our site. So a champion you never picked is there at once too, also on a slow line or with OP.GG down. It covers Emerald+, the usual choice. Tips aren't in it.
- With nothing saved, not in that file either, and OP.GG not answering, it says so within 5 seconds, and asks again after 4, 8 and then every 16 seconds until champ select ends. The runes go in as soon as it answers.

### F2. Safe import

The moment: you lock in, the timer is running, and you go into the game with whatever is on the page.

- Write the new page first and remove the old one only after that. With every slot used, write over our page.
- Never touch the player's own pages. If they fill every slot, say so.
- If the player changed our page, an automatic import for the same champion and lane keeps their version, also when it was changed while Locket wasn't open. "Import again" replaces it.
- "Imported" only once League itself lists the page as selected and valid. A page it won't delete gets another name first, which is a bug of League's.
- League takes 64 KB of item sets. If the player's own leave little room, the build you play goes in and the others stay out.
- A failed import is retried until it's in. A refresh never resets spells the player picked after the import. Flash keeps its key.
- Say what worked and what didn't: "Items and spells imported. Couldn't import runes: …". When all went well that's a hexagon that closes and "Imported", with the rest on hover.
- No Undo: the player's own pages are never changed, so going back is one click in the client.
- Every build the window offers goes into League, not only the chosen one: a rune page for each while there's room, and an item set for each that buys something else. The chosen one stays selected. The last champion's are removed. Locked in before the enemy laner shows, the other rune pages and situational items are those into a common opponent, until his are known. In ARAM there is one build.
- **What you do in League's rune menu counts here too,** in ranked and draft, once your build is in:
  - Select another of our pages, and the window, the item set and the plan for the game follow. It's remembered as if you'd chosen it here.
  - Change runes on one, and that's **your own build** for this champion and lane: its card stands last, under its name or "Yours", and the next game starts with it. The build it was made from gets a page again. There's one for each champion and lane; once it has a name, runes changed on another page don't replace it.
  - Rename one, and the build has that name. Without "Locket" in it, it's your page: Locket selects it and never writes to it.
  - Delete one, and it stays away for this champ select. Your own build is deleted here as well.
  - Select a page you made yourself, and it stays selected: the window shows its name and runes beside the items of the build.
- **Your own build can be made here too,** in ranked and draft until the game starts. The moment: you want one rune different and there's time on the clock.
  - The pencil after the builds makes yours from the one that's chosen and opens its runes: press a rune, a small one or a tree. The last two pressed stay in the second tree. "Done" or Esc closes them.
  - It's kept at once, and goes into League when you pause for 0.6 seconds, so ten presses are one import.
  - Press its name to write another, 16 characters at most. League's page gets it too.
  - The bin asks once, "Delete? Press again", and stops asking by itself. If it was chosen, the usual build comes back.
  - Only your own build has a pencil and a bin of its own. The usual builds and pages you made in League have neither.
- The item set has Blitz's five blocks and titles: "Starting Items", "Core Build Order" (the first three items, each after what it's made of), "Core Final Build" (six), "Situational items that are also good" and "Boots Options".

### F3. Trust labels

| Games on OP.GG | Shown as |
|---|---|
| Under 30 | "Too few games", no percentage; "New" in a list of picks |
| 30–99 | Percentage, "Few games", no verdict; a grey percentage in a list of picks |
| 100 or more | Percentage and verdict. Under 250 the matchup hardly moves it (F4) |

On the cards of the builds the percentage is green from 50%, red below, and grey under 100 games. Against an enemy it's always into that enemy, on the usual runes too, and there's none until his numbers are there.

Your own games have their own rules: a record shows from the first game in a matchup (F10), a ban when they beat you at least twice and more often than not (F9).

Later item slots look better than they are, because players who reach a fifth item are often already winning. So items are ordered by how often they're
bought, and an item's win rate is never compared with the champion's.

### F4. Matchup verdict

One OP.GG call returns a champion's results against about 50 lane opponents. Small samples are pulled towards what the two champions' overall strength predicts:

```
expected = my lane win rate − enemy lane win rate + 50%
adjusted = (wins + 750 × expected) / (games + 750)
```

- **Good:** adjusted is 52% or more. **Even:** 48% up to 52%. **Hard:** under 48%. 48 and 52 are starting points.
- The top of the screen shows the word, the real win rate and the game count. A list of picks shows the rate and the count, the rate green for Good and red for Hard.
- 750 is measured. Once luck is removed, matchups differ from expected by about 1.7 points in mid and 2.0 in top (25 most-played champions each, patch 16.24), and the best pull is
  0.25 / spread². In a simulation it got 21–25% of verdicts wrong, against 26–29% with 200. So a verdict is a lean, not a fact.
- The median matchup has 600–800 games, where luck alone moves the result by 3.5–4 points either way. Never call one a counter from its raw win rate, and never narrow matchups to a high rank.
- **Under 250 games** it says "Based on champion strength" on hover, because that's where three quarters of it comes from.

### F5. Enemy laner detection

- **Only locked picks count.** An enemy who hovers may still change.
- Every way to assign the enemies to the five lanes is tried, each for as much as those champions are played there. That gives every enemy a chance to be in your lane, and what's left is the chance that yours hasn't picked.
- **OP.GG's lane list leaves out the lanes a champion is rarely played in.** Those come from `assets/lanes.json`: 6,611 ranked games, Diamond and up, counted by `tools/lanes.js`. Count again after a season that moves champions around.
- **Named from 80%, or when the player presses one.** Below that no item, rune or verdict changes for a guess. From 10% the likeliest one is outlined; the chances are only on hover.
- A manual choice stays until champ select ends.
- **Bot lane:** both enemies show, with the best answer to the other one beside your own opponent's. Verdict, items and runes go by your own opponent, as OP.GG has no numbers for the pair.
- Right for 406 of 450 laners in 90 real ranked teams (`tests/drafts.json`); 370 are named, 98% of those rightly. On 4,021 other games filling the rare lanes took it from 87.4% to 89.9%.
- **Don't build a trained model for this.** A small neural net, pairs of teammates and your own team as context were all tried and none beat counting. Not tested: players below Emerald.

### F6. Counterpicks from your pool

- With a known or likely enemy laner: by the **chance to win the draft** (`picks::odds`). Its parts are added up as log-odds, so a matchup never counts twice:

```
chance = my lane win rate + each teammate's − each enemy's       (all pulled towards 50% by 750 games)
       + matchup beyond what the two win rates say (F4)          (times the chance that this enemy is your laner)
       + how much better than expected I do with each teammate   (pulled by 2,100 games)
```

  So the order can differ a little from the lane win rates shown. Betting on the likeliest laner alone loses more games.
- **Yours stay on top.** People new to a champion win 8–13 points less, and a typical matchup is only worth about 2. The other champions with 0.5% of the lane's games are in the drawer, in the order of the number they show.
- A champion whose own table isn't saved is read from the enemy laner's, turned round. One request then covers the whole role.
- Before any enemy laner: by the **chance of a Hard lane**, lowest first. Don't count Hard matchups: luck creates false ones.

```
off    = win rate in a matchup − expected            (for every opponent)
spread = √( average of off² − average of luck² )     luck² = expected × (1 − expected) / games
chance = normal curve below 48%, centred on my lane win rate, as wide as spread
```

  Averages are weighted by how often each opponent is picked, and `off` is centred on its own average first. Not for tables under 30,000 games.
- Spread (patch 16.24): in mid Ahri 1.2, typical 1.7, Yasuo 2.6. In top Aatrox 1.3, typical 2.0, Malphite 2.9. Low is for picking early, high for picking late; go by the champion, never by the role. With a known enemy it no longer matters.
- **Whom it fears:** one or two, only if common and Hard after adjusting.
- Only champions the client says you can pick.
- **Autofilled** into a lane none of yours is for: champions you've played that also fit it come first, then what's strong and common there, with "New to you". None of them is suggested as a ban.

### F7. Items for this enemy, with reasons

- Items bought clearly more often into this enemy than into the champion's other saved matchups, with at least 100 games. With fewer than three saved, it's plain popularity and doesn't claim to be a counter.
- A reason only when a simple rule supports it: armour into physical damage, magic resist into magic damage, anti-heal into heavy healing. The whole enemy team counts, not only the laner. Healers are a reviewed list in `counter.rs`.
- At most three, in the same row as the rest of the build in the item set. The window shows one of them, in its place in the list.
- **Support:** World Atlas is the start and its upgrade is in the list. Which upgrade is a rule by hand in `counter.rs`, not a statistic. **Bot:** seven items, as boots have a place of their own.

### F8. What to do in the matchup

- Every matchup shows one answer in a few words, made from both champions' cards: "Hold your E". Why ("Until their W is used") is on hover. `advice/duels.rs` decides it. Other answers wait in a small row under it; a press plays one.
- The two portraits act it out, with Riot's own ability icons flying between them. It plays three times (13 s), then stands still at the moment that explains it. It never moves when Windows asks for less motion.
- Hovering the answer shows OP.GG's tip word for word instead, where there is one. **Never store it rewritten:** its terms restrict copying.
- It's decided before the game. The marks (F16) repeat it and never react to what the enemy does.
- Meters, stacks, counted hits and reloads count as dangers: "Back off at 3 shots" into Jhin. The moment after is an answer of its own: "Go in as they reload." A meter that decides when they fight goes first, but a surer counter from your own kit, like cancelling a channel, stays ahead. Small ones stay out, and long-term stacks belong to the strength curve (F17).
- `duels.txt` is written by `design/duels-build.js` from `design/kits.txt`, `design/threats.txt` and the cards (`src/advice/cards.txt`, `design/scenes.txt`). Change those.

### F9. Ban suggestions

The moment: the ban timer is running and you're hovering the champion you want to play. Which ones ruin *your* game?

1. **Who kills you early** (before 14:00): "Kills you early" for your laner, "Ganks you early" for anyone else. At least two games against them, and one early death a game more than you usually have. Known only for games with "In game" on.
2. **Your own results:** "Beat you 3 of 4 times", at least twice and more often than not. In a bot lane either enemy counts.
3. **The champion you're hovering:** `pick share × (50% − adjusted)`, so a rare nightmare doesn't beat a common problem.
4. **Your pool,** when nothing is hovered: the same sum, averaged over your champions.

- Not champions already banned, nor those a teammate is hovering. Dying late or losing late never becomes a ban.
- **Don't promise wins.** The best matchup ban is worth about 0.1 points of win rate. Show the reason, never a percentage gained.

### F10. Personal record

- Saved per game, on this PC only: champion, lane, enemies in it, result, keystone, items, score, minions a minute, length, early deaths, when the first big item was there, patch. No names of other players.
- Games from before Locket, or while it was closed, come from the client's own list of your last 20, without early deaths and the first item's time. The list doesn't name the enemy laner, but the whole game lists both teams from top to support, which shows as the only Smite is second in each. Listed otherwise, it's worked out as in a draft, with the jungler known by Smite. Games from before you deleted your results stay away.
- **Last games** on the first screen, with "1 won, 1 lost today" beside the heading (minions a minute and KDA on hover) and today's LP, "+4", beside your rank. Today starts at midnight on this PC's clock. Hovering says what each number is compared with. What an older Locket didn't save stays empty.
  - CS/min is green from 85% of what the champion's best players get, red under 70%, yellow between (`assets/farm.json`, Master and up, made by `tools/farm.js`). A champion with under 4 a minute, or in a lane
    where less than half of its counted games are played (80% for one that's farmed differently from lane to lane, as Ekko), is measured by the lane instead: the middle one of the champions that count there. No colour for supports.
  - The first item is anything with parts that costs 2,000 gold or more. Green a minute sooner than your average in that lane, red a minute later, from three games.
  - Two or more deaths to enemy champions before 14:00 show in red in place of "KDA".
- **"See all"** beside them opens every game that's kept, however many. The moment: Zed again, and what did I build the last time I beat him? By lane, by your champion, by the enemy and by patch; your champion and the enemy together are a matchup. Each row offers only what the other choices leave, the most played first, and a second press takes a choice off. The line at the top counts what's listed, "12 won, 8 lost", without a percentage. The file is read when the screen opens, and 30 games are drawn at a time. A press on a game opens its matchup, and Back returns to the same list.
- The record stands next to the global number, never mixed into it: a coin flip gets 3–1 or better 31% of the time. No colour, and it never changes the order of picks.

### F11. Settings

The download is an installer, `locket.exe`: one small window in the app's look with another champion each time (`design/installer.html`). It installs as the window shows, without admin rights, to `%LOCALAPPDATA%\locket`, with a switch for starting with Windows (off at first) and a button that opens Locket. It adds the Start menu entry, the entry in Windows' list of apps and an uninstaller. An update only asks when Locket is open, and an older version only goes in if the player says so. Uninstalling keeps settings, champions and last games unless the player switches that off, and takes Locket's rune page and item sets out of League; when League isn't open they stay, and the window says so. All of it works with Tab, Space, Enter, Esc and a screen reader. See `src/installer/`.

Your own champion is at the top. Four parts: **Look** (theme, each shown on a very small first screen), **Champ select** (runes, items, spells, with the icons of what they put in; whose builds: F13; open by itself, start with League, accept matches), **In game** (marks at all, each one with a small picture of what it looks like, their size) and **About** (report a problem, how many games are kept and deleting them, legal). Quit is always at the bottom left.

- **Themes:** Graphite, Black, Navy, Ice, Violet and Pink change the background and cards. What's chosen takes the champion's colour (section 8); green, red and Riot's colours stay. The marks over the game don't follow the theme.
- **What deletes or quits is red.** Deleting asks once more.
- **Accept matches for me** is off until the player turns it on, and says that Riot may not allow it. The moment: they're at the desk on their phone when a match is found. It waits 3 seconds, then accepts once, in every queue, from the window or the tray. If they accepted or declined themselves, nothing happens.

- **Report a problem** copies the version, the settings and a small log, without your Windows name or long ids, and opens a form on GitHub. Nothing is sent by itself.
- **"Locket X is out"** shows on the first screen, the build and Settings, never while banning or picking, and beside a failed import that an update could fix. "Update" downloads the installer, checks that it's signed with our key (`src/signed.rs`), runs it silently and opens the new Locket. Nothing is downloaded before that press. If the download ends during champ select or a game it waits, unless it was asked for in that champ select. When it fails, Locket stays as it is and a button opens the website.
  When the website went back to an older Locket because the new one was bad, that one is offered the same way: "Locket X works better for now" and "Go back". Its installer asks once more.
- **Borderless.** No marks can show over full-screen League. The first time Locket's window opens it sets League to Borderless by itself and says so; Windows asks nothing. Only that once: someone who goes back to full screen keeps it, and is offered **Use Borderless**. It changes `WindowMode` in League's `game.cfg`, never during a game, and not with "Show over the game" off. Changed in League instead, the line goes within a few seconds.

### F12. Whole-team view

The pick screen shows both teams on one line over the two lists, yours left and theirs right: the faces from top to support, you among yours, and how many of them deal physical and magic damage. Yours go by the lane League gave each; the enemies by where they fit best together (F5), so the order can change as more pick. Each side always has five places, with a "?" for who hasn't picked. Before any enemy is there, the right side also shows whom your champion is hard into. A champion of yours that can take hits is marked when nobody else on your team can.
When someone locks in, their face lands on its "?", the others move aside, and the outline closes around your opponent. The damage count changes as the face lands, with a small bump on the number that went up. It takes 0.4 s and never happens when Windows asks for less motion. A teammate who only hovers just appears.
Damage mix makes little difference between 20% and 80% physical, so it never changes the order.

### F13. Choice of rank

- **Emerald+** (default), **My rank** or **All ranks**. Unranked players get All ranks.
- Under 100 games for a build, the next wider group is used and named: "Emerald+, not enough Silver games".
- **Limit:** OP.GG's matchup guide takes no rank, and its lane list ignores one. So builds follow the setting, but verdicts, bans and blind picks can't.
- Expect little from it: for 11 champions, win rates in Silver and Emerald+ differed by 2 points at most.

### F14. Build styles

The moment: you lock in Kayn and want Red, but the popular build is Blue, or a mix of both. Or it's Jax into three tanks, and you want the AP build with the same runes.

- **"Ways to play"** only shows where the builds really differ, and each says what it is. 36 champions and lanes have builds of different kinds: Bruiser, AP, Tank, Crit, On-hit, Lethality, Enchanter, or a name of their own (Kayn's Blue and Red, Darius' Speed). One click changes runes, items and boots together, also where the runes are the same.
  Each card has the two items only that build has, and how often it wins: counted from whoever buys what only that build buys, first or second. People who finish a second item win more often whatever it is, so that much comes off.
- Eight of them are a list in `styles.rs`, checked by a person. The other 28 are in `assets/styles.json`, made by `tools/styles.js` from the same sample as `fits.json`: a kind counts when 10 players and a tenth of the builds have it. The tool holds the kind of each item and the champions left out by hand. Look at both on big item patches.
- Buying order and rune pages come from the matchup guide. A build whose items hardly anyone buys into this enemy isn't offered.
- **Everyone else** has OP.GG's two or three most-used rune pages under "Runes", each with its keystone's own name and its second tree's icon. What they're for ("Poke", "Easier lane") only shows on hover: on the card it would look like a build of its own, as "Bruiser" and "AP" are. The items follow the page where players clearly buy something else with that keystone, and each card then shows the item that tells it apart.
- What goes with which keystone is in `assets/fits.json`, made by `tools/fits.js` from 41,579 builds of Master players and up. It counts players, not games, so one main's habit isn't a rule; its `check` says how much is luck
  (about 5%). It found a difference for 132 champions. Take a new sample on big item patches.
- Your choice is remembered per champion and lane.

### F15. ARAM bench help

One row: your champion and the bench, each with its ARAM win rate, best first. Games on hover. OP.GG has 65,000–90,000 ARAM games per champion, so these need no correction.
Each one's build comes along, so after a swap it shows at once. A press shows it before you swap, with yours still outlined; a press on yours goes back. Swapping happens in League.

### F16. Marks over the game

Section 3 says what shows and when, [OVERLAYS.md](OVERLAYS.md) why. The design is in `design/overlay.js`. On by default: the user decided on 25 December not to wait for Riot, as other apps have the same. Registration still comes before a public release (section 9).

**Data.** Riot's Live Client Data API once a second: your levels, gold and minions, who is in your lane, and everyone's items from the scoreboard. In between your own gold and level alone, four times a second, and everything at once when the gold drops, as something was bought. A League that's slow to answer is asked less. While the game loads, the
League client on this PC gives each player's rank and last 20 games. No memory reading, no screen reading, no injection.

- **People.** Names are never read or shown. Accounts and ranks stay in memory and are gone after the loading screen. Someone without an account in the client's answer gets no marks.
- The client often says others have no losses. Then it's "Won 12 of last 20" instead of a season's share. "Only plays" is 7 of 10 of their last games, "main" 4 of 10. A streak counts from 3.
- **Minions.** Your usual is from your saved games in that lane, or your last games in the client; at least three. League tells other programs only every tenth minion, so the difference is taken when the number moves. Not for supports. It needs everyone's lane, as that's the order of the rows.
- **Next item.** The first of the build you don't have, less the parts you own. With all six places full, only a part that goes into something you carry. Upgraded boots and an item League turned into another count as had.
- **Leads** count what items cost, not gold in the pocket, which League doesn't tell.
- **Camps of one monster are League's own.** Blue, red and the rest die without a word from Riot's API; Blitz has code inside the game for it, which we don't do, and since October 2026 Riot [blocks unknown apps](https://support.riotgames.com/en-us/riot/performance/game-memory-access-removed-for-third-party-apps) from reading the game's memory. Nor can they be worked out from minions: Riot rounds that number down to tens [so that nobody works out a jungler's path](https://github.com/RiotGames/developer-relations/issues/416). League has timers on the minimap, but only for a camp your team saw cleared, or whose spot it sees shortly before it's back (a minute for blue and red, 10 seconds for the others). An enemy camp taken out of sight has none, and whether the scuttle crab has one isn't confirmed. A jungler who has them off gets a button that turns that setting on. It's never changed without that press.
- **The epic monsters are timed here, for every role.** League's minimap only says "2m+" until two minutes are left, which is late to plan around. The API reports each of their kills, so the dragon, the Elder, the Voidgrubs, the herald and the baron are timed under League's kills and your own score, left of its frame rate and wherever the minimap is. Each pit shows its next one, in whole minutes until the last. A running Baron (3:00) or Elder (2:30) buff stands in its pit's place, and the inhibitor that's back first (5:00) stands before them, in its team's colour as on the minimap. The plate ends at the frame rate and grows to the left, so nothing moves when an inhibitor falls. One table in `game/live.rs`, from the LoL Wiki's pit pages for patch 16.24: drakes at 5:00 and every 5:00, the Elder instead once a team has taken its fourth drake and every 6:00 after, the Voidgrubs at 8:00 until 14:45, the herald at 15:00 until 19:45, the baron at 20:00 and every 6:00 after. Only in games Riot calls `CLASSIC`: Swiftplay has the same map with other times. And only in the season they were last checked in (`CHECKED`), as that's when Riot moves them: a wrong time is worse than none. After each patch `patch-check.js` asks for somebody to look. The Voidgrubs leave the list once all three are dead; Riot reports them one at a time.
- **The next cannon wave** is last on that plate, so you can go back before or after it: seconds until it leaves its base, not until it's in your lane. From the LoL Wiki: 1:30 and every 1:30 until 13:30, then every 0:50 from 14:25 to 24:25. After that every wave has one and it's gone. Not for junglers.
- **The ward reminder** stands beside the next item only with the gold there or while dead, one at a time: the trinket to change the yellow one for (Oracle Lens at 15:00 for supports and junglers, Farsight at 20:00 for the rest), else a control ward from 5:00 when you have none and there's room.
- **Against healing** is only on the scoreboard, on the enemies who heal: by champion (`counter::heals`) or by an item that heals in a fight (not shields, healing after the fight, or items that only add to other healing). It takes two such champions, one and such an item, or three such items, and none against healing in your bag. It shows Bramble Vest for tanks, Oblivion Orb for magic damage, else Executioner's Calling. It needs everyone's lane, as that's the order of the rows.

**The look** is League's own, as the user decided on 28 December: Beaufort and Spiegel, dark teal plates with a thin brass edge, square icons, cream and gold. No name, nothing that moves, and while playing never under 12.5 pixels. Teal and red mean good and bad, blue and red the teams, as League colours them for you. Riot asks that products don't closely resemble theirs, so this has to come up when registering.

**The fonts** (0.3 MB) come from CommunityDragon the first time Locket runs and are kept in `hud/`. They're Riot's, so they're never in the exe or in git. Until they're there Barlow stands in.

**Places** are on League's own grid (1600 by 1200, anchored like its HUD; 1920 by 1440 for the loading screen), taken from its layout files. `GlobalScale` is how far along League's size slider is: 0 draws at 66% (measured in a real game), 1 at 100%, and between them it's taken as a straight line (not measured). Only the next item follows it: League's own files say the scoreboard and the score bar don't. The blue side stands on the left of the scoreboard for everyone.
**They keep up by themselves.** Once per patch, outside a game, Locket reads four of League's layout files from CommunityDragon and keeps where the scoreboard's rows, the minions, the inventory and the score bar are in `hud/places.json`. If they're late, missing or make no sense, the last ones count, else those in `hud.rs`. The curve and the loading screen aren't in there.
League's settings are read every 3 seconds during a game, the newer of `game.cfg` or `input.ini` and `PersistedSettings.json` first: the size, a mirrored scoreboard, full screen, and the key or mouse button that holds the scoreboard open, which this document calls Tab. On one Locket doesn't know, the minions, the leads and dragging can't show, and Settings asks for Tab.
Borderless at another shape than the screen's (1920 by 1080 on 1920 by 1200): if League's window fills the screen, its picture is taken to be stretched over it, and the marks move along. Not seen in a real game.
**Size** in Settings sets it by hand, and changes during a game too. Each mark has a switch there.

**Windows.** One small layered window for each mark, drawn on the processor and only when it changes. Always on top, ignores the mouse, never takes focus. Only while Tab is held each of them can be dragged elsewhere, one by one, but for the loading screen's; a double or right click puts it back. Where they are is kept in `marks-pos.json` as soon as one is let go, as parts of the game's size, and they start there in the next game. The minions keep their distance from your row, which changes with your lane. In full screen a window on top never reaches the monitor (tried), and
drawing from inside League is what cheats do. The one other way is Windows' `uiAccess`: it needs a paid certificate and an install in Program Files with administrator rights, nobody has shown it over real full screen, and what Vanguard makes of it isn't known. A Game Bar widget often doesn't show there either.

**Rethink it if** a real game shows any of these: frame rate drops by more than 2%, Vanguard complains, League loses focus or a click, a mark is in the wrong place, or Tab isn't noticed.

### F17. When you're strong

**Moment:** picking ("do I want a late champion here?"), locked in, and in game ("do I fight now or wait?").

- Each champion has a strength from 1 to 5 for early, mid and late, the levels or items it jumps at, and a plan of a few words, in `src/advice/power.txt`.
- Against a known enemy it's one curve over levels 1 to 18 between the two champions: green and high where you're stronger, red and low where they are, grey where it's even, with a dotted line for even. The only marks are where it turns: a dotted line down to about the minute that level comes in your lane, and to "Level 6" too where the title doesn't say it (`power::minute`: worked out from League's waves and experience, not measured; level 6 is 5 minutes in mid and 7 in bot). The lane's win rate moves the early part.
- One line says what to do: "Play safe until level 9". For a jungler: "Avoid them until level 9".
- While picking, each of your champions has a small curve of its own against this enemy.
- **It's judgement, not a statistic,** so the curve has no scale for strength and the screen never shows a number for it.

### F18. Combos

The moment: you're locked in with a champion you haven't played for a while, or look one up, and want to know what to press once you're in range.

- One or two for each champion under its skills: a short one ("Trade", "Poke", "Gank") and the full one ("All in", "Engage"). Riot's own ability icons with their keys, in order; the orange blade is a basic attack. Why it goes in that order is on hover.
- They're written by hand in `src/advice/combos.txt`, one line for each champion. `node design/combos-build.js` copies them to the design page. Only in the window, never over the game.

## 5. Game modes

| Mode | Runes, items, spells | Matchups |
|---|---|---|
| Ranked, Draft | Yes | Yes |
| Swiftplay | Yes, for both champions, in the lobby | From the loading screen on |
| Practice Tool, custom | Yes | When there's an enemy, in champ select or once the game runs |
| ARAM, ARAM: Mayhem | Yes | No lanes |
| Anything else | "No builds for this game mode" | No |

**Swiftplay** has no champ select to speak of, so everything happens in the lobby, where you choose two champions with a lane each.

- Choosing one puts its runes and spells into its place in the lobby, and both item sets into the shop. No rune page of yours is touched. Nothing can be changed once the queue has started.
- What you change there yourself stays; choosing other runes in Locket puts those in. "Imported" shows only while League says the runes are really there.
- The window shows either build, and a press goes to the other. Each has its champion and League's icon for the lane. Both are on the first screen too while you're in the lobby. The tray does all this without a window.
- When the game starts, League says which champion and lane you got. The marks (F16) use that one.
- Starting items are Swiftplay's own (Guardian's instead of Doran's).

## 6. Data

| Source | Used for | Decision |
|---|---|---|
| League client (local) | Draft, imports, mastery, results | **Use.** Not officially supported by Riot, so expect changes. Every call is in [SHARING.md](SHARING.md) |
| Our shared cache (`api/`) | OP.GG's answers, saved for everyone | **Asked first,** 2 s at most, then OP.GG itself. Left alone for 5 minutes after trouble. One address gets 60 new questions a minute, then only saved answers |
| The daily file (`/locket/v1/all`) | Every ranked build and win-rate table for Emerald+, and the lane list | **Fetched ahead,** about 110 KB once a day. `api/all.mjs` makes it from about 530 OP.GG answers, for everyone at once |
| OP.GG MCP | Builds, matchups, tips, lane list, and a player searched while League is closed | **Main source.** Public, no key, and made for apps to call |
| Riot Data Dragon | Names, icons, item types, art of skins | **Use** |
| Our own site (`/locket/art/`) | Everyone's art, made smaller by `tools/site-art.js` at each deploy | **Asked first,** then Riot |
| CommunityDragon | League's fonts and where its HUD has things, for the marks over the game (F16) | **Fonts once,** places once per patch, then from disk |
| U.GG, Lolalytics, Blitz, Mobalytics and others | – | **Don't scrape.** Their terms forbid it |
| Riot match API | – | **Not now** (section 2) |

### OP.GG calls (measured 23 December 2026)

| Call | Gives | Compressed | Time |
|---|---|---|---|
| `lol_get_champion_analysis` | One build | about 0.5 KB | 0.5–0.9 s |
| `lol_get_lane_matchup_guide` | About 50 matchups, several rune pages, items for this enemy, tip | 3–7 KB | 0.7 s |
| `lol_list_lane_meta_champions` | Win, pick and lane rates for every champion and lane | 8 KB | about 0.6 s |
| `lol_get_champion_synergies` | How a champion does with its commonest partners in one lane | not measured | not measured |

- For the whole role (F6) the enemy laner's guide and one synergies call for each locked teammate are asked for, one at a time, after your own champion's, and only until you lock in. The synergies aren't in our shared cache.

- The matchup guide answers in plain JSON. The others use the `class …` format that `opgg.rs` parses.
- The matchup table in a guide is the same whichever opponent you ask about; the items and runes change.
- Never send a `tier` for ARAM: with `emerald_plus` Ashe had 1,243 games instead of 23,448. ARAM needs `position: "mid"`.
- Without a `tier`, ranked results match `emerald_plus`. `all` has about four times the games. The matchup guide has no `tier` option.
- Items per slot in the guide have far more games than whole three-item builds. Use the slots.
- Asking for `data.counters_meta` causes a warning. It arrives by itself when samples are too small.
- It states no rate limit or uptime. Send `client_app: "locket/<version>"`, one request at a time, and back off on errors.

### What's saved

In `%LOCALAPPDATA%\locket`:

| Data | Fresh for | Limit |
|---|---|---|
| Builds, by champion, lane, mode and rank | 12 hours | 800 files with the next three, about 2 MB |
| Matchup tables, guides and teammates' partners | 24 hours, or a new patch | |
| Lane list | 24 hours | |
| The daily file (`ahead.txt`), used where nothing newer of the above is saved. Its age counts from when it was made | As the above | One, under 1 MB |
| Names and item types, reduced to needed fields, and the few read at each start (`names.json`) | Until the next patch | Two patches |
| Icons, one file each whatever the patch. After a patch each is compared by size with Riot's, and only those that changed are fetched | Forever | None: about 18 MB |
| Icons as the last windows drew them (`icons/ready.bin`), written when the window closes | Until one of them changes | 3 MB |
| Picks (`picks.json`: champion, lane, time) | Forever | Last 300 |
| Results (`history.json`, F10), chosen styles, champions added or taken off (`own.json`), your name, rank, mastery and skins (`me.json`, deleted with the results), settings, the window's size (`window.json`) | Forever | – |
| Log (`log.txt`: starts, imports, failures) | – | 64 KB |

- Old data still works when OP.GG doesn't answer; it's labelled, not hidden. The last complete patch stays until the new one is fully saved.
- Write to a temporary file, then rename. A damaged file is dropped and fetched again.
- Never import saved data that doesn't match the current champion, lane and mode.

## 7. Performance and slow internet

| | Measured | Limit |
|---|---|---|
| Tray CPU, idle | 0.000 s over 15 s | Same |
| Tray memory | about 7 MB | 10 MB |
| Window memory | 64–67 MB, up to 76 MB with pictures to download; maximised 71–72 MB, but 82 MB in 2 of 7 runs | 80 MB |
| Window CPU, idle | 0.004 s over 5 s | 0.05 s |
| Open and import, at the first size (980x860) | 0.49–0.53 s CPU on a quiet PC; maximised 0.66–0.70 s, and 0.75–0.76 s the first time at that size | 0.7 s at the first size; `e2e` fails above it |
| The same, first time you pick a champion | 0.56–0.63 s, with 9 pictures to download | 0.7 s |
| The same, right after installing | 0.76–0.82 s, with 72 pictures to download | **Over** |
| The lane playing, first 13 s after an enemy shows | 5–6% of one core, 4–8% maximised | 10% |
| Saved build on screen | Under 100 ms (a test) | 100 ms |
| New build, no saved copy | Answer or clear error within 5 s | 5 s |
| Marks: CPU in game | 0.06–0.08 s over the first 15 s | 0.5% of one core |
| Marks: memory, frame rate | Not measured in a real game | 25 MB more, 2% lower |

A feature that breaks the tray or in-game limits doesn't ship. `FRESH=new ./x.cmd e2e` measures a first pick, `FRESH=1` one right after installing.

1. **Disk first, always.** Version checks never hold up the window.
2. **One build request at a time.** Keep only the newest waiting request; merge duplicates. The first is asked for at once; only going from champion to champion waits 0.25 s before each. A matchup is asked for beside it, so a slow one never holds up a new pick's build.
3. **5 seconds in total** for a build in champ select, including one retry. Longer for background work.
    Our cache gets 2 s of it for a build and 4.3 s for a matchup: one nobody asked for lately takes OP.GG 2.5 s, whoever asks. Only when the cache itself is in trouble is it left alone for 5 minutes.
4. **Retry only temporary failures,** with growing random delays. Respect `Retry-After`. Never retry during a game. A matchup that didn't come is asked for once more after a second, as the enemy may be the last to pick.
5. **Icons never block text.** Eight are fetched at a time, as Riot takes about half a second for each, and decoded outside the window. An icon already on disk is decoded at once, until about 8 ms of a drawing have gone: no new one is started after that, and the rest wait for the background. What stayed away is asked for again after a minute, art after 10 s.
    While nothing is going on the pictures are fetched ahead, four at a time: those of your champions' builds, the art of whom the first three meet most, then every rune, every champion's face and every item (once, about 7 MB). Last, one at a time, everyone's art, whom you meet most first (once, about 6 MB), so no pick waits for the line. This also runs before League is open, and when OP.GG is down.
    A picture that fails is passed over and tried again after two minutes; three in a row stop the round. What's fetched ahead waits while the window wants something, and a picture already on its way is never asked for twice.
    A champion's art as it comes is asked from our own site first, in the size the window keeps: 36 KB instead of 109. Riot has the other skins, new champions, and all of it when our site doesn't answer within 4 s, which then rests for 5 minutes.
    Riot has 12 s to answer and 45 s to send a file, so a slow line still gets there.
    On a champion for 0.7 s in a draft, its art, abilities and items are fetched too, so they're there as you lock in. Then, one at a time, the art of the enemies already there and of the 8 most met in that lane (0.3 MB the first time), until the enemy laner is on screen.
    Art still on its way leaves its place empty, with only the light. The champion's small face stands in only when the art couldn't be had.
6. **Trim game data.** `item.json` is two thirds of the start-up download; only needed fields are saved.
7. **Read only the fields we need** from champ select messages, which arrive about once a second.
8. **No internet in game.** The marks read only this PC; pictures they lack are fetched while the game loads. Nothing saved is refreshed then, and no new patch or Locket is looked for.
    Only what's missing altogether for the game that's on is asked for, as when Locket is opened after champ select, and a champion the player looks up.
9. **A mark is drawn only when it changes.** Nothing moves.
10. **The window draws on the processor** (`CpuFirst::Only`). The graphics driver alone took 60 MB, and the CPU use is the same.
    Art is made once for its place and size, solid and pixel for pixel: Rune copies that about a hundred times faster than something see-through or scaled.
    Rune also has a copy of every picture for as long as we keep it, so old ones go soon: portraits share 3.6 MB, and the lane keeps those of its last drawing. Of the small ones 20 stay, or as many as are on screen, and of the icons 200.
11. **Moving things go in fixed steps, and state changes are instant.** Rune otherwise animates every change for 0.7 s at full speed. The one thing it may animate is the drawer of the pick screen, for 0.22 s.
12. **One drawing for each burst.** A whole window costs 20–40 ms to draw. News from League waits until it's been quiet for 30 ms, 100 ms at most. Pictures asked for together come up together; if that takes over
    150 ms, what's there is shown every half second. Both wait outside the window: waking it already draws.
    News that needs a champion's art from disk is drawn when that's read, 15 ms later, and not once before and once after. Art that has to be downloaded isn't waited for.
    Each thing the window wakes up for has one timer of its own (`WakeKey`): timers without a key add up, as every wake sets the next.

## 8. Design

- **It's a build companion, not a wiki,** and a desktop app at every size. Opens as large as it was left; the first time at 980 × 860, or what the screen has room for. Goes down to 600 × 440 with scrolling; 640 × 720 fits beside the League client on a 1080p screen. Two columns from the start, three from 1,180 wide. **A full screen shows more, not just bigger:** there the text grows only once 1,480 × 860 of content fits (about 1.2 times on a 1920 × 1080 screen). The text gets smaller in a wider window only where the third column appears.
- **One screen per moment:** between games, ban, pick, build, in game. Locket moves between them by itself. A new screen needs a moment these can't serve.
- **Every group has its own shape** (curve, board, list, tiles), so you can find it mid-game without reading. More information means more to see, not more sentences.
- **Items are one thing, like Blitz:** one list in buying order.
- **No screen is ever just empty.** While something loads or is missing, it shows what is known and says what's coming.
- **Colour is never the only signal.** Verdicts always have a word, or in a list of picks the win rate itself.
- **Hover** any item, rune, spell or ability, everywhere, for its name, price or cooldown, stats and what it does, in Riot's words for the patch, with what each word changes coloured as in the game.
- **Hover a champion's face** for how often it usually wins, in this lane or else its main one, and in how many games. Not in ARAM.
- **Keyboard:** Tab reaches everything, Enter activates, and 1–3 switches builds.
- **The accent is the champion's own,** read from their art in the skin you wear: the strongest hue, skin tones counting for little, at the same brightness for everyone. A hue near the red or green that means bad or good moves to the nearest one that can't be taken for it. Runes light up in their tree's colour instead, and so does the line of what to buy. With no champion at the top it's your main's.
- **The look:** neutral dark greys, Barlow, champion art at the top that throws its own colours on the page, white for what matters. Soft shapes without outlines: a picture spills a little of its colour onto its card, and what's chosen spills more and has a thin edge that fades out. Green and red only mean good and bad; red is also for buttons that delete or quit. Over the game the marks look like League's own (F16).
- **No title bar:** the art runs to the top edge, with Windows' own three buttons on it. That line moves the window and holds settings, and between games the logo and the search: a bar of light glass in the middle of the art, which grows into the search page when pressed. It stays see-through when the page is scrolled: only the window buttons have a shade behind them.
- **One logo,** the white hexagon, also at the top left between games. `tools/logo.js` makes every copy, with the version Windows shows.
- **Something has to give.** The main answer must still read in two seconds at 640 × 720. If an addition slows that down, shorten it, move detail to hover or leave it out.
- **Reuse before inventing.** A new pattern replaces an old one; it doesn't sit beside it.

## 9. Riot's rules

From Riot's developer policies, read 23 December 2026. Riot says it will rewrite them in 2027, so check again before release.

| Rule | What Locket does |
|---|---|
| Don't dictate decisions; offer several choices | Always shows alternatives; never picks or bans without the player's press |
| No "taking actions on your behalf" (Riot support) | "Accept matches for me" does, for those who turn it on. The user decided to have it; Riot names no such feature, so say so when registering |
| Don't identify hidden players | Never looks up or shows names in champ select, or when streamer mode hides them, and never links a searched player to a hidden enemy. Live opponent profiles and `Name#Tag` lookup via the local client, or OP.GG while League is closed (in memory only, never saved, custom games excluded) are a user decision to declare when registering |
| Don't track enemy cooldowns | Never shown or estimated in game. A base cooldown on hover before it is static data |
| Overlays may show "static data that is available prior to the game" | The lane tip and the curve are, and the objectives' spawn times. The rest isn't: the gold to your next item, minions, gold leads from the scoreboard, and what the game's own events say has been taken. The user decided to have them (F16); say so when registering |
| No "drawing conclusions for you during gameplay" (Riot support) | Marks show numbers and the plan made before the game, not what to do about the enemy |
| Don't show win rates for augments or Arena items | Neither is shown |
| No game memory access (blocked since 6 October 2026) | Uses only the local client APIs |
| Register products that serve players | **To do: blocks release** ([SHARING.md](SHARING.md)) |
| Show Riot's legal notice where players see it | In Settings, the README and the website |

## 10. Where things are in the code

Two processes, one exe: the window, and a tray without a window or the GPU. JSON files, no database, no async runtime.

**When something breaks:** after a crash Locket comes back in the tray by itself. A window that crashes within a minute of opening isn't opened again by League or champ select: the tray imports without it, and the saved builds, drawn icons and window size are thrown away, as a damaged file would crash it every time. A tray that crashes within a minute stays closed. League's client can hang up while it runs on; Locket listens again within a second and the draft stays as it is.

| File | Job |
|---|---|
| `engine.rs` | Watches League and tells the window what to show. What the rest of the engine shares is here |
| `engine/builds.rs`, `advise.rs`, `import.rs` | Asks OP.GG for the build with one worker; who you face and the advice for it; runes, items and spells into League |
| `engine/act.rs`, `accept.rs` | Declares, bans and locks in when the player pressed for it; accepts matches where they turned that on |
| `engine/ready.rs`, `swiftplay.rs`, `browse.rs`, `demo.rs`, `view.rs` | Your champions, fetched ahead; Swiftplay's two; looking a champion up; made-up drafts; what the window gets, and the settings. `engine/tests/` has a file for each |
| `league/lcu.rs`, `opgg.rs`, `statics.rs`, `me.rs` | League's client, OP.GG and our cache, Riot's names and icons, who you are |
| `league/cache.rs`, `ahead.rs`, `words.rs`, `players.rs`, `riot.rs` | Saving; the daily file; what an item, rune or ability does; everyone's rank for the loading screen; Riot's small icons |
| `advice/pool.rs`, `draft.rs` | The champions you play; both teams, bans and lanes |
| `advice/matchup.rs`, `picks.rs`, `counter.rs`, `styles.rs` | Verdicts; counterpicks and bans; item reasons; build styles and what goes with a keystone |
| `advice/history.rs`, `farm.rs` | Your results, and what they're compared with |
| `advice/cards.rs`, `combos.rs`, `duels.rs`, `play.rs`, `power.rs` | A card per champion; its combos; the answer to the enemy laner and how it moves; when each is strong |
| `game/live.rs`, `hud.rs`, `panel.rs`, `overlay.rs` | Reads the running game; where each mark goes; draws them; keeps them up to date |
| `ui/home.rs`, `past.rs`, `find.rs`, `draft.rs`, `build.rs`, `settings.rs` | One file per screen. `lane.rs` has the face-off and curve, `looks.rs` its pictures, `runes.rs` the rune board, `tip.rs` the hover card, `kit.rs` shared parts, `demo.rs` the scenes |
| `installer/` | A small program of its own, without Rune: what players download, and the uninstaller |
| `report.rs`, `update.rs`, `signed.rs`, `win.rs` | The log and report, getting the newest version, whether it's really ours, and Windows itself |
| `otel.rs` | How long each part takes, in the file `LOCKET_OTEL_FILE` names and nowhere else. Off without it. Only numbers and words from our own code, so no name or id can get in |

## 11. Sources

- The research behind F5, F8, F16 and F17 is in git: `git log --diff-filter=D --name-only -- docs/research` names the files and the commit that took them out; `git show <commit>^:"<file>"` shows one.
- MachineLoLing on [blind picks](https://youtu.be/3t5dEYyLua0), [pick order](https://youtu.be/j7tOMY-HAsk) and [scaling](https://youtu.be/6mW51fHz7yk): the method behind F4 and F6, checked again on OP.GG's numbers.
- [OP.GG MCP](https://github.com/opgginc/opgg-mcp), [League client schema](https://github.com/dysolix/hasagi-types)
- [Riot League docs and policy](https://developer.riotgames.com/docs/lol), [general policies](https://developer.riotgames.com/policies/general), [December 2026 update](https://developer.riotgames.com/devrel-update-december-2026.html), [memory access change](https://support.riotgames.com/en-us/riot/performance/game-memory-access-removed-for-third-party-apps)
