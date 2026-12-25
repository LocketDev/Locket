# Enemy champ-select / post-select signals: real dumps and code

## Scope / method
- **Goal:** settle, with quoted JSON or code, which enemy fields are filled/empty in ranked/normal draft, how a hovered (not locked) enemy champion appears, how enemy pick turn can be inferred, whether in-game/gameflow gives enemy positions or Smite and from when, and which exact Riot policy sentences matter for showing a *guessed* enemy lane.
- **Method (no web search):** fetched pages/files directly with `webfetch`/`curl` on 2026-12-25. Read local `signals.md` first (not edited).
- **Evidence labels:** `DUMP` = real JSON/log payload seen. `CODE` = working code seen. `OFFICIAL DOC` = Riot/Overwolf doc. `CLAIM` = issue/article text (not a dump). `INFERENCE` = reasoning.
- **Not done:** no League client contacted; no repo files changed except this note.

## Sources read (dated)
- Local: `docs/research/notes/Guessing the enemy laner/signals.md` (existing summary, cites KebsCS 26.20 fetched 2026-12-25, Riot policies last-updated May 29 2025 / Aug 21 2026 as shown there).
- NinjaGoldfinch/ninja-recorder issue #361 "Champ select: exact role, bans and pick order" (created 2026-09-27T23:20:03Z, fetched via GitHub API 2026-12-25). https://github.com/NinjaGoldfinch/ninja-recorder/issues/361
- Gist xadamxk/8cb5d21d24bb78d63c5241e97087bb23 (GET /lol-champ-select/v1/session examples; gist content fetched 2026-12-25; first JSON internalNowInEpochMs=1577066092327 => 2019-12-23T01:54:52Z). https://gist.github.com/xadamxk/8cb5d21d24bb78d63c5241e97087bb23
- Pastebin raw 77h9HDLF (fetched 2026-12-25; undated spectator-style session dump). https://pastebin.com/raw/77h9HDLF
- Pastebin raw ByvjjU1P (fetched 2026-12-25; client log dated 2017-01-07, app version 6.24.0.226, NA1 per log header). https://pastebin.com/raw/ByvjjU1P
- Overwolf LoL Launcher champ_select docs (fetched 2026-12-25). https://dev.overwolf.com/ow-native/live-game-data-gep/supported-games/league-of-legends-launcher/
- molenzwiebel/Mimic `web/src/components/champ-select/champ-select.ts` (fetched raw 2026-12-25). https://github.com/molenzwiebel/Mimic/blob/master/web/src/components/champ-select/champ-select.ts
- vigovlugt/draftgap `apps/frontend/src/contexts/LolClientContext.tsx` (fetched raw 2026-12-25). https://raw.githubusercontent.com/vigovlugt/draftgap/main/apps/frontend/src/contexts/LolClientContext.tsx
- LeagueAkari/LeagueAkari types/state/code (fetched raw 2026-12-25): `src/shared/types/league-client/champ-select.ts`, `src/main/shards/league-client/lc-state/champ-select.ts`, `src/main/shards/ongoing-game/champ-select-members.ts`. https://github.com/LeagueAkari/LeagueAkari
- uniliga/uniliga-lol-relay `sessiondump.json` and `relay.py` (fetched raw 2026-12-25; dump contains internalNowInEpochMs=1755180139223 => 2025-08-14T14:02:19Z). https://github.com/uniliga/uniliga-lol-relay
- Riot LoL developer docs (fetched 2026-12-25): Game Integrity / Unapproved Use Cases / Live Client Data. https://developer.riotgames.com/docs/lol
- GameRiv article quoting Riot DevRel tweet (published 2022-11-13, fetched 2026-12-25). https://gameriv.com/third-party-apps-after-champion-select-anonymity/

## Key question 1: For `theirTeam` entries in a real draft, are assignedPosition, spell1Id, spell2Id, championPickIntent and puuid empty or filled? Quote JSON and say queue/date.

### Takeaway
Real dumps show **no single ranked-solo-queue player-POV draft dump** in the fetched sources. The best direct dumps are: a 2017 blind-pick NA1 normal log (enemy identity/spells hidden as 0/empty, old schema), a 2019 solo local-only session (no enemies present), an undated spectate-style dump (enemy summonerId/spells present but no names/positions), and a 2025 custom-game spectate dump (enemy puuid/summonerId/spells present, names/positions empty). Code (LeagueAkari 2024+ codebase) explicitly models `nameVisibilityType`/obfuscated puuid and deobfuscation, implying ranked enemies can be hidden. `assignedPosition` is empty in every enemy dump seen here.

### Cited Findings
- `DUMP`, 2017-01-07, NA1, client 6.24.0.226, blind pick (`actions` are 10 simultaneous picks, no bans, `phase:"BAN_PICK"`; log shows queue-enter then champ select). `theirTeam` enemies have empty displayName, zeroed spells/ward, no puuid/summonerId/nameVisibilityType fields (old schema):
  ```json
  "theirTeam":[{"assignedPosition":"","cellId":5,"championId":0,"championPickIntent":0,"displayName":"","selectedSkinId":0,"spell1Id":0,"spell2Id":0,"team":2,"wardSkinId":-1}, ...]
  ```
  My team same session has names/spells: `"displayName":"(a name)","spell1Id":14,"spell2Id":12",...` — [ByvjjU1P log](https://pastebin.com/raw/ByvjjU1P).
- `DUMP`, 2019-12-23T01:54:52Z (`internalNowInEpochMs:1577066092327`), solo local session (only local player in `myTeam`, `theirTeam: []`, `isSpectating:false`, `localPlayerCellId:0`); not a draft enemy-visibility case. Shows fields exist: `assignedPosition:""`, `championPickIntent:0`, `spell1Id:14`, `spell2Id:4`, `summonerId:(filled in)`. — [xadamxk gist](https://gist.github.com/xadamxk/8cb5d21d24bb78d63c5241e97087bb23).
- `DUMP`, undated (fetched 2026-12-25), spectate-style event payload (`"eventType":"Create"`, `"isSpectating":True`, `localPlayerCellId:-1`, 5v5 both teams present, timer empty, actions have one ban in progress). `theirTeam` entries have non-zero `summonerId`, default `spell1Id:1, spell2Id:3`, but no names/positions/puuid fields:
  ```python
  'theirTeam': [{
    'assignedPosition': '',
    'cellId': 5,
    'championId': 0,
    'championPickIntent': 0,
    'entitledFeatureType': '',
    'playerType': 'PLAYER',
    'selectedSkinId': 0,
    'spell1Id': 1,
    'spell2Id': 3,
    'summonerId': (filled in),
    'team': 2,
    'wardSkinId': -1
  }, ...]
  ```
  — [77h9HDLF](https://pastebin.com/raw/77h9HDLF).
- `DUMP`, 2025-08-14T14:02:19Z (`internalNowInEpochMs:1755180139223`), custom game spectate (`isCustomGame:true`, `isSpectating:true`, `localPlayerCellId:-1`, `queueId:0`, `isLegacyChampSelect:true`). Both teams include `puuid`, `summonerId`, `gameName`, `tagLine`, `nameVisibilityType`, `obfuscatedPuuid/obfuscatedSummonerId`; for enemies these identity fields are empty/zero while IDs/spells are present:
  ```json
  {"assignedPosition":"","cellId":5,"championId":0,"championPickIntent":0,"gameName":"","internalName":"","isHumanoid":false,"nameVisibilityType":"","obfuscatedPuuid":"","obfuscatedSummonerId":0,"pickMode":0,"pickTurn":0,"playerAlias":"","playerType":"PLAYER","puuid":"(filled in)","selectedSkinId":0,"spell1Id":1,"spell2Id":3,"summonerId":(filled in),"tagLine":"","team":2,"wardSkinId":-1}
  ```
  Same shape for `myTeam` in this dump (spectator view). Later in same dump spells can differ (e.g. cell 1 has `spell1Id:6, spell2Id:1`). — [uniliga sessiondump.json](https://raw.githubusercontent.com/uniliga/uniliga-lol-relay/main/sessiondump.json).
- `CODE`, LeagueAkari (fetched 2026-12-25) models hidden identity and only trusts PUUID when visible/non-empty:
  ```ts
  export function getVisibleChampSelectPuuid(member: ChampSelectTeam, deobfuscationEnabled: boolean) {
    if (member.nameVisibilityType === 'HIDDEN' && member.obfuscatedPuuid && deobfuscationEnabled) {
      return magic(member.obfuscatedPuuid) || null
    }
    if (!member.puuid || member.puuid === EMPTY_PUUID) {
      return null
    }
    return member.puuid
  }
  ```
  and collects members using `championId || championPickIntent || 0`, `assignedPosition.toUpperCase()`, `spell1Id||0`, `spell2Id||0`. — [LeagueAkari champ-select-members.ts](https://raw.githubusercontent.com/LeagueAkari/LeagueAkari/main/src/main/shards/ongoing-game/champ-select-members.ts).
- `CODE/SCHEMA`, LeagueAkari type (fetched 2026-12-25) shows modern fields including `nameVisibilityType`, `obfuscatedPuuid`, `obfuscatedSummonerId`, `gameName`, `tagLine`, `puuid`, `assignedPosition`, `championPickIntent`, `spell1Id/2Id`. — [LeagueAkari champ-select.ts type](https://raw.githubusercontent.com/LeagueAkari/LeagueAkari/main/src/shared/types/league-client/champ-select.ts).

### Inferences
- Across real dumps seen, `assignedPosition` was `""` for every enemy (and also empty in blind/custom/spectate contexts shown). This is consistent with "no enemy position in champ select" but is **not** a ranked-solo-queue player-POV proof.
- `spell1Id/spell2Id` can be present for enemies in spectate/custom dumps (values 1/3 defaults or chosen spells), but the 2017 blind-pick enemy view showed 0/0. Visibility likely depends on mode/era/observer role; not settled for ranked.
- `puuid/summonerId` presence for enemies is mode/era dependent: absent in 2017 blind-pick dump, present in 2025 custom spectate dump. Ranked-solo-queue anonymity may hide/obfuscate identity (`nameVisibilityType`/obfuscated fields exist in schema/code) but no ranked dump confirmed exact values.

### Gaps
- No real ranked solo/duo or normal draft (SR draft, player POV, post-2022 anonymity) `theirTeam` dump found. Cannot definitively state which of `assignedPosition`, `spell1Id`, `spell2Id`, `championPickIntent`, `puuid` are blank/zero/obfuscated for enemies in ranked.

## Key question 2: Enemy hover (not locked) — is `championId` filled with completed false? Is `theirTeam[].championId` filled at the same moment?

### Takeaway
No real dump showing an enemy hover before lock was found. Code shows two separate signals: per-action `championId` (with `completed`/`isInProgress`) and team `championPickIntent`/`championId`. Draftgap uses `championPickIntent` as a hover fallback for other players; Mimic/LeagueAkari types include both. NinjaRecorder issue claims enemy picks are visible only as they lock.

### Cited Findings
- `CODE`, Draftgap (fetched 2026-12-25) treats locked pick as `selection.championId` and hover/intent as `selection.championPickIntent` for others:
  ```ts
  if (selection.championId) {
      const championKey = selection.championId.toString();
      ...
      pickChampion(team, index, championKey, role, ...);
      return true;
  } else {
      let championKey = undefined;
      if (
          selection.championPickIntent &&
          selection.summonerId !== currentSummoner.summonerId
      ) {
          championKey = selection.championPickIntent.toString();
      }
      ...
      hoverChampion(team, index, championKey, role);
  }
  ```
  — [Draftgap LolClientContext.tsx](https://raw.githubusercontent.com/vigovlugt/draftgap/main/apps/frontend/src/contexts/LolClientContext.tsx).
- `CODE/SCHEMA`, LeagueAkari action has `championId`, `completed`, `isInProgress`, `type`, `actorCellId`, `isAllyAction`; team has `championId` and `championPickIntent`. — [LeagueAkari champ-select type](https://raw.githubusercontent.com/LeagueAkari/LeagueAkari/main/src/shared/types/league-client/champ-select.ts).
- `CODE`, Mimic models action as `completed` boolean and no `isInProgress`; comments note "might be more types". It drives pick UI from actions (`currentTurn` = actions with any not completed). — [Mimic champ-select.ts](https://github.com/molenzwiebel/Mimic/blob/master/web/src/components/champ-select/champ-select.ts).
- `CLAIM` (issue text, not dump), NinjaRecorder #361 (2026-09-27): "Enemy picks are visible only as they lock, and there is **no enemy position**. The lane opponent still comes from the scoreboard." — https://github.com/NinjaGoldfinch/ninja-recorder/issues/361
- `DUMP`, uniliga custom-game spectate dump (2025-08-14) shows ban action in progress: `"actorCellId":0,"championId":0,"completed":false,"id":1,"isAllyAction":true,"isInProgress":true,"type":"ban"`. Later completed ban has `championId:84,"completed":true,"isInProgress":false`. This confirms action `championId` can be 0 while in progress and set when completed (ban example). No enemy pick-hover example present. — [uniliga sessiondump.json](https://raw.githubusercontent.com/uniliga/uniliga-lol-relay/main/sessiondump.json).

### Inferences
- For picks, the likely representation is: hover/intent may appear in `championPickIntent` and/or action `championId` while `isInProgress=true`; locked pick appears as `completed=true` and/or `theirTeam[].championId` set. But enemy visibility before lock is disputed/unproven: NinjaRecorder claims "visible only as they lock".
- Draftgap's use of `championPickIntent` for opponents suggests it can be non-zero for other players at least in some modes/contexts; but this is code behavior, not a ranked enemy-hover dump.

### Gaps
- No dump showing an enemy hovered-but-not-locked pick with simultaneous `actions[]` and `theirTeam[]` values.
- No evidence settling whether `theirTeam[].championPickIntent` exposes enemy hover during their pick turn in ranked solo queue after anonymity changes.

## Key question 3: How can an app tell the pick turn of each enemy: cellId order, `actions` groups, pickTurn?

### Takeaway
Pick-turn structure is visible in `actions` groups and action fields (`actorCellId`, `isAllyAction`, `pickTurn`, `type`, `completed`, `isInProgress`). `cellId` identifies slots but not lanes. Pick-order swaps exist in schema; LeagueAkari has `pickOrderSwaps` in session type.

### Cited Findings
- `DUMP`, 2017 blind pick NA1 log: all 10 picks in one actions group, each with `actorCellId` 0-9 and `type:"pick"`, no per-action pickTurn field shown. — [ByvjjU1P](https://pastebin.com/raw/ByvjjU1P).
- `DUMP`, 2019 local-only session: actions grouped by turn with `pickTurn` and ban/pick types (e.g. pick action has `"pickTurn":1,"type":"pick","completed":false`). — [xadamxk gist](https://gist.github.com/xadamxk/8cb5d21d24bb78d63c5241e97087bb23).
- `DUMP`, 2025 custom-game spectate: actions include `isAllyAction`, `isInProgress`, `pickTurn`; grouped arrays represent sequential/active turns (first ban completed, second ban in progress). Example:
  ```json
  "actions":[[{"actorCellId":0,"championId":84,"completed":true,"id":1,"isAllyAction":true,"isInProgress":true,"pickTurn":1,"type":"ban"}],[{"actorCellId":5,"championId":0,"completed":false,"id":2,"isAllyAction":false,"isInProgress":true,"pickTurn":2,"type":"ban"}]]
  ```
  — [uniliga sessiondump.json](https://raw.githubusercontent.com/uniliga/uniliga-lol-relay/main/sessiondump.json).
- `CODE`, Draftgap determines next pick/ban from flattened `actions`: finds incomplete picks (`type==="pick" && !a.completed`), finds in-progress ally bans, uses `actorCellId` to map to team index. — [Draftgap LolClientContext.tsx](https://raw.githubusercontent.com/vigovlugt/draftgap/main/apps/frontend/src/contexts/LolClientContext.tsx).
- `CODE`, Mimic uses current turn = first actions group with any not completed; action for member by `actorCellId`. — [Mimic champ-select.ts](https://github.com/molenzwiebel/Mimic/blob/master/web/src/components/champ-select/champ-select.ts).
- `SCHEMA/CODE`, LeagueAkari session includes `pickOrderSwaps`, `positionSwaps`, `trades`; action includes `actorCellId`, `isAllyAction`, `pickTurn`, `type`. — [LeagueAkari type](https://raw.githubusercontent.com/LeagueAkari/LeagueAkari/main/src/shared/types/league-client/champ-select.ts).

### Inferences
- The reliable way to know "whose turn" is: flatten/scan `actions` for incomplete/in-progress actions and use `actorCellId` + `isAllyAction` (or compare to team cellIds). `pickTurn` is metadata, not a lane.
- Enemy cellId/pick order does not identify lane; NinjaRecorder also states "no enemy position" and lane opponent comes from scoreboard.

### Gaps
- No ranked draft dump showing pick-order swap effect on enemy action ordering.

## Key question 4: Does in-game API or gameflow session give enemy positions or Smite, and from when?

### Takeaway
Live Client Data (official) exposes `allPlayers[].position` and `allPlayers[].summonerSpells` for all players during an active game; Riot's sample shows `position` can be empty (`""`) while summoner spells are present. No evidence here for availability before game start/loading screen. No real `/lol-gameflow/v1/session` dump showing enemy positions/Smite.

### Cited Findings
- `OFFICIAL DOC`, Riot Live Client Data (fetched 2026-12-25): "The Live Client Data API provides a method for gathering data during an active game. It includes general information about the game as well player data." Endpoint: `GET https://127.0.0.1:2999/liveclientdata/playerlist` "Retrieve the list of heroes in the game and their stats." Example includes `position`, `summonerSpells`, `team`, `championName`, `riotId`. — https://developer.riotgames.com/docs/lol#game-client-api_live-client-data-api
- `OFFICIAL SAMPLE`, Riot `liveclientdata_sample.json` (referenced by docs; structure cited in local signals): shows `"position": ""` and summoner spells objects for player entries (sample includes summoner spells like Flash/Ignite). — https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json (referenced; see local `signals.md` evidence captured 2026-12-25).
- `OFFICIAL DOC`, Riot also documents `/liveclientdata/allgamedata`, `/liveclientdata/activeplayer`, etc., all on 127.0.0.1:2999 during active game. — https://developer.riotgames.com/docs/lol

### Inferences
- Enemy Smite can be inferred from `allPlayers[].summonerSpells` once Live Client Data is available in-game (strong, because sample/docs show summoner spells per player). Not proven during loading screen.
- `position` is not reliable for "real enemy lane" because official sample shows empty string; treat as optional/untrusted.

### Gaps
- No dump proving Live Client Data availability during loading screen / champ-select-to-ingame transition.
- No real gameflow session dump proving enemy assigned positions or smite before load.

## Key question 5: Which exact Riot policy sentences matter for showing a GUESSED enemy lane, made only from champion picks the player can already see?

### Takeaway
Riot's LoL docs/policies prohibit hidden-player identification, competitive-edge/unknown session-specific info, and unfair advantages; they allow some static pre-game overlays. A public-stats lane guess is not explicitly named, but must avoid hidden data, certainty, and unfair advantage. Riot DevRel also explicitly told apps not to reveal player names/stats in champ select for Ranked Solo/Duo (2022).

### Cited Findings
- `OFFICIAL DOC`, Riot LoL "Game Integrity" (fetched 2026-12-25): "Products must not use or incorporate information not present in the game client that would give players a competitive edge (e.g., automatically or manually allowing tracking enemy ultimate cooldowns), especially when such data is not already accessible through regular gameplay." — https://developer.riotgames.com/docs/lol#game-integrity
- `OFFICIAL DOC`, same: "Products cannot alter the goal of the game (i.e. Destroy the Nexus)." — https://developer.riotgames.com/docs/lol#game-integrity
- `OFFICIAL DOC`, same: "Products cannot create an unfair advantage for players, like a cheating program or giving some players an advantage that others would not otherwise have." — https://developer.riotgames.com/docs/lol#game-integrity
- `OFFICIAL DOC`, same: "Products should increase, and not decrease the diversity of game decisions (builds, compositions, characters, decks)." — https://developer.riotgames.com/docs/lol#game-integrity
- `OFFICIAL DOC`, same: "Products should not remove game decisions, but may highlight decisions that are important and give multiple choices to help players make good decisions." — https://developer.riotgames.com/docs/lol#game-integrity
- `OFFICIAL DOC`, same: "Products cannot create alternatives for official skill ranking systems such as the ranked ladder. Prohibited alternatives include MMR or ELO calculators." — https://developer.riotgames.com/docs/lol#game-integrity
- `OFFICIAL DOC`, same: "Products cannot identify or analyze players who are deliberately hidden by the game." — https://developer.riotgames.com/docs/lol#game-integrity
- `OFFICIAL DOC`, Riot LoL "Examples of Approved Use Cases" (fetched 2026-12-25): "Game overlays that provide static data that is available prior to the game." — https://developer.riotgames.com/docs/lol#game-policy
- `OFFICIAL DOC`, Riot LoL "Examples of Unapproved Use Cases" (fetched 2026-12-25): "Products cannot display win rates for Augments or Arena Mode items. This applies to all websites, applications and overlays." — https://developer.riotgames.com/docs/lol#game-policy_use-cases-for-production-keys
- `OFFICIAL DOC`, same: "Products may not provide any game-session-specific information that would be previously unknown to the player." — https://developer.riotgames.com/docs/lol#game-policy_use-cases-for-production-keys
- `OFFICIAL DOC`, same: "Apps that dictate player decisions." — https://developer.riotgames.com/docs/lol#game-policy_use-cases-for-production-keys
- `OFFICIAL DOC`, same: "Apps that violate the general game policies." — https://developer.riotgames.com/docs/lol#game-policy_use-cases-for-production-keys
- `OFFICIAL DOC`, same: "Products may not publicly display a player's match history from the custom match queue unless the player opts in to share this specifically for League of Legends. Otherwise, a player’s custom match data may only be made available to them using RSO." — https://developer.riotgames.com/docs/lol#game-policy_use-cases-for-production-keys
- `CLAIM` (news quoting Riot DevRel tweet), GameRiv 2022-11-13 article quotes @RiotGamesDevRel (Nov 10 2022): "In Oct the LoL team posted about Champ Select Anonymity. Next week with 12.22 we will be updating policy to align with this. Apps that reveal player names or stats in Champ Select will be asked to remove this feature immediately. This specifically applies only to Ranked Solo/Duo" — https://gameriv.com/third-party-apps-after-champion-select-anonymity/ (contains tweet URL https://twitter.com/RiotGamesDevRel/status/1590825927717838848).

### Inferences
- A guessed enemy lane based only on publicly visible picked champions + public role statistics is not "identifying/analyzing deliberately hidden players" by itself, and is closer to static/pre-game data than to hidden session-specific intel. But it is risky if presented as certain, if it reveals hidden assigned roles/identities, or if judged to create unfair advantage / unknown session-specific info. Riot makes the final call.
- For ranked solo/duo champ select, the 2022 DevRel anonymity policy quoted above is directly relevant: do not reveal player names or stats in champ select.

### Gaps
- No explicit Riot sentence found that specifically blesses or bans "enemy lane guess from public champion-pick statistics". The answer is an inference from cited rules.
- Overwolf game-compliance LoL page URL attempted (`/ow-native/guides/game-compliance/league-of-legends/`) returned 404 on 2026-12-25; no Overwolf-specific policy text captured.

## Bottom line (what is actually settled)
- **Settled by dumps/code:** `actions[]` carries turn structure (`actorCellId`, `isAllyAction`, `pickTurn`, `completed`, `isInProgress`, `type`, `championId`). `theirTeam[]/myTeam[]` carries `championId`, `championPickIntent`, `assignedPosition`, spells, IDs; modern schema also has `nameVisibilityType`/obfuscated fields (`SCHEMA/CODE`).
- **Settled by real dumps seen:** in 2017 blind-pick enemy view, enemy names/spells were zeroed/empty; in 2025 custom-game spectate dump, enemy puuids/summonerIds/spells were present but gameName/tagLine/assignedPosition/nameVisibilityType/obfuscated IDs were empty. No ranked solo/duo player-POV dump was found.
- **Settled by official docs:** Live Client Data is active-game local API and exposes all-player summoner spells and a `position` field (sample shows `""`). Riot policies prohibit using hidden/non-client competitive info, identifying deliberately hidden players, and providing unknown game-session-specific info.
- **Not settled:** enemy hover-before-lock visibility in ranked; exact ranked enemy field blanking for assignedPosition/spells/puuid; live-client position reliability/timing.