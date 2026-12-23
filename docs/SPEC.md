# hexlite spec

Status: draft, 23 December 2026. Describes what hexlite should become. Section 2 says what exists today.

## 1. What it is

**hexlite answers three questions in champ select, on a weak laptop with slow internet:**

1. Who should I pick into this?
2. How do I build and play it into this enemy?
3. Can I trust that number?

Then it puts the answer into League and gets out of the way before the game starts.

### Principles

- **The answer first.** One line you can read in two seconds, with details below it.
- **Every win rate shows its game count.** Too few games means no verdict, not a confident wrong one.
- **Offer choices, don't give orders.** Always show alternatives. Riot's policy also requires this (section 9).
- **Never touch what's yours.** Only pages and item sets that start with `hexlite` are replaced, and not if you edited them.
- **Instant.** Champ select should never wait for OP.GG if hexlite has seen the champion before.
- **Nothing runs over the game.** No overlay. Riot's own shop shows our items; that is the in-game interface.

### Why use this instead of the others

No free tool we looked at does all of this in one place: read the draft, give a matchup verdict,
offer a champion's real build styles, import the one you choose, and explain the items that suit
this enemy. Blitz has named styles, Lolalytics has the most open matchup data, and OP.GG Desktop
adapts to the enemy. hexlite aims to combine those ideas, without ads or a browser engine.

### Who it's for

A player with a small champion pool, mainly mid lane, on a low-end machine. All five lanes work.

## 2. Today

Working against a simulated client; **not yet tested against the real one**.

- Imports one rune page, one item set and summoner spells on lock-in. Flash keeps its key.
- Builds and game data are saved: shown from disk first, refreshed after 12 hours or a new patch.
- Lane switcher, import toggles, tray, and "Open in champ select".
- One exe with two modes. The tray has no window and doesn't use the GPU.

Problems to fix, found while writing this spec:

| Problem | Where | Effect |
|---|---|---|
| Failed icons are never retried | `ui.rs` `load_icons` | Blank squares until restart |
| Matchups are worked out but not shown, so they're switched off in `main.rs` | `ui.rs` | Waits for the matchup screen |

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
- Pool matchups aren't fetched early yet. That waits for the matchup screen.

### While picking: who should I pick?

The enemy laner is worked out from the lanes each enemy champion is normally played in. It's a
guess, so it's labelled as one and can be changed with a click.

```
┌──────────────────────────────────────────┐
│ Mid vs  [Zed ▾]  likely mid              │
│                                          │
│ FROM YOUR POOL                           │
│ ★ Annie      53.7%   1,089 games   Good  │
│ ★ Ahri       51.1%   4,119 games   Even  │
│   Swain      50.0%     220 games   Even  │
│                                          │
│ ALSO STRONG INTO ZED                     │
│   Malzahar   54.2%   1,779 games         │
│   Katarina   54.1%   2,732 games         │
│   Ekko       54.1%   2,544 games         │
│                                          │
│ Bans to consider: Aurora · Katarina      │
└──────────────────────────────────────────┘
```

Zed figures and game counts are real (OP.GG, patch 16.24). The bans are placeholders.

- **No enemy laner yet:** rank your pool by how safe each champion is as a blind pick, and list what it fears.
- **Picked and banned champions** disappear from the list.
- **Picking stays in the League client.** hexlite never picks or bans for you.

### After picking: how do I play it?

```
┌──────────────────────────────────────────┐
│ (Ahri)  Ahri vs Zed                      │
│         Even · 51.1% over 4,119 games    │
│ Save Charm until Zed uses Living Shadow. │
│                                          │
│ STYLE  [Popular]  [Burst]  [Battlemage]  │
│ Runes   ◉ ○ ○ ○ │ ○ ○ │ · · ·            │
│ Start   ▢ ▢     Spells ▢ ▢    Q > W > E  │
│ Core    ▢ ▢ ▢   Boots  ▢                 │
│                                          │
│ GOOD INTO ZED                            │
│ ▢ Plated Steelcaps   armour · 467 games  │
│ ▢ Zhonya's           armour · 2,224 games│
│                                          │
│ My note: "respect level 6"        [edit] │
│ ✓ Runes, items and spells imported       │
└──────────────────────────────────────────┘
```

The verdict, tip and game counts are real. Style names, the skill order and which items count as "good into Zed" are placeholders.

- **Lock-in imports the selected style**, as now. "Popular" is selected unless you chose another for this champion before.
- **Switching style re-imports straight away.**
- **If the enemy laner appears after you lock in,** the verdict and items update. Your runes do not change by themselves; a "Use runes for Zed" button appears if there's enough data.

### In game: silent

The window closes and the tray does nothing until the game ends. The item set in Riot's shop
carries the advice in its block titles:

`Start · max Q > W > E` → `Core` → `Into Zed · armour` → `Boots` → `Fourth item` …

### After the game: remember

hexlite saves the result with your champion, enemy laner and style, on your PC only. Next time you
see "You: 3–1 into Zed". An optional one-line note comes back whenever that matchup does.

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
| F9 | Ban suggestions | P2 | OP.GG |
| F10 | Personal record and notes | P2 | League client, local |
| F11 | Start with Windows | P2 | Windows |
| F12 | Whole-team view | P2 | OP.GG + Data Dragon |
| F13 | Choice of rank | P2 | League client + OP.GG |
| F14 | Build styles | P3 | OP.GG top players' games |
| F15 | ARAM bench help | P3 | OP.GG |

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
- Say what worked and what didn't: "Items and spells imported. Couldn't import runes: …".
- No Undo: the player's own pages are never changed, so going back is one click in the client.

### F3. Trust labels

| Games | Shown as |
|---|---|
| Under 30 | "Too few games", no percentage |
| 30–99 | Percentage in grey, "low sample", no verdict |
| 100 or more | Percentage and verdict |

This applies to every number: runes, items, spells and matchups. It matters now: in one saved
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
adjusted = (wins + 200 × expected) / (games + 200)
```

- **Good:** adjusted is 52% or more. **Even:** 48% up to 52%. **Hard:** under 48%.
- The verdict uses the adjusted number. The screen shows the real win rate and game count.
- Example: Swain into Katarina is 77 wins in 176 games (43.8%). Adjusted, that's about 47%: Hard, but not hopeless.
- The constants (200, 48, 52) are starting points, to be tuned once real drafts are tested.

### F5. Enemy laner detection

- Read the enemy team, bans and pick order from the champ select session.
- Try every way to assign the enemies to the five lanes, and take the one that best fits how often each champion plays each lane.
- Call it "likely" when there's a clear winner and "maybe" when there isn't.
- The player can always change it. A manual choice stays until champ select ends.
- For bot lane, show the enemy marksman and support together.
- Measured on 90 real ranked teams (`tests/drafts.json`), whole team showing: right for 404 of 450 laners (89.8%).
  "Likely" was right 96% of the time, "maybe" 50%. With three enemies showing, "likely" was right 92% of the time.
  So the screen must make "maybe" look unsure and easy to correct.

### F6. Counterpicks from your pool

- With a known enemy laner: sort the pool by adjusted win rate, then by games. Below it, show the best answers outside the pool.
- Without one: sort by the share of common opponents that are Hard matchups, fewest first.
- Only list champions the client says you can pick.
- Pool size: 3–15 champions per player, with a lane for each.

### F7. Items for this enemy, with reasons

- List items bought clearly more often into this enemy than into others, with at least 100 games.
- "Into others" is the average over the champion's other saved matchups. With fewer than three saved, show plain popularity and don't claim it's a counter.
- Give a reason only when a simple rule supports it: armour into physical damage, magic resist into magic damage, anti-heal into heavy healing. No rule means no reason shown.
- Healing champions come from a small reviewed list in the app.
- At most three items, added as their own block in the item set.

### F8. Matchup tip

- Show OP.GG's one-line tip for the matchup, credited to OP.GG.
- Some matchups have none (Swain into Zed, for example). Then show nothing; don't make one up.
- Ignore OP.GG's "lane advantage" field for now. For Swain into Zed it named Zed while also calling the lane "even".

### F9. Ban suggestions

Rank enemies by how much they hurt your chosen champion **and** how often they're picked, so a rare
nightmare doesn't beat a common problem. Show two or three, never one order.

### F10. Personal record and notes

- Save result, champion, enemy laner, style and patch. No names of other players.
- Show the record next to the global number, never mixed into it.
- One note per matchup, 140 characters. Settings has "Delete my history".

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
- **Limit:** OP.GG's matchup guide takes no rank, so builds can follow the setting but the full matchup table can't yet. Label matchups with their own rank group. Asking OP.GG for it is optional.
- Save the rank with every cached build from the start, so adding this later doesn't mean changing the cache.

### F14. Build styles (research first)

OP.GG's build call gives only the most popular build, and its rune and item lists are separate, so
they can't tell us which runes go with which items. Its match history can: each game has the
keystone, second tree and items together.

Proposed method:

1. Get a champion's top players, then their recent games on that champion and lane.
2. Group games by completed items. Name groups from item types: AP, Burst, Bruiser, Tank, Crit, On-hit.
3. Keep a style only with 20 or more games from at least 3 players.
4. Take the full rune page from the matchup guide's page with the same keystone and second tree.
5. Label it "from top players' games", because it's a different sample from "Popular".

A game costs about 0.7 KB, so 100 games is about 70 KB. Fetch this once per champion per patch,
before queue only.

**Go ahead only if** a trial on Swain, Ahri, Aatrox, Kai'Sa and Shaco finds styles a player would
recognise. Until then, show OP.GG's two or three most-used rune pages and core builds as separate
choices, without style names.

### F15. ARAM bench help (research first)

Compare your champion with the bench by win rate. Regular ARAM builds work today. Augment win rates
are off the table: Riot forbids showing them.

## 5. Game modes

| Mode | Runes, items, spells | Matchups |
|---|---|---|
| Ranked, Draft, Swiftplay | Yes | Yes |
| Practice Tool, custom | Yes | When there's an enemy |
| ARAM, ARAM: Mayhem | Yes, where the client allows rune pages (check Mayhem) | No lanes |
| URF, ARURF, Nexus Blitz | "No builds for this mode" until OP.GG's endpoint accepts them | No |
| Arena, TFT, others | "No builds for this mode" | No |

## 6. Data

### Sources

| Source | Used for | Decision |
|---|---|---|
| League client (local) | Draft, imports, mastery, results | **Use.** Not officially supported by Riot, so expect changes |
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
- Without a `tier`, results match `emerald_plus`. Other ranks work, and `all` has about four times the games. The matchup guide has no `tier` option.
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
| Record, notes, settings | – | Forever | – |

- Old data still works when OP.GG doesn't answer; it's labelled, not hidden.
- Keep the last complete patch until the new one is fully saved.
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
| Tray private memory | about 6 MB | Under 10 MB |
| Window memory | about 65 MB | Under 80 MB |
| Window CPU, idle | 0.000 s over 8 s | Same |
| Open and import | about 0.5 s CPU | Under 0.7 s |
| Saved build on screen | Not possible | Under 100 ms after the pick |
| New build, no saved copy | No limit under 20 s | Answer or clear error within 5 s |
| Data per champ select, saved pool | Not measured | Under 30 KB, without new icons |
| hexlite processes in game | 1 | 1 |

### Rules

1. **Disk first, always.** Version checks never hold up the window.
2. **One build request at a time.** Keep only the newest waiting request; merge duplicates.
3. **Separate time limits.** 5 seconds in total for a build in champ select, including one retry. Longer for background work.
4. **Retry only temporary failures,** with growing random delays. Respect `Retry-After`. Never retry during a game.
5. **Use Rune's own image cache** (`PersistentCache` with `fetch_persistent_scaled`) instead of our icon code. It limits downloads to four at once, decodes off the UI thread and rechecks old files.
6. **Icons never block text.** Show the name until the icon arrives.
7. **Trim game data.** `item.json` is 100 KB of the 149 KB start-up download. Fetch it in the background once per patch and save only names and types.
8. **Read only the fields we need** from champ select messages, which arrive about once a second.
9. **No network in game.** The pool refresh runs only when the client is open and no game is on.

Optional and low value: replace the 4-second check for the League client with a Windows file
notification. Measured CPU use is already zero.

## 8. Design

- **Window:** 440 × 690, dark, one column. It must work at 420 × 420 with scrolling.
- **Two screens:** Pick and Build. hexlite moves between them by itself as the draft moves on, and you can go back.
- **Colour is never the only signal.** Verdicts always have a word: Good, Even or Hard.
- **Keyboard:** Tab reaches everything, Enter activates, and 1–3 switches styles.
- **Hover** an item or rune for its name. No long tooltips.
- **Settings** sit behind one button: imports, Flash key, rank, pool, start with Windows, delete history.
- **Focus:** opening the window must not steal focus while you type in champ select chat. Check what Rune allows.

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
| Don't identify hidden players | Never shows or looks up names from champ select |
| Don't track enemy cooldowns | No in-game features at all |
| Don't show win rates for augments or Arena items | Neither is shown |
| No game memory access (blocked since 6 October 2026) | Uses only the local client API |
| Register products that serve players | **To do: blocks release** |
| Show Riot's legal notice where players see it | **To do:** add the full text to Settings and the README |

**hexlite will be shared publicly.** Riot registration is the release blocker; steps are in
[SHARING.md](SHARING.md). All provider code stays behind one interface so the source can be swapped.

**Not planned:** in-game overlay, auto-accept, auto-pick, player lookup, accounts, telemetry, ads.

## 10. How it fits the code

Keep the two-process design and the current files. Add:

| File | Job |
|---|---|
| `cache.rs` | Saving, freshness, limits, safe writes |
| `draft.rs` | Both teams, bans, lane detection. No network, so easy to test |
| `matchup.rs` | Verdicts, counterpicks, bans, item reasons. No network either |
| `history.rs` | Record and notes |

- `opgg.rs` gains the guide and lane-list calls. `lcu.rs` gains the enemy team, mastery and results.
| `pool.rs` | The champions you play and your lanes, from mastery and past picks. No network |
- `engine.rs` replaces a thread per hover with one worker.
- No new async runtime or database. JSON files are enough at this size.

League client endpoints to add. All exist in the published client schema, but none has been tried on a real client:

- `/lol-champion-mastery/v1/local-player/champion-mastery` – starting pool
- `/lol-champ-select/v1/pickable-champion-ids` – what can be picked
- `/lol-end-of-game/v1/eog-stats-block` – result
- `/lol-ranked/v1/current-ranked-stats` – your rank
- `PUT /lol-perks/v1/pages/{id}` – update a page in place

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
- Lane detection is right for about 90% of enemy laners in real drafts, and 95% when it says "likely". Measured: 89.8% and 96%.
- With a saved pool, counterpicks update within 100 ms of an enemy pick.
- No verdict anywhere is shown with under 100 games.

**M3. Personal (F9–F13).** Done when results survive a restart, and "Delete my history" removes them all.

**M4. Styles (F14), then ARAM (F15).** Start with the five-champion trial.

**Release.** Only when Riot has answered, and M0 and M1 are done.

Every step re-measures the section 7 targets. A feature that breaks the tray or in-game targets doesn't ship.

## 12. Open questions

1. Does the real client show the enemy team early enough in each queue for F5 to help?
2. Can a Rune window open without taking focus?

## 13. Where this came from

- Live OP.GG and Data Dragon requests, 23 December 2026. Sizes and win rates above are from these.
- Tool comparison: `C:/Users/gio/Projects/reports/LoL mid lane pick and build.md`
- Performance research: T3 thread "LoL app low-spec performance"
- [OP.GG MCP](https://github.com/opgginc/opgg-mcp)
- [Riot League docs and policy](https://developer.riotgames.com/docs/lol), [general policies](https://developer.riotgames.com/policies/general), [December 2026 update](https://developer.riotgames.com/devrel-update-december-2026.html), [memory access change](https://support.riotgames.com/en-us/riot/performance/game-memory-access-removed-for-third-party-apps)
- [League client schema](https://github.com/dysolix/hasagi-types)
