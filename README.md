# hexlite

Imports runes, items and summoner spells into League of Legends when you lock in, like Blitz,
without a browser running behind your game. Written in Rust with [Rune](https://github.com/anomalyco/rune).
Builds come from OP.GG.

## Use

Run `hexlite.exe`. Pick a champion, lock in, and the build is imported. The window shows what was
imported and lets you switch lanes. Closing it leaves hexlite in the tray; quit from the tray menu.

- Rune pages and item sets it makes start with `hexlite`. It only ever replaces those, never yours.
  If all your rune pages are in use, delete one to make room.
- Flash stays on the key you have it on.
- Turn off "Open in champ select" to import from the tray without a window.

## Why it's light

One exe with two modes, and only one runs at a time. The window is for champ select. When the game
starts it exits and a tray watcher takes over: no window, no GPU, no timers, efficiency mode and
below-normal priority. It sleeps on the League client's socket until something changes.

## Build

    cargo build --release
    cargo test
    cargo test live -- --ignored --nocapture    # asks OP.GG and Riot for real

Rune is pinned to a git revision; the first fetch is large.
Try every screen without League: `cargo run --features dev -- --demo` (a random matchup, imports nothing).
Save one as a picture: `cargo run --features dev -- --snap out.png --scene build --settle`.

Settings and icons are kept in `%LOCALAPPDATA%\hexlite`. If League isn't found, set
`HEXLITE_LEAGUE_DIR` to its install folder.

hexlite isn't endorsed by Riot Games or OP.GG.
