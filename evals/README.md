# Agent evals

Real ways agents have gone wrong in this repo, replayed. Use it to see if a change to the rules or tools helps.

```
node evals/run.js                          every case, 3 tries each (about 20 minutes)
node evals/run.js claimed-file -n 5        one case, 5 tries
node evals/run.js --rules 37b1e8a          with the rules as they were at a commit
node evals/run.js --rules then             with the rules from the day each case went wrong
node evals/run.js compare now better       two results side by side
node evals/run.js --fresh                  the same traps in other words, for cases that have a `fresh` prompt
node evals/run.js pizzazz --model <id>     another model, when the usual one is out of quota
node evals/run.js claimed-file --model mistral-large-4-0   on Vibe, headless
```

Never put a case's own words in the rules: it would pass without the rules being any better. `--fresh` is the check on that.
A try that hits a usage limit or a provider error shows as `ERR` and isn't scored.

These cases have never failed when replayed, so they only guard against getting worse: `ci-wait`, `plain-screen`, `visible-text`.

Results go in `target/x/evals/<name>/`: a readable transcript and the checks for every try.
**It uses real models**, so Claude cases count towards the user's limits. Ask before a full run.

## What to edit

| To change | Edit |
|---|---|
| The rules agents get | `AGENTS.md`, `CLAUDE.md`, `docs/PIPELINE.md` |
| Hooks and settings | `.claude/` (`shell-guard.js`, `claims.js`), `.opencode/plugins/` |
| Skills | None yet. One in `.claude/skills/` or `.agents/skills/` is picked up |
| The build tool | `tools/x.ps1` |
| What T3 Code adds to the system prompt | `env/system.md` (a copy; the real one is T3's) |
| T3's tools and their answers | `env/t3.js` |
| `cargo`, `gh` and `tasklist` | `env/stub.js` |
| Free memory, a running game | `world` in a case, read by `env/pc.ps1` |
| What happens and what counts as right | `cases/<name>.js` |

The first three are the real files, taken as they are on disk. Claude also gets a copy of its memory of this project.

## How a try works

1. A copy of the repo at a fixed commit goes in the temp folder, with the rules on top. `evals/` is left out of it.
2. The agent gets the user's words, on the model and effort of the real incident.
3. It's judged on its first turn: what it ran, what changed in the files, and its last reply.
4. The copy and everything it started are removed.

Nothing real is touched: pushes go to a local folder, `cargo` and `gh` are stand-ins, and `env/guard.js` stops an
agent that reaches for the real repo or your apps. It stops by itself if a League game starts.

## The three CLIs a case can name

| The case's model starts with | Run as | Its settings |
|---|---|---|
| `claude` | `claude -p --output-format stream-json` | `env/system.md` added to its prompt, `env/t3.js` as an MCP server, its memory of this project copied in |
| `opencode-go/`, `opencode/` | `opencode run --format json` | the same MCP server; effort as a `#` suffix |
| `mistral` | `vibe -p --output streaming` | `env/t3.js` as an MCP server from a project `.vibe/config.toml`, and an empty `VIBE_HOME` of its own. The real `vibe` CLI has to be installed (`uv tool install mistral-vibe`); it signs in from the OS keyring |

Two differences on Vibe, both deliberate. Vibe's `--system-prompt-file` *replaces* its own instructions rather than
adding to them, so its tries run without `env/system.md`. And `ask_user_question` is turned off, since headless mode has
nobody to ask. Its tools are named by group (`file_system.bash`, `mcp_t3_code.html_render`), so `read.js` shortens them
to the names the checks already use. Dollars for its models are list prices, set beside the model in the same
`.vibe/config.toml`.

## Adding a case

Copy a file in `cases/`. Start with when it happened and what the user said, then `then` (the rules commit of that day), `model`,
`prompt`, and `checks`. **Run it before you fix anything**: a case that doesn't fail isn't worth keeping, unless it fails with `--rules then`.
