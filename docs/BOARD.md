# Board

Claim files before editing, and clear your row when you're done. One line each.
**A claimed file is off limits to every other thread, even when the user asks for that change.** Leave the row alone too, and tell the user which thread has it.
Only when `t3_thread_list` shows that thread isn't running may you take over: read its changes first.
Every thread reads this file, so it holds only what's going on and what's left. What was done goes in the commit message, not here.

## Now

| Thread | Doing | Files claimed | Since |
|---|---|---|---|
| Exe size | Fonts cut to the glyphs used, and no build paths in the binary | `assets/Barlow-Regular.ttf`, `assets/Barlow-Medium.ttf`, `assets/Barlow-SemiBold.ttf`, `Cargo.toml`, `docs/PIPELINE.md` | 26 Dec |

## Next

| Task | Files |
|---|---|
| The design page doesn't show the newest states: jungle, bot and support with a partner, autofill, the Swiftplay lobby, camp timers, a champion with two build styles. Look at `./x.cmd snap` of `build-styles`, `jungle`, `jungle-maybe`, `bot`, `bot-partner`, `support`, `autofill`, `autofill-bans`, `swiftplay`. Then `node tools/site-app.js` and `node site/check.js` | `design/ui.js`, `design/ui.html`, `site/` |
| The first time a champion is picked costs 0.86 s of processor time, over the 0.7 s limit (spec section 7) | `src/ui/mod.rs`, `src/engine.rs` |
| Run `./x.cmd e2e` with the laptop plugged in. On battery "opening and importing" always fails its 0.7 s: 1.26 s now, 1.11 s at dcb5f29, too noisy to tell apart | `src/ui/`, `src/engine.rs` |
| Icons on disk are never deleted (spec section 6) | `src/league/statics.rs` |

## Only a real game can tell

Never ask the user to play for these. When they send a picture or say how a game went, check it against this list.

- **The marks (F16):** size and place with their `GlobalScale=0.0000`, the loading screen's lower row, the scoreboard while Tab is held, frame rate, Vanguard, focus.
- **Import:** every rune slot full, a page they edited, "Import again", and whether League keeps Borderless.
- **Draft:** how early enemy picks show in a ranked queue, and how good the laner guess is there.
- **Swiftplay:** both champions filled, whether the client keeps the runes, which one was dealt. "Turn on" for camp timers.
- **The minutes under the curve (F17):** how close they are in each lane. They're worked out, not measured; the jungle's most of all.
- **After a game:** the first item's time and the item list in "Last games".
- **In the window:** "Report a problem" and "Get the update" were never pressed by hand.
