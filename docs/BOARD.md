# Board

Claim files before editing, and clear your row when you're done. One line each.
**A claimed file is off limits to every other thread, even when the user asks for that change.** Leave the row alone too, and tell the user which thread has it.
Only when `t3_thread_list` shows that thread isn't running may you take over: read its changes first.
Every thread reads this file, so it holds only what's going on and what's left. What was done goes in the commit message, not here.

## Next

| Task | Files |
|---|---|
| **Decided 26 Dec: the download is the installer, `tools/hexlite.nsi`, named `hexlite.exe`.** `src/install.rs` and its first-run screen are not shipping: two installers wrote the same entry in Windows' list of apps, with different default folders. Drop them, or rework what is left into Settings only. Their Settings rework (five parts, six themes) is independent of installing and is still uncommitted | `src/install.rs`, `src/main.rs`, `src/ui/`, `README.md`, `docs/SPEC.md` |
| **The installer has never been built.** There is no `makensis` on this PC, so `tools/hexlite.nsi` has only been read, not compiled. Run `release.yml` by hand on a branch and look at the size it prints, then install it once: the question about starting with Windows (off unless ticked, and remembered on an update), the folder, the Start menu entry, the apps list entry, and that uninstall takes back the startup entry and `%LOCALAPPDATA%\hexlite` | `tools/hexlite.nsi`, `.github/workflows/release.yml` |
| **The R2 bucket `hexlite-downloads` doesn't exist, and `CLOUDFLARE_API_TOKEN` has no R2 write.** Until both are true the site deploy stops at the upload step, so nothing on the website changes yet | `site/wrangler.toml`, `.github/workflows/deploy-site.yml` |
| Nothing has been deployed: `site/download.js` has only been syntax-checked, never run against a real bucket or a real `Range` request | `site/download.js` |
| Release build with the new Settings: it ran out of memory (exit 76), so its size isn't known | |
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
