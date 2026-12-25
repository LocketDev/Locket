# Enemy lane/role signals available to a companion app (LoL PC client)

## Scope / evidence standard
- **Goal (from assignment):** catalogue every possible signal the League of Legends PC client gives a companion app about the ENEMY team during champion select and up to game start that could reveal which lane an enemy plays; note when available, field name, whether proven for normal ranked solo queue draft (not custom/tournament), and whether Riot allows using it.
- **Constraints respected:** no League client talked to; no repo build/run; no downloads >2MB (largest: KebsCS swagger 2.49MB saved to temp for local parsing; Riot liveclient sample 6.5KB). No subagents.
- **Evidence labels used below:** `SCHEMA` = published LCU schema/type defs (KebsCS lcu-and-riotclient-api swagger, client version 26.20, fetched 2026-12-25; dysolix/hasagi-types dist, fetched 2026-12-25). `OFFICIAL DOC` = Riot developer docs/policies. `OFFICIAL SAMPLE` = Riot-published Live Client Data sample. `COMMUNITY WIKI` = LoL Wiki page. `INFERENCE` = reasoning from cited evidence (not a direct observation). No real ranked-session dump was captured in this run (web search tool returned HTTP 402; GitHub issue search did not surface a dump) — gaps are called out.
- **Dates:** Riot General Policies page "LAST UPDATED: MAY 29, 2025" (https://developer.riotgames.com/policies/general). Riot LoL docs/policy page fetched 2026-12-25 (https://developer.riotgames.com/docs/lol, includes "Game Integrity" and "Examples of Unapproved Use Cases"). Riot Game-specific policies page "LAST UPDATED: AUGUST 21, 2026" (https://developer.riotgames.com/policies/game-specific). KebsCS swagger "Client Version: 26.20" (https://lcu.kebs.dev/, fetched 2026-12-25). LoL Wiki "Team drafting" last edited 14 September 2025 (https://wiki.leagueoflegends.com/en-us/Team_drafting).

## Key question 1: In LCU `/lol-champ-select/v1/session`, what does `theirTeam` / enemy `actions` contain in ranked solo queue? Which fields are blank/zero for enemies?

### Takeaway
The LCU champ-select session schema exposes a rich `theirTeam` player-selection object (champion, pick intent, assigned position, spells, cell/puuid/summoner IDs, nameVisibilityType, etc.) and action objects (actor cell, championId, completed/inProgress/pickTurn/type). However, schema/type defs alone do **not** prove which of these are populated for *enemy* players in *ranked solo queue*; the presence of `nameVisibilityType`/obfuscated IDs and Riot's anonymity/integrity policies strongly imply enemy identity fields are hidden in ranked solo queue, but I found no real ranked `theirTeam` dump in this run to confirm exact blank/zero behavior.

### Cited Findings
- `GET /lol-champ-select/v1/session` returns `TeamBuilderDirect-ChampSelectSession` (schema). Session fields include `myTeam`, `theirTeam` (arrays of player selection), `actions` (array of action objects), `bans` (`myTeamBans`/`theirTeamBans`/`numBans`), `localPlayerCellId`, `timer`, `isCustomGame`, `isSpectating`, `hasSimultaneousPicks/Bans`, etc. — [KebsCS LCU schema, /lol-champ-select/v1/session](https://lcu.kebs.dev/) (Client Version 26.20, fetched 2026-12-25); schema extracted from local copy of `https://lcu.kebs.dev/swagger.json`.
- `theirTeam[]` / `myTeam[]` player-selection schema (`TeamBuilderDirect-ChampSelectPlayerSelection`) fields: `assignedPosition` (string), `cellId` (int64), `championId` (int32), `championPickIntent` (int32), `gameName` (string), `internalName` (string), `isAutofilled` (bool), `isHumanoid` (bool), `nameVisibilityType` (string), `obfuscatedPuuid` (string), `obfuscatedSummonerId` (int64), `pickMode` (int32), `pickTurn` (int32), `playerAlias` (string), `playerType` (string), `puuid` (string), `selectedSkinId` (int32), `spell1Id` (int64), `spell2Id` (int64), `summonerId` (int64), `tagLine` (string), `team` (int32), `wardSkinId` (int64). — [KebsCS swagger schema](https://lcu.kebs.dev/) (26.20, fetched 2026-12-25); corroborated by [dysolix/hasagi-types `ChampSelectPlayerSelection`](https://github.com/dysolix/hasagi-types/blob/main/dist/lcu-types.d.ts) (fetched 2026-12-25).
- Action schema (`TeamBuilderDirect-ChampSelectAction`) fields: `actorCellId` (int64), `championId` (int32), `completed` (bool), `duration` (int64), `id` (int64), `isAllyAction` (bool), `isInProgress` (bool), `pickTurn` (int32), `type` (string). Session `actions` is typed as a generic object array in the session schema but action objects exist in schema/type defs. — [KebsCS swagger schema](https://lcu.kebs.dev/) (26.20, fetched 2026-12-25); [hasagi-types `TeamBuilderDirect_ChampSelectAction` / `TeamBuilderDirect_Action`](https://github.com/dysolix/hasagi-types/blob/main/dist/lcu-types.d.ts) (fetched 2026-12-25).
- Bans schema: `bans.myTeamBans[]`, `bans.theirTeamBans[]`, `bans.numBans`. — [KebsCS swagger schema](https://lcu.kebs.dev/) (26.20, fetched 2026-12-25); [hasagi-types `ChampSelectBannedChampions`](https://github.com/dysolix/hasagi-types/blob/main/dist/lcu-types.d.ts).
- The LoL developer policy states: "Products cannot identify or analyze players who are deliberately hidden by the game." — [Riot Developer Portal, LoL Game Integrity](https://developer.riotgames.com/docs/lol#game-integrity) (fetched 2026-12-25).
- LoL Wiki states ranked solo/duo champ select hides allies' names: "In the [Ranked Solo/Duo](/en-us/Ranked_game "Ranked game") queue exclusively, allies' player names are additionally hidden (dubbed *Champion Selection anonymity*). Allies' player names are substituted with aliases..." and "Opponents' player names and assigned roles are hidden until the game begins." — [LoL Wiki, Team drafting / Champion Selection](https://wiki.leagueoflegends.com/en-us/Team_drafting#Champion_Selection) (last edited 14 Sep 2025).

### Inferences
- `nameVisibilityType` existing on player selection is consistent with deliberate hiding/anonymization behavior; in ranked solo queue enemies are likely `HIDDEN`/not visible and identity fields (`gameName`, `tagLine`, `puuid`, `summonerId`, maybe `internalName`) are likely empty/zeroed/obfuscated for enemies, but this is **not directly confirmed by a dump in this run**.
- `assignedPosition` is present in schema for both teams; because the wiki says "Opponents' player names and assigned roles are hidden until the game begins" for champ select generally, enemy `assignedPosition` is likely not a reliable revealed field for normal draft/ranked (INFERENCE, needs dump confirmation).

### Gaps
- No real ranked solo queue LCU `/lol-champ-select/v1/session` JSON dump was obtained to prove exact enemy field values (blank/zero/obfuscated) for `gameName`, `tagLine`, `puuid`, `summonerId`, `obfuscatedPuuid`, `obfuscatedSummonerId`, `assignedPosition`, `nameVisibilityType`, `spell1Id/2Id`.
- No confirmed enum values for `nameVisibilityType` (types show string).
- Did not confirm whether `spell1Id/2Id` become visible for enemies before game start in ranked (schema allows them; visibility unverified).

## Key question 2: Does an enemy who only HOVERS a champion during their turn show up in `theirTeam[].championId` or in their `actions` entry before locking in?

### Takeaway
Schema supports two candidate signals: `theirTeam[].championPickIntent` and per-action `championId` with `isInProgress`/`completed` on the acting player's action. The LoL Wiki says selections during a player's turn are visible to the enemy team, which supports visibility during turn, but "hover at any time" vs "selection during turn / intent" is not proven by a dump here.

### Cited Findings
- Player selection has `championPickIntent` (int32) and `championId` (int32). — [KebsCS swagger](https://lcu.kebs.dev/) (26.20, fetched 2026-12-25); [hasagi-types](https://github.com/dysolix/hasagi-types/blob/main/dist/lcu-types.d.ts).
- Action has `actorCellId`, `championId`, `completed`, `isInProgress`, `type`, `pickTurn`, `id`. — [KebsCS swagger](https://lcu.kebs.dev/) (26.20); [hasagi-types](https://github.com/dysolix/hasagi-types/blob/main/dist/lcu-types.d.ts).
- Wiki (Team drafting): "Selecting a champion *declares intent* for picking or banning and announces it to the ally team. ... Pick intent selections are displayed in the main (circular) portrait of the player." — [LoL Wiki, Declaring Intent - Locking](https://wiki.leagueoflegends.com/en-us/Team_drafting#Declaring_Intent_-_Locking) (last edited 14 Sep 2025).
- Wiki: "During a player's turn to pick, their selections are visible to the enemy team as well." (stated under Draft pick/Tournament Draft description of turn visibility) — [LoL Wiki, Draft](https://wiki.leagueoflegends.com/en-us/Team_drafting#Draft) / Tournament Draft notes (last edited 14 Sep 2025).
- Wiki (same Draft section): "During a player's turn to pick, their selections are visible to the enemy team as well." appears for Blind-Ban Draft and Tournament Draft pick phases. — [LoL Wiki, Blind-Ban Draft](https://wiki.leagueoflegends.com/en-us/Team_drafting#Blind-Ban_Draft) and [Tournament Draft](https://wiki.leagueoflegends.com/en-us/Team_drafting#Tournament_Draft) (last edited 14 Sep 2025).

### Inferences
- A "hover" in UI terms is likely represented as `championPickIntent` (declared intent) and/or as the current action's `championId` while `isInProgress=true` for the acting actor; for enemies this would only be reliably visible when it's that enemy's turn to act, per wiki. (INFERENCE; not a dump-confirmed field-level behavior.)
- `championId` on `theirTeam[]` is likely the locked/confirmed pick (or 0 before lock) while `championPickIntent` may change before lock; but no dump confirms this for ranked enemies.

### Gaps
- No real session dump showing an enemy mid-hover (before lock) with corresponding `theirTeam[].championPickIntent`, `theirTeam[].championId`, and `actions[]` values.
- Not confirmed whether enemies' hover outside their turn is visible in ranked solo queue via LCU (wiki suggests turn-based visibility).

## Key question 3: Does order of enemy cells or picks say anything about lanes? Is order random, and did pick order swaps change who picks late? Any data on which roles pick first/last?

### Takeaway
Cell/pick order is a draft-order concept, not a lane identity signal by itself. In normal/ranked SR draft, lobby/role assignment happens before champ select and pick order is randomized within draft constraints; assigned roles are hidden for enemies until game begins. Pick-order swaps exist (schema/UI) and can change who picks when, but do not reveal enemy lane. There is no reliable lane-from-pick-order rule.

### Cited Findings
- Session includes `actions` with `pickTurn`/`actorCellId` and per-player `cellId`, `pickTurn`, `assignedPosition`. — [KebsCS swagger](https://lcu.kebs.dev/) (26.20).
- Swap contracts exist: `pickOrderSwaps`, `positionSwaps`, `trades` (each has `id`, `cellId`, `state`). — [KebsCS swagger](https://lcu.kebs.dev/) (26.20).
- Wiki: "In the [Normal](/en-us/Normal_game "Normal game") and [Ranked](/en-us/Ranked_game "Ranked game") queues on Summoner's Rift, the order is random." — [LoL Wiki, Champion Selection / General](https://wiki.leagueoflegends.com/en-us/Team_drafting#General) (14 Sep 2025).
- Wiki: "Pick Order swaps may take place before any of the two swapping players have locked in their pick... If the pick order swap is accepted, the two players' pick orders are swapped." and "Pick Order swaps are allowed in only certain matchmade modes. They are strictly unavailable in tournament modes, which includes Clash." — [LoL Wiki, Swapping](https://wiki.leagueoflegends.com/en-us/Team_drafting#Swapping) (14 Sep 2025).
- Wiki: "Opponents' player names and assigned roles are hidden until the game begins." — [LoL Wiki, Champion Selection / General](https://wiki.leagueoflegends.com/en-us/Team_drafting#General) (14 Sep 2025).
- Wiki on Draft pick flow: "Blue Team pick one champion, then teams alternate and pick two at a time..." (Blind-Ban Draft / current SR draft style). — [LoL Wiki, Blind-Ban Draft](https://wiki.leagueoflegends.com/en-us/Team_drafting#Blind-Ban_Draft) (14 Sep 2025).

### Inferences
- Because pick order is random in normal/ranked SR and roles are pre-assigned but hidden for enemies, enemy `cellId`/pick slot order does not map to lane for an observer. (INFERENCE based on wiki statements.)
- Pick-order swaps can change who picks late, further weakening any statistical lane inference from pick slot. (INFERENCE.)

### Gaps
- No authoritative data found on empirical role-vs-pick-slot distribution in solo queue (would be statistical, not a client signal).
- No source confirming exact timing when pick order swaps were added (wiki mentions feature behavior but not patch date); not required to use signal safely.

## Key question 4: Are enemy bans tied to a cell or player, and visible before picks?

### Takeaway
Ban actions are tied to an `actorCellId` in schema; ban results are also exposed as team ban lists. Visibility timing depends on draft type: in normal/ranked SR blind-ban draft, allies' ban intents/locks are shown immediately but opponents' bans are not revealed until ban reveal; in tournament draft, ban selections are visible to both teams. Enemy ban-to-player identity is not safely usable in ranked solo queue.

### Cited Findings
- Action schema includes `actorCellId`, `type`, `championId`, `completed`, `isInProgress`, `isAllyAction`. — [KebsCS swagger](https://lcu.kebs.dev/) (26.20).
- Session bans object includes `myTeamBans`, `theirTeamBans`, `numBans`. — [KebsCS swagger](https://lcu.kebs.dev/) (26.20).
- Wiki (Blind-Ban Draft): "Ban Phase [30s]: All players simultaneously issue a ban. Allied ban intent selections and locks are shown immediately, opponents' bans are not revealed. Ban Reveal [5s]: Bans are revealed to all teams. *It is possible for teams to ban the same champion.*" — [LoL Wiki, Blind-Ban Draft](https://wiki.leagueoflegends.com/en-us/Team_drafting#Blind-Ban_Draft) (14 Sep 2025).
- Wiki (Tournament Draft): "Ban intent selections and locks are visible to both teams." — [LoL Wiki, Tournament Draft](https://wiki.leagueoflegends.com/en-us/Team_drafting#Tournament_Draft) (14 Sep 2025).
- Wiki: "Banning a champion is entirely optional..." and "Failing to select a ban will result in the player automatically banning none. Failing to lock in a ban will result in the player automatically banning that selection." — [LoL Wiki, Declaring Intent - Locking / Interruption handling](https://wiki.leagueoflegends.com/en-us/Team_drafting#Declaring_Intent_-_Locking) (14 Sep 2025).

### Inferences
- Even if a ban action has `actorCellId`, mapping that cell to an enemy role in ranked is blocked by enemy role/name hiding; the champion banned is visible after reveal but not attributable to a known enemy lane. (INFERENCE.)
- `theirTeamBans` gives banned champion IDs (after reveal) but no player/role mapping. (INFERENCE from schema.)

### Gaps
- No dump confirming whether enemy ban actions appear in `actions[]` before reveal in ranked, or only after reveal.
- No dump confirming whether `actorCellId` for enemy ban actions is meaningfully observable in ranked client state.

## Key question 5: After champ select, do `/lol-gameflow/v1/session` or Live Client Data (port 2999) give real enemy lanes or Smite, and how early?

### Takeaway
`/lol-gameflow/v1/session` exists and its gameData includes team arrays/player champion selections in schema, but team/player objects are not strongly typed in the extracted swagger and this run found no dump proving enemy lane/position fields. Live Client Data (official sample/docs) clearly exposes `allPlayers[].position` and `allPlayers[].summonerSpells` for all players (including enemies) *during an active game*; the sample shows `position` as empty string (`""`), so position is not reliably populated. Smite is inferable from enemy summoner spells once Live Client Data is available; timing is "active game" per docs (not guaranteed during loading screen by this evidence).

### Cited Findings
- LCU gameflow session schema: `LolGameflowGameflowSession` has `phase`, `gameData`, `gameClient`, `map`, `gameDodge`; `LolGameflowGameflowGameData` has `gameId`, `gameName`, `isCustomGame`, `playerChampionSelections` (generic objects), `queue`, `teamOne`/`teamTwo` (generic object arrays). — [KebsCS swagger schema](https://lcu.kebs.dev/) (26.20, fetched 2026-12-25).
- Riot Live Client Data API: "The Live Client Data API provides a method for gathering data during an active game. It includes general information about the game as well player data." Endpoint `GET https://127.0.0.1:2999/liveclientdata/playerlist` "Retrieve the list of heroes in the game and their stats." Example shows `position`, `summonerSpells`, `team`, `championName`, `riotId`/`summonerName` etc. — [Riot LoL Docs, Live Client Data API](https://developer.riotgames.com/docs/lol#game-client-api_live-client-data-api) (fetched 2026-12-25).
- Official Live Client Data sample (`allPlayers[0]`) includes `"position": ""`, `"summonerSpells": { "summonerSpellOne": {"displayName":"Flash",...}, "summonerSpellTwo": {"displayName":"Ignite",...} }`, `"team":"ORDER"`, plus champion/level/items/scores/runes. (No per-player `riotId` field present in this sample object; docs example does show riotId fields.) — [Riot official sample](https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json) (fetched 2026-12-25).
- Live Client Data docs also expose `GET /liveclientdata/playerscores?riotId=` and active player endpoints; this confirms API is local game-client HTTPS on 127.0.0.1:2999. — [Riot LoL Docs](https://developer.riotgames.com/docs/lol#game-client-api) (fetched 2026-12-25).

### Inferences
- Enemy Smite is visible once `playerlist` is available because summoner spells are listed for all players in playerlist (INFERENCE from schema/example; strong practical signal, but timing before load-in not proven).
- `position` is not a trustworthy "real enemy lane" signal from this evidence alone: official sample shows empty string. Treat as optional/unreliable metadata. (INFERENCE.)
- Gameflow session likely contains participant identities/champion selections around champ select/end-of-champ-select, but this run did not prove it exposes enemy assigned lanes in ranked.

### Gaps
- No evidence captured here showing Live Client Data availability during loading screen vs only after game start.
- No real `/lol-gameflow/v1/session` dump for a ranked solo queue transition out of champ select showing `teamOne/teamTwo`/`playerChampionSelections` contents for enemies.
- No evidence that gameflow gives "real enemy lanes" (as opposed to preselected roles, which may be hidden).

## Key question 6: What do Riot's policies say about using or showing such information? Is showing a GUESS of enemy lanes from public pick statistics fine?

### Takeaway
Riot policies explicitly prohibit using information not present in the game client that gives a competitive edge, providing game-session-specific information previously unknown to the player, and identifying/analyzing players who are deliberately hidden by the game. Champ-select anonymity and hidden opponent names/roles are deliberate game behavior (wiki) and are reinforced by policy. A guess based only on public champion statistics (not hidden player identity/session-hidden data) appears less directly prohibited than exposing hidden identities/cooldowns, but it can still be risky if presented as certainties or if it uses hidden/deliberately obscured game data; Riot approval/registration and "no competitive edge / no unknown session-specific info" rules still apply.

### Cited Findings
- "Products must not use or incorporate information not present in the game client that would give players a competitive edge (e.g., automatically or manually allowing tracking enemy ultimate cooldowns), especially when such data is not already accessible through regular gameplay." — [Riot LoL Docs, Game Integrity](https://developer.riotgames.com/docs/lol#game-integrity) (fetched 2026-12-25).
- "Products cannot identify or analyze players who are deliberately hidden by the game." — [Riot LoL Docs, Game Integrity](https://developer.riotgames.com/docs/lol#game-integrity) (fetched 2026-12-25).
- "Products cannot create an unfair advantage for players, like a cheating program or giving some players an advantage that others would not otherwise have." — [Riot LoL Docs, Game Integrity](https://developer.riotgames.com/docs/lol#game-integrity) (fetched 2026-12-25).
- "Products should not remove game decisions, but may highlight decisions that are important and give multiple choices to help players make good decisions." — [Riot LoL Docs, Game Integrity](https://developer.riotgames.com/docs/lol#game-integrity) (fetched 2026-12-25).
- "Products may not provide any game-session-specific information that would be previously unknown to the player." — [Riot LoL Docs, Examples of Unapproved Use Cases](https://developer.riotgames.com/docs/lol#game-policy_use-cases-for-production-keys) / Unapproved Use Cases section (fetched 2026-12-25).
- "Apps that dictate player decisions." — [Riot LoL Docs, Examples of Unapproved Use Cases](https://developer.riotgames.com/docs/lol#game-policy_use-cases-for-production-keys) (fetched 2026-12-25).
- "Game overlays that provide static data that is available prior to the game." (listed as an approved/example use case category) — [Riot LoL Docs, Game Policy / Examples of Approved Use Cases](https://developer.riotgames.com/docs/lol#game-policy) (fetched 2026-12-25).
- LCU is "not officially supported for use with third party applications" and "We provide no guarantees..." — [Riot LoL Docs, League Client API](https://developer.riotgames.com/docs/lol#league-client-api) (fetched 2026-12-25).
- Registration/policy baseline: "If your product serves players, you must register it with us regardless of whether or not your product uses official documented APIs." and "Products should use supported services from Riot Games for data ingestion" / "If your product utilizes the League Client API..." — [Riot General Policies](https://developer.riotgames.com/policies/general) (LAST UPDATED: MAY 29, 2025).
- Champ-select hidden info: "Opponents' player names and assigned roles are hidden until the game begins." and "In the Ranked Solo/Duo queue exclusively, allies' player names are additionally hidden..." — [LoL Wiki, Team drafting](https://wiki.leagueoflegends.com/en-us/Team_drafting#General) (14 Sep 2025).

### Inferences
- Showing a *guess* of enemy lanes derived only from public champion/role statistics (e.g., "this champion is usually played mid") is not the same as revealing hidden player identities or hidden assigned roles from the client; it is closer to "static/pre-game data" than to hidden session-specific intel. But it must not claim certainty, must not use deliberately hidden game data, and must not create an unfair advantage / provide unknown session-specific info. (INFERENCE; Riot would make final determination.)
- Using LCU-hidden enemy identity/role fields to de-anonymize ranked opponents would conflict with "cannot identify or analyze players who are deliberately hidden by the game" and the ranked anonymity behavior. (INFERENCE.)

### Gaps
- No specific 2024-2026 "overlay policy" document text beyond the LoL docs/policies pages above was located via available tools (web search API returned 402). The key enforceable rules found are in LoL Game Integrity / Unapproved Use Cases / General Policies.
- No explicit Riot sentence found that names "enemy lane guess from public stats" as allowed or disallowed; answer is an inference from cited rules.

## Consolidated signal table (all candidate signals considered)

| Signal | Source / field | When available (per evidence) | Ranked solo queue (normal draft) proven? | Riot policy / risk |
|---|---|---|---|---|
| Enemy picked champion (locked) | LCU champ select `theirTeam[].championId` and/or completed pick `actions[]` (`actorCellId`,`championId`,`completed`,`type`,`isInProgress`) | During champ select after lock/when action completes (SCHEMA; turn visibility per wiki) | Not dump-proven here; schema supports it | Using visible game info is generally safer than hidden info, but do not combine with hidden identity data; follow [Game Integrity](https://developer.riotgames.com/docs/lol#game-integrity). |
| Enemy hover / pick intent | `theirTeam[].championPickIntent`; `actions[].championId` with `isInProgress=true` | During acting player's turn (wiki says selections during turn visible to enemy team); exact hover timing not dump-proven | Not dump-proven | Same as above; do not present hidden info. |
| Enemy assigned role/position | `theirTeam[].assignedPosition` | Field exists in schema during champ select | **Unknown / likely hidden for enemies** (wiki says opponents' assigned roles hidden until game begins) | High risk if used to reveal hidden role: conflicts with hidden-info/anonymity principles ([Game Integrity](https://developer.riotgames.com/docs/lol#game-integrity), [Team drafting](https://wiki.leagueoflegends.com/en-us/Team_drafting#General)). |
| Enemy summoner spells | `theirTeam[].spell1Id/spell2Id` (champ select schema); Live Client Data `allPlayers[].summonerSpells` | Champ select fields exist in schema (visibility unproven); Live Client Data gives spells for all players during active game (OFFICIAL DOC/SAMPLE) | Live Client Data: yes for in-game active players; champ-select enemy visibility unproven | In-game visible info; do not turn into hidden/unknown session-specific advantage beyond normal gameplay. |
| Enemy ban champion IDs | `bans.theirTeamBans[]`; ban `actions[]` | Ban reveal / per draft timing (wiki) | Draft-rule evidence, not ranked dump | Banned champs are visible after reveal; don't attribute to hidden player identity/role. |
| Ban actor -> enemy player | `actions[].actorCellId` / `isAllyAction` | During ban phase/actions | Not proven; enemy roles hidden | Avoid deanonymizing hidden players ([Game Integrity](https://developer.riotgames.com/docs/lol#game-integrity)). |
| Pick order / cell order | `cellId`, `pickTurn`, action ordering, `pickOrderSwaps` | Champ select | Order random in normal/ranked SR (wiki); not a lane signal | Statistical guess only; avoid claiming hidden role. |
| Enemy identity (name/puuid/summonerId) | `gameName`,`tagLine`,`puuid`,`summonerId`,`internalName`,`obfuscated*`,`nameVisibilityType` | Fields exist in schema | Likely hidden/obfuscated in ranked; not dump-proven | Do not identify/analyze deliberately hidden players ([Game Integrity](https://developer.riotgames.com/docs/lol#game-integrity)). |
| Live Client `allPlayers[].position` | Live Client Data playerlist `position` | During active game (official doc) | Field exists; official sample shows `""` (empty) | Not reliable as "real lane"; using it is not same as hidden identity but may be inaccurate. |
| Live Client enemy Smite / spells | Live Client Data `allPlayers[].summonerSpells` | During active game (official doc/sample) | Yes by schema/sample for listed players | Visible in-game info; acceptable if not paired with prohibited hidden data. |
| Gameflow team/player selections | `/lol-gameflow/v1/session` `gameData.teamOne/teamTwo`, `playerChampionSelections` | Session phases around lobby/champ/game (schema) | Not proven for enemy lane/role exposure | Treat as sensitive; do not expose hidden identities/roles. |
| Public-stat role guess (not from client hidden field) | External public champion-role stats + visible picked champions | Any time after champion is known | N/A (external inference) | Probably allowed only if clearly a guess, based on public data, not hidden session data, not unfair advantage; final call is Riot's ([Game Integrity](https://developer.riotgames.com/docs/lol#game-integrity), [Unapproved Use Cases](https://developer.riotgames.com/docs/lol#game-policy_use-cases-for-production-keys), [General Policies](https://developer.riotgames.com/policies/general)). |
