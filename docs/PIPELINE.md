# Pipeline

How work moves from idea to release on a PC that is also used for gaming. Rules for agents are in `AGENTS.md`; this explains them.

## The PC

| Part | What it has | What it means |
|---|---|---|
| CPU | Ryzen AI 7 350, 8 cores, 16 threads | Plenty. Builds get 6 threads at low priority |
| Memory | 15.2 GB, about 7 GB free with agents open | **The main limit.** One build at a time |
| Page file | 3 GB, sized by Windows | Little to fall back on when memory runs out |
| Disk | 1 TB SSD, 53 GB free on 23 December | Tight. Each worktree has its own build folder. When there is too little room, `x.cmd` first clears compiler caches unused for three days |
| Graphics | Radeon 860M, shares system memory | Games and builds compete for the same memory |
| Internet | Slow at times | Builds are offline; downloads need a yes |

After an edit a test takes about 5 s and up to 0.8 GB of memory, and needs 1.4 GB free to start. It needs 5 GB free on the disk, and 15 when Rune has to be built too. A release build takes 7–15 s and 1.8 GB.
From nothing, a debug build takes 13 minutes and 2 GB with one job. With 6 GB free `x.cmd` gives it six jobs, which is faster and takes more. Release takes 124 s and 4.1 GB.

- **What keeps debug builds small:** Rust's own linker (`x.ps1`), no `.pdb` (`build.rs`) and libraries at `opt-level = 1` (`tools/light.toml`, which GitHub doesn't use: there it cost 14 minutes). Linking was the peak, at 1.3 GB. Fewer jobs change nothing after an edit.
  Without a `.pdb`, panics still say the file and line, but backtraces have no line numbers.
- **Builds have low memory priority,** so when memory gets tight Windows takes it from them before the user's apps.
- **`x.cmd` always uses the same flags.** With different ones, or plain `cargo`, all of Rune is built again: 13 minutes.
- **Link-time optimization is off here** and on in `release.yml`, because it goes through all of Rune after every edit. To measure that exe here, set
  `CARGO_PROFILE_RELEASE_LTO=thin` and `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=4` before `./x.cmd release`.

## Path of a change

```
Idea ─► HTML or spec ─► user says yes ─► Rust ─► test ─► snap ─► game, e2e ─► user tries it
        no compiling                     3 s      3 s     8 s     1–2 min
```

Move right only when the step before is settled. The left side costs nothing, so change your mind there.

| Change | Check it with |
|---|---|
| Look or layout | `design/ui.html`, then `snap` at three window sizes once ported, then `demo` |
| Parsing, matchups, saved data | `test` |
| Importing, tray and window switching | `test`, then `e2e` |
| The marks over the game | `test` (pictures in `target/x/panel/`), then `game`, and look at `target/x/game-*.png` |
| A new patch | `live` for OP.GG and Riot's data, and `node tools/e2e/patch-check.js` for champions, items and runes our code names that are gone. With the League client open, `node tools/e2e/drift.js` says which fields our fake League has that the real one doesn't. With `watch` it follows along until the client closes, in the background while the user plays anyway |
| Speed or memory | `release` and `e2e`, which prints both |
| Website | `node site/check.js`, and `node site/download-test.mjs` for `download.js` |
| Installer | `design/installer.html`, then `release` and `tools/installer-test.js` |
| Docs | Nothing |

Put strong models on design decisions and tricky code, and cheap fast ones on searching and repetitive edits.

## Worktrees

Each agent works in a git worktree of its own, not the shared checkout. Changes are merged later. Every worktree has its own build folder. A new one takes Rune, already built, from another worktree with the same `Cargo.lock`, `Cargo.toml` and `tools/light.toml`, as links that need no room on the disk, so only the very first build takes 13 minutes. Builds from all of them still queue in `x.cmd`, one at a time.

## Open work

| Task | Where |
|---|---|
| The design page's in-game screen only follows a mid player and a jungler | `design/ui.js` |
| A maximised window (1920x1040) with its icons saved took 82 MB instead of 72 in 2 of 7 runs, over the 80 MB limit. Why isn't known | `src/ui/` |
| Icons on disk are never deleted (spec section 6), nor is `hud/` with League's fonts (0.3 MB) | `src/league/statics.rs` |
| `drift.js` has only run against stand-ins. The next time the League client is open, run it with `watch` and correct `fake.js` where the real one differs | `tools/e2e/fake.js` |
| Every test run leaves about 30 small folders (`locket-test-…`) in Windows' Temp; 9,577 had piled up. The tests should delete their own | `src/league/cache.rs` |
| With Locket closed, measure `./x.cmd release` and lower its limit if it uses less than 1.8 GB. Its linker is still Microsoft's | `tools/x.ps1` |

## Only a real game can tell

Never ask the user to play for these. When they send a picture or say how a game went, check it against this list.

- **Accept matches for me (F11):** that the real client takes it, in a normal queue and Swiftplay.
- **The objective timers (F16):** whether anything of League's sits under the kills and score at the top right, that Swiftplay calls itself something other than `CLASSIC`, and that each Voidgrub comes as its own `HordeKill`.
- **The marks (F16):** size and place now that `GlobalScale=0.0000` draws at 66% (measured on the ability bar only), and with the slider anywhere else; the loading screen's lower row, the scoreboard while Tab is held (its rows, a mirrored one, another key for it, Borderless at 1920x1080 on a 1920x1200 screen, and the blue side on the left also for a player on the red side), where the next item sits on the inventory's edge, that the curve at the top left clears the unit you clicked and its buffs, dragging it with Tab, frame rate, Vanguard, focus.
- **The window during a game:** its memory and CPU on their PC, that it stays behind League, and that it still has the game after the client or Locket restarts.
- **Skins:** that the first screen shows ones they own, without a game played since.
- **Import:** that every build of the champion shows in the rune menu and the shop with the chosen one selected, every rune slot full, a page they edited, "Import again", and whether League keeps Borderless. That League lists our page as selected and valid, so "imported" shows, and whether the log ever says "League hung up, and is back".
- **League's rune menu (F2):** that the client tells of a page selected, changed, renamed or deleted there (`/lol-perks/v1/pages`), and in which order it lists the nine runes.
- **Draft:** how early enemy picks show in a ranked queue, how good the laner guess is there, and whether the faces landing and swapping places (F12) look calm when picks come close together. That hovering or locking in closes a champion you're looking up at the right moment and never in the way, and that the mouse's back button works in the real window.
- **Declare, ban and lock in:** that League takes them, what it answers when it refuses, whether a teammate's ban shows before it's done, whether League forgets whom you declared once they're banned, and that its list of champions you can pick is there while you ban.
- **Swiftplay:** both champions filled, whether the client keeps the runes, which one was dealt. "Turn on" for camp timers.
- **The minutes under the curve (F17):** how close they are in each lane. They're worked out, not measured; the jungle's most of all.
- **Games from League's own list (F10):** that the real client answers `/lol-match-history/v1/games/{id}` with all ten, and that the lane and enemy it works out are right.
- **After a game:** the first item's time and the item list in "Last games".
- **In the window:** the first opening size, that a changed size is kept after closing, and the hexagon closing at "Imported" (only its last picture was seen). "Report a problem" was never pressed by hand. "Update" was, against a server on this PC; from the website only once there are two releases.

## Gaming

| Situation | Agents may |
|---|---|
| Game running | Read, write docs and HTML. `x.cmd` refuses builds |
| Only the League client open | Everything. Prefer `test` over `release` |
| Locket open | Everything except `release`, which would replace it. `e2e` then tests a debug build, without its speed |

## GitHub and hosting

On the user's own GitHub and Cloudflare accounts, on free plans. The repo is **private**.

| Stage | Workflow | Does |
|---|---|---|
| Push to `master` or a PR that touches what `cargo test` sees | `ci.yml` | `cargo test --locked` on Windows, the installer's test, `e2e`, and a site check |
| By hand | `ci.yml` | The same, and `cargo clippy` |
| Push of a `v*` tag | `release.yml` | Tests, clean release build, the installer and its test, signed checksums, draft release. By hand on a branch: only a build |
| Publishing a release | `release.yml`, then `deploy-site.yml` | The website gets the download, and `version.json`, which the app asks for new versions |
| Every day | `smoke.yml` | Fetches the live site, checks required text, headers, a 404, and the download against its checksum |
| Push touching `site/` | `deploy-site.yml` | Checks the site, then deploys `locket-site` to https://gspil.dev/locket/ |
| By hand | `deploy-api.yml` | Tests the shared cache in `api/`, then deploys `locket-api`, which answers on `gspil.dev/locket/v1/` |

- **Cloudflare:** `locket-site` only has the route `gspil.dev/locket*`. The rest of `gspil.dev` is the user's own site on GitHub Pages: never route more than that. The address `locket.gspil.dev`
  sends visitors on, and keeps `riot.txt` (Riot checks it there) and `/v1/` for the shared cache.
- **The daily check asks the way a browser does.** Cloudflare's Bot Fight Mode blocks plain `curl` from GitHub, and on the free plan no rule can exempt it. Decided on 26 December: leave it on.
  When the check is challenged anyway it fails with that said outright.
- **Deployments** use the `production` environment, only from `master`. Its `CLOUDFLARE_API_TOKEN` covers this account's Workers and `gspil.dev`'s routes and DNS, and has no expiry; rotate it if it leaks.
- **CI stays small,** as private repos have a monthly allowance. A new folder the build reads has to be added to `ci.yml`. Checks never call OP.GG; they use saved answers.
- **`e2e` and `game` get OP.GG's answers from `tests/opgg/e2e.json`,** here and on GitHub. When Locket asks something new, they fail and say so: run `RECORD=1 ./x.cmd e2e` once (PowerShell: `$env:RECORD=1`, and take it away after),
  which asks the real OP.GG and saves what it says. A champion that isn't saved is answered as if OP.GG is down. On GitHub `e2e` runs a debug build, without the speed numbers. `game` stays on this PC.
- **Clippy** warns in dozens of places, so there's no `-D warnings`. There's no `cargo fmt --check` either: it would rewrite the compact style.
- **Shared cache:** `node --test api/test.mjs` tests it without internet; `node api/local.mjs` runs it against the real OP.GG. Any status but 200 means the app asks OP.GG itself.
- **To release:** change the version in `Cargo.toml`, run `node tools/logo.js` (it writes the version Windows shows) and get both onto `master`. Then `git tag v0.2.0` and `git push origin v0.2.0`.
  After changing a dependency, run `node tools/notices.js` too.
- **Releases stay drafts until Riot has answered** (`SHARING.md`). After that, set the repository variable `RELEASE_LIVE` to `yes`: a tag then publishes and reaches the website by itself.
- **The checksum** is SHA-256, signed with an Ed25519 key. The secret half is only in the GitHub secret `RELEASE_KEY`, the public half is `tools/release.pem`. Every site deploy stops if the file, checksum and
  signature don't belong together. If the key is lost or leaks: delete `tools/release.pem`, run `node tools/release.js key` and make a new release.
  The app checks the same signature before it updates itself, with the public half it was built with. So after a new key, everyone's "Update" fails once and sends them to the website.
- **The download is not in the site's own files.** Cloudflare takes 25 MiB (26,214,400 bytes) for one file in `site/public`, which the exe passed on 26 December at 25,991,680, so the program lives in the R2 bucket
  `locket-downloads` and `site/download.js` streams it out of it, with ranges, on the same `gspil.dev/locket*` route. `deploy-site.yml` fills the bucket from the release. Nothing the exe does can hit a size limit now;
  `tools/release.js` only refuses anything over 200 MB, which would be a build gone wrong.
- **Players download `locket.exe`, and it is an installer**, 9.6 MB: the small program in `src/installer/` with the app behind it, put there by `tools/pack.ps1`. What it does is in F11 of the spec.
  If Locket is open it asks, then has it quit through the event `Local\locket-quit`. It never stops programs by name: it's called `locket.exe` itself.
  `tools/installer-test.js` installs, updates and removes it for real, as `locket-test`. Run it after `./x.cmd release` when you change `src/installer/`; how is at the top of the file.
- **A bad release:** every version stays on GitHub. Run `gh release edit v0.1.0 --latest` with the good one, then `deploy-site.yml` by hand: the website hands that one out again. Players who run it are asked if they want to go back.
  The three Barlow fonts only have ASCII, Europe's Latin letters and the few other signs our texts use. A new sign needs them cut again from the full ones, else Windows' own font shows it.
  `node tools/release.js test` checks the rules without a release.

## When something goes wrong

| Problem | Do |
|---|---|
| Build refused (75) | Read the reason and do work that needs no build. If only a running game blocks work the user asked for, leave a background watcher that runs it when the game ends; don't ask them to say go |
| Tests fail to compile in a file you didn't change | Leave that file alone; don't sleep or retry waiting for it. Make your edit and report the file and error |
| Memory ran out (76) | Stop, tell the user, suggest closing apps |
| Build folder over 5 GB | Someone used other flags. Find out who, then ask before `cargo clean` |
| Two agents change one file | They work in separate worktrees; resolve the overlap when merging their changes |
| A helper's model is overloaded | Move the task to the fallback, Mistral's `deepseek-v4-1-flash-1017`, at the first failure. Don't start it again on the same model or ask the user |
| A look tweak becomes a redesign | Keep it to CSS or a few lines; keep the page's words and add no sections, tabs or files |
| Code changed under you | Read it again and build on it. Never put your old version back |
