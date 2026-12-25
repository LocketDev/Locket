# Scaling lane advice to all champions: in-game changing state and what can be detected

Researched 23 December 2026 against patch 16.24 / 26.24 (same patch; Riot's files use 16.24 while the wiki and patch pages call it 26.24). Sources: Riot Live Client Data API docs and official sample payloads, League of Legends Wiki pages (read on 23 Dec 2026), Riot patch 26.24 notes, and the project's earlier notes on laner needs and live-data policy (re-cited where reused).

All timings are Summoner's Rift unless stated. "Published sample" means the official Riot sample JSON; real payloads may contain more.

---

## 1. What changes during laning, and with what timings?

### Takeaway
The lane is a schedule of fixed clocks (waves, XP, objectives, camp respawns) crossed with unpredictable player state (recalls, wave position, spell use, trades). The **fixed clocks** can be pre-computed for any champion; the **player state** is what an app can only partly detect (§2) or must ask about. Patch 26.01 (Jan 2026) materially changed several clocks: turret plating is no longer removed at 14:00, buffs spawn at 0:55, Scuttler at 2:55, Voidgrubs at 8:00, Herald at 15:00, Atakhan and Feats of Strength are gone, and Role Quests are in.

### Cited Findings

**Waves and XP (0:00–14:00 is the core lane)**
- First wave spawns at **0:30**, then every **30 s** until 14:00; from **14:00** every **25 s**; from **30:00** every **20 s**. Minions in a wave spawn 0.792 s apart — [League Wiki, Minion](https://wiki.leagueoflegends.com/en-us/Minion_\(League_of_Legends\)).
- First-wave minions are ghosted for **28 s** in top/bottom and **18 s** in mid: they ignore champions until a champion walks close or the waves meet — [League Wiki, Minion](https://wiki.leagueoflegends.com/en-us/Minion_\(League_of_Legends\)).
- First siege minion spawns with wave 3 at **1:30**; every third wave until 14:00; every two waves after 14:00; every wave after 25:00 — [League Wiki, Minion](https://wiki.leagueoflegends.com/en-us/Minion_\(League_of_Legends\)).
- Minions get an upgrade every **90 s** starting at 0:30; the minion-pushing buff starts applying at **3:30** — [League Wiki, Minion](https://wiki.leagueoflegends.com/en-us/Minion_\(League_of_Legends\)).
- A caster wave is worth about **102 gold before 14:00**; a cannon adds about **50** (reused from earlier notes, sourced to the wiki) — [previous notes, What League laners need](https://wiki.leagueoflegends.com/en-us/Minion_\(League_of_Legends\)); wave prices in the project's notes on recall gold are dated to 16.24.
- XP needed per level: 1→2 **280**, 2→3 **380**, 3→4 **480**, 4→5 **580**, 5→6 **680**; cumulative to level 6 is **2,400** — [League Wiki, Experience (champion)](https://wiki.leagueoflegends.com/en-us/Experience_\(champion\)).
- Solo-wave counts to reach levels: **2 waves for level 2, 3 for level 3, 4 for level 4, 6 for level 5, 9 for level 6, 11 for level 7** (assuming all minion XP collected solo) — [League Wiki, Experience (champion)](https://wiki.leagueoflegends.com/en-us/Experience_\(champion\)).
- Level 2 is 7 minions (first wave plus one melee from the second) — [previous notes, citing Mobalytics and BoostRoom](https://boostroom.com/blog/laning-phase-guide-trading-patterns-level-spikes-and-recall-timings).
- Implication: with every wave fully collected, the 9th wave spawns at 0:30 + 8×30 s = **4:30** and reaches lane shortly after; so **level 6 lands roughly 5:00–5:30** and level 11 arrives well after 14:00. A player who is zoned or misses waves arrives at 6 late. This is an inference from the wave and XP tables, not a recorded measurement.

**Summoner spells and ultimates**
- All summoner spells start on a **15-second cooldown** at game start (same time base gates open) — [League Wiki, Summoner spell](https://wiki.leagueoflegends.com/en-us/Summoner_spell).
- Summoner's Rift base cooldowns: **Flash 300 s**; **Teleport 300 s**; **Ghost, Heal, Exhaust, Cleanse, Clarity 240 s**; **Barrier, Ignite 180 s**; **Smite 90 s**; **Hexflash 20 s** — [League Wiki, Summoner spell](https://wiki.leagueoflegends.com/en-us/Summoner_spell); [League Wiki, Flash](https://wiki.leagueoflegends.com/en-us/Flash).
- **Teleport** becomes **Unleashed Teleport at 10:00**; its cooldown is **330–240 s based on level**; the cooldown starts when the dash ends; travel is 0.5–5 s (Unleashed 0.5–4 s) and a timer is visible to all players at the target — [League Wiki, Teleport](https://wiki.leagueoflegends.com/en-us/Teleport).
- **Top lane Role Quest** (added 26.01): if Teleport is equipped at completion it grants a **shield of 35 % maximum health for 10 s** after the channel and reduces Unleashed Teleport's cooldown by **30 s**; otherwise the quest slot grants a bonus Unleashed Teleport on a **390 s** cooldown (26.19, reduced from 420 s) — [League Wiki, Role Quests](https://wiki.leagueoflegends.com/en-us/Role_Quests); [League Wiki, Teleport](https://wiki.leagueoflegends.com/en-us/Teleport). *Conflict:* the Summoner spell table still lists a 420 s tier next to the top-quest Teleport icon, so treat 390 s as current and 420 s as stale.
- Summoner-spell haste can shorten these (Cosmic Insight, Ionian Boots of Lucidity, Crimson Lucidity); only Smite's *recharge* is affected by summoner spell haste, not its cast cooldown — [League Wiki, Summoner spell](https://wiki.leagueoflegends.com/en-us/Summoner_spell).
- Ultimates normally unlock at **level 6** and get ranks at **11 and 16**. Cooldown is champion- and rank-specific. Examples from the project's earlier wiki reading: Aatrox R **120 s** at rank 1; Kennen R **120 s**; Yone R **120 s** — [previous notes, What League laners need](https://wiki.leagueoflegends.com/en-us/Aatrox).
- Ultimates have their own haste: **Ultimate Hunter** grants **6 + 5 per Bounty Hunter stack ultimate haste, up to 31 at 5 stacks** — [League Wiki, Ultimate Hunter](https://wiki.leagueoflegends.com/en-us/Ultimate_Hunter).
- Haste formula: **new cooldown = base cooldown × 100 / (100 + haste)**; ability haste is capped at 500 — [League Wiki, Haste](https://wiki.leagueoflegends.com/en-us/Ability_haste). So a 120 s ult is 91.6 s at 31 ultimate haste, and a 300 s Flash is 254 s with 18 summoner-spell haste (Cosmic Insight).

**Recall, shopping and death**
- **Recall** channels **8 s** after a 0.5 s cast; **Empowered Recall** (Baron or Void buff) channels **4 s** after 0.5 s; any damage interrupts except the last 0.1 s; Recall is **not visible through fog of war** once unobserved — [League Wiki, Recall](https://wiki.leagueoflegends.com/en-us/Recall).
- Role-quest passive point earning is disabled for **12 s after recalling**, and every 2 minutes spent in lane banks 1 minute of roaming without penalty — [League Wiki, Role Quests](https://wiki.leagueoflegends.com/en-us/Role_Quests).
- Death timer = **base respawn wait by level** × time factor after 15:00. Base by level 1–18: **10, 10, 12, 12, 14, 16, 20, 25, 28, 32.5, 35, 37.5, 40, 42.5, 45, 47.5, 50, 52.5 s**; time factor rises to a 50 % cap; maximum is 78.75 s at level 18 at 55 minutes — [League Wiki, Death](https://wiki.leagueoflegends.com/en-us/Death). So a level-6 death before 15:00 is only 16 s; a level-11 death is 35 s. While dead you can shop and buy — same page.
- Item price points that matter for first and later backs (Data Dragon 16.24, as gathered in the project's earlier notes): start items 400–450; Boots 300, Cloth Armor 300, Long Sword 350, Ruby Crystal 400, Null-Magic Mantle 400, Control Ward 75, Refillable 150; **components 800–1,300** (Executioner's 800, Bramble Vest 800, Chain Vest 800, Negatron 850, Pickaxe 875, Dirk 1,000, Warhammer 1,050, Phage 1,100, Hextech Alternator 1,100, Lost Chapter 1,200, Tiamat 1,200, B. F. Sword 1,300, Hexdrinker 1,300); boots 900–1,250; full items 2,900–3,100. An old, unverified community figure puts total gold at first back (including the 500 start) around 1,400 — [previous notes, citing MetaBot and a Medium post](https://metabot.gg/en/league/guides/when-to-recall-back-timing-economy).

**Turrets and plating (changed in 26.01)**
- Lane turrets have **five plates**; destroying one grants **120 local gold** to the killer and nearby allies (600 for all five) and triggers **Bulwark** stacks at 90/75/55/30 % health (30–50 resistances per stack, up to 120–200 at 4 stacks) — [League Wiki, Turret](https://wiki.leagueoflegends.com/en-us/Turret).
- **Since V26.01 plating is no longer removed at 14:00**; gold per plate fell from 125 to 120; plates no longer take 17 % reduced damage from minions/ranged champions; inner and inhibitor turrets now also have plating; melee champions deal 20 % more damage to turrets; first turret takedown grants a bonus **300 gold** — [League Wiki, Turret, patch history](https://wiki.leagueoflegends.com/en-us/Turret).
- Any advice saying "plates fall at 14:00" is wrong for the current patch. The table in earlier project notes and many older guides still repeats it.
- **Crystalline Overgrowth** (26.01): after 90 s a lane turret crystallises; the next enemy champion attack consumes it for true damage equal to **2–3.3 % of turret max health at team level 1 up to 8.8–18.9 % at level 18**, ramping over time — [League Wiki, Turret](https://wiki.leagueoflegends.com/en-us/Turret).
- Outer turrets **decay from 11:00 to 15:00** (losing armor/MR 15 per minute, capped at −60); outer turret gold value −10/min capped −40 — [League Wiki, Turret](https://wiki.leagueoflegends.com/en-us/Turret).
- Turrets take 20 % increased damage from melee champions — [League Wiki, Turret](https://wiki.leagueoflegends.com/en-us/Turret).
- **Lane Swap Detector was removed from top and mid outer turrets in 26.01** — [League Wiki, Turret, patch history](https://wiki.leagueoflegends.com/en-us/Turret). In 25.20 its top-lane detection end time had been extended to 4:00; that rule no longer applies to top/mid.

**Neutral objectives and jungle clocks (26.x)**
- **Dragon** first spawns at **5:00**, respawns **5 minutes** after being slain; after the second drake the map becomes an Elemental Rift based on the third drake; Elder spawns after four drakes and respawns every **6 minutes** — [League Wiki, Dragon pit](https://wiki.leagueoflegends.com/en-us/Dragon_pit).
- **Voidgrubs** spawn at **8:00** as three grubs, once per game, and despawn permanently at **14:45** (14:55 if in combat); killing grubs grants Touch of the Void to the team, with Hunger of the Void at higher stacks; each grub gives 30 gold and 65 XP — [League Wiki, Voidgrub](https://wiki.leagueoflegends.com/en-us/Voidgrub_camp).
- **Rift Herald** spawns at **15:00** and despawns at **19:45** (19:55 if in combat); **Baron Nashor** spawns at **20:00** — [League Wiki, Rift Herald](https://wiki.leagueoflegends.com/en-us/Rift_Herald); [League Wiki, Rift Scuttler](https://wiki.leagueoflegends.com/en-us/Rift_Scuttler_camp).
- **Atakhan was removed in 26.01**; **Feats of Strength were removed in 26.01** — [League Wiki, Atakhan](https://wiki.leagueoflegends.com/en-us/Atakhan); [League Wiki, Feats of Strength](https://wiki.leagueoflegends.com/en-us/Feats_of_Strength).
- **Rift Scuttler** first spawns at **2:55** (moved from 3:30 in 26.01), respawns **2:30**; two spawn initially (top and bottom river) and both must die before the shared respawn starts; afterwards only one is on the map at a time; killing one spawns a **90 s Speed Shrine** — [League Wiki, Rift Scuttler](https://wiki.leagueoflegends.com/en-us/Rift_Scuttler_camp).
- **Camps (26.01 spawn changes):** Blue Sentinel and Red Brambleback spawn at **0:55**, respawn **5:00**; Murk Wolves, Raptors and Krugs spawn at **0:55**, respawn **2:15**; Gromp spawns at **1:07**, respawns **2:15** — [League Wiki, Blue Sentinel](https://wiki.leagueoflegends.com/en-us/Blue_Sentinel), [Red Brambleback](https://wiki.leagueoflegends.com/en-us/Red_Brambleback), [Murk Wolf camp](https://wiki.leagueoflegends.com/en-us/Murk_Wolf_camp), [Raptor camp](https://wiki.leagueoflegends.com/en-us/Raptor_camp), [Krug camp](https://wiki.leagueoflegends.com/en-us/Krug_camp), [Gromp](https://wiki.leagueoflegends.com/en-us/Gromp).
- Camp respawn timers are only shown accurately to a team that had vision when the camp was cleared; otherwise the minimap timer appears only shortly before respawn (60 s for buffs, 10 s for small camps). Epic monster kills are announced to both teams with an exact timer — [League Wiki, Jungling](https://wiki.leagueoflegends.com/en-us/Jungling). An app without vision cannot know enemy clear times.
- **Top lane Role Quest**: 1200 points; passive **1.5 points per second** while in top lane from 1:05; passive completion at **14:25** if permanently in lane; 2 points per minion kill, 15 per champion takedown, 40 per plate, 50 per turret, 30 per epic monster — [League Wiki, Role Quests](https://wiki.leagueoflegends.com/en-us/Role_Quests). Rewards include 600 XP, +11 % XP, +80 XP per takedown, level cap 20, and the Teleport upgrade above. This makes **14:25 the nominal "top quest online" clock**, earlier with CS/trades/plates.
- Mid/bot lanes earn 25 %-reduced gold and XP for minions outside their lane until level 3 / 5 respectively — [League Wiki, Role Quests](https://wiki.leagueoflegends.com/en-us/Role_Quests).

**Patch-day state**
- **Patch 26.24 released 8 December 2026**; 23 December is therefore mid-patch (26.24 is current). Ranked Season 3 2026 ends **6 January 2027** (23:59 local) and the next patch is 27.1 — [League Wiki, V26.24](https://wiki.leagueoflegends.com/en-us/V26.24).
- 26.24 changed lane-relevant numbers, e.g. Darius passive bleed AD ratio 30 % → 25 %, Kennen E attack speed duration 4 → 5 s and R damage per bolt up from 40/80/120, Wukong R cooldown 130/110/90 → 130/120/110 s, Rumble R AP ratio 40 → 48 % — [League Wiki, V26.24](https://wiki.leagueoflegends.com/en-us/V26.24). A cached build or matchup tip from 26.23 can be wrong on numbers like these.
- Data Dragon updates are **manual and not always immediate after a patch** — [Riot LoL docs](https://developer.riotgames.com/docs/lol).
- Riot says policy pages are out of date and it is refreshing policies with Legal and game teams in 2027; API details for the coming "New Dawn" are promised after the January 2027 reveal — [DevRel December 2026 update](https://developer.riotgames.com/devrel-update-december-2026.html) (reused from earlier notes).

### Inferences
- A compact lane timeline that can be shown once, pre-game, without any API: `0:30 wave 1 → 1:30 first cannon → 2:55 scuttle → 5:00 dragon → ~5:00–5:30 level 6 → 8:00 grubs → 10:00 Unleashed Teleport → 14:00 wave speed-up / lost lane penalty ends → 14:25 top quest passive → 14:45 grubs gone → 15:00 Herald → 19:45 Herald gone → 20:00 Baron`.
- The most useful *dynamic* clocks for a top laner are the ones tied to player actions, not the map: level 2 race (7th minion), level 6, first-back gold (component at ~1,050–1,300), and the 14:25 quest spike. These are exactly the ones the Live Client API partly exposes (level, gold, items) or that need the player's own observation (wave).

### Gaps
- I found no official, per-patch table of "time to level 6 in top lane". The 5:00–5:30 figure is derived from the wiki wave and XP tables and assumes every minion's XP is collected.
- No source gives the real distribution of first-recall gold by rank; the ~1,400 total-gold figure is old and unverified.
- Patch schedule beyond 27.1 was not retrieved; Riot's patch cadence page was not read.
- Whether the live game client currently emits a Voidgrub-specific event is not documented in the published sample (§2).

---

## 2. What does the Riot Live Client Data API actually expose?

### Takeaway
The Live Client Data API (local HTTPS at `https://127.0.0.1:2999/liveclientdata/`, self-signed cert) is rich on **identity and end-state**: every player's champion, level, items, summoner spell names, scores, alive/dead state and respawn timer, plus the active player's exact unspent gold, stats, ability ranks and full runes. It exposes **no cooldowns** (not even your own), **no enemy ability ranks**, **no enemy gold**, **no positions, health bars, wave or jungle state**, and no direct plate, recall or cast events.

### Cited Findings

**Access and shape**
- The API is served over HTTPS by the running game, "only available locally for native applications", with a self-signed certificate; `/allgamedata` returns everything and Riot advises the smaller endpoints unless all data is needed — [Riot LoL docs](https://developer.riotgames.com/docs/lol#game-client-api_live-client-data-api).
- The docs give **no refresh rate and no rate limit** (gap confirmed in the project's earlier notes) — [previous notes, showing_and_live_data](https://developer.riotgames.com/docs/lol).

**Endpoints** (all relative to `https://127.0.0.1:2999/liveclientdata/`) — [Riot LoL docs](https://developer.riotgames.com/docs/lol#game-client-api_live-client-data-api)

| Endpoint | Scope | Exact fields in docs / official sample |
|---|---|---|
| `allgamedata` | Everything | `activePlayer`, `allPlayers`, `events`, `gameData` |
| `activeplayer` | You only | `abilities` (Q/W/E/R: `abilityLevel`, `displayName`, `id`, raw strings; `Passive` name/id), `championStats` (AD, AP, armor, MR, attack speed, crit, current/max health, resource, move speed, tenacity, lifesteal, etc.), `currentGold`, `fullRunes` (generalRunes, keystone, primary/secondary trees, statRunes), `level`, Riot ID fields |
| `activeplayername` | You only | Riot ID string |
| `activeplayerabilities` | You only | Same abilities block: **ability levels only, no cooldown field** |
| `activeplayerrunes` | You only | Full rune page |
| `playerlist` | All 10 players | `championName`, `isBot`, `isDead`, `items`, `level`, `position` (empty in sample), raw champion name, `respawnTimer`, `runes` (keystone + primary/secondary trees only), `scores` (kills, deaths, assists, creepScore, wardScore), `skinID`, summoner name, `summonerSpells` (two names), `team` |
| `playeritems?riotId=` | Any player | `itemID`, `displayName`, `count`, `price`, `slot`, `canUse`, `consumable` |
| `playerscores?riotId=` | Any player | `kills`, `deaths`, `assists`, `creepScore`, `wardScore` |
| `playersummonerspells?riotId=` | Any player | The two spell names (e.g. Flash, Ignite). **No cooldowns** |
| `playermainrunes?riotId=` | Any player | `keystone`, `primaryRuneTree`, `secondaryRuneTree` |
| `eventdata` | Game | `Events[]` with `EventID`, `EventName`, `EventTime`, plus event-specific fields |
| `gamestats` | Game | `gameMode`, `gameTime`, `mapName`, `mapNumber`, `mapTerrain` |

- Official sample payload: [liveclientdata_sample.json](https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json). It shows the active player at level 1 on Annie with `currentGold`, ability levels at 0 and no cooldown fields anywhere.
- Documented event names in the official sample: **`GameStart`, `MinionsSpawning`, `FirstBrick`, `TurretKilled`, `InhibKilled`, `DragonKill` (`DragonType`, `Stolen`), `HeraldKill`, `BaronKill`, `ChampionKill` (`VictimName`, `KillerName`, `Assisters`), `Multikill` (`KillStreak`), `Ace`** — [liveclientdata_events.json](https://static.developer.riotgames.com/docs/lol/liveclientdata_events.json). `TurretKilled` carries the turret name (`Turret_T2_L_03_A`), killer and assisters.
- The published sample has **no item-purchase event, no level-up event, no ability-cast event, no summoner-spell event, no plate event and no Voidgrub event** — same source. (Absence in a sample is not proof the live client never emits them; see Gaps.)

**What the data lets an app know about the present**
- Enemy/alive state and death timers: `isDead` and `respawnTimer` are in `playerlist` for every player; `ChampionKill` events give kill times — [sample](https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json); [events](https://static.developer.riotgames.com/docs/lol/liveclientdata_events.json).
- Enemy level: `playerlist[].level`; ult availability *could* be inferred from level ≥ 6/11/16, but not whether a rank was put in R, not its rank, and not its cooldown — [sample](https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json). Policy separately forbids using this for alerts (§4).
- Enemy items: `playerlist[].items` / `playeritems?riotId=` give every purchase with price, slot and count; summing prices gives item value but **not unspent gold** — [Riot LoL docs](https://developer.riotgames.com/docs/lol); [previous notes](https://developer.riotgames.com/docs/lol).
- Enemy summoner spells: names are exposed for all players through `playerlist`/`playersummonerspells`; **cooldowns are not** — [sample](https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json).
- Your own economy: exact `currentGold`, owned items and `level`; `championStats` gives current/max health and resources; `fullRunes` gives your full page — [Riot LoL docs](https://developer.riotgames.com/docs/lol).
- Game clock and mode: `gameTime`, `gameMode`, `mapName`, `mapNumber`, `mapTerrain` — [sample](https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json). Note the API gives **no patch version field** in the docs/sample.
- Objective kills: `DragonKill` (with type and stolen flag), `HeraldKill`, `BaronKill` — [events](https://static.developer.riotgames.com/docs/lol/liveclientdata_events.json).
- Turret/inhibitor destruction: `TurretKilled`, `InhibKilled`, `FirstBrick` — same source.

**What is not exposed (or is only inferable)**
- **Cooldowns of any kind** — no ability, summoner spell, item or ultimate cooldown fields. A developer asking Riot for a broadcast version says much of this API is "either omitted, rounded up or is only in the context of a single player", and reads Riot as not comfortable providing cooldowns, gold totals and positions (user's reading, not a Riot statement) — [Riot developer-relations issue 216](https://github.com/RiotGames/developer-relations/issues/216); confirmed by the absence of such fields in [Riot LoL docs](https://developer.riotgames.com/docs/lol).
- **Enemy ability ranks / skill order** — `abilities` is active-player-only; enemy `playerlist` has no ability block — [sample](https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json).
- **Enemy gold (unspent)** — only the active player has `currentGold`; `allPlayers` has no gold field — same source; also confirmed in [previous notes](https://developer.riotgames.com/docs/lol).
- **Positions, distances, health bars of other players, wave state, minion counts/positions, jungle camp state, objective HP, ward positions, turret HP/plate count** — none appear in any documented endpoint. `position` in the sample is an empty string — [sample](https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json).
- **Recall / cast / summoner-spell usage / item-buy timing** — no events; purchases can only be diffed between polls of `items`, and a recall finishing is only visible indirectly (base position not exposed).
- **Enemy minor runes** — enemy runes are only keystone + two trees; only the active player has the full page — [sample](https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json).
- **Plate takedowns** — `TurretKilled` exists, but no plate event is documented in the sample — [events](https://static.developer.riotgames.com/docs/lol/liveclientdata_events.json).
- **Voidgrub takedowns** — not listed in the published sample; whether a live event exists is unverified — same source.
- **Refresh/update latency** — the docs do not say how quickly `items`, `scores` or `isDead` update, nor whether they update while the subject is in fog of war — [Riot LoL docs](https://developer.riotgames.com/docs/lol); flagged as unknown in [previous notes](https://developer.riotgames.com/docs/lol).

### Inferences
| Changing factor | Detectable via Live Client Data? | How |
|---|---|---|
| Your gold, items, level, HP/mana, ability ranks | **Yes, exact** | `activeplayer` |
| Your death and respawn time | **Yes** | `playerlist` (`isDead`, `respawnTimer`) |
| Enemy/ally level, items, deaths, summoner **names**, keystone | **Yes** (how fresh is undocumented) | `playerlist`, `playeritems`, `playersummonerspells`, `playermainrunes` |
| Enemy ultimate "unlocked by level" | **Inferable** (level ≥ 6/11/16), rank/cooldown **no** | `playerlist.level` |
| Enemy items → power-spike or build change | **Diffable between polls**, but latency and fog-of-war visibility unknown | `playeritems` |
| Turrets and inhibitors destroyed | **Yes** via events | `TurretKilled`, `InhibKilled` |
| Dragon / Herald / Baron kills | **Yes** via events | `DragonKill`, `HeraldKill`, `BaronKill` |
| Objective respawn countdown | **Computable** from event time + fixed respawn (5:00 dragon, 6:00 elder; Baron schedule fixed) | `eventdata` + `gameTime` + wiki timers |
| Plates destroyed, wave position, recall, spell/ability casts, cooldowns | **No** | not in payloads |

- Any live advice built on this API should be **event- or poll-diff-driven** on state it truly gets (your gold/items/level, enemy items, kills, turret/objective kills, game clock), and must treat everything else as unknown.

### Gaps
- No official refresh rate, rate limit or fog-of-war behavior; a real game capture is required to measure how stale enemy items/scores get.
- Whether real `eventdata` contains additional names (e.g. FirstBlood, Voidgrub kill, plates) beyond the published sample was not tested against a live game.
- Whether the active player also receives a `summonerSpells` field elsewhere (the sample's `activePlayer` block does not include one) — your own spell cooldowns are not exposed either way.
- No check was made of whether `position` on a real client carries role or map coordinates.

---

## 3. How do LCU endpoints and external overlays compare?

### Takeaway
The **League Client (LCU)** is the right source for **pre-game** state (draft, picks/bans, assigned role, summoner, rank, mastery, rune pages, item sets) but is officially unsupported and has no game-internal state. The Live Client API is the right source for a **live** session. External overlays advertise live timers, jungle tracking, gold/item comparison and power-spike alerts, but their exact data pipeline is not public; the parts that go beyond what Riot exposes (enemy cooldown or ult tracking, wave inference) are either player-input heuristics or policy-prohibited.

### Cited Findings

**League Client (LCU)**
- The LCU is the local CEF-to-C++ service on the player's desktop; Riot states it "is not officially supported for use with third party applications" with no guarantees of documentation, uptime or change communication — [Riot LoL docs](https://developer.riotgames.com/docs/lol#league-client-api).
- Pre-game data the project already plans to read from it: `/lol-champ-select/v1/session` (both teams, bans, pick order, local cell), `/lol-gameflow/v1/gameflow-phase` (or the gameflow session) to know when champ select/game starts and ends, `/lol-summoner/v1/current-summoner`, `/lol-champion-mastery/v1/local-player/champion-mastery` for the pool, `/lol-champ-select/v1/pickable-champion-ids`, `/lol-ranked/v1/current-ranked-stats` for the player's rank, `/lol-perks/v1/pages` for rune pages, `/lol-end-of-game/v1/eog-stats-block` for the result; these paths are in the published client schema but none was tried on a real client in this project — [project SPEC §10](C:/Users/gio/Projects/hexlite/docs/SPEC.md); [hasagi-types schema mirror](https://github.com/dysolix/hasagi-types).
- The LCU does **not** carry live game state (gold, cooldowns, wave, item timers); that is the Live Client API's job. During the game the client hands off to the game process on port 2999.

**External overlays — what they advertise**
- Blitz: rune import, scouting, benchmark overlay, item-value difference, skill order, minimap timers, jungle path — [Blitz overlays](https://blitz.gg/lol/overlays); [previous notes](https://blitz.gg/lol/overlays).
- Porofessor: counters, scouting, jungle and objective timers, team gold difference, CS/ward tracking, next-item overlay — [Porofessor on Overwolf](https://www.overwolf.com/app/trebonius-porofessor.gg); [previous notes](https://www.overwolf.com/app/trebonius-porofessor.gg).
- OP.GG Desktop: item builds, skill order, jungle path and timers, inhibitor timers, control-ward count, healing-item tracker, gold and item comparison — [OP.GG overlays](https://op.gg/desktop/en/overlays/lol); [previous notes](https://op.gg/desktop/en/overlays/lol).
- Mobalytics: hold-Tab overlay with stats, gold to next item — [Mobalytics overlay guide](https://mobalytics.gg/blog/lol-how-to-use-mobalytics-overlay-live-companion/).
- These features (item values, timers, pathing) match what can be built from the Live Client API plus fixed wiki timers plus player input; none of the public pages states its data pipeline. Exact sources are **not public** — same pages.
- Riot's rules constrain what overlays may do: no tracking/helping track enemy ability or summoner cooldowns; Overwolf's compliance guide says League apps may not send "notifications that alert players when a power spike hits (for example, X champion has hit level 6)" or "notifications that dictate player action based on the current game state (for example, enemy champion is underleveled, go gank top lane)" — [Overwolf compliance guide](https://dev.overwolf.com/ow-native/guides/game-compliance/riot-games); [Riot game policy](https://developer.riotgames.com/docs/lol).
- Starting 6 October 2026 Riot "proactively prevent[s] game memory access by default for all unknown third-party applications"; official APIs become "the only allowed mechanism for retrieving game data"; known/approved tools have until April 2027 to move — [Riot Support, 29 Sep 2026](https://support.riotgames.com/en-us/riot/performance/game-memory-access-removed-for-third-party-apps). This rules out memory-reading as a source for cooldowns or wave state.

**What each source knows**

| Data | LCU (champ select / client) | Live Client Data API | External overlays (advertised / inferred) |
|---|---|---|---|
| Enemy team, picks, bans, order | Yes (session) | Only after load | Yes |
| Your champ/role/rank/mastery/runes | Yes | Partial (in game) | Yes |
| Your gold, items, level, ability ranks | No | Yes | Yes (via Live API) |
| Death timers | No | Yes (`respawnTimer`) | Yes |
| Enemy items and summoner spell names, level | No | Yes | Yes |
| Enemy cooldown / spell / ult timers | No | No | Advertised by some (e.g. "timers"); cannot be measured from official data — player marks or heuristic; policy-prohibited for enemy cooldowns |
| Wave state, recall, who is winning lane | No | No | Not measurable from official API; player marks or inference |
| Jungle camp state / gank tracking | No | No | Path + fixed timers + player-entered sightings |

### Inferences
- hexlite's own design ("in game: silent", advice carried by the item set in Riot's shop) needs only LCU for imports; if a live advice layer is added later, the only data it can trust without player input is: your gold/items/level/HP, all levels and items, kills, turret/objective kills, game clock and respawn timers. Everything else must be pre-game fixed facts or player-marked.
- "External overlays show X" is not evidence that X is allowed or reliably derivable; several shipped features sit directly against Overwolf's own compliance examples (power-spike alerts, jungle-path calls).

### Gaps
- No external overlay's source code or data pipeline was inspected; all statements about how they obtain live data are inferred from their feature lists.
- Whether Overwolf's own League integration reads the Live Client API, an Overwolf event API, or both, was not verified.
- Current exact LCU response shapes were not fetched from a live client; only endpoint names are asserted, with the published schema as reference.

---

## 4. Design implications: automatic, player-marked, or timer-approximated — and avoiding wrong or stale advice

### Takeaway
Split every piece of lane advice into four buckets: **auto** (from Live API state you truly receive), **timer** (fixed clocks computed from game time, labelled as estimates), **pre-game fixed** (matchup and champion facts decided before the game, shown in the shop item set), and **player-marked** (anything the API does not expose: wave state, recall, enemy spell use). Never present an unknown as a known, never emit enemy cooldown timers, and invalidate everything patch- or age-stale. For a low/mid-rank top laner, the highest-value automatic pieces are your own level/gold/items; the highest-value timers are 7th minion, 6, 10:00 Teleport, 14:25 quest, scuttle 2:55, dragon 5:00, grubs 8:00.

### Cited Findings
**Policy boundaries (these bound what "automatic" may be used for)**
- Riot's game policy: products "must not use or incorporate information not present in the game client that would give players a competitive edge (e.g., automatically or manually allowing tracking enemy ultimate cooldowns)"; unapproved include "Apps that dictate player decisions" and providing "game-session-specific information that would be previously unknown to the player"; approved includes "Game overlays that provide static data that is available prior to the game" — [Riot LoL docs](https://developer.riotgames.com/docs/lol).
- Riot support: apps must not draw "conclusions for you during gameplay" or alter "your field of intelligence (… global ult alerts)" — [Riot Support, Third Party Applications](https://support.riotgames.com/en-us/riot/events/third-party-applications).
- Overwolf compliance examples: banned are notifications that a power spike hit (e.g. enemy hit level 6), action calls based on game state ("go gank top lane"), and tracking/helping track enemy ability or summoner cooldowns — [Overwolf compliance guide](https://dev.overwolf.com/ow-native/guides/game-compliance/riot-games).
- Earlier project notes' reading: static pre-game advice, item-set ownership, "gold still needed" for your own chosen item are low risk; live instructions triggered by game state, power-spike alerts and enemy cooldown timers are prohibited or ambiguous — [previous notes, showing_and_live_data §2](C:/Users/gio/Projects/hexlite/design/research_notes/What%20League%20laners%20need/showing_and_live_data.md).
- Riot's shop already shows affordability, gold needed and recommended items in the in-game interface, and the spec says "in game: silent" with the item set carrying advice in block titles — [project SPEC §3](C:/Users/gio/Projects/hexlite/docs/SPEC.md); [League Wiki, Shop](https://wiki.leagueoflegends.com/en-us/Shop) (reused from earlier notes).

**What the data supports (from §2)**
- Live API gives your exact `currentGold`, `items`, `level`, `championStats`, `fullRunes`, plus every player's `level`, `items`, `isDead`/`respawnTimer`, `scores`, summoner spell names, and event list with `gameTime` — [sample](https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json); [Riot LoL docs](https://developer.riotgames.com/docs/lol).
- Live API gives **no** cooldowns, wave state, recall state, plate/turret HP, camp state or enemy unspent gold — [Riot LoL docs](https://developer.riotgames.com/docs/lol); [sample](https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json).
- Timers that can be computed from game clock alone (no API needed except `gameTime`): wave spawns 0:30/30 s, first cannon 1:30, level-2 7th minion, scuttle 2:55, dragon 5:00, grubs 8:00 (until 14:45), Teleport transform 10:00, top quest passive 14:25, Herald 15:00, Herald gone 19:45, Baron 20:00 — sources in §1.

### Inferences

**A. Classification table per changing factor**

| Factor | How to get it | Recommended treatment | Why |
|---|---|---|---|
| Your level, gold, items, HP/mana, ability ranks | Live API `activeplayer` | **Automatic** | Exact and visible to you; own-state only |
| Whether a planned purchase is affordable / how much gold is missing | Live API `currentGold` + owned items + Data Dragon prices | **Automatic (low risk)** | Restates what the shop shows; fallback buy ladder (e.g. "Warhammer 1,050; short → Long Sword 350") can ship in the item-set notes |
| Your death timer / when you can shop | Live API `isDead`, `respawnTimer`, `playerlist` | **Automatic** | Death screen already shows it; useful pause moment |
| Enemy ult availability by level | `playerlist[].level` | **Do not alert live**; static card "respect level 6 / 11 / 16" | Level is exposed, but Overwolf explicitly bans power-spike alerts; rank and cooldown are unknown anyway |
| Enemy ultimate/ability cooldowns | None | **Never** | Not in API; prohibited |
| Enemy summoner spell identity (Flash/TP/Ignite/Ghost) | `playerlist`, pre-game LCU | **Pre-game fixed card** | Identity known; cooldown never exposed |
| Enemy summoner spell used/cooldown | None | **Do not build**; if ever, only player-marked with "you marked this", never auto | API has no cast event; Riot/Overwolf prohibit tracking |
| Enemy items → swap advice | `playeritems` diff | **Pre-game item set + player-opened panel**; live auto-rewrite is possible but policy-ambiguous and latency unknown | Items are exposed; Riot policy forbids previously-unknown info and decisions calls; shop itself adapts |
| Enemy unspent gold / total gold lead | Not exposed (only item value) | **Do not show** | Not detectable; item value is not gold in hand |
| Turret destroyed / first turret / lane over | `TurretKilled`, `InhibKilled`, `FirstBrick` | **Automatic**; update "lane phase over, plates on that turret gone" | Documented events; no plate-level detail |
| Turret plates (count, HP) and when they fall | No event/field; since 26.01 plates never fall at 14:00 | **Do not timer-predict "plates fall at 14:00"**; show as pre-game fact only ("plates persist until destroyed"); player observes count | Plate takedowns are not in the sample; old guides are wrong |
| Objective spawn/respawn (dragon, grubs, Herald, Baron) | `gameTime` + `DragonKill`/`HeraldKill`/`BaronKill` event times | **Timer with assumptions** ("dragon 5:00, then 5:00 after each kill"), not a command | Fixed schedule + kill events; Voidgrub kill event unverified — player marks if needed |
| Jungle camp respawns / ganks | No camp state; enemy clears unseen | **Pre-game clock card** (buffs 0:55, Gromp 1:07, scuttle 2:55, small camps 2:15) + optional **player-marked** "enemy jungler seen top/bot" | Camp state not exposed; only your vision gives timers (wiki) |
| Wave state (push/crash/freeze/recall) | Not exposed | **Player-marked** ("wave crashing" button) or pre-game rule card ("crash → recall"); never auto-claim wave state | No wave/minion data in API |
| Your recall timing / when you are in base | Not exposed (position absent) | **Timer/rule pre-game + player-marked**; do not guess from gold or CS | Recall invisible to API |
| Role quest progress (top 1200 pts) | Not exposed directly | **Timer estimate** (passive 14:25; earlier with CS/plates/kills) labelled "if always in lane"; player confirms buff | Points are computed from in-game actions not exposed |
| Champion/item balance changes on patch day | Patch number / data version | **Invalidate and refetch** when patch differs; otherwise show "saved patch 16.23" | 26.24 changed champion numbers; Data Dragon manual; OP.GG builds lag unmeasured |
| Patch version | Not in Live API `gamestats` | Read from LCU before the game; store with cache | Live payload sample has no version field |

**B. Rules to avoid wrong or stale advice**
1. **Three states, always labelled: known / unknown / estimated.** Unknown enemy spell: "Enemy Flash: unknown" (never "up"); estimated quest time: "~14:25 if in lane"; stale build: age and patch label.
2. **Own-state only for automatic prompts.** Anything about the enemy beyond static pre-game facts or Tab-visible items should be a question the player answers, not an assertion. Riot's own policy text and Overwolf's examples both target state-based calls.
3. **No automatic enemy cooldown or power-spike timers** — even if an event could be inferred. The API gives no anchor for when a spell was cast, and policy forbids it.
4. **Anchor every timer.** Only start a countdown from a known event (`DragonKill` time, your own level-up time, game start). If the anchor is missing, show the schedule ("spawns 5:00") rather than a false countdown.
5. **Event-driven invalidation.** `ChampionKill`, `TurretKilled`, `DragonKill`/`HeraldKill`/`BaronKill` should retract advice that assumed the prior state (e.g. "enemy jungler pathing top" is void after `ChampionKill` shows them mid). Your own level-up invalidates pre-6 advice on the same tick.
6. **Patch- and age-key everything.** Show "saved 2 days ago, patch 16.23" when the cache is old or from another patch; rebuild the timeline constants per patch because 26.01/26.24 changed them; do not serve a 26.23 item set as current. Data Dragon is manually updated after patches.
7. **No network in game.** Keep the performance rule: live advice must be computable from the local API/cache; refresh only before queue or in the client tray. If a fresher build would be needed mid-game and isn't cached, show the saved/card version with its age rather than fetching.
8. **Rank-aware format.** Low rank: one action, explicit trigger, no jargon, 2 s glance ("7th minion = level 2", "Crash wave → recall", "1,050 Warhammer, short: 350 Sword"). Mid rank: timings and numbers ("E down 26 s", "component 800–1,300", "14:25 quest"). This follows evidence in §5 and the earlier notes on glance design.
9. **Prefer a question over a conclusion when state is missing.** "Wave crashing? [yes]" lets the player confirm before showing "Recall now". The act of asking keeps the app out of "dictating decisions" and out of being confidently wrong.

### Gaps
- Riot has not published a ruling on gold-based purchase prompts or on adjusting an item set live from enemy purchases; both are ambiguous per earlier notes and would need a Developer Portal question.
- No data exists on how often low/mid-rank players would use or ignore player-marked controls, or on acceptable false-positive rates for timers.
- The exact latency of Live API item/death fields is unknown, so how "live" a diff-based prompt would be is unmeasured.
- Whether adding any live layer is compatible with the project's "silent in game" principle is a product decision, not settled here.

---

## 5. What do low/mid-rank laners commonly fail to track, and what does research say?

### Takeaway
The best-measured gap between low and mid bands is **farm**, not deaths: median laners sit around 59 CS at 10 minutes in Iron–Silver and 71 in Emerald, while deaths per player per game are nearly flat (~6.5–7). Every specific failure — trading without a cooldown trigger, recalling on the wrong wave, sitting on gold, fighting inside a large enemy wave, ignoring gank windows — is coach opinion rather than measured behaviour, but the advice converges. Low-band players benefit most from one explicit trigger; mid-band from timing and state.

### Cited Findings

**Measured**
- Medians, 1,010 games, Brazil, patch 26.23: CS at 10 minutes 59 (Iron), 59 (Bronze), 65 (Silver), 66 (Gold), 71 (Platinum), 71 (Emerald), 76 (Challenger); CS/min 5.6 to 7.7 — [EloAscend](https://www.eloascend.com/blog/lol-cs-per-minute-by-rank). Samples are 35–50 games per rank below Master, so treat small gaps as noise.
- A larger sample (20,793 games, 15 regions, patches 26.20–26.21, includes supports): CS/min Iron 4.91, Bronze 5.11, Silver 5.38, Gold 5.57, Platinum 5.73, Emerald 5.88 — [SenseOS](https://senseos.gg/guides/league-of-legends/cs-kda-and-game-length-by-rank/).
- Top-lane-only medians, patch 26.20: Iron 5.92, Bronze 6.24, Silver 6.60, Gold 7.08, Platinum 7.06, Emerald 7.07 — [lol2llm](https://lol2llm.com/en/guides/target-stats-by-rank).
- Deaths per player per game: Iron 6.84, Silver 6.83, Gold 6.83, Emerald 6.53, Challenger 5.74 — [SenseOS](https://senseos.gg/guides/league-of-legends/cs-kda-and-game-length-by-rank/).
- Side-lane kills between 8:00 and 16:00 are followed by a plate, tower or objective within a minute 67 % of the time in Iron and 73 % in Challenger — [EloAscend](https://www.eloascend.com/blog/lol-cs-per-minute-by-rank).
- Late solo deaths are followed by an enemy objective within a minute 41 % in Iron vs 56 % in Challenger — [EloAscend](https://www.eloascend.com/blog/lol-cs-per-minute-by-rank).

**Coach/guide opinion on failures (low → mid)**
- Low elo trades at random and takes more damage than dealt — [League Coach Merch](https://www.leaguecoachmerch.com/league-coaching-for-low-elo/).
- Low elo starts an all-in while their own key ability is down — [BuyBoosting](https://buyboosting.com/blog/low-elo-mistakes-costing-you-wins-league-of-legends/).
- Bronze: poor wave management and random recalls — [Sulfur, top lane fundamentals](https://sulfurgame.com/top-lane-fundamentals-lol).
- Bronze: do not start a fight inside the enemy wave (about six minions join); track one enemy ability per game and trade only while it is down — [MetaBot trading guide](https://metabot.gg/en/league/guides/laning-phase-trading-fundamentals); [MID.GG trading guide](https://mid.gg/guides/trading-in-lane).
- Silver to Emerald: pushing every wave without a plan, recalling while the wave pushes toward you; Gold–Platinum: recalling on a badly placed wave is called the most common macro mistake — [Loltheory](https://blog.loltheory.gg/wave-management-league-of-legends/); [LoL Coaching](https://lol-coaching.net/blog/league-of-legends-wave-management).
- Default recall rule: crash the wave into the enemy tower and recall while it dies, return for the next wave; low health overrides — [MID.GG recall guide](https://mid.gg/guides/recall-timing). Backing only when low, backing without enough gold for a real purchase, and sitting on gold are common recall mistakes — [MetaBot recall guide](https://metabot.gg/en/league/guides/when-to-recall-back-timing-economy).
- Low ranks need fewer words and one main recommendation; LeagueBot (33 novices) found long explanations unhelpful in play and one-first recommendations less confusing — [LeagueBot review](https://www.themoonlight.io/en/review/leaguebot-a-voice-llm-companion-of-cognitive-and-emotional-support-for-novice-players-in-competitive-games); [paper](https://arxiv.org/pdf/2602.01213) (reused from earlier notes; paper not read directly).
- A 2025 study of live companion tools (Mobalytics, a Valorant tracker) rated clarity and trust high but decision help lower; comments said tools assume prior knowledge — [Wang, Dormann, Wallner, ACM](https://dl.acm.org/doi/10.1145/3723498.3723801) (reused from earlier notes, read via search extracts).

**Gank-avoidance specifics that can be grounded**
- Scuttler spawns at 2:55 and the river shrine lasts 90 s; buff camps first spawn at 0:55 and respawn every 5:00; small camps respawn every 2:15 — sources in §1. These are the fixed points a top laner can use to expect jungle proximity without any tracker.
- Camps are only on the minimap timer for a team that saw them cleared; an enemy clear outside vision is intentionally not knowable — [League Wiki, Jungling](https://wiki.leagueoflegends.com/en-us/Jungling). Therefore any "enemy jungler is top in 20 s" advice is either from a player mark or a guess.

### Inferences
- **Low band (Iron–Silver)**: give the trigger and the action, not the theory. "7th minion = level 2: go in first or step back"; "Crash the wave, then recall"; "Heap: 1,050 Warhammer; short: 350 Long Sword"; "3 bleeds on you: walk away"; "At 2:55 the enemy jungler is likely near river — play safe until you see them." Avoid showing win-rate decimals or long build paths.
- **Mid band (Gold–Emerald)**: add the numbers that change decisions — cooldown windows (enemy key ability down for 10–26 s at rank 1, rank-dependent), 800–1,300 component spikes, 14:25 top-quest completion and its Teleport shield, dragon 5:00 / grubs 8:00 / Herald 15:00, plates persist all game and are worth 120 local gold each. Show the fallback purchase rule (armour/MR/anti-heal) rather than a full six-item build.
- **What to make automatic vs static**: automatic — your level (so "level 6 now" is *your* state, not an enemy alert), your gold vs the next item, your death timer. Static pre-game — enemy powers and "respect" triggers. Timer — map clocks. Player-marked — wave, recall, enemy spell use (if ever shown, which policy argues against).
- **Avoid "you die too much"**: deaths are nearly flat across ranks; the actionable, rank-separating lever is not losing waves and converting leads (kills → plates/objectives 67 % → 73 %).

### Gaps
- No per-rank measurement of first-recall time, gold at first recall, cooldown discipline, wave-management mistakes or gank deaths before 10 minutes; these are all guide opinion.
- No survey or dataset ranks which questions Iron–Silver or Gold–Emerald players actually ask; the low/mid split is a synthesis.
- LeagueBot tested novices (below level 30 / under 20 ranked games), not typical Iron–Silver ranked players; the 2025 companion study was read only through extracts.
- No data found on which live advice formats are acted on in a MOBA; the trigger-card design is a reasoned proposal, not a tested intervention.

---

### Key source list
- Riot Live Client Data API docs: https://developer.riotgames.com/docs/lol#game-client-api_live-client-data-api
- Official Live Client sample: https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json
- Official event sample: https://static.developer.riotgames.com/docs/lol/liveclientdata_events.json
- Riot DevRel December 2026: https://developer.riotgames.com/devrel-update-december-2026.html
- Riot memory-access change: https://support.riotgames.com/en-us/riot/performance/game-memory-access-removed-for-third-party-apps
- Overwolf compliance guide: https://dev.overwolf.com/ow-native/guides/game-compliance/riot-games
- League Wiki pages: Minion, Experience (champion), Summoner spell, Flash, Teleport, Recall, Death, Turret, Role Quests, Voidgrub camp, Dragon pit, Rift Scuttler camp, Rift Herald, Atakhan, Feats of Strength, Jungle camps (Blue Sentinel, Red Brambleback, Gromp, Murk Wolf camp, Raptor camp, Krug camp), Jungling, Haste, Ultimate Hunter, V26.24 — all under https://wiki.leagueoflegends.com/en-us/
- Prior project notes: `design/research_notes/What League laners need/showing_and_live_data.md` and `laning_needs_by_rank.md`; project spec `docs/SPEC.md`.
