# Board

Claim files before editing, and clear your row when you're done. One line each.
A claim whose thread is no longer running can be taken over: read the changes first.

## Now

| Thread | Doing | Files claimed | Since |
|---|---|---|---|
| Champion matchup animations | Second design (the portraits act it out, no boxes) in `design/duels-play.html`, waiting for the user's approval. Nothing ported yet | `design/duels*`, `design/serve.js` (css type), `src/advice/duels.*`, `src/ui/lane.rs`, `src/game/scene.rs`, `docs/SPEC.md` (F8) | 25 Dec |

## Next, in order

| # | Task | Files | Needs |
|---|---|---|---|
| 9 | Real client, still to check: full rune slots, an edited page, and how early enemy picks show in a real draft queue | – | User plays |
| 12 | Matchup answers in the app. Decided 25 Dec: **no real footage** and no drawings of our own; animations made from good League assets that explain what to do. The advice itself is ported and matches the page for all 29,756 pairs (`src/advice/duels.rs`, no screen uses it yet) | `src/ui/lane.rs`, `src/game/scene.rs` | User approves the animations in HTML |
| 11 | In-game panel trial: turn on "Show in game" in Practice Tool, four checks (F16) | – | User's laptop, a free evening |

## Done

- 25 Dec: matchup advice in the app's code, without a screen. The trial with Riot's ability clips is dropped: `design/clips*`, `tools/clips/`, `clips.yml` and branch `ability-loops` are only kept until the user says to delete them.
- 25 Dec: website and shared cache moved to `gspil.dev/hexlite`, live. `hexlite.gspil.dev` still answers for Riot's `riot.txt` and older copies of the app. Every address checked, 147 unit tests pass; the app itself isn't rebuilt yet, so the exe still uses the old cache address.
- 24 Dec: Riot's ability clips cut to short loops for ten champions, looked at frame by frame. Nothing published, nothing in the app. A champion with two forms has a second clip (`Q2`): Jayce's 1 is the cannon, 2 the hammer; the other form-changers are not checked.
- 24 Dec: matchup answers for all 173 champions as an HTML page, not in the app yet. All 29,756 pairs were run and all 8,329 drawings checked for staying on the stage and looping; about 70 were looked at. Tags checked against Riot's ability text by `node design/duels-build.js <championFull.json> <meraki champions.json>`. Abilities redrawn with wind-up, trail and impact. No good player has checked the advice.
- 24 Dec: a one-line note for every matchup, made from the champion cards, with OP.GG's tip on hover (F8). 147 unit tests and the full `e2e` pass, and the screens were looked at. Lane drawings for all 173 champions (308 cues) as an HTML page, not in the app yet. Not run: the real client, hovering with a real mouse, and no good player has checked the notes.
- 24 Dec: research on automatic matchup notes and real strength curves, in `docs/research/reports/Automatic matchup notes sources.md`. Advice: build the note from our champion cards, show OP.GG's tip on hover, and rebuild the curve from Riot's match data once there's a key. Nothing coded; the user decides.
- 24 Dec: round 2 of the redo. Champion art face-off with a level curve, a rune board like the client's, a buy list, hover cards everywhere, and a small window that looks like a desktop app. The window draws on the processor (40 MB, was 104), and the lane scenes no longer redraw 100 times a second. 145 unit tests and the full `e2e` pass, and the screens were looked at. Not run: the real client, and hovering with a real mouse.
- 24 Dec: the app redone. A screen for every moment at three window widths, when you're strong (F17, window and panel), looking up builds between games, the plan when opened during a game, bans with visible reasons, `demo`, and `src/` in folders. 140 unit tests pass, every scene was looked at, and `demo` ran with real OP.GG data. Not run: `release` and `e2e` (the user's hexlite was open), and the real client.
- 23 Dec: shared cache live at `hexlite.gspil.dev/v1/`, asked before OP.GG; the app leaves it alone for 5 minutes after trouble. Matchups with Nunu fixed. Privacy text updated on the website.
- 23 Dec: the approved Pick, Build and Settings screens in Rune, lane scenes, game panel (off by default), bans from your weaknesses, ARAM bench, own-rank builds, build styles for eight champions (F4, F6, F7, F9–F16). 131 unit tests pass and every screen was looked at. The full `e2e` passes; not run on the real client. Opening and importing costs 0.53 s CPU (limit 0.7 s); the lane scenes about 0.09 s per second for 12 s, then nothing.
- 23 Dec: personal suggestions in the spec: bans from your own games and pool, your record beside verdicts, only champions you play, "Better picked late", pool check (F4, F6, F9, F10). Spec only: not coded, not in the mockup.
- 23 Dec: rune pages, item sets and messages read properly in League ("Hexlite: Ahri Mid"). Pages under the old lowercase name are still recognised and replaced. Unit tests and the full `e2e` pass; new names not seen in the real client yet.
- 23 Dec: first run on the real client (custom draft, Ahri mid): runes, items and spells imported on lock-in, own page kept, tray only in game, pick remembered. Mastery and early fetch work (10 champions in the gap between two games). Against a bot, `theirTeam` listed its champion by the end of champ select.

- 23 Dec: verdict constant 200 → 750 and a new blind-pick rule, from the MachineLoLing videos and checked on 50 OP.GG tables (F4, F6). Unit tests pass. The blind-pick rule is spec only, not coded.
- 23 Dec: builds for the champions you play are fetched before champ select, from mastery and past picks; your usual lane is used when none is assigned (F1). Unit tests and the full `e2e` pass; mastery not tried on the real client.
- 23 Dec: shared build cache in `api/`. 14 tests and five real lookups pass on Node; not run on Cloudflare, not used by the app.
- 23 Dec: spec fit rules (section 8), labelled guideline scenes allowed (F8, section 1), two mockup conflicts logged (section 12). Docs only, nothing built.
- 23 Dec: enemy laner, verdict and tip, logic only (F4, F5, F8). Right for 404 of 450 laners in real games. Off until there's a screen.
- 23 Dec: GitHub checks (`ci.yml`, `smoke.yml`) and the website at https://hexlite.gspil.dev, deployed from `site/` by Actions to Cloudflare Worker `hexlite-site`.
- 23 Dec: safe import (F2). Unit tests and the full `e2e` pass; not run on the real client.
- 23 Dec: saved builds and game data, one request at a time, one retry, 5 s limit (F1). Unit tests and the full `e2e` pass; not run on the real client.
- 23 Dec: first commit, private GitHub repo.
- 23 Dec: UI redesign "named runes" in `ui.rs`. Unit tests pass; not run on the real client.
- 23 Dec: `x.cmd`, build settings and agent rules. Debug folder from 11.3 GB to 1.5 GB.
