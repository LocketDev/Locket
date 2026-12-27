# Board

Claim files before editing, and clear your row when you're done. One line each.
**A claimed file is off limits to every other thread, even when the user asks for that change.** Leave the row alone too, and tell the user which thread has it.
Only when `t3_thread_list` shows that thread isn't running may you take over: read its changes first.
Every thread reads this file, so it holds only what's going on and what's left. What was done goes in the commit message, not here.

## Now

| Thread | What | Files |
|---|---|---|

## Next

| Task | Files |
|---|---|
| `release.yml` fails on GitHub: the installer's test wants `tools/e2e/key.pem`, which isn't in git. The fix is in the main folder's unsaved `tools/installer-test.js`; run it by hand once that's pushed | `tools/installer-test.js` |
| The design page's in-game screen only follows a mid player and a jungler | `design/ui.js` |
| The first time a champion is picked costs 0.82–0.92 s of processor time, over the 0.7 s limit (spec section 7) | `src/ui/mod.rs`, `src/engine.rs` |
| Icons on disk are never deleted (spec section 6), nor is `hud/` with League's fonts (0.5 MB), which nothing uses since the marks have their own look | `src/league/statics.rs` |

## Only a real game can tell

Never ask the user to play for these. When they send a picture or say how a game went, check it against this list.

- **The objective timers (F16):** whether anything of League's sits under the kills and score at the top right, that Swiftplay calls itself something other than `CLASSIC`, and that each Voidgrub comes as its own `HordeKill`.
- **The marks (F16):** size and place with their `GlobalScale=0.0000`, the loading screen's lower row, the scoreboard while Tab is held (its rows, and the blue side on the left also for a player on the red side), whether the thin outline is noticed at a level-up, frame rate, Vanguard, focus.
- **Import:** every rune slot full, a page they edited, "Import again", and whether League keeps Borderless.
- **Draft:** how early enemy picks show in a ranked queue, and how good the laner guess is there.
- **Swiftplay:** both champions filled, whether the client keeps the runes, which one was dealt. "Turn on" for camp timers.
- **The minutes under the curve (F17):** how close they are in each lane. They're worked out, not measured; the jungle's most of all.
- **After a game:** the first item's time and the item list in "Last games".
- **In the window:** the first opening size, that a changed size is kept after closing, and the hexagon closing at "Imported" (only its last picture was seen). "Report a problem" was never pressed by hand. "Update" was, against a server on this PC; from the website only once there are two releases.
