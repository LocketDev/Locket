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
| Release build | 69–100 s | Not re-measured |

Two causes made the folder that big, both fixed:

- **Different flags.** `test`, `check` and `run --features dev` each kept their own copy of Rune. `x.cmd` always uses the same flags.
- **Full debug info for Rune.** Now off in `Cargo.toml`. Our own code still reports line numbers.

## Path of a change

```
Idea ─► HTML or spec ─► user says yes ─► Rust ─► test ─► snap ─► e2e ─► user tries it
        no compiling                     3 s      3 s     8 s     1 min
```

Move right only when the step before is settled. The left side costs nothing, so change your mind there.

| Change | Check it with |
|---|---|
| Look or layout | `design/ui.html`, then `snap` once ported |
| Parsing, matchups, saved data | `test` |
| Importing, tray and window switching | `test`, then `release` and `e2e` |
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
| hexlite open | Everything except `release` and `e2e`, which would replace or stop it |

## GitHub and hosting

From the CI and hosting design in the thread "LoL app low-spec performance". The repo is
**private** on GitHub. The checks and hosting below are **not set up yet**. Only the user's own GitHub and Cloudflare accounts are used, on free plans.

| Stage | Where | Does |
|---|---|---|
| Every push | GitHub Actions, one Windows job | Lint, test, release build |
| Version tag | GitHub Actions | Draft release with checksums and licence notices |
| Website | Cloudflare, static files | About, privacy, legal notice |
| Game data and icons | Cloudflare, static files | Smaller downloads, once the app is ready for them |

- **Full lint and clean release builds belong on GitHub,** not on this PC.
- Standard runners are free for public repos. Private ones have a monthly allowance, and Windows uses it faster.
- `cargo fmt --check` isn't included: it would rewrite the current compact style. Decide on a format first.
- Checks never call OP.GG. They use saved answers.
- hexlite calls OP.GG directly. A server in between is a later option, only if measurements call for one.
- Releases stay drafts until Riot has answered (`SHARING.md`).

## When something goes wrong

| Problem | Do |
|---|---|
| Build refused (75) | Read the reason and do work that needs no build |
| Memory ran out (76) | Stop, tell the user, suggest closing apps |
| Build folder over 5 GB | Someone used other flags. Find out who, then ask before `cargo clean` |
| Two agents need one file | The board decides. The second one waits or takes another task |
| Code changed under you | Read it again and build on it. Never put your old version back |
