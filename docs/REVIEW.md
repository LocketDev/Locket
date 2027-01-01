# Reviewing Locket like a player

How an agent drives the real app on a hidden desktop to spot visual, motion, interaction, and runtime bugs faster.

## Commands

All commands isolate settings, League, OP.GG, and Windows startup entries (`Software\locket-test`). External links, updates, and problem reports are no-ops under `LOCKET_TEST`.

```powershell
# 1. Fast sweep across all ~110 scenes × 3 window sizes (only snaps failures)
./x.cmd use sweep
./x.cmd use sweep --filter home --all-themes --reduced-motion
./x.cmd use sweep --motion

# 2. Interactive session on the hidden desktop (stays open; ~0.2-0.4 s per step)
./x.cmd use start --mode demo --matchup mid:Ahri:Zed --step locked --size 960x1000
./x.cmd use look --snap s1
./x.cmd use click settings --snap s2
./x.cmd use key Escape
./x.cmd use hover past
./x.cmd use resize 640x720 --snap small
./x.cmd use appearance --reduce-motion true --text-scale 1.25
./x.cmd use save-repro weird-transition
./x.cmd use stop

# 3. Full draft & chaos session against fake League + fake OP.GG
./x.cmd use start --mode lcu --size 960x1000
./x.cmd use lcu select?pos=middle
./x.cmd use lcu hover?c=103
./x.cmd use chaos delay=3000
./x.cmd use lcu lock
./x.cmd use chaos off
./x.cmd use stop

# Ten bad moments by themselves, about a minute: what the player sees and what League gets (tools/use/chaos-scenarios.ts)
./x.cmd use chaos-sweep
./x.cmd use chaos-sweep --filter opgg-slow --stay   # stays open where it failed or ended; then look, and stop

# 4. In-game overlay session (F16 marks over stand-in game)
./x.cmd use start --mode game
./x.cmd use lcu ten
./x.cmd use lcu select?pos=middle
./x.cmd use lcu hover?c=127
./x.cmd use lcu foe?c=516,64,157,51,267
./x.cmd use lcu lock
./x.cmd use lcu game
./x.cmd use overlay front
./x.cmd use lcu start?lane=jungle
./x.cmd use overlay shot playing playing
./x.cmd use overlay tab on
./x.cmd use overlay shot tab tab
./x.cmd use overlay scale 0.0
./x.cmd use stop

# 5. Frame-by-frame motion strip + Rune motion gate
./x.cmd use film locking-play --frames 72 --every 6 --cols 6
./x.cmd use film arriving-play --frames 60 --every 6 --cols 5
```

Every `look`, `click`, `hover`, `key`, `resize`, and `appearance` automatically checks:
- **Layout:** off-viewport controls/text, Rune overflow & duplicate-key warnings, overlapping interactive controls, off-screen tooltips, and `textCut` truncation.
- **Accessibility & copy:** Rune `a11y.audit` (contrast + target size), leaked `"OP.GG"` outside About, and visible word density.
- **Runtime health:** `stderr` `RUNE_PERF_WARN` (main-thread stalls > 8 ms, idle redraws, scroll commits), dead clicks (`tree.diff` unchanged), new `log.txt` lines, and process RAM (budget: 80 MB).

## Six player journeys to run

Pick the journey closest to your change, play it start to finish, and always `stop` when done.

1. **First run & cold icons:** `start --mode lcu --fresh --size 960x1000`. Check placeholders before art arrives, search by typing a champion name directly, open a champion, press mouse `back`, resize across `640x720`, `960x1000`, `1920x1040`.
2. **Frantic 30 s draft:** `start --mode lcu`. Run `select?ban`, `turn?for=declare`, hover, `swap?pos=mid`, `turn?for=ban`, arm ban + cancel + confirm, `turn?for=lock`, ban your hover mid-confirm (`gone?c=...`), then lock another and bring in enemies (`foe?c=...`). Verify calm motion, clear status, and no stale prompts.
3. **Custom rune page:** lock in a champion, click `pencil`, toggle runes & trees, click `own` to name it (`type` + `Backspace` + `Enter`), test `1`/`2`/`3` build-slot shortcuts, click `bin` once (verify confirm, not instant delete).
4. **OP.GG slow or down:** run `chaos delay=3000` and `chaos fail=503` mid-draft. Verify loading states, stale cached builds, lane/enemy switches stay responsive, and no raw error codes or stuck spinners appear.
5. **Keyboard, themes & accessibility:** navigate Home -> Find -> Champion -> Settings -> About using only `type`, `Tab`, `Enter`, `Escape`, and `back`. Test `appearance --reduce-motion true --text-scale 1.25` and `sweep --all-themes`.
6. **In-game overlay (F16):** run `--mode game`, step `loading` -> `playing` -> `tab` -> `late` -> `late-tab`, toggle marks and HUD size in Settings, and test `overlay scale 0.0` / `0.6732` / `1.0` and `overlay open 2560 1440` / `1366 768`.

## Reporting findings

Separate **hard defects** (offscreen/overlapping controls, dead clicks, `RUNE_PERF_WARN`, RAM > 80 MB, motion-gate findings, broken state) from **UX/polish notes** (hierarchy, pacing, wording > 7 words).

Every claim must cite concrete evidence: a saved PNG path, a motion strip frame (`@18`), a `tree.diff` / audit line, or a `.runecap` file from `save-repro`.
