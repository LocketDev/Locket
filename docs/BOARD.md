# Board

Claim files before editing, and clear your row when you're done. One line each.
**A claimed file is off limits to every other thread, even when the user asks for that change.** Leave the row alone too, and tell the user which thread has it.
Only when `t3_thread_list` shows that thread isn't running may you take over: read its changes first.
Every thread reads this file, so it holds only what's going on and what's left. What was done goes in the commit message, not here.

## Now

| Thread | Doing | Files | Since |
|---|---|---|---|
| (no thread is working right now) | | | |

## Next

| Task | Files |
|---|---|
| The design page's in-game screen only follows a mid player and a jungler | `design/ui.js` |
| A maximised window (1920x1040) with its icons saved took 82 MB instead of 72 in 2 of 7 runs, over the 80 MB limit. Why isn't known | `src/ui/` |
| Icons on disk are never deleted (spec section 6), nor is `hud/` with League's fonts (0.5 MB), which nothing uses since the marks have their own look | `src/league/statics.rs` |
| `drift.js` has only run against stand-ins. The next time the League client is open, run it with `watch` and correct `fake.js` where the real one differs | `tools/e2e/fake.js` |
| Every test run leaves about 30 small folders (`hexlite-test-…`) in Windows' Temp; 9,577 had piled up. The tests should delete their own | `src/league/cache.rs` |
| With hexlite closed, measure `./x.cmd release` and lower its limit if it uses less than 1.8 GB. Its linker is still Microsoft's | `tools/x.ps1` |
| `e2e` has never run on GitHub yet. Look at the first push: whether a window opens there, and whether its slower PC keeps within the waits in `run.js` | `.github/workflows/ci.yml`, `tools/e2e/` |

## Only a real game can tell

Never ask the user to play for these. When they send a picture or say how a game went, check it against this list.

- **The objective timers (F16):** whether anything of League's sits under the kills and score at the top right, that Swiftplay calls itself something other than `CLASSIC`, and that each Voidgrub comes as its own `HordeKill`.
- **The marks (F16):** size and place with their `GlobalScale=0.0000`, the loading screen's lower row, the scoreboard while Tab is held (its rows, and the blue side on the left also for a player on the red side), whether the thin outline is noticed at a level-up, frame rate, Vanguard, focus.
- **Import:** every rune slot full, a page they edited, "Import again", and whether League keeps Borderless.
- **Draft:** how early enemy picks show in a ranked queue, how good the laner guess is there, and whether the faces landing and swapping places (F12) look calm when picks come close together. That hovering or locking in closes a champion you're looking up at the right moment and never in the way, and that the mouse's back button works in the real window.
- **Swiftplay:** both champions filled, whether the client keeps the runes, which one was dealt. "Turn on" for camp timers.
- **The minutes under the curve (F17):** how close they are in each lane. They're worked out, not measured; the jungle's most of all.
- **After a game:** the first item's time and the item list in "Last games".
- **In the window:** the first opening size, that a changed size is kept after closing, and the hexagon closing at "Imported" (only its last picture was seen). "Report a problem" was never pressed by hand. "Update" was, against a server on this PC; from the website only once there are two releases.
