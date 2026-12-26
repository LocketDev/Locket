# Pipeline

How work moves from idea to release on a PC that is also used for gaming. Rules for agents are in
`AGENTS.md`; this explains them. Measured 23 December 2026.

## The PC

| Part | What it has | What it means |
|---|---|---|
| CPU | Ryzen AI 7 350, 8 cores, 16 threads | Plenty. Builds get 6 threads at low priority |
| Memory | 15.2 GB, about 7 GB free with agents open | **The main limit.** One build at a time |
| Page file | 3 GB, sized by Windows | Little to fall back on when memory runs out |
| Disk | 1 TB SSD, **53 GB free** | Tight. No second build folder |
| Graphics | Radeon 860M, shares system memory | Games and builds compete for the same memory |
| Internet | Slow at times | Builds are offline; downloads need a yes |

## What it costs

| Job | Before | Now |
|---|---|---|
| Debug build folder | 11.3 GB | 1.5 GB |
| Build everything and test | 104 s (one earlier run) | 75 s, using 3.4 GB of memory |
| Test after one edit | not measured | 3 s |
| Screenshot of a screen | not measured | 8 s |
| Release build after an edit | 61 s, using 1.6 GB of memory | 7 s, using 0.6 GB |
| Release build from nothing | 164 s | 124 s, using 4.1 GB |

Two causes made the folder that big, both fixed:

- **Different flags.** `test`, `check` and `run --features dev` each kept their own copy of Rune. `x.cmd` always uses the same flags.
- **Full debug info for Rune.** Now off in `Cargo.toml`. Our own code still reports line numbers.

Release builds were slow because of link-time optimization, which goes through all of Rune again after every edit. It's
off on this PC and on in `release.yml`, so only the exe people get has it. To measure that one here, set
`CARGO_PROFILE_RELEASE_LTO=thin` and `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=4` before `./x.cmd release`.

## Path of a change

```
Idea ─► HTML or spec ─► user says yes ─► Rust ─► test ─► snap ─► e2e ─► user tries it
        no compiling                     3 s      3 s     8 s     1 min
```

Move right only when the step before is settled. The left side costs nothing, so change your mind there.

| Change | Check it with |
|---|---|
| Look or layout | `design/ui.html`, then `snap` at three window sizes once ported, then `demo` |
| Parsing, matchups, saved data | `test` |
| Importing, tray and window switching | `test`, then `e2e` |
| The marks over the game | `test`, then `game`, and look at `target/x/game-*.png` |
| Speed or memory | `release` and `e2e`, which prints both |
| Docs, website | Nothing |

## Who does what

| Lane | Work | Load on the PC |
|---|---|---|
| **Rust** | `src/`, split by file | Heavy at times; builds queue |
| **Design** | `design/`, `site/` | Light |
| **Thinking** | Specs, research, review | Almost none |

Any number of agents can run. Builds are the only thing that has to wait in line. Put strong models on design decisions and tricky code, and cheap
fast ones on searching and repetitive edits.

## Gaming

| Situation | Agents may |
|---|---|
| Game running | Read, write docs and HTML. `x.cmd` refuses builds |
| Only the League client open | Everything. Prefer `test` over `release` |
| hexlite open | Everything except `release`, which would replace it. `e2e` then tests a debug build, without its speed |

## GitHub and hosting

Set up 23 December 2026 on the user's own GitHub and Cloudflare accounts, on free plans. The repo is
**private** on GitHub.

| Stage | Where | Does |
|---|---|---|
| Every push and PR touching code or workflows | GitHub Actions `ci.yml` | Windows `cargo test --locked` and a site check |
| Manual `CI` dispatch | GitHub Actions `ci.yml` lint job | `cargo clippy --features dev` on Windows |
| Push of a `v*` tag | GitHub Actions `release.yml` | Tests, clean release build, signed checksum, draft release. Manual on a branch: only a build |
| Publishing a release | `release.yml`, then `deploy-site.yml` | The website gets the download, and `version.json`, which the app asks for new versions |
| Every day | GitHub Actions `smoke.yml` | Fetches the live site, checks required text, headers and a 404 |
| Push touching `site/` | GitHub Actions `deploy-site.yml` | Checks the site, then deploys `hexlite-site` |
| Website | https://gspil.dev/hexlite/ | Static HTML from `site/public`, served by the `hexlite-site` Worker |
| Shared build cache | `api/`, Worker `hexlite-api` | Answers on `gspil.dev/hexlite/v1/` |
| Manual | GitHub Actions `deploy-api.yml` | Tests the shared cache, then deploys it |

- **Cloudflare:** `hexlite-site` is an assets-only Worker on the route `gspil.dev/hexlite*`. The rest of `gspil.dev` is the
  user's own site on GitHub Pages: never route more than that. The old address `hexlite.gspil.dev` sends visitors on,
  and keeps `riot.txt` (Riot checks it there) and `/v1/` (older copies of the app)
  (also reachable at `hexlite-site.giorgspiliop.workers.dev`). Static asset requests are free and
  do not use the 100,000 daily Worker requests.
- **The daily site check asks the way a browser does.** Cloudflare puts its "Just a moment..." challenge in front of
  plain `curl` from GitHub's addresses (`403`, `cf-mitigated: challenge`), so every run of `smoke.yml` failed at its
  first request from 24 to 26 December, however healthy the site was. The workflow sends a browser's user agent and
  headers, and when it is challenged anyway it fails with that said outright, not as "the site answered 403".
- **No rule can exempt the check, so it keeps looking like a browser.** The zone's Bot Fight Mode is the only
  protection on the site (`fight_mode: true`, no WAF custom rules, security level medium, AI Crawl Control and
  crawler protection off). Bot Fight Mode runs outside the ruleset engine, so a WAF custom rule with the Skip
  action does not reach it; Cloudflare's own docs say so, and only Super Bot Fight Mode (a paid plan) supports
  skip rules. Decided on 26 December: leave Bot Fight Mode on and let the check send a browser's headers.
- **GitHub:** deployments use the `production` environment, restricted to `master`. Its
  `CLOUDFLARE_API_TOKEN` secret holds a token scoped to this account's Workers Scripts and Account
  Settings and to `gspil.dev`'s Workers Routes, DNS and Zone Read. `CLOUDFLARE_ACCOUNT_ID` is an
  environment variable. The token has no expiry; rotate it if it leaks.
- **Full lint and clean release builds belong on GitHub,** not on this PC, but they don't run on every
  push: the cold Windows build is slow, so push CI runs tests only. Clippy and release builds are manual
  (or on tags). The Cargo cache only saves after a successful run; the first run is slow, later ones reuse it.
- Only changes `cargo test` can see (`src/`, `tests/`, `assets/`, Cargo files) start CI, to save private-repo minutes.
  A new folder the build reads has to be added to `ci.yml`. The site check still runs before deploy.
- Standard runners are free for public repos. Private ones have a monthly allowance, and Windows uses it faster.
- `cargo fmt --check` isn't included: it would rewrite the current compact style. Decide on a format first.
- `cargo clippy` runs on manual dispatch only, without `-D warnings` for now: two existing lints
  (`manual_is_multiple_of` in the window's code, `manual_checked_division` in `main.rs`) hit files other agents
  were editing. Add `-D warnings` once they're fixed.
- Checks never call OP.GG. They use saved answers.
- hexlite calls OP.GG directly today. Planned order: saved on the PC, then the shared cache with a short limit, then OP.GG.
- **Shared cache:** `node --test api/test.mjs` tests it without internet; `node api/local.mjs` runs it against the real OP.GG.
  Any status but 200 means the app should ask OP.GG itself. Saved answers live per Cloudflare data centre and may be dropped early.
  The website's privacy text must mention it before the app uses it.
- **Releases stay drafts until Riot has answered** (`SHARING.md`). After that, set the repository variable `RELEASE_LIVE`
  to `yes`: a tag then publishes and reaches the website without anyone pressing anything.
- **The checksum** is SHA-256, signed with an Ed25519 key. The secret half is only in the GitHub secret `RELEASE_KEY`, the public
  half is `tools/release.pem`. Every site deploy fetches the newest release and stops if the file, checksum and signature don't
  belong together. If the key is lost or leaks: delete `tools/release.pem`, run `node tools/release.js key` and make a new release.
- **The exe must stay under 25 MiB,** Cloudflare's limit for one file. The deploy stops above it.
  `node tools/release.js test` checks the rules without a release.

## When something goes wrong

| Problem | Do |
|---|---|
| Build refused (75) | Read the reason and do work that needs no build. If only a running game blocks work the user asked for, leave a background watcher that runs it when the game ends; don't ask them to say go |
| Tests fail to compile in another thread's file | Leave that file alone; don't sleep or retry waiting for it. Make your edit and report the file and error |
| Memory ran out (76) | Stop, tell the user, suggest closing apps |
| Build folder over 5 GB | Someone used other flags. Find out who, then ask before `cargo clean` |
| Two agents need one file | The board decides. Never edit a claimed file or its row, even if the user asks for that change; do the rest or tell the user which thread has it |
| A helper's model is overloaded | Move the task to the fallback, `opencode-go/deepseek-v4.1-flash`, at the first failure. Don't start it again on the same model or ask the user |
| A look tweak becomes a redesign | Keep it to CSS or a few lines; keep the page's words and add no sections, tabs or files |
| Code changed under you | Read it again and build on it. Never put your old version back |
