# OP.GG contract fixtures

Real answers from OP.GG's MCP endpoint (`https://mcp-api.op.gg/mcp`), saved so the tests in
`src/league/opgg.rs` catch a format change before a player does. OP.GG answers in a compact
constructor notation (`Runes(8010,8000,[..],..)` after a `class Runes: id,..` header); if that
notation changes, `parse` breaks and every build hexlite shows breaks with it.

## Files

| File | What it covers |
|---|---|
| `aatrox-top-ranked.json` | A standard ranked build: runes, spells, items, skill order |
| `ahri-aram.json` | An ARAM build: no tier, plus `summary.average_stats` for overall games and win rate |
| `kaisa-mid-ranked.json` | A champion whose name needs `champion_key` (`Kai'Sa` → `KAISA`) |
| `error-unknown-champion.json` | A JSON-RPC error: OP.GG does not know the champion |
| `edge-truncated.json` | The constructor notation cut off mid-expression; `parse` must fail cleanly |
| `e2e.json` | Every question `./x.cmd e2e` and `game` ask, with its answer. `tools/e2e/opgg.js` plays them back, and `RECORD=1 ./x.cmd e2e` records them again |

Each of the others holds the raw `result.content[0].text` OP.GG sent, plus what was asked (`ask`), the
HTTP code, and whether OP.GG flagged it as an error. No player names or PUUIDs: these endpoints
return aggregate champion stats only.

## Re-recording

When OP.GG's format is in question, or on patch day:

```
node tools/e2e/record-opgg.js
```

The script asks OP.GG for the same builds hexlite asks for, and overwrites the files here.
Then run `./x.cmd test`: the tests check that each fixture still parses and has the right
shape (4 primary runes, 2 secondary, 3 shards, items, spells, skills). They do not check
specific ids — those change every patch. If a fixture no longer parses, OP.GG changed its
format and `src/league/opgg.rs` needs updating.

## Adding a fixture

Add a case to `record-opgg.js`, run it, then add a test in `src/league/opgg.rs` that loads the
new file with `include_str!` and asserts what `Build::read` makes of it.
