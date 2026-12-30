<div align="center">

<img src="assets/logo/64.png" width="64" height="64" alt="">

# Locket for League of Legends

**Lock in, and your runes and items are already there.**

A light League of Legends companion for Windows. No ads, no account, no browser running behind your game.

[![CI](https://github.com/LocketDev/Locket/actions/workflows/ci.yml/badge.svg)](https://github.com/LocketDev/Locket/actions/workflows/ci.yml)
[![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue)](LICENSE)
![Windows](https://img.shields.io/badge/platform-Windows-0078D4)
![Rust](https://img.shields.io/badge/made_with-Rust-B7410E)

### [Download for Windows](https://gspil.dev/locket/)

[Features](#features) · [Build it](#build-from-source) · [Report a problem](https://github.com/LocketDev/Locket/issues/new/choose) · [Privacy](https://gspil.dev/locket/privacy)

<img src="docs/images/build.jpg" width="100%" alt="The build screen for Ahri against Zed: when to be careful, what to do about Zed, runes, skills and items in buying order">

</div>

## Features

- **Imports your build when you lock in:** runes, items and summoner spells. Flash stays on the key you have it on.
- **Tells you how to play the lane:** when you're strong, when to be careful, and what to do about the enemy's key ability.
- **Helps you ban and pick** from the champions you play, by your own games and the enemy laner.
- **Shows how far to trust a number.** Win rates come with their game count, and too few games get no verdict.
- **Adds a few quiet marks to the game,** each of which you can turn off.
- **Works in** ranked, draft, Swiftplay and ARAM.

### Pick

Your champions against the enemy laner, both teams' damage, and the build you'd get.

<img src="docs/images/pick.jpg" width="100%" alt="The pick screen: Ahri into Zed, with the best picks from your champions and the build">

### Ban, and between games

<table>
<tr>
<td width="50%"><img src="docs/images/ban.jpg" alt="The ban screen: Katarina, who beat you 3 of 4 times, and your safest picks"></td>
<td width="50%"><img src="docs/images/home.jpg" alt="The first screen: your profile, your champions, your last games and who beats you"></td>
</tr>
<tr>
<td align="center">Who ruins your games</td>
<td align="center">Your champions and last games</td>
</tr>
</table>

### In game

While the game loads: everyone's rank, one thing about them, and what to do about your opponent.

<img src="docs/images/loading.jpg" width="100%" alt="The loading screen with a rank above each champion's name, and a tip for the lane on Zed">

While you play: when to fight, which objective is next, and when you can afford your next item. Holding Tab adds your minions against your usual, and who's ahead in gold.

<img src="docs/images/marks.png" width="100%" alt="Three marks: the lane's strength curve, the objective timers and the next item">

<sub>Pictures are from the app, with made-up players and games. The in-game ones are over a stand-in for League.</sub>

## Using it

1. [Download](https://gspil.dev/locket/) and run `locket.exe`. It needs no admin rights. If Windows warns you, press More info, then Run anyway.
2. Open League. Locket opens with it, and again in champ select.
3. Lock in. The build is in League, and the window shows how to play it.

Closing the window leaves Locket in the tray. Quit from Settings or the tray menu.

<details>
<summary><b>What does it change in League?</b></summary>

- It makes rune pages and item sets whose names start with `Locket`, and only ever replaces those, never yours.
- It deletes the rune pages and item sets Blitz left behind (`Blitz: …`), and empty sets still called "New Item Set".
- If all your rune pages are in use, delete one to make room.
- Marks can't show over full screen, so the first time its window opens Locket sets League to Borderless, which fills the screen too. It does that once; change it back and it stays.

</details>

<details>
<summary><b>Can I use it without the window?</b></summary>

Yes. In Settings, under Champ select, turn off "Open by itself". Locket then imports from the tray.

</details>

<details>
<summary><b>How do I update or remove it?</b></summary>

When a new version is out, press "Update" in the app. To remove it, use Windows' list of installed apps.

</details>

<details>
<summary><b>Something doesn't work</b></summary>

Press **Report a problem** in Settings. It copies what Locket did lately and opens a page to paste it in. Nothing is sent by itself.

If League isn't found, set `LOCKET_LEAGUE_DIR` to its install folder.

</details>

## Why it's light

| | Measured |
|---|---|
| Memory in the tray | about 7 MB |
| Memory with the window open | 64–76 MB, up to 82 MB maximised |
| Processor use while idle in the tray | none measurable |
| Installer | 9.6 MB |

It's one program with two modes, and only one runs at a time: the window, or a tray watcher without a GPU. Between games it sleeps until League says something. In a game it runs in Windows' efficiency mode, and each mark is drawn only when it changes.

It reads League's own local APIs, never the game's memory.

## Build from source

You need Windows, [Rust](https://rustup.rs) (CI uses 1.99.1) and Microsoft's C++ build tools. The first build downloads [Rune](https://github.com/anomalyco/rune), which is large, and takes several minutes.

```sh
git clone https://github.com/LocketDev/Locket
cd locket
cargo build --release
```

| Command | Does |
|---|---|
| `cargo test` | Runs the tests, without internet or League |
| `cargo run --features dev -- --demo` | Opens the window with a random matchup. Imports nothing |
| `cargo run --features dev -- --snap out.png --scene build --settle` | Saves one screen as a picture |
| `cargo test live -- --ignored --nocapture` | Asks OP.GG and Riot for real |

Settings and icons are kept in `%LOCALAPPDATA%\locket`.

### Where things are

| Folder | Holds |
|---|---|
| `src/advice/` | The decisions: matchups, picks, bans, items. No network, no window |
| `src/league/` | League's client, OP.GG and saved data |
| `src/game/` | The marks over the game |
| `src/ui/` | The window, one file per screen |
| `src/installer/` | The installer |
| `design/` | Every screen in HTML, where the look is worked out first |
| `api/`, `site/` | The shared cache and the website, on Cloudflare |

More: [what Locket does and why](docs/SPEC.md), [how it's built, tested and released](docs/PIPELINE.md), [the marks over the game](docs/OVERLAYS.md), and [Riot's and OP.GG's terms](docs/SHARING.md).

## Contributing

Found a bug? [Open an issue](https://github.com/LocketDev/Locket/issues/new/choose). For a new feature, open one before you write code, and look at [what's been turned down](docs/SPEC.md#2-not-built-and-turned-down). Run `cargo test` before a pull request.

## Credits and legal

Builds and matchup numbers come from [OP.GG](https://op.gg). The window is made with [Rune](https://github.com/anomalyco/rune).

The code is under the [MIT licence](LICENSE), and builds on the work in [THIRD_PARTY_NOTICES.txt](assets/THIRD_PARTY_NOTICES.txt). Pictures from League, such as those in `assets/riot` and `docs/images`, belong to Riot Games and aren't under that licence.

Locket was created under Riot Games' "Legal Jibber Jabber" policy using assets owned by Riot Games. Riot Games does not endorse or sponsor this project.

Locket isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc. OP.GG doesn't endorse Locket either.
