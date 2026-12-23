# Board

Claim files before editing, and clear your row when you're done. One line each.
A claim whose thread is no longer running can be taken over: read the changes first.

## Now

| Thread | Doing | Files claimed | Since |
|---|---|---|---|
| Improve product UI design | Clickable UI page, in-game panel | `design/`, in-game parts of `docs/SPEC.md` | 23 Dec |

## Next, in order

| # | Task | Files | Needs |
|---|---|---|---|
| 9 | Real client, still to check: full rune slots, an edited page, and how early enemy picks show in a real draft queue | – | User plays |
| 11 | In-game panel trial: turn on "Show in game" in Practice Tool, four checks (F16) | – | User's laptop, a free evening |

## Done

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
