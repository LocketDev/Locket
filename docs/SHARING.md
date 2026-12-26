# Sharing hexlite

What has to happen before anyone else gets a copy. Checked 23 December 2026. This is a plain
reading of the terms, not legal advice.

## What blocks release

**Riot registration**, required even without an API key (section 2). OP.GG doesn't block it.

## 1. OP.GG: fine to use

Decision, 23 December 2026: hexlite uses OP.GG's public MCP endpoint in the released app.

- The endpoint is public, needs no key, and is made for programs to call.
- Its own instructions ask callers to name themselves and give `MyLoLOverlay/2.1` as an example, so League companion apps are an expected use.
- It states no request limits.

One leftover: OP.GG's [general website terms](https://op.gg/policies/agreement) restrict automated scripts and
copying content. They don't mention the endpoint. The remaining risk is that OP.GG changes or closes it.

What hexlite does:

- Sends `client_app: "hexlite/<version>"`, as they ask. It leaves out the optional `user_intent`.
- Credits OP.GG in the app and links to its site.
- Makes one request at a time, saves answers for 12–24 hours, and backs off on errors.
- Keeps the provider code behind one interface, in case the endpoint changes.

An email to contact@op.gg is optional. It could help with matchups by rank, which the guide doesn't offer.

## 2. Riot

### Why it applies

hexlite uses no Riot API key, but [Riot's policy](https://developer.riotgames.com/policies/general)
names the League client API directly: read the documentation, then "Register your product through the
Developer Portal". Products "must be registered in, and audited by Riot Games".

### Steps

1. Sign in at [developer.riotgames.com](https://developer.riotgames.com/) with your Riot account.
2. Choose **Register Product**, then the type meant for public products.
3. Describe the app and list every client endpoint it uses, and why. The list is below.
4. Provide something to review: a working build, screenshots, and a simple website. Riot says an
   unfinished website makes approval unlikely.
5. Watch the portal for questions. Riot replies there.

**Waiting time:** Riot promises none. In December 2026 it reported a backlog of thousands of API key
requests, with some people waiting over 12 months. We don't know whether client-only apps wait as long.

**Sharing while you wait:** for apps with a key, Riot counts open alphas and betas as public, and
doesn't allow them before approval. It doesn't say so for client-only apps, but the safe reading is
the same: no public download before Riot answers. Ask in the application whether a small closed test is fine.

### What to put in the application

> hexlite is a free, ad-free Windows companion for low-end PCs. In champion select it shows builds
> and matchup statistics with game counts, and imports the player's chosen runes, item set and
> summoner spells. It always offers several choices and never picks, bans or accepts for the player.
> Its window closes when the game starts. Small marks, which can be turned off, then show each player's rank on the loading screen, and in
> game the player's own next item and skill, their minions against their own usual, and gold in items per lane while the scoreboard is open.
> **We ask whether these are fine; they use the Live Client Data API and the client's ranked stats.** It reads no game memory, tracks no cooldowns, and doesn't identify hidden players. It uses no Riot web API.

| Client endpoint | Why |
|---|---|
| `/lol-gameflow/v1/gameflow-phase`, `/session` | Know when champ select starts, and the mode |
| `/lol-champ-select/v1/session` | Read the draft |
| `/lol-champ-select/v1/session/my-selection` | Set summoner spells |
| `/lol-perks/v1/pages`, `/inventory` | Import hexlite's own rune page |
| `/lol-item-sets/v1/item-sets/{id}/sets`, `/lol-summoner/v1/current-summoner` | Import hexlite's own item set |
| Live Client Data API: own gold, level and minions, everyone's items | Marks over the game |
| `/lol-gameflow/v1/session`, `/lol-ranked/v1/ranked-stats/{puuid}`, `/lol-match-history/v1/products/lol/{puuid}/matches` | Ranks on the loading screen, never saved |
| Mastery, pickable champions, own ranked stats, end of game | Champion pool, rank default, personal record |

### Rules that shape the app

- **Legal notice** where players can easily see it. Copy the current text from the policy page. It says
  hexlite isn't endorsed by Riot and that Riot's names are its trademarks. It's in Settings, the README and on the website.
- **No Riot logos**, and nothing that looks like an official Riot product. This includes the icon and website.
- **Free.** Riot's pages disagree on donations: the developer policy allows them for registered,
  approved products, but the older [fan project rules](https://www.riotgames.com/en/legal) want a
  written licence for crowdfunding. Take no money until Riot confirms.
- **Several choices**, no augment win rates, no hidden players, no cooldown tracking.
- **You must be old enough to sign a contract** where you live.

### If we skip it

Riot can cut off access, take legal action, or shut a project down at any time. Registration lowers
that risk but doesn't remove it: the client API is unsupported and can change without warning.

## 3. Smaller things

| What | Why | State, 26 December 2026 |
|---|---|---|
| **Licence for hexlite** | Without one nobody else may legally reuse the code | MIT, in `LICENSE`. Riot's pictures aren't under it |
| **Other people's licences** | Rune, its fonts and the Rust libraries require their notices | `assets/THIRD_PARTY_NOTICES.txt`, in the exe and opened from Settings. A release fails when it's out of date |
| **Privacy page** | hexlite contacts OP.GG and Riot, which see the user's IP address | `gspil.dev/hexlite/privacy`. Keep it true when the app sends or keeps something new |
| **Checking a download** | Someone may want to know a file is ours | Every release has a SHA-256 checksum, signed with our key. The website takes nothing else |
| **Windows warnings** | Windows warns about a program without a paid certificate | Left as it is, decided 26 December. The website says what to press |
| **Updates** | A League patch can break old copies | "hexlite 0.2.0 is out" with a button to the website. Nothing downloads by itself |
| **Name** | Another product may already use "hexlite" | **To do:** search |
| **Bug reports** | Logs could contain player names or the client password | "Report a problem" copies a log without either. The player pastes it on GitHub. **Needs a public repo,** or players see a 404 |

Collecting no accounts, analytics or crash reports keeps privacy duties small. Keep it that way.

## Order

1. Done: licence, legal notice, notices file, privacy page, website and release pipeline.
2. Test on the real client and take screenshots.
3. Register with Riot.
4. Make the repo public, or give reports another place (one line in `site/public/_redirects`).
5. **Release when Riot has answered:** publish the draft, or set `RELEASE_LIVE` to `yes` so that tags publish by themselves.
