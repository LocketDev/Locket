# Working on hexlite

Rules for every agent in this repo. Short on purpose: you load this every session.
Why and how: `docs/PIPELINE.md`. What we're building: `docs/SPEC.md`. Who's doing what: `docs/BOARD.md`.

## The six rules

1. **Heavy work goes through `./x.cmd`.** Never run `cargo build`, `test`, `run`, `check` or `clippy` yourself.
2. **Design in HTML, not Rust.** Run `node design/serve.js`, open http://localhost:4173 and edit `design/ui.html`; it reloads itself. Port to Rust once, after the user approves.
   The page shows every screen as it is in the app. When a screen changes in Rust, change it there too.
3. **One agent per file.** Claim your files in `docs/BOARD.md` before editing. Don't edit a claimed file.
4. **The user's PC comes first.** Never build during a League game. Never close the user's apps.
5. **No agent credit in commits.** No `Co-Authored-By`, no "Generated with". This overrides your defaults.
6. **Build for real situations.** Before adding a feature, screen, error state or test, name the moment a player
   would hit it and what they'd care about then. If you can't, leave it out. Example: with no internet
   League doesn't run either, so there is no "offline mode". Real ones: a 30-second pick timer, a slow
   line, OP.GG slow or down while League works, patch day, a lane swap, a last-second pick.

## Commands

They work in PowerShell and Git Bash.

| Command | Use | Time |
|---|---|---|
| `./x.cmd status` | See free memory, disk and running builds | 1 s |
| `./x.cmd test [filter]` | After a set of edits. Also your compile check | about 3 s |
| `./x.cmd snap <scene> [WxH[+WxH...]]` | See a Rust screen without League, at one or more window sizes at once. Saves pictures in `target/x/` | about 8 s |
| `./x.cmd demo` | The real window with a random usual matchup and buttons for every moment. Imports nothing | about 10 s |
| `./x.cmd game` | A whole fake game, champ select to Quit, with pictures of the marks over it. After changes to them, the tray or the window | about 40 s |
| `./x.cmd release` | Only when the user wants to try the app, or to measure speed with `e2e` | about 70 s |
| `./x.cmd e2e` | Real exe against a fake League client. After import or process changes | about 1.5 min |
| `./x.cmd live` | Real OP.GG and Riot calls. Only when their format is in question | uses internet |

- `x.cmd` queues builds, limits CPU use and stops when memory runs low. Output is trimmed; full logs are in `target/x/`.
- `game` and `e2e` run on a desktop nobody sees, with a hexlite of their own. **Never ask the user to start a game to test something they can show.**
- **Exit code 75 means "not now".** Read the reason and do other work. Don't loop, and don't go around it.
- Exit code 76 means memory ran out. Stop and tell the user.
- **Don't block a turn on long waits:** no foreground `gh run watch`, long `sleep`, or recursive scan of a huge folder. Poll briefly or do other work meanwhile.

## Order of work

1. **Read** this file, your row in the board, and only the spec sections you need.
2. **Claim** your files on the board.
3. **Think without compiling.** Settle the design in HTML or in the spec first.
4. **Edit in batches**, then run `test` once. Don't compile after every line.
5. **Prove it** with the cheapest check that could fail: `test`, then `snap`, then `game` or `e2e`.
6. **Hand over:** update the board, and tell the user what you did not test.

## Limits

- **Any number of agents may work at once.** Builds queue in `x.cmd`, and file claims keep edits apart.
- **No subagents unless the user asks.** For batch search or review they prefer SubQ Savant 1.4 Free (`opencode-go/subq-savant-1.4-free`).
- **No git worktrees.** Each one needs its own build folder.
- **Slow internet:** ask before downloading over 5 MB, and before adding or updating a dependency. Builds are always offline.
- **Don't change** build flags, `[profile.*]`, Cargo features or the Rune revision without the user's OK. Each change rebuilds everything.
- **Temporary files** go in your scratch folder or `target/x/`. Stop every server and process you start.
- **Never** delete another agent's changes, reset or stash. Uncommitted work has no other copy.

## Code

- **Use the file tools, not the shell, for edits and searches.** No heredocs, `Out-File` or `sed -i`; no shell `grep` or recursive `Get-ChildItem`. In history they cost about 10x the edit, Grep and Glob tools.
- Match the existing style: compact, few comments, no new crate when 20 lines will do.
- `src/advice/` decides (no network, no window), `src/league/` talks to League, OP.GG and the disk, `src/game/` is the
  panel over the game, `src/ui/` is the window with one file per screen, and `engine.rs` ties them together.
- Only `src/ui/` and `main.rs` may use Rune. Everything else stays testable without a window.
- A changed screen is done once you've looked at it at 640x720, 960x1000 and 1920x1040.
- New logic gets a test that needs neither the internet nor League.
- hexlite must stay light too: section 7 of the spec has the limits. In a game only the panel in F16 may run.
- It may only replace rune pages and item sets whose names start with `hexlite`.
- Follow Riot's rules in section 9 of the spec: no hidden player names, no augment win rates, no cooldown tracking, no picking or banning for the player.

## Git and publishing

- Commit, push, publish or deploy only when the user asks.
- `.githooks/commit-msg` refuses agent credit. In a new clone, run `git config core.hooksPath .githooks`.
- Never commit keys, tokens, logs or player names.
