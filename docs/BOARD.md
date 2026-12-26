# Board

Claim files before editing, and clear your row when you're done. One line each.
**A claimed file is off limits to every other thread, even when the user asks for that change.** Leave the row alone too, and tell the user which thread has it.
Only when `t3_thread_list` shows that thread isn't running may you take over: read its changes first.
Every thread reads this file, so it holds only what's going on and what's left. What was done goes in the commit message, not here.

## Now

| Thread | Doing | Files claimed | Since |
|---|---|---|---|

## Next

| Task | Files |
|---|---|
| The design page doesn't show the newest states: jungle, bot and support with a partner, autofill, the Swiftplay lobby, camp timers. Look at `./x.cmd snap` of `jungle`, `jungle-maybe`, `bot`, `bot-partner`, `support`, `autofill`, `autofill-bans`, `swiftplay`. Then `node tools/site-app.js` and `node site/check.js` | `design/ui.js`, `design/ui.html`, `site/` |
| `./x.cmd snap <scene> <one size>` fails: in `x.ps1` a single size becomes text, and `$sizes[0]` is its first letter. Give two sizes until it's fixed | `tools/x.ps1` |
| The first time a champion is picked costs 0.86 s of processor time, over the 0.7 s limit (spec section 7) | `src/ui/mod.rs`, `src/engine.rs` |
| Icons on disk are never deleted (spec section 6) | `src/league/statics.rs` |
| Wanted by the user and not built: spec section 2 | – |

## Only a real game can tell

Never ask the user to play for these. When they send a picture or say how a game went, check it against this list.

- **The marks (F16):** size and place with their `GlobalScale=0.0000`, the loading screen's lower row, the scoreboard while Tab is held, frame rate, Vanguard, focus.
- **Import:** every rune slot full, a page they edited, "Import again", and whether League keeps Borderless.
- **Draft:** how early enemy picks show in a ranked queue, and how good the laner guess is there.
- **Swiftplay:** both champions filled, whether the client keeps the runes, which one was dealt. "Turn on" for camp timers.
- **After a game:** the first item's time and the item list in "Last games".
- **In the window:** "Report a problem" and "Get the update" were never pressed by hand.
