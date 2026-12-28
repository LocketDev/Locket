# hexlite

Imports runes, items and summoner spells into League of Legends when you lock in, like Blitz,
without a browser running behind your game. Written in Rust with [Rune](https://github.com/anomalyco/rune).
Builds come from OP.GG.

## Use

Run `hexlite.exe`. It installs hexlite for your account, without admin rights. Switch on "Start with League"
if it should start with Windows. When a new version is out, press "Update" in the app. To remove it, use Windows' list of installed apps.

Pick a champion, lock in, and the build is imported. The window shows how to play
the matchup and what to buy. Closing it leaves hexlite in the tray; quit from Settings or the tray menu.

In game it adds a few marks to League's own screen: everyone's rank while it loads, then when to fight,
your next skill, and who's ahead while you hold Tab. This needs League's Window Mode on Borderless,
which fills the screen too. If League is in full screen, hexlite offers to switch it: press **Use Borderless**.

- Rune pages and item sets it makes start with `hexlite`. It only ever replaces those, never yours.
  Rune pages and item sets Blitz left behind are removed when hexlite imports, and so is an empty "New Item Set".
  If all your rune pages are in use, delete one to make room.
- Flash stays on the key you have it on.
- The window opens when League starts and in champ select. In Settings, under Champ select, turn off
  "Open by itself" to import from the tray without a window.
  Under In game, turn each mark over the game on or off. Under Look, pick a theme.

## Why it's light

One exe with two modes, and only one runs at a time: the window, and once you close it a tray watcher without
a GPU. Between games it sleeps on the League client's socket. In a game either runs in efficiency mode at
below-normal priority and draws the marks, each only when it changes.

## Build

    cargo build --release
    cargo test
    cargo test live -- --ignored --nocapture    # asks OP.GG and Riot for real

Rune is pinned to a git revision; the first fetch is large.
Try every screen without League: `cargo run --features dev -- --demo` (a random matchup, imports nothing).
Save one as a picture: `cargo run --features dev -- --snap out.png --scene build --settle`.

The logo and the version Windows shows come from `node tools/logo.js`; run it after changing the version in `Cargo.toml`.

Settings and icons are kept in `%LOCALAPPDATA%\hexlite`. If League isn't found, set
`HEXLITE_LEAGUE_DIR` to its install folder.

## Release

Change the version in `Cargo.toml`, run `node tools/logo.js`, and get both onto `master`. Then:

    git tag v0.2.0
    git push origin v0.2.0

GitHub builds it, signs its checksum and drafts a release. Publishing that puts it on the
[website](https://gspil.dev/hexlite/), and copies already out there say there's a new version.
More in `docs/PIPELINE.md`.

## Something doesn't work

Press **Report a problem** in Settings. It copies what hexlite did lately, from
`%LOCALAPPDATA%\hexlite\log.txt`, and opens a page to paste it in. Nothing is sent by itself.
What hexlite sends and keeps is on the [privacy page](https://gspil.dev/hexlite/privacy).

## Legal

The code is under the [MIT licence](LICENSE). It's built on the work in
[THIRD_PARTY_NOTICES.txt](assets/THIRD_PARTY_NOTICES.txt), made by `node tools/notices.js`. Run that after changing
a dependency. Pictures from League, such as those in `assets/riot`, belong to Riot Games and aren't under that licence.

hexlite isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially
involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks
or registered trademarks of Riot Games, Inc. OP.GG doesn't endorse hexlite either.
