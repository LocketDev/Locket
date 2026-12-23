# Board

Claim files before editing, and clear your row when you're done. One line each.
A claim whose thread is no longer running can be taken over: read the changes first.

## Now

| Thread | Doing | Files claimed | Since |
|---|---|---|---|
| Improve product UI design | Clickable UI page | `design/`, `src/ui.rs` | 23 Dec |
| hexlite: next steps | Fetch the champions you play before champ select (F1) | `src/pool.rs`, `src/engine.rs`, `src/cache.rs`, `src/opgg.rs`, `src/statics.rs`, `src/main.rs`, `tools/e2e/`, pool parts of `docs/SPEC.md` | 23 Dec |

## Next, in order

| # | Task | Files | Needs |
|---|---|---|---|
| 3 | Rune's own icon cache, retry failed icons (F1) | `ui.rs`, `statics.rs` | UI claim cleared |
| 6 | Pick screen and matchup screen, in HTML first | `design/`, then `ui.rs` | Data is ready: `Engine::versus()` and `set_enemy()`. Pass `true` for matchups in `main.rs` `window()` |
| 9 | Test on the real League client | – | User, with agents closed |

## Done

- 23 Dec: enemy laner, verdict and tip, logic only (F4, F5, F8). Right for 404 of 450 laners in real games. Off until there's a screen.
- 23 Dec: builds for the champions you play are fetched before champ select, from mastery and past picks; your usual lane is used when none is assigned (F1). Mastery not tried on the real client.
- 23 Dec: GitHub checks (`ci.yml`, `smoke.yml`) and the website at https://hexlite.gspil.dev, deployed from `site/` by Actions to Cloudflare Worker `hexlite-site`.
- 23 Dec: safe import (F2). Unit tests and the full `e2e` pass; not run on the real client.
- 23 Dec: saved builds and game data, one request at a time, one retry, 5 s limit (F1). Unit tests and the full `e2e` pass; not run on the real client.
- 23 Dec: first commit, private GitHub repo.
- 23 Dec: UI redesign "named runes" in `ui.rs`. Unit tests pass; not run on the real client.
- 23 Dec: `x.cmd`, build settings and agent rules. Debug folder from 11.3 GB to 1.5 GB.
