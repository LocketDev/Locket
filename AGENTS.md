# Working on Locket

Rules for every agent in this repo. Short on purpose: you load this every session.
Why and how: `docs/PIPELINE.md`. What we're building: `docs/SPEC.md`.

## The six rules

1. **Heavy work goes through `./x.cmd`.** Never run `cargo build`, `test`, `run`, `check` or `clippy` yourself.
2. **Design in HTML, not Rust.** Run `node design/serve.js`, open http://localhost:4173 and edit `design/ui.html`; it reloads itself. Port to Rust once, after the user approves.
   The page shows every screen as it is in the app. When a screen changes in Rust or in the design page, change the other too. After editing `design/`, run `node tools/site-app.js` so the website's copy in `site/public/locket/app/` matches, then `node site/check.js`.
3. **One agent per worktree.** Work in a git worktree of your own, not the shared checkout. Leave your changes there for merging later, and never edit another agent's worktree.
4. **The user's PC comes first.** Never build during a League game. Never close the user's apps, and never stop processes by name (`taskkill /IM node.exe`): only by the id of one you started.
   One exception: when Locket itself blocks a `release` the user asked for, quit it yourself through its own signal, the event `Local\locket-quit`, never by killing it, and not during a game. Say that you did.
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
| `./x.cmd use <cmd>` | Drive Locket like a player on the hidden desktop (`start`, `look`, `click`, `sweep`, `film`, `stop`). See `docs/REVIEW.md` | 0.2 s/step |
| `./x.cmd game` | A whole fake game, champ select to Quit, with pictures of the marks over it. After changes to them, the tray or the window | about 40 s |
| `./x.cmd release` | Only when the user wants to try the app, or to measure speed with `e2e` | about 15 s, 2 min from nothing |
| `./x.cmd e2e` | Real exe against a fake League client. After import or process changes | about 45 s |
| `./x.cmd live` | Real OP.GG and Riot calls. Only when their format is in question | uses internet |

- `x.cmd` queues builds, limits CPU use and stops when memory runs low. Output is trimmed; full logs are in `target/x/`.
- `game` and `e2e` run on a desktop nobody sees, with a Locket of their own. **Never ask the user to start a game to test something they can show.**
- **Exit code 75 means "not now".** Read the reason and do other work. Don't loop in the foreground, and don't go around it. If the user asked for a build or test and only a running League game blocks it, leave a background watcher that runs `./x.cmd` after the game ends (or `Monitor`/`schedule_task`), then end the turn without asking the user to say "go" or tell you when they are done. For another build or low RAM, do other work or one background retry.
- **If `test` fails to compile in a file you didn't change,** don't touch it, don't sleep and don't rerun waiting for it. Make your own change and report that file and the error.
- **If the user wants to know whether CI passes**, never run foreground `gh run watch` and never tell the user to check CI themselves. For a PR call `watch_pull_request`; for a push to `master`, start a background `gh run watch --exit-status` (or `Monitor`/`schedule_task`) and end the turn.
- Exit code 76 means memory ran out. Stop and tell the user.
- **Don't block a turn on long waits:** no foreground `gh run watch`, long `sleep`, or recursive scan of a huge folder. Use a background job and do other work meanwhile.

## Order of work

1. **Read** this file and only the spec sections you need.
2. **Work in your own worktree.**
3. **Think without compiling.** Settle the design in HTML or in the spec first.
4. **Edit in batches**, then run `test` once. Don't compile after every line.
5. **Prove it** with the cheapest check that could fail: `test`, then `snap`, then `game` or `e2e`.
6. **Hand over:** say what's left or untested, and tell the user what you did not test.
   No history in any md file: what was done goes in the commit message. When a feature changes, change its lines in the spec instead of adding to them.

## Limits

- **Any number of agents may work at once.** Builds queue in `x.cmd`, and each agent works in its own worktree.
- **No subagents unless the user asks.** When they do, run helpers on Mistral 5 Flash (`acpRegistry_mistral_vibe`, model `mistral-5-0-flash`) through `delegate_task`. If it is overloaded or fails, switch that task to Mistral's DeepSeek at once (same provider, model `deepseek-v4-1-flash-1017`), never the `opencode-go` one; don't retry the overloaded model and don't ask the user. Check their output.
- **Each worktree has its own build folder,** so disk and memory use add up.
- **No cold builds on this PC.** Build incrementally in the worktree you already have — never create a fresh worktree just to build: a cold build costs minutes of CPU and gigabytes of disk and RAM this PC doesn't have. Helpers share the parent agent's worktree on disjoint files. When `x.cmd` refuses for RAM or disk, do other work; never retry in a loop.
- **Worktrees are temporary.** Delete your own when you finish; ask the user before deleting another agent's — their uncommitted work has no other copy.
- **Slow internet:** ask before downloading over 5 MB, and before adding or updating a dependency. Builds are always offline.
- **Don't change** build flags, `[profile.*]`, Cargo features or the Rune revision without the user's OK. Each change rebuilds everything.
- **Temporary files** go in your scratch folder or `target/x/`. Stop every server and process you start.
- **Never** delete another agent's changes, reset or stash. Uncommitted work has no other copy.

## UI and wording

- Screens are glanceable and match the existing app look: reuse its colours, fonts and cards. No new sections, tabs, demos or colour schemes unless asked.
- A small ask gets a small change. Polishing a look is a few lines of CSS: keep the page's words and add no files, sections or copy.
- On-screen text: 7 words at most per phrase, about 125 on the fullest screen, in plain words players know. No short codes, no source names, no new toggles; explanations go on hover.
- Cleaning up "text" or "the frontend" means the words players see, not code comments.
- When the user asks about screens or states, the pictures are the answer: `html_preview` then `html_render` of the design page, or `./x.cmd snap`. Under them, one short line per screen and no more, about 100 words in all.
- Do the obvious next step yourself. Don't end by asking whether to do it.

## Code

- **Read, search and edit project files with the file tools, not the shell, even for one line.** No `cat`, `grep`, `sed`, `Get-Content`, `Select-String`, heredocs or `Out-File` on them. In history the shell cost about 10x as much.
- **No scripts inside a command** (`node -e`, `python -c`, here-strings): PowerShell breaks their quotes. Write the script to `target/x/name.js` with the file tool, run it, delete it.
- Match the existing style: compact, few comments (don't delete existing ones), no new crate when 20 lines will do.
- `src/advice/` decides (no network, no window), `src/league/` talks to League, OP.GG and the disk, `src/game/` is the
  panel over the game, `src/ui/` is the window with one file per screen, and `engine.rs` ties them together.
- Only `src/ui/` and `main.rs` may use Rune. Everything else stays testable without a window.
- A changed screen is done once you've looked at it at 640x720, 960x1000 and 1920x1040.
- New logic gets a test that needs neither the internet nor League.
- Locket must stay light too: section 7 of the spec has the limits. In a game only the panel in F16 may run.
- It may only replace rune pages and item sets whose names start with `locket`. Two exceptions the user asked for, both deleted at import: rune pages and item set files Blitz left behind (`Blitz: …`), and unnamed sets ("New Item Set", in any language) without a single item.
- Follow Riot's rules in section 9 of the spec: no hidden player names, no augment win rates, no cooldown tracking, no declaring, banning or locking in without the player's own press.

## Git and publishing

- Commit, push, publish or deploy only when the user asks.
- `.githooks/commit-msg` refuses agent credit. In a new clone, run `git config core.hooksPath .githooks`.
- Never commit keys, tokens, logs or player names.
