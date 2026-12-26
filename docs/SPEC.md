# hexlite spec

Status: draft, 23 December 2026. Describes what hexlite should become. Section 2 says what exists today.

## 1. What it is

**hexlite answers three questions in champ select, on a weak laptop with slow internet:**

1. Who should I pick into this?
2. How do I build and play it into this enemy?
3. Can I trust that number?

Then it puts the answer into League, and keeps the few facts you need on League's own screen while you play.

### Principles

- **The answer first.** One line you can read in two seconds, with details below it.
- **Every win rate shows its game count.** Too few games means no verdict, not a confident wrong one.
- **Yours first.** Suggestions start from your champions and your games. OP.GG's numbers support them; they don't replace them. Two players in the same draft should see different suggestions.
- **Highlight, don't dictate.** Show the decisions that matter with the choices around them; never pick, ban or act for the player. Riot allows highlighting with multiple choices and forbids dictating (section 9).
- **Never touch what's yours.** Only pages and item sets that start with `hexlite` are replaced, and not if you edited them.
- **Instant.** Champ select should never wait for OP.GG if hexlite has seen the champion before.
- **Over the game you shouldn't notice it's hexlite.** A few marks in League's own fonts, colours and gaps, each where you already look (F16). Never an enemy's cooldown.

### Why use this instead of the others

No free tool we looked at does all of this in one place: read the draft, give a matchup verdict,
offer a champion's real build styles, import the one you choose, and explain the items that suit
this enemy. Blitz has named styles, Lolalytics has the most open matchup data, and OP.GG Desktop
adapts to the enemy. hexlite aims to combine those ideas, without ads or a browser engine.

### Who it's for

A player with a small champion pool, mainly mid lane, on a low-end machine. All five lanes work.

## 2. Today

Import, early fetching and the tray were seen working in the real client on 23 December. Everything else is tested against a simulated one.

- Imports one rune page, one item set and summoner spells on lock-in. Flash keeps its key.
- Builds and game data are saved: shown from disk first, refreshed after 12 hours or a new patch.
- Reads the draft: enemy laner, verdict, tip, items for this enemy with reasons, up to three rune pages (F4–F8, F12).
- Two ways to play for eight champions, and your choice is remembered (F14).
- What to do against the enemy laner, from both champions, for all 173: acted out by the two portraits at the top of the window, and in two lines on the loading screen. A good player still has to check the cards.
- Shows who is stronger in the lane, level by level, as a curve between the two champions (F17).
- Runes on a board laid out like the client's, with the picks joined by a line.
- Hover any item, rune, spell or ability for what it does, its price or its cooldown.
- Every moment has its own screen, at any window size: between games, ban, pick, locked in, ARAM and in game.
- Between games, press one of your champions to look up its build. Nothing is imported.
- Opened during a game, the window shows that game's plan with what to buy.
- `./x.cmd demo` shows all of it with a random usual matchup, without League.
- Marks over the game (F16): ranks on the loading screen, then the next skill, next item, minions and gold leads. On by default, not yet tried over a real game.
- No Windows title bar: the art runs to the top edge, with Windows' own three buttons on it.
- Ranks your champions for the lane, says when one is better picked late, and suggests bans with a reason (F6, F9).
- Keeps your results on this PC and shows your record (F10).
- Compares the ARAM bench by win rate (F15).
- Builds from Emerald+, your own rank or all ranks (F13). Starts with Windows if you want (F11).
- Lane switcher, import toggles, tray, and "Open in champ select".
- One exe with two modes. The tray has no window and doesn't use the GPU.
- When a game starts the window goes to the tray. Opening hexlite again, from its exe or the tray icon, puts the window in front.
  The one that comes by itself in champ select goes over the other windows too, but leaves the keyboard to League.
- Opened during a game the window stays, and so do the marks over the game (F16).
- One logo, the gold hexagon, in the exe, taskbar, tray, Settings and website. `tools/logo.js` makes them all, with the version Windows shows.
- Settings shows the version, says that closing the window keeps hexlite in the tray, and has a button to quit.
- **Report a problem** in Settings copies the version, the settings and a small log, without your Windows name or long ids, and opens a form on GitHub. Nothing is sent by itself.
- "hexlite X is out" shows on the first screen, the build and Settings, never while banning or picking, and beside a failed import that an update could fix.
  **Get the update** opens the website; hexlite downloads nothing itself.
- With League in full screen nothing can show over the game, so the first screen and Settings offer **Use Borderless**. It changes one line of League's `game.cfg`
  (`WindowMode` 0 to 2), only when pressed and never during a game. During a game the window says where to change it by hand.

Problems to fix, found while writing this spec:

| Problem | Where | Effect |
|---|---|---|
| Nothing known | | |

## 3. The experience

### Before queue: get ready quietly

When the League client opens, the tray refreshes your **pool**: the champions you play, each with your
lane. It starts from your champion mastery, then learns from the champions you take into games. A pick
counts for half after a month, and one recent game outweighs any old mastery. So the first pick of the
day, or of a new patch, is as quick as any other. You can star or remove champions (not built yet).

- **What's fetched:** builds for the top ten that are a day old, from an older patch or missing. One at a
  time, only between games. It stops for champ select, a game or an error, then rests for half an hour.
- **Your lane first:** when League assigns no lane, hexlite uses the lane you usually play that champion
  in, and OP.GG's most popular one otherwise.
- **It stays on this PC.** ARAM isn't counted, because it deals the champions out.
- **Matchups too:** one guide a day for each of the ten, and guides against four common enemies for the first three, once per patch.
  Comparing those four is what tells an item for this enemy from one that's always bought.
- **Pool check:** the Ready screen marks which of your champions are safe to pick early and which are better picked late (F6).
  If none are safe, it says so here, between games, when you have time to do something about it.

### While picking: who should I pick?

Your champion stands alone at the top: this screen is about whom you pick. The enemy laner is worked out from the lanes each enemy
champion is played in (F5). Until that's clear every enemy shows with their chance, and one press says who it is.

```
┌──────────────────────────────────────────┐
│ Who's in your lane?  Zed 64%  Vi         │
│                                          │
│ BEST SO FAR                              │
│ ★ Annie   Good    1,089 games   you 2–0  │
│ ★ Ahri    Even    4,119 games   you 3–1  │
│   Swain   Even?     220 games   no games │
│                                          │
│ YOUR BANS                                │
│   Katarina   beat you 3 of 4             │
│   Yasuo      hard for Swain, common      │
└──────────────────────────────────────────┘
```

Zed figures and game counts are real (OP.GG, patch 16.24). Your record and the bans are placeholders. Bans show only during the ban phase, before the enemy laner is known; they share a drawing here to save space.

- **No enemy laner yet:** rank your pool by how safe each champion is as a blind pick, and list what it fears.
- **Not clear yet:** rank it by all enemies at once, each for as much as they're likely to be in your lane (F6).
- **Better picked late:** if you're hovering a champion that depends on its matchup and the enemy laner hasn't shown, say so and
  point to the safe one in your pool. The moment: someone offers to swap pick order.
- **Picked and banned champions** disappear from the list.
- **Picking stays in the League client.** hexlite never picks or bans for you.

### After picking: how do I play it?

```
┌───────────────────────────────────────────────┐
│ (art)      Play safe until level 9      (art) │
│       Even lane  51.1% of 4,119 games         │
│       curve: green ahead, red behind          │
│ Ahri     Level 1    6    11    16   18  Darius│
├───────────────────────┬───────────────────────┤
│ Go in: E misses   26s │ Leave: 3 bleeds       │
├───────────────────────┴───────────────────────┤
│ Q > E > W   Q E W Q Q R ...                   │
│ rune board, as in     │ Buy, in order         │
│ the client, picks     │ ▢ Lost Chapter  1,200 │
│ joined by a line      │ ▢ Luden's Echo  2,750 │
│ Spells  Start  Boots  │ ▢ Steelcaps, against ○│
└───────────────────────┴───────────────────────┘
```

- **Lock-in imports the selected style**, as now. "Popular" is selected unless you chose another for this champion before.
- **Switching style re-imports straight away.**
- **Until it's clear who's in your lane** you stand alone at the top, with the build for anyone. Then the enemy laner joins you there.
- **If the enemy laner appears after you lock in,** the verdict and items update. Your runes do not change by themselves; a "Use runes for Zed" button appears if there's enough data.

### In game: marks on League's own HUD

You spend most of your time here. The window closes, and a few marks join League's HUD, each in the place
your eyes already go to. They use League's fonts, colours and art, so you forget they're an overlay.
The design is in `design/overlay.js`; its pictures are laid over a copy of the HUD.

| Moment | Your question | What you see, and where |
|---|---|---|
| Loading screen | Who are these people? | On every card above League's name: rank, how much they win, and one thing about them ("Only plays Zed", "Lost last 4") |
| Loading screen | What does my opponent do to me? | On their card: "Hold your E / Until their W is used" |
| The lane | Can I fight? | By your portrait: "Play safe until level 12". Gone at that level, and after 14:00 |
| Level up | Which one? | League's own button for it is lit; the others step back |
| Any time | What am I saving for? | The next item, faint, in the first free place of your inventory, with the gold still missing |
| Farming | Am I behind? | After League's minion number: "+6" against your own usual by this time |
| Holding Tab | Who's ahead? | Between the two sides: gold in items, each lane and the team. Plus and blue is yours, minus and red is theirs |
| In the shop | What next? | League's own shop shows our item set, as today |

- **Left out:** runes and the starting item (already chosen), the verdict and win rates (nothing left to decide with them).
- **Never over the game:** enemy cooldowns or ultimates, "buy now" or "fight now" messages, power-spike alerts, guesses
  about waves or the jungler, names, ads, sounds.
- **Off switch:** "In game" in Settings.

### After the game: remember

hexlite saves the result with your champion, enemy laner and style, on your PC only. Next time you
see "You: 3–1 into Zed".

### Review, 23 December

The user's notes on the first build of the app. They outrank older text in this spec.

1. **Items are one thing, like Blitz.** The app split them into Start, First trip, Boots, Build, Fourth, Fifth and Sixth. Show one row, as the mockup does. The item set in League's shop holds the rest.
2. **Too basic, too little information.** The app had dropped things the mockup shows: how well you know each champion, who your team needs, and the font. More information means more to see, not more sentences.
3. **What's shown in game is a main part, not an extra.** It's where players spend their time. It's on by default, and it gets the same care as Pick and Build.
4. **Check the app against the design and this spec, with pictures.** See section 8.

## 4. Features

**P0** makes what exists reliable. **P1** is the reason to use hexlite. **P2** makes it feel personal. **P3** needs research first.

| # | Feature | Priority | Source |
|---|---|---|---|
| F1 | Instant builds, even when OP.GG is slow | P0 | Local cache |
| F2 | Safe import | P0 | League client |
| F3 | Trust labels | P0 | OP.GG game counts |
| F4 | Matchup verdict | P1 | OP.GG matchup guide |
| F5 | Enemy laner detection | P1 | League client + OP.GG lane list |
| F6 | Counterpicks from your pool | P1 | OP.GG + champion mastery |
| F7 | Items for this enemy, with reasons | P1 | OP.GG + Data Dragon |
| F8 | Matchup tip | P1 | OP.GG matchup guide |
| F9 | Ban suggestions | P2 | Your games + OP.GG |
| F10 | Personal record | P2 | League client, local |
| F11 | Start with Windows | P2 | Windows |
| F12 | Whole-team view | P2 | OP.GG + Data Dragon |
| F13 | Choice of rank | P3 | League client + OP.GG |
| F14 | Build styles | P3 | Matchup guide, our own list |
| F15 | ARAM bench help | P3 | OP.GG |
| F16 | Marks over the game | P1 | Saved build, Live Client Data, League client |

### F1. Instant builds, even when OP.GG is slow

The pick timer is short, and OP.GG can be slow or down while League works fine. With no internet at all
League doesn't run either, so that case gets no features, screens or tests.

- Show saved data at once, refresh it in the background, and update the screen only if it changed.
- Data older than a day, or from an older patch, says so: "Saved 2 days ago, patch 16.23".
- With nothing saved and OP.GG not answering, say so within 5 seconds.

### F2. Safe import

The moment: you lock in, the timer is running, and you go into the game with whatever is on the page.

- Write the new `hexlite` page first and remove the old one only after that. With every slot used, write over our page.
- Never touch the player's own pages. If they fill every slot, say so.
- If the player changed the `hexlite` page, an automatic import for the same champion and lane keeps their version.
  "Import again" replaces it.
- A background refresh never resets spells the player picked after the import.
- Say what worked and what didn't: "Items and spells imported. Couldn't import runes: …". When all went well that's a tick and "Imported" under your champion's name, with the rest on hover.
- No Undo: the player's own pages are never changed, so going back is one click in the client.

### F3. Trust labels

| Games | Shown as |
|---|---|
| Under 30 | "Too few games", no percentage |
| 30–99 | Percentage in grey, "low sample", no verdict |
| 100 or more | Percentage and verdict. Matchups with 100–249 games look unsure (F4) |

These count **everyone's** games on OP.GG. The player's own games have their own rules:

| Yours | Shown |
|---|---|
| Record, "you 3–1" (F10) | From your first game in that matchup |
| Ban, "beat you 3 of 4" (F9) | They beat you at least twice, and more often than not |

The first table applies to every OP.GG number: runes, items, spells and matchups. It matters now: in one saved
Aatrox build the runes have 32,980 games but the core items only 67.

Later item slots look better than they are, because players who reach a fifth item are often
already winning. So hexlite orders items by how often they're bought, and never compares an item's
win rate with the champion's overall win rate.

### F4. Matchup verdict

One OP.GG call returns the champion's results against about 50 lane opponents, so one saved answer
covers nearly every matchup. The same call for the *enemy* champion lists what beats it.

Small samples are pulled towards what we'd expect from the two champions' overall strength:

```
expected = my lane win rate − enemy lane win rate + 50%
adjusted = (wins + 750 × expected) / (games + 750)
```

- **Good:** adjusted is 52% or more. **Even:** 48% up to 52%. **Hard:** under 48%.
- The verdict uses the adjusted number. The screen shows the word and the game count; the real win rate is on hover.
- Example: Swain into Katarina is 77 wins in 176 games (43.8%). Adjusted, that's about 49%: Even. 176 games can't show more.
- 750 is measured. Once luck is removed, matchups differ from expected by about 1.7 points in mid and 2.0 in top
  (25 most-played champions each, patch 16.24), and the best pull is 0.25 / spread². In a simulation it got
  21–25% of verdicts wrong, against 26–29% with the old 200. So a verdict is a lean, not a fact.
- The median matchup has 600–800 games, where luck alone moves the result by 3.5–4 points either way (95%).
  Never call one a counter from its raw win rate, and never narrow matchups to a high rank: that adds mostly noise.
- 48 and 52 are still starting points.
- **Unsure:** under 250 games of that matchup, at least three quarters of the verdict comes from how strong the two champions are overall, not from the
  matchup. Show it with the same dashed "not sure" look as the lane guess. 250 is a starting point.
- Junglers get the same verdict as everyone else.

### F5. Enemy laner detection

- Read the enemy team, bans and pick order from the champ select session.
- **Only locked picks count.** An enemy who hovers may still change, so they're neither your opponent nor taken from your list.
- Try every way to assign the enemies to the five lanes, each for as much as those champions are played there. That gives every enemy a chance
  to be in your lane, and what's left is the chance that yours hasn't picked.
- **OP.GG's lane list leaves out the lanes a champion is rarely played in.** Those come from `assets/lanes.json`: 6,611 ranked games, Diamond and up, counted by
  `tools/lanes.js`. The listed lanes keep OP.GG's numbers. Count again after a season that moves champions around.
- **Named from 80%, or when the player presses one.** Below that nothing in the build changes for a guess: no items, runes or verdict.
  From 10% an enemy's chance shows beside their face; when nobody reaches it, the enemy laner "hasn't picked".
- The player can always change it. A manual choice stays until champ select ends.
- For bot lane, show the enemy marksman and support together: "Caitlyn, with Leona", with the best answer to the other one beside your own opponent's.
  Whichever of the two is clear first shows alone ("Facing Leona"). Verdict, items and runes still go by your own opponent, as OP.GG has no numbers for the pair.
- A jungler reads "their jungler" and "matchup" instead of "in your lane" and "lane".
- Measured on 90 real ranked teams (`tests/drafts.json`): the likeliest of a whole team is right for 406 of 450 laners. 370 of them are named, 98% of those rightly;
  with three enemies showing, 94%. On 4,021 other games filling the gaps took it from 87.4% to 89.9%. Trained models added nothing to that
  (`docs/research/reports/Guessing the enemy laner.md`).

### F6. Counterpicks from your pool

- With a known enemy laner: sort the pool by adjusted win rate, then by games, with your own record beside each (F10).
- While it's unclear who that is: sort by the win rate to expect, which is the adjusted win rate into each enemy times their chance, and
  the champion's average in this lane for the chance that nobody has picked. Betting on the likeliest one alone loses more games.
- **Only champions you play.** No "also strong into Zed" list: people playing a champion for the first time do badly all game,
  and a typical matchup is only worth about 2 points. How rarely you've played one decides whether it's in your pool; it isn't a score.
- Without a known enemy laner: sort by the **chance of a Hard lane**, lowest first. Don't count Hard matchups: luck creates false ones. In our
  simulation counting overstated the share of counters by 8 points; the method below was within 1.

```
off    = win rate in a matchup − expected            (for every opponent)
spread = √( average of off² − average of luck² )     luck² = expected × (1 − expected) / games
chance = normal curve below 48%, centred on my lane win rate, as wide as spread
```

  Averages are weighted by how often each opponent is picked, and `off` is centred on its own average first.
  It uses only the saved matchup table and lane list, so it needs no new requests.
- Spread (mid, patch 16.24): Ahri 1.2, typical 1.7, Yasuo 2.6. In top: Aatrox 1.3, typical 2.0, Malphite 2.9.
  Only tested on tables of 30,000 games or more; below that, don't rate safety.
- **Low spread is for picking early, high spread for picking late.** Once the enemy laner is known, spread no longer matters:
  use the matchup. Go by the champion, never by the role ("jungle and bot pick first" is a poor rule).
- **What it fears:** name a champion only if it's common and Hard after adjusting. One or two at most.
- Only list champions the client says you can pick.
- Pool size: 3–15 champions per player, with a lane for each.
- **Autofilled** into a lane none of your champions is for: champions you've played that also fit this lane come first, then what's strong and common in it.
  That's the one exception to "only champions you play", as there's nothing else to offer. One you never played says "New to you". Bans that your own games don't fill are the strongest common ones there.

### F7. Items for this enemy, with reasons

- List items bought clearly more often into this enemy than into others, with at least 100 games.
- "Into others" is the average over the champion's other saved matchups. With fewer than three saved, show plain popularity and don't claim it's a counter.
- Give a reason only when a simple rule supports it: armour into physical damage, magic resist into magic damage, anti-heal into heavy healing. No rule means no reason shown.
- Healing champions come from a small reviewed list in the app.
- **Support:** World Atlas is the start and its upgrade is in the list and in the item set, after about two items and without a price. Which of the upgrades is a rule by hand in
  `counter.rs` (healers, tanks, attack damage, the rest), not a statistic: OP.GG doesn't say. **Bot:** seven items, as boots have a place of their own.
- At most three items, in the same row as the rest of the build in the item set, with the other suggested items and without starting items. The window shows one of them, in the same row as the rest.

### F8. Matchup tip

- Every matchup shows one answer of our own in a few words, made from both champions: "Hold your E. Until their W is used." `advice/duels.rs` decides it, with no network. Other answers wait in a small row under it; a press plays one.
- The two portraits at the top act it out: they lean in, sidestep, light up when hit and go grey when stunned, with Riot's own ability icons flying between them. There's no box, no footage and no ability drawn by us. It plays three times (13 s), then stands still at the moment that explains it. It never moves when Windows asks for less motion.
- Hovering the answer shows OP.GG's tip for the matchup, word for word. It is never stored rewritten. The source isn't named there: it's no use to a player with 30 seconds left. The website credits OP.GG.
- Some matchups have no OP.GG tip (Swain into Zed, for example). Then there's nothing to hover, and our own answer still shows.
- Guidelines are decided before the game. The marks over the game (F16) repeat them word for word and never react to what the enemy does.
- Ignore OP.GG's "lane advantage" field for now. For Swain into Zed it named Zed while also calling the lane "even".

### F9. Ban suggestions

The moment: the ban timer is running and you're hovering the champion you want to play. Which ones ruin *your* game?

- Show two or three, each with its reason, from these sources in this order:
  1. **Who kills you early** (before 14:00): "Kills you early" for your laner, "Ganks you early" for anyone else. At least two games against them,
     and one early death a game more than you usually have. If you die early to everyone, no ban fixes that. One game's result depends on nine other
     players; how your lane went depends mostly on two, so this shows a weakness in fewer games. Dying late or losing late never becomes a ban.
     Known only for games with "In game" on (F16), from Riot's local game data.
  2. **Your own results:** a laner that beat you in at least two games, and more often than not. "Beat you 3 of 4".
  3. **The champion you're hovering:** `pick share × (50% − adjusted)`, so a rare nightmare doesn't beat a common problem. "Hard for Yasuo, common".
  4. **Your pool,** when nothing is hovered: the same sum, averaged over your champions.
- Leave out champions already banned, and those a teammate is hovering.
- Two players on the same champion can get different bans. That's the point.
- **Don't promise wins.** On OP.GG's numbers the best matchup ban is worth about 0.1 points of win rate on average (50 champions,
  patch 16.24). A ban is for a game you'd enjoy more, so show the reason, never a percentage gained.

### F10. Personal record

- In a bot lane both enemies are saved, and either one can become a ban (F9). The record and "beats you" on the first screen stay with your own opponent.
- Save result, champion, enemy laner, style and patch, and for the last games: score, minions a minute, items, length, early deaths and
  when the first big item was there. No names of other players.
- **Last games** on the first screen: a row each with keystone and items, first item, CS/min, KDA and the result. The small window leaves out the build
  and the first item. Hovering says what each number is compared with. Games saved by an older hexlite keep those places empty.
  - CS/min is green from 85% of what the champion's best players get, red under 70% (`assets/farm.json`, Master and up). That number is for all lanes together,
    so there's no colour for supports, for champions with under 4 a minute, or in a lane where less than half of their counted games are played
    (80% for a champion that's farmed differently from lane to lane).
  - The first item is anything with parts that costs 2,000 gold or more. Green a minute sooner than your average in that lane, red a minute later, from three games.
    The process behind the marks (F16) sees it bought, so a game where hexlite came in after that has none.
  - Two or more deaths to enemy champions before 14:00 show in red in place of "KDA".
- Show the record next to the global number, never mixed into it. It's a memory, not a verdict: a coin flip gets 3–1 or better
  31% of the time. So no colour, no "Good", and it never changes the order of picks. It does feed bans (F9).

### F11. Start with Windows

A toggle, off by default. Starts in the tray.

### F12. Whole-team view

One line on the enemy team: "4 physical, 1 magic · heavy healing". It adds the matching item to F7
when the whole team justifies it, not only the laner.

### F13. Choice of rank

- Setting: **Emerald+** (default), **My rank**, or **All ranks**.
- "My rank" reads your solo queue rank from the client. Unranked players get All ranks.
- If your rank has under 100 games for a build, use the next wider group and say so: "Emerald+, not enough Silver games".
- The screen always names the rank used.
- **Limit:** OP.GG's matchup guide takes no rank, and its lane list ignores one (identical answers for seven rank groups, 23 December). So builds can follow the setting, but verdicts, bans and blind picks can't yet. Label matchups with their own rank group. Asking OP.GG for it is optional.
- Expect little from it: for 11 champions, win rates in Silver and Emerald+ differed by 2 points at most.
- Save the rank with every cached build from the start, so adding this later doesn't mean changing the cache.

### F14. Build styles

The moment: you lock in Kayn and want Red, but the popular build is Blue, or a mix of both.

- Champions with two real ways to play get two buttons where the rune pages are. One click changes runes, items and boots together.
- **Eight have them today:** Kayn, Shaco, Varus, Vayne, Udyr, Nocturne, Miss Fortune and Malphite. All 173 were screened,
  21 checked in top players' games (20 games from 3 players per style). AP Malphite is thin: 14 games from 4 players.
- **Left out:** Katarina (one player), Galio, Volibear and Swain (unclear). Senna, Ashe, Ekko, Pantheon, Jarvan and Seraphine only looked split.
- Which items and keystones belong to a style is a list in `styles.rs`, checked by a person on big patches. Buying order and rune
  pages come from the matchup guide, so they stay current. No extra requests.
- The guide alone can't pair runes with items: it got the keystone right 7 times out of 12.
- **Everyone else** has OP.GG's two or three most-used rune pages, and the items follow the page: start, core, boots and late items change
  where players clearly buy something else with that keystone, and the item set in League with them. Each card then shows the item
  that tells it apart. Where the sample shows no clear difference the items stay the same, because then they are the same.
- What goes with which keystone is in `assets/fits.json`: a sample of ranked games of Master players and up, from OP.GG's records of single
  games (keystone and final items of all ten players, no names kept). `tools/fits.js` makes it, and its `check` tells how much is luck (about 5%).
  A player's games count for less the more there are, so one main's habit isn't taken for a rule. The order in an inventory says nothing about what was bought first. Which item comes first, second and so on
  stays with the matchup guide, weighed by how much more or less it's bought with that keystone. Take a new sample on big item patches.
- What you choose is there again next game, per champion and lane. The popular build is the default.

### F15. ARAM bench help

The moment: a champion lands on the bench and you have seconds to decide whether to swap.

- One row under the header: your champion and the bench, each with its ARAM win rate, best first. Yours is outlined. Games on hover.
- OP.GG has 65,000–90,000 ARAM games per champion, so these numbers need no correction.
- One request per champion on the bench. Its build comes along, so after a swap it shows at once.
- Swapping happens in League. Augment win rates are off the table: Riot forbids showing them.
- ARAM: Mayhem uses the same bench as far as we know; not checked in the client.

### F16. Marks over the game

Section 3 says what shows and when. This is how it works and what must still be proved.

**Data.** Riot's Live Client Data API (`https://127.0.0.1:2999/liveclientdata`) once a second, and four times a second
while a skill point waits: your gold, levels, items and minions, and everyone's items from the scoreboard. While the game loads, the
League client on this PC gives each player's rank and last 20 games. No memory reading, no screen reading, no injection.

- **People.** Names are never read or shown. Accounts and ranks stay in memory and are gone after the loading screen. Someone without an account in the client's answer gets no marks.
- The client often says others have no losses. Then it's "Won 12 of last 20" instead of a season's share.
- "Only plays" is 7 of 10 of their last games, "main" 4 of 10. A streak counts from 3.
- **Minions.** Your usual is from your saved games in that lane, or your last games in the client; at least three. League tells other programs only every tenth minion, so the difference is taken when the number moves. Not for supports.
- **Skills.** The build's order, corrected for what you really took. Only buttons that can be pressed are touched.
- **Leads** count what items cost, not gold in the pocket, which League doesn't tell.
- **Bot lane:** on the loading screen the other enemy's card has its own answer too.
- **Camp timers are League's own.** Riot's API doesn't say when a camp dies; other apps get that from Overwolf, and reading memory or the screen is ruled out. League has
  timers on the minimap since patch 25.17. When they're off, a jungler sees "Camp timers are off" with a button that turns that League setting on (`HUD.MinimapEnableAllTimers`). It's never changed without that press.

**League's own look.** Two fonts and one picture of HUD parts (0.5 MB) come from CommunityDragon the first time and are kept in `hud/`.
They're Riot's, so they're never in the exe or in git. Without them Barlow stands in and the lit button stays away.

**Places** are on League's own grid (1600 by 1200, anchored like its HUD; 1920 by 1440 for the loading screen), taken from its
layout files. League's HUD size comes from `GlobalScale` in `game.cfg`. **How that number maps to a size isn't documented:**
`hud::size` is a guess until it's measured on a real picture. The loading screen's size and its upper row are measured on one from 25 December. `"hud": 0.9` in `settings.json` sets it by hand.

**Windows.** One small layered window for each mark, drawn on the processor and only when it changes. Always on top, ignores the mouse, never
takes focus. Needs League in borderless or windowed mode. In full screen nothing shows: tried on 25 December with a DirectX 11 stand-in, a window
on top of everything never reached the monitor. Drawing from inside League would work, but that is what cheats do and Vanguard looks for. Changed during a game, they come within 5 seconds.

**Decided 25 December:** the user wants everything on without waiting for Riot, as other apps have the same features. Registration still comes before a public release (section 9).

**Still to try in a real game.** Rethink if any of these fail:

1. Frame rate on the user's laptop drops by more than 2%. A window on top can take away a game's fastest way of drawing.
2. Vanguard complains, or League loses focus or a click.
3. A mark isn't exactly where it belongs: HUD size, the order of the loading screen's cards, the scoreboard's rows.
4. Tab isn't noticed, or somebody plays with another key for the scoreboard.

### F17. When you're strong

**Moment:** picking ("do I want a late champion here?"), locked in, and in game ("do I fight now or wait?").

- Each champion has a strength from 1 to 5 for early, mid and late, the levels or items it jumps at, and a plan of a few words. All 173 are in `src/advice/power.txt`.
- Against a known enemy it's one curve over levels 1 to 18, between the two champions' art: a light that's green and high where you're stronger, red and low where they are, and grey where it's even. It has no axis. The only marks are the levels where it turns, the same ones as in the sentence. What makes each of you jump is on hover. The lane's win rate moves the early part. In a window under about 600 high there's no room for it, and the sentence stays.
- One line above it says what to do: "Play safe until level 9". For a jungler: "Avoid them until level 9", "Fight them before level 12".
- While picking, each of your champions has a small curve of its own against this enemy.
- In game the same sentence stands by your portrait until its last level.
- **It's judgement, not a statistic.** OP.GG has no win rate by game length, and that would mix up strength with who was already ahead. So the curve has no scale and the screen never shows a number for it. A good player still has to check the table.

## 5. Game modes

| Mode | Runes, items, spells | Matchups |
|---|---|---|
| Ranked, Draft | Yes | Yes |
| Swiftplay, Quickplay | Yes, for both champions, in the lobby | From the loading screen on |
| Practice Tool, custom | Yes | When there's an enemy |
| ARAM, ARAM: Mayhem | Yes, where the client allows rune pages (check Mayhem) | No lanes |
| URF, ARURF, Nexus Blitz | "No builds for this mode" until OP.GG's endpoint accepts them | No |
| Arena, TFT, others | "No builds for this mode" | No |

**Swiftplay** has no champ select to speak of, so everything happens in the lobby, where you choose two champions with a lane each.

- Choosing one puts its runes and spells into its place in the lobby, and both item sets into the shop. No rune page of yours is touched. Nothing can be changed once the queue has started.
- What you change there yourself stays; choosing other runes in hexlite puts those in. "Imported" shows only while League says the runes are really there.
- The window shows either build, and a press goes to the other. The tray does all this without a window.
- When the game starts, League says which champion and lane you got. The marks (F16) use that one, with the enemies' lanes.
- Starting items are Swiftplay's own (Guardian's instead of Doran's).

## 6. Data

### Sources

| Source | Used for | Decision |
|---|---|---|
| League client (local) | Draft, imports, mastery, results | **Use.** Not officially supported by Riot, so expect changes |
| Our shared cache (`api/`) | OP.GG's answers, saved for everyone | **Asked first,** 2 s at most, then OP.GG itself. Default ranks only |
| OP.GG MCP | Builds, matchups, tips, lane list | **Main source.** Public, no key, and made for apps to call ([details](SHARING.md)) |
| Riot Data Dragon | Names, icons, item types | **Use** |
| U.GG data files | – | **Don't use.** Undocumented, the terms couldn't be checked, and the file tested (127 KB) had one build per rank and lane, no styles |
| Lolalytics, Blitz, Mobalytics | – | **Don't scrape.** Used as design references only |
| Riot match API | – | **Not now.** Needs approval and a server; usable matchup data takes about 100,000 games per patch |

### OP.GG calls (measured 23 December 2026)

| Call | Gives | Compressed | Time |
|---|---|---|---|
| `lol_get_champion_analysis` | One build | about 0.5 KB | 0.5–0.9 s |
| `lol_get_lane_matchup_guide` | About 50 matchups, several rune pages, items for this enemy, tip | 3–7 KB | 0.7 s |
| `lol_list_lane_meta_champions` | Win, pick and lane rates for every champion and lane | 8 KB | about 0.6 s |
| `lol_list_summoner_matches` | Five full games | 3.3 KB | 1.8 s |

Notes for implementation:

- The matchup guide answers in plain JSON. The others use the `class …` format that `opgg.rs` parses.
- The matchup table in a guide is the same whichever opponent you ask about; the items and runes change.
- Never send a `tier` for ARAM: with `emerald_plus` Ashe had 1,243 games instead of 23,448.
- Without a `tier`, ranked results match `emerald_plus`. Other ranks work, and `all` has about four times the games. The matchup guide has no `tier` option.
- Items per slot in the guide have far more games than whole three-item builds. For Ahri into Zed: 5,630 games for the top first item, 264 for the top full core. Use the slots.
- ARAM needs `position: "mid"`. URF and Nexus Blitz want `NONE`, which the endpoint then refuses.
- Asking for `data.counters_meta` causes a warning. It arrives by itself when samples are too small.
- OP.GG states no rate limit or uptime promise. Send `client_app: "hexlite/<version>"`, as its server asks. Keep to one request at a time and back off on errors.

### What's saved

In `%LOCALAPPDATA%\hexlite`:

| Data | Key | Fresh for | Limit |
|---|---|---|---|
| Builds | champion, lane, mode, rank, patch | 12 hours | 2 MB |
| Matchup table | champion, lane, patch | 24 hours | With the builds |
| Matchup tip | champion, enemy, lane, patch | 24 hours | With the builds |
| Lane list | patch | 24 hours | One per patch |
| Names and item types | patch, reduced to needed fields | Until the next patch | Two patches |
| Icons | patch and path | Until the next patch | 16 MB, oldest removed first |
| Picks (`picks.json`: champion, lane, time) | – | Forever, never sent anywhere | Last 300 |
| Results (`history.json`: champion, lane, enemy champion, won, keystone, patch) | – | Forever, never sent anywhere | – |
| Record, settings | – | Forever | – |
| Newest hexlite version | – | 6 hours | One line |
| Log (`log.txt`: starts, imports, failures) | – | Never sent by itself | 64 KB |

- Old data still works when OP.GG doesn't answer; it's labelled, not hidden.
- Keep the last complete patch until the new one is fully saved.
- **Patch day:** a new matchup table is thin. Blend last patch's in at a lower weight until the new one fills up. First check, on the
  next patch day, whether OP.GG's table already covers more than one patch.
- Write to a temporary file, then rename. A damaged cache file is dropped and fetched again.
- Never import saved data that doesn't match the current champion, lane and mode.

## 7. Performance and slow internet

This section adopts the performance research done for hexlite. Its main finding: rendering is
already cheap, so the gains are in caching, fewer requests and better retries.

### Targets

Baseline numbers were measured with the simulated client.

| | Today | Target |
|---|---|---|
| Tray CPU, idle or in game | 0.000 s over 15 s | Same |
| Tray private memory | about 7 MB | Under 10 MB |
| Window memory | about 50 MB, 68 MB maximised, while a lane plays | Under 80 MB |
| Window CPU, idle | 0.000 s over 8 s | Same |
| Open and import | 0.62 s CPU; 0.86 s the first time you pick a champion, with 65 pictures to download | Under 0.7 s |
| The lane playing, first 13 s after an enemy shows | 6–7% of one core, 8–9% maximised (1920x1200) | Under 10% |
| Saved build on screen | Not possible | Under 100 ms after the pick |
| New build, no saved copy | No limit under 20 s | Answer or clear error within 5 s |
| Data per champ select, saved pool | Not measured | Under 30 KB, without new icons |
| hexlite processes in game | 1 | 1 |
| Panel: extra memory in game | – | Under 25 MB, 80 MB with the Rune fallback |
| Panel: CPU in game | – | Under 0.5% of one core |
| Panel: frame rate | – | No more than 2% lower |

### Rules

1. **Disk first, always.** Version checks never hold up the window.
2. **One build request at a time.** Keep only the newest waiting request; merge duplicates.
3. **Separate time limits.** 5 seconds in total for a build in champ select, including one retry. Longer for background work.
4. **Retry only temporary failures,** with growing random delays. Respect `Retry-After`. Never retry during a game.
5. **Use Rune's own image cache** (`PersistentCache` with `fetch_persistent_scaled`) instead of our icon code. It limits downloads to four at once, decodes off the UI thread and rechecks old files.
6. **Icons never block text.** Show the name until the icon arrives.
7. **Trim game data.** `item.json` is 100 KB of the 149 KB start-up download. Fetch it in the background once per patch and save only names and types.
8. **Read only the fields we need** from champ select messages, which arrive about once a second.
9. **No internet in game.** The pool refresh runs only when the client is open and no game is on. The marks read only this PC; pictures they lack are fetched while the game loads.
10. **A mark is drawn only when it changes.** Nothing moves.
11. **The window draws on the processor** (`CpuFirst::Only`). The graphics driver alone took 60 MB, and the CPU use is the same.
12. **Moving things go in fixed steps, and state changes are instant.** Rune otherwise animates every change for 0.7 s at full speed.
13. **One drawing for each burst.** A whole window costs 20–40 ms of processor time to draw. News from League waits until it's been quiet for 30 ms, 100 ms at most.
    Pictures asked for together come up together. If that takes over 150 ms they're being downloaded, and what's there is shown every half second. Both wait outside the window: waking it already draws.

Optional and low value: replace the 4-second check for the League client with a Windows file
notification. Measured CPU use is already zero.

## 8. Design

- **Window:** opens at 640 × 720, which fits beside the League client on a 1080p screen, and goes down to 600 × 440 with scrolling. It's a desktop app at every size: two columns from the start, three from 1,180 wide once that doesn't make the text smaller, never one phone-like column. A wider window never has smaller text. Everything grows until the build fills the window.
- **It's a build companion, not a wiki.** The build and the lane come first; anything to read is on hover.
- **Every group has its own shape** (curve, board, list, tiles), so you can find it mid-game without reading.
- **One screen per moment:** between games, ban, pick, build and in game. hexlite moves between them by itself, and Esc or the arrow goes back.
- **No screen is ever just empty.** While something loads or is missing, it shows what is known and says what's coming.
- **Colour is never the only signal.** Verdicts always have a word: Good, Even or Hard.
- **Keyboard:** Tab reaches everything, Enter activates, and 1–3 switches styles.
- **Hover** any item, rune, spell or ability, on every screen and at every size, for a card with its name, price or cooldown, stats and what it does. The words come from Riot's data for the patch.
- **Settings** sit behind one button: imports, rank, when hexlite shows itself, start with Windows, delete results, quit.
- **Focus:** opening the window must not steal focus while you type in champ select chat. Check what Rune allows.
- **New things join an existing screen.** Each belongs to one moment in section 3: before queue, picking, after picking or after the game. A new screen needs a moment that Pick and Build can't serve.
- **Something has to give.** The main answer must still read in two seconds at 640 × 720. If an addition slows that down, shorten it, move detail to hover or leave it out.
- **Reuse before inventing.** Use the current fonts, colours, icons and layouts. A new pattern replaces an old one; it doesn't sit beside it.
- **The look:** neutral dark greys, Barlow, champion art at the top, white for what matters. Green and red only mean good and bad. Every group has a small label, and runes and core items have their names. Over the game it's League's own look instead (F16).
- **The window has no title bar of its own.** Windows' three buttons lie on the art, in a line 48 high that moves the window. Search and settings share that line. Once the page scrolls, the line is solid. While there's more below, the page fades out at the bottom.
- **The app is the reference.** `design/ui.html` shows the same screens for trying things out, and is kept in step with it.
- **Not done until looked at.** After any change to a screen, run `./x.cmd snap` at 640x720, 960x1000 and 1920x1040. For the marks over the game, `./x.cmd test` puts pictures in `target/x/panel/`.
- **One look at a time.** When a design is approved, update sections 3 and 8 with it. Until then, this spec decides what hexlite does, and the mockup only how it might look.

| State | What it says |
|---|---|
| No client | Waiting for League |
| Client open | Connected. Your pool is ready (10 champions) |
| OP.GG not answering, saved data | Couldn't reach OP.GG. Build saved 2 days ago, patch 16.23 |
| OP.GG not answering, nothing saved | Couldn't reach OP.GG |
| Enemy unknown | Enemy mid not shown yet. Choose one |
| Few games | Too few games to judge |
| Unsupported mode | No builds for this mode |

## 9. Riot's rules

From Riot's developer policies, read 23 December 2026. Riot says it's rewriting them, so check again before release.

| Rule | What hexlite does |
|---|---|
| Don't dictate decisions; offer several choices | Always shows alternatives; never picks or bans |
| Don't identify hidden players | Never shows or looks up names. Ranks only once the game loads, when League itself shows who's playing |
| Don't track enemy cooldowns | Never shown or estimated |
| Overlays may show "static data that is available prior to the game" | The lane tip and item order are. The rest isn't: your next item and skill, minions, and gold leads from the scoreboard. The user decided to have them (F16); say so when registering |
| No "drawing conclusions for you during gameplay" (Riot support) | Marks show numbers and the plan made before the game, not what to do about the enemy |
| Don't show win rates for augments or Arena items | Neither is shown |
| No game memory access (blocked since 6 October 2026) | Uses only the local client API |
| Register products that serve players | **To do: blocks release** |
| Show Riot's legal notice where players see it | In Settings, the README and the website |

**hexlite will be shared publicly.** Riot registration is the release blocker; steps are in
[SHARING.md](SHARING.md). All provider code stays behind one interface so the source can be swapped.

**Not planned:** enemy timers, live fight or buy commands, auto-accept, auto-pick, player profiles, accounts, telemetry, ads.

## 10. How it fits the code

Two processes, one exe. `engine.rs` ties these together:

| File | Job |
|---|---|
| `league/cache.rs` | Saving, freshness, limits, safe writes |
| `advice/pool.rs` | The champions you play and your lanes, from mastery and past picks. No network |
| `advice/draft.rs` | Both teams, bans, lane detection. No network, so easy to test |
| `advice/matchup.rs`, `picks.rs`, `counter.rs` | Verdicts, counterpicks and bans, item reasons. No network either |
| `advice/history.rs` | Record |
| `advice/cards.rs` | One card per champion: ability, trigger, answer. Data, no network |
| `advice/duels.rs`, `play.rs` | What to do against the enemy laner, from both champions, and how it moves. No network |
| `advice/power.rs` | When each champion is strong. Data, no network |
| `league/words.rs` | What an item, rune, spell or ability does, from Riot's data |
| `league/players.rs` | Rank and form of everyone in the game, for the loading screen |
| `game/live.rs` | Reads the running game; works out the next skill and item, minions and leads |
| `game/hud.rs` | Where each mark goes on League's HUD. No window |
| `game/panel.rs`, `overlay.rs` | Draws the marks, and shows them |
| `ui/home.rs`, `draft.rs`, `build.rs`, `settings.rs` | One file per screen; `lane.rs` has the face-off and curve, `looks.rs` the pictures made ready for it, `runes.rs` the rune board, `tip.rs` the hover card, `kit.rs` the shared parts, `demo.rs` the made-up scenes |

- `opgg.rs` gains the guide and lane-list calls. `lcu.rs` gains the enemy team, mastery and results.
- `engine.rs` replaces a thread per hover with one worker.
- No new async runtime or database. JSON files are enough at this size.

League client endpoints to add. All exist in the published client schema, but none has been tried on a real client:

- `/lol-champion-mastery/v1/local-player/champion-mastery` – starting pool
- `/lol-champ-select/v1/pickable-champion-ids` – what can be picked
- `/lol-end-of-game/v1/eog-stats-block` – result
- `/lol-ranked/v1/current-ranked-stats` – your rank
- `/lol-gameflow/v1/session` – who's in the game; `/lol-ranked/v1/ranked-stats/{puuid}` and `/lol-match-history/v1/products/lol/{puuid}/matches` – their rank and last games
- `PUT /lol-perks/v1/pages/{id}` – update a page in place
- `/lol-lobby/v2/lobby` – the queue and your two Swiftplay champions; `GET` and `PUT /lol-lobby/v1/lobby/members/localMember/player-slots` – their runes and spells
- `GET` and `PATCH /lol-game-settings/v1/game-settings` – League's camp timers; nothing else in there is touched

## 11. Plan

Each step can be used on its own.

**M0. Prove it on the real client.** When the laptop is free, with other work closed. Custom game: runes, item set, spells and Flash key all correct,
and the player's own pages untouched. Save the real champ select messages, with names removed, as test
data.

**M1. Reliable (F1–F3).** Done when:
- A saved champion's build shows in under 100 ms and imports, also when OP.GG doesn't answer.
- Twenty quick hovers cause at most two build requests, and only the last champion is shown.
- An icon that failed to download is tried again, without a restart.
- A failed import never leaves the player with fewer rune pages than before.
- Slow, dropped, 429, 500 and damaged-cache cases all pass on a fake server.

**M2. Matchups (F4–F8).** Done when:
- Verdicts match hand-worked examples, including the too-few-games cases.
- Lane detection is right for about 90% of enemy laners in real drafts, and 95% when it names one. Measured: 90.2% and 98%.
- With a saved pool, counterpicks update within 100 ms of an enemy pick.
- No verdict anywhere is shown with under 100 games.

**M2b. Marks over the game (F16).** Built; the trial is next. Done when:
- The trial passes all four checks on the user's laptop.
- Loading, playing and Tab all work in a Practice Tool game, with League never losing focus.
- The section 7 targets in game hold over a full game.

**M3. Personal (F9–F13).** Done when results survive a restart, and "Delete my history" removes them all.

**M4. Styles (F14), then ARAM (F15).** Start with the five-champion trial.

**Release.** Only when Riot has answered, and M0 and M1 are done.

Every step re-measures the section 7 targets. A feature that breaks the tray or in-game targets doesn't ship.

## 12. Open questions

1. Does the real client show the enemy team early enough in each queue for F5 to help?
2. Can a Rune window open without taking focus?
3. Does Riot accept the marks over the game (F16)? Ask through the Developer Portal, with pictures, when registering.
4. Does League's Tab key reach hexlite without a hook that Vanguard dislikes? (F16 trial)
5. Is the strength table (F17) right? It was written by hand. MachineLoLing has real curves; using them needs his permission.
6. Are the 173 cards, and the lines made from them, right? A good player should check them.

## 13. Where this came from

- Live OP.GG and Data Dragon requests, 23 December 2026. Sizes and win rates above are from these.
- Tool comparison: `C:/Users/gio/Projects/reports/LoL mid lane pick and build.md`
- Performance research: T3 thread "LoL app low-spec performance"
- MachineLoLing's videos on [blind picks](https://youtu.be/3t5dEYyLua0), [pick order](https://youtu.be/j7tOMY-HAsk) and [scaling](https://youtu.be/6mW51fHz7yk). The method behind F4 and F6, checked again on OP.GG's numbers.
- [OP.GG MCP](https://github.com/opgginc/opgg-mcp)
- [Riot League docs and policy](https://developer.riotgames.com/docs/lol), [general policies](https://developer.riotgames.com/policies/general), [December 2026 update](https://developer.riotgames.com/devrel-update-december-2026.html), [memory access change](https://support.riotgames.com/en-us/riot/performance/game-memory-access-removed-for-third-party-apps)
- [League client schema](https://github.com/dysolix/hasagi-types)
