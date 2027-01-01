# Sharing Locket

What has to happen before anyone else gets a copy. This is a plain reading of the terms on 23 December 2026, not legal advice.

## What's left, in order

1. Take screenshots, and check the marks in a real game (`docs/PIPELINE.md` has the list).
2. **Register with Riot.** This is what blocks release, even without an API key.
3. Search whether another product already uses the name "Locket".
4. Make the repo public, or "Report a problem" gives players a 404. The other way is another place for reports: one line in `site/public/_redirects`.
5. **Release when Riot has answered:** publish the draft, or set `RELEASE_LIVE` to `yes` so that tags publish by themselves.

## 1. OP.GG: fine to use

Decided by the user on 23 December 2026: Locket uses OP.GG's MCP endpoint in the released app. It's public, needs no key, is made for programs to call, and gives a League overlay as an example of a caller.
It states no request limits. OP.GG's [general website terms](https://op.gg/policies/agreement) restrict automated scripts and copying content, but don't mention the endpoint. The remaining risk is that OP.GG changes or closes it.

So Locket names itself (`client_app: "locket/<version>"`), credits OP.GG in the app and links to it, asks our shared cache first, makes one request at a time, saves answers for 12–24 hours, backs off on errors,
and never stores its tips rewritten.

## 2. Riot

Locket uses no Riot API key, but [Riot's policy](https://developer.riotgames.com/policies/general) names the League client API directly: products "must be registered in, and audited by Riot Games".

### Steps

1. Sign in at [developer.riotgames.com](https://developer.riotgames.com/) with your Riot account.
2. Choose **Register Product**, then the type meant for public products.
3. Describe the app and list every client endpoint it uses, and why. Both are below.
4. Provide something to review: a working build, screenshots, and the website.
5. Watch the portal for questions. Riot replies there.

**Waiting time:** Riot promises none. In December 2026 it reported a backlog of thousands of API key requests, with some people waiting over 12 months. We don't know whether client-only apps wait as long.

**Sharing while you wait:** for apps with a key, Riot counts open alphas and betas as public, and doesn't allow them before approval. It doesn't say so for client-only apps, but the safe reading is
the same: no public download before Riot answers. Ask in the application whether a small closed test is fine.

### What to put in the application

> Locket is a free, ad-free Windows companion for low-end PCs. In champion select, and in the Swiftplay lobby, it shows builds and matchup statistics with game counts, and imports the player's chosen
> runes, item set and summoner spells. It always offers several choices and never picks or bans by itself.
> **We ask whether one setting is fine:** "Accept matches for me", off by default, accepts a found match after 3 seconds unless the player has answered. We'll remove it if it isn't.
> Small marks over the game, which can be turned off, show each player's rank on the loading screen, and in game when the player's champion is strong in the lane, the gold missing for their next item, their minions against
> their own usual, and gold in items per lane while the scoreboard is open.
> **We ask whether these are fine; they use the Live Client Data API and the client's ranked stats.** It reads no game memory, tracks no cooldowns, and doesn't identify hidden players. It uses no Riot web API key.

Every call the app makes to League. Keep this list true when `src/` changes.

| Client endpoint | Why |
|---|---|
| `/lol-gameflow/v1/gameflow-phase`, `/session` | Know when champ select and a game start, the mode, and who's in the game |
| `/lol-matchmaking/v1/ready-check`, `POST …/accept` | Accept a found match, only when the player turned that on and hasn't answered |
| `/lol-champ-select/v1/session`, `/pickable-champion-ids` | Read the draft, and what the player can pick |
| `PATCH /lol-champ-select/v1/session/my-selection` | Set summoner spells |
| `/lol-perks/v1/pages`, `/currentpage`, `/inventory` | Make, replace and select Locket's own rune pages, one for each build of the champion |
| `/lol-item-sets/v1/item-sets/{id}/sets`, `/lol-summoner/v1/current-summoner` | Import Locket's own item sets; the player's own name, level and icon on the first screen, kept on this PC only |
| `/lol-lobby/v2/lobby`, `/lol-lobby/v1/lobby/members/localMember/player-slots` | Swiftplay: the two champions, and their runes and spells |
| `/lol-champion-mastery/v1/local-player/champion-mastery` | The champions the player plays, and their mastery levels |
| `/lol-inventory/v2/inventory/CHAMPION_SKIN` | Which skins the player owns, to show their champions in them |
| `/lol-ranked/v1/current-ranked-stats` | The player's own rank, for "My rank" and the first screen |
| `/lol-game-data/assets/v1/champions/{id}.json` | Which skin a chroma belongs to, for the art |
| `/lol-summoner/v1/alias/lookup`, `/lol-summoner/v1/summoners-by-puuid-cached/{puuid}` | Player page from a live game (only when not hidden by streamer mode) or Search (`Name#Tag`), kept in memory only and never saved |
| `/lol-ranked/v1/ranked-stats/{puuid}`, `/lol-match-history/v1/products/lol/{puuid}/matches` | Rank and recent non-custom Rift games on the loading screen and player page, never saved; the player's own usual minions |
| `/lol-match-history/v1/game-timelines/{id}`, and `/lol-match-history/v1/games/{id}` for a support | How somebody plays their lane, on their player page: where the ten players of their last 12 games stood each minute, kills, dragons, the first bot tower and vision score. Read only when the page is opened, kept in memory only, never a name |
| `/lol-match-history/v1/products/lol/current-summoner/matches`, `/lol-match-history/v1/games/{id}` | The player's own last games, kept on this PC only. Of the others only champion, team and spells are read, to tell who was in their lane; never a name |
| `/lol-end-of-game/v1/eog-stats-block` | The player's own results |
| `/lol-game-settings/v1/game-settings` | Whether League's own camp timers are on, and turning them on when the player presses the button |
| Live Client Data API, `/liveclientdata/allgamedata` and `/liveclientdata/activeplayer` | Marks over the game: own level, gold and minions, everyone's items. The enemy laner, where champ select didn't show one |

It also changes one line of League's `game.cfg` (`WindowMode`), once by itself when its window first opens, and after that only when the player presses "Use Borderless".

### Rules that shape the app

- **Legal notice** where players can easily see it: in Settings, the README and on the website. Copy the current text from the policy page.
- **No Riot logos**, and nothing that looks like an official Riot product. This includes the icon and website.
- **Free.** Riot's pages disagree on donations: the developer policy allows them for registered, approved products, but the older [fan project rules](https://www.riotgames.com/en/legal) want a written licence
  for crowdfunding. Take no money until Riot confirms.
- The rest is in section 9 of the spec.
- **You must be old enough to sign a contract** where you live.

Without registration Riot can cut off access, take legal action, or shut the project down at any time. Registration lowers that risk but doesn't remove it.

**Player search while League is closed** uses no Riot endpoint: the typed `Name#Tag` and server go to OP.GG (`lol_get_summoner_profile`, `lol_list_summoner_matches`), decided by the user on 1 January 2027. Never a name from a game, never through our cache, never saved.

## 3. Keep these true

- **Licence:** Locket is MIT. Riot's pictures aren't under it.
- **Other people's licences** are in `assets/THIRD_PARTY_NOTICES.txt`, in the exe and opened from Settings. A release fails when it's out of date.
- **Privacy page:** `gspil.dev/locket/privacy`. Change it when the app sends or keeps something new. No accounts, analytics or crash reports, which keeps privacy duties small.
- **Reports** hold no player names or client password. The player pastes them on GitHub.
- **Windows warns** about a program without a paid certificate. Left as it is, decided 26 December. The website says what to press once there's a download.
- **The download is an installer, under the plain name `locket.exe`.** It asks for no administrator rights, leaves starting with Windows off unless the player switches it on, puts Locket in `%LOCALAPPDATA%\locket`, and its uninstaller takes back the Start menu entry and the startup entry, and asks before deleting the saved data.
