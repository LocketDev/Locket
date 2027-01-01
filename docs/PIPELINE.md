# Pipeline

How work moves from idea to release. Rules for agents are in `AGENTS.md`; this explains them.

## Building

`x.cmd` is made for a laptop that is used for other things too: it builds one thing at a time, at low priority, and refuses when memory or disk is short or a League game runs.

After an edit a test takes about 5 s and up to 0.8 GB of memory, and needs 1.4 GB free to start. It needs 5 GB free on the disk, and 15 when Rune has to be built too. A release build takes 7–15 s and 1.8 GB.
From nothing, a debug build takes 13 minutes and 2 GB with one job. With 6 GB free `x.cmd` gives it six jobs, which is faster and takes more. Release takes 124 s and 4.1 GB.

- **What keeps debug builds small:** Rust's own linker (`x.ps1`), no `.pdb` (`build.rs`) and libraries at `opt-level = 1` (`tools/light.toml`, which GitHub doesn't use: there it cost 14 minutes). Linking was the peak, at 1.3 GB. Fewer jobs change nothing after an edit.
  Without a `.pdb`, panics still say the file and line, but backtraces have no line numbers.
- **`x.cmd` always uses the same flags.** With different ones, or plain `cargo`, all of Rune is built again: 13 minutes.
- **When there is too little room,** `x.cmd` first clears compiler caches unused for three days.
- **Link-time optimization is off here** and on in `release.yml`, because it goes through all of Rune after every edit. To measure that exe here, set
  `CARGO_PROFILE_RELEASE_LTO=thin` and `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=4` before `./x.cmd release`.

## Path of a change

```
Idea ─► HTML or spec ─► approved ─► Rust ─► test ─► snap ─► game, e2e ─► tried by hand
        no compiling                 3 s      3 s     8 s     1–2 min
```

Move right only when the step before is settled. The left side costs nothing, so change your mind there.

| Change | Check it with |
|---|---|
| Look or layout | `design/ui.html`, then `snap` at three window sizes once ported, then `demo` |
| Parsing, matchups, saved data | `test` |
| Importing, tray and window switching | `test`, then `e2e` |
| What the player sees when OP.GG or League fails, or a pick changes late | `use chaos-sweep` |
| The marks over the game | `test` (pictures in `target/x/panel/`), then `game`, and look at `target/x/game-*.png` |
| A new patch | `live` for OP.GG and Riot's data, and `node tools/e2e/patch-check.ts` for champions, items and runes our code names that are gone. It also asks for the monsters' times: compare them with the LoL Wiki's pit pages, then set `CHECKED` in `src/game/live.rs`. The daily check fails until that's done, and a new season hides them in the app. With the League client open, `node tools/e2e/drift.ts` says which fields our fake League has that the real one doesn't. With `watch` it follows along until the client closes |
| Speed or memory | `release` and `e2e`, which prints both |
| Which part is slow | `e2e` with `LOCKET_OTEL_FILE=target/x/trace.jsonl` (a new file, as it's added to), then `node tools/e2e/trace.ts target/x/trace.jsonl`. `ONLY=round` with it is one game as a player has it |
| Website | `node site/check.js`, and `node site/download-test.mjs` for `download.js` |
| Installer | `design/installer.html`, then `release` and `tools/installer-test.js`, with `--window` on the hidden desktop |
| The e2e tools themselves | `npm run test:tools` |
| Docs | Nothing |

## Real-game tapes and HUD calibration

- **Record a real game as a tape:** `node tools/e2e/record-game.ts` sits read-only beside a real game (Practice Tool or Custom). Every player name, Riot ID, PUUID and token becomes a stable pseudonym before a byte reaches disk. A tape has not yet been verified against a real game — treat it as sensitive until one has been checked. Flags: `--out`, `--league-dir`, `--game-url`, `--poll-ms`, `--live-ms`, `--duration`.
- **Replay a tape in the fake client:** `node tools/e2e/fake.ts --tape <file.jsonl> --speed 1|10` (add `--paused` to start paused). Once up, `GET /_do/tape?file=<path>&speed=<n>` loads another, and `GET /_do/replay?action=pause|resume|restart|stop|step|clear&speed=<n>` drives it. `./x.cmd e2e` and `./x.cmd game` are unchanged when no tape is loaded.
- **Calibrate the F16 marks against real League:** with a real League game open (Practice Tool or Custom), `node tools/e2e/calibrate-hud.ts capture <scene>` grabs the game window; `tag <scene> <image.png>` files an existing PNG. Scenes: `loading`, `playing`, `tab`, `late`, `late-tab`. They land in `tools/e2e/seed/hud/<WxH>@<scale>/` across resolutions and `GlobalScale` values (`0.0`, `0.5`, `0.6732`, `1.0`). `list` shows what's saved, `matrix` what's missing, `config` what the real League Config says. `./x.cmd game` picks these up automatically alongside the default `1920x1080` @ `0.6732` pass.

## Worktrees

Each agent works in a git worktree of its own, not the shared checkout. Changes are merged later. Every worktree has its own build folder. A new one takes Rune, already built, from another worktree with the same `Cargo.lock`, `Cargo.toml` and `tools/light.toml`, as links that need no room on the disk, so only the very first build takes 13 minutes. Builds from all of them still queue in `x.cmd`, one at a time.

## Open work

| Task | Where |
|---|---|
| The design page's in-game screen only follows a mid player and a jungler | `design/ui.js` |
| A maximised window (1920x1040) with its icons saved took 82 MB instead of 72 in 2 of 7 runs, over the 80 MB limit. Why isn't known | `src/ui/` |
| A debug build stops itself in about 1 of 5 runs when the window changes size while icons still download: `dead slot … has non-empty topo`, a check of Rune's that the release build doesn't have. Whether anything shows there isn't known. `chaos-sweep` lets the icons come first | Rune's `topo.rs` |
| Icons on disk are never deleted (spec section 6), nor is `hud/` with League's fonts (0.3 MB) | `src/league/statics.rs` |
| `drift.js` has only run against stand-ins. Run it with `watch` beside a real client and correct `fake.js` where the real one differs | `tools/e2e/fake.js` |
| Every test run leaves about 30 small folders (`locket-test-…`) in Windows' Temp. The tests should delete their own | `src/league/cache.rs` |
| With Locket closed, measure `./x.cmd release` and lower its limit if it uses less than 1.8 GB. Its linker is still Microsoft's | `tools/x.ps1` |

## Only a real game can tell

When somebody sends a picture or says how a game went, check it against this list.

- **Accept matches for me (F11):** that the real client takes it, in a normal queue and Swiftplay.
- **The objective timers (F16):** whether anything of League's sits under the kills and score at the top right, that Swiftplay calls itself something other than `CLASSIC`, and that each Voidgrub comes as its own `HordeKill`.
- **The marks (F16):** size and place now that `GlobalScale=0.0000` draws at 66% (measured on the ability bar only), and with the slider anywhere else; the loading screen's lower row, the scoreboard while Tab is held (its rows, a mirrored one, another key for it, which side button of the mouse League calls `Button 4`, Borderless at 1920x1080 on a 1920x1200 screen, and the blue side on the left also for a player on the red side), where the next item sits on the inventory's edge, that the curve at the top left clears the unit you clicked and its buffs, dragging it with Tab, frame rate, Vanguard, focus.
- **The window during a game:** its memory and CPU, that it stays behind League, and that it still has the game after the client or Locket restarts.
- **Skins:** that the first screen shows ones they own, without a game played since.
- **Import:** that every build of the champion shows in the rune menu and the shop with the chosen one selected, every rune slot full, a page they edited, "Import again", and whether League keeps Borderless. That League lists our page as selected and valid, so "imported" shows, and whether the log ever says "League hung up, and is back".
- **League's rune menu (F2):** that the client tells of a page selected, changed, renamed or deleted there (`/lol-perks/v1/pages`), and in which order it lists the nine runes.
- **Draft:** how early enemy picks show in a ranked queue, how good the laner guess is there, and whether the faces landing and swapping places (F12) look calm when picks come close together. That hovering or locking in closes a champion you're looking up at the right moment and never in the way, and that the mouse's back button works in the real window.
- **Declare, ban and lock in:** that League takes them, what it answers when it refuses, whether a teammate's ban shows before it's done, whether League forgets whom you declared once they're banned, and that its list of champions you can pick is there while you ban.
- **Swiftplay:** both champions filled, whether the client keeps the runes, which one was dealt. "Turn on" for camp timers.
- **The minutes under the curve (F17):** how close they are in each lane. They're worked out, not measured; the jungle's most of all.
- **Games from League's own list (F10):** that the real client answers `/lol-match-history/v1/games/{id}` with all ten, and that the lane and enemy it works out are right.
- **After a game:** the first item's time and the item list in "Last games".
- **In the window:** the first opening size, that a changed size is kept after closing, and the hexagon closing at "Imported" (only its last picture was seen). "Report a problem" was never pressed by hand. "Update" was, against a local server; from the website only once there are two releases.

## GitHub

| Stage | Workflow | Does |
|---|---|---|
| Push to `master` or a PR that touches what `cargo test` sees | `ci.yml` | `cargo test` on Windows with the demo screens (`--features dev`), the installer's test, `e2e` and `chaos-sweep` with that build, and a site check |
| A PR touching `site/`, `api/`, `tools/release.*` or a workflow | `web.yml` | Checks the site, the download and the shared cache |
| By hand | `ci.yml` | The same, and `cargo clippy` |
| Push of a `v*` tag | `release.yml` | Tests, clean release build, the installer's test and `e2e` with that build, signed checksums, draft release. By hand on a branch: the same without the release |
| Publishing a release | `release.yml`, then `deploy-site.yml` | The website gets the download, and `version.json`, which the app asks for new versions |
| Every day | `smoke.yml` | Fetches the live site, checks required text, headers, a 404, and the download against its checksum. Compares our code with Riot's newest patch |
| Push touching `site/` | `deploy-site.yml` | Makes everyone's art for the app (`tools/site-art.js`), checks the site, then deploys it. Run it by hand after a new champion: until then its art comes from Riot |
| Every day, or by hand | `all.yml` | Makes the file of every ranked build (`api/all.mjs`) and puts it where the shared cache gives it out. If OP.GG answers too little it fails, and yesterday's stays |
| By hand | `deploy-api.yml` | Tests the shared cache in `api/`, then deploys it |

- **The daily check asks the way a browser does,** as bot protection turns plain `curl` away. When it's challenged anyway it fails with that said outright.
- **CI stays small.** A new folder the build reads has to be added to `ci.yml`. Checks never call OP.GG; they use saved answers.
- **`e2e` and `game` get OP.GG's answers from `tests/opgg/e2e.json`,** here and on GitHub. When Locket asks something new, they fail and say so: run `RECORD=1 ./x.cmd e2e` once (PowerShell: `$env:RECORD=1`, and take it away after),
  which asks the real OP.GG and saves what it says. A champion that isn't saved is answered as if OP.GG is down. On GitHub `e2e` runs a debug build, and a release's own, without the speed numbers. `game` only runs locally.
- **Clippy** warns in dozens of places, so there's no `-D warnings`. There's no `cargo fmt --check` either: it would rewrite the compact style.
- **Shared cache:** `node --test api/test.mjs` tests it without internet; `node api/local.mjs` runs it against the real OP.GG. Any status but 200 means the app asks OP.GG itself.

## Releasing

- **To release:** change the version in `Cargo.toml`, run `node tools/logo.js` (it writes the version Windows and the design page show) and `node tools/site-app.js`, and get all of it onto `master`. Then `git tag v0.2.0` and `git push origin v0.2.0`.
  After changing a dependency, run `node tools/notices.js` too.
- **A release is a draft** until it's published by hand. With the repository variable `RELEASE_LIVE` set to `yes`, a tag publishes and reaches the website by itself.
  A draft doesn't follow `master`. To make it again, move the tag (`git tag -f v0.2.0`, `git push -f origin v0.2.0`): the new draft takes the old one's place. One that's published is never replaced.
- **The checksum** is SHA-256, signed with an Ed25519 key. The secret half is only in the GitHub secret `RELEASE_KEY`, the public half is `tools/release.pem`. Every site deploy stops if the file, checksum and
  signature don't belong together. If the key is lost or leaks: delete `tools/release.pem`, run `node tools/release.js key` and make a new release.
  The app checks the same signature before it updates itself, with the public half it was built with. So after a new key, everyone's "Update" fails once and sends them to the website.
- **The download is not in the site's own files,** as it can pass the host's limit for one file. `deploy-site.yml` puts it in storage beside the site, and `site/download.js` streams it from there, with ranges.
  It's stored under its checksum, and the site's checksum file says which one is out, so the program and what the app checks it with change in the same moment. Older ones stay in storage.
  `tools/release.js` refuses anything over 200 MB, which would be a build gone wrong.
- **Players download `locket.exe`, and it is an installer**, 9.6 MB: the small program in `src/installer/` with the app behind it, put there by `tools/pack.ps1`. What it does is in F11 of the spec.
  Microsoft's C++ runtime is built into both, by `release.yml` only, as a new Windows doesn't have it. A build from this PC needs it installed.
  If Locket is open it asks, then has it quit through the event `Local\locket-quit`. It never stops programs by name: it's called `locket.exe` itself.
  `tools/installer-test.js` installs, updates and removes it for real, as `locket-test`. Run it after `./x.cmd release` when you change `src/installer/`; how is at the top of the file.
- **winget** has Locket as `LocketDev.Locket`, and doesn't hear of a new version by itself. Once one is published, run `wingetcreate update LocketDev.Locket -v 0.2.0 -u <its locket.exe on GitHub> --submit`.
  Always GitHub's file of that version, never the website's: that one changes, and winget refuses a file with another checksum.
- **A bad release:** every version stays on GitHub. Run `gh release edit v0.1.0 --latest` with the good one, then `deploy-site.yml` by hand: the website hands that one out again. Players with the bad one are offered to go back, in Locket and by the installer.
- **Fonts:** the three Barlow fonts only have ASCII, Europe's Latin letters and the few other signs our texts use. A new sign needs them cut again from the full ones, else Windows' own font shows it.
- `node tools/release.js test` checks the rules without a release.

## When something goes wrong

| Problem | Do |
|---|---|
| Build refused (75) | Read the reason and do work that needs no build |
| Tests fail to compile in a file you didn't change | Leave that file alone. Make your edit and report the file and error |
| Memory ran out (76) | Stop and close some apps |
| Build folder over 5 GB | Someone used other flags. Find out who before `cargo clean` |
| Two agents change one file | They work in separate worktrees; resolve the overlap when merging their changes |
| Code changed under you | Read it again and build on it. Never put your old version back |
