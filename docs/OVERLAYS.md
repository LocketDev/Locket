# What belongs over the game

What each mark is for, what to leave out, and why it looks as it does. The design is `design/overlay.js` ("In game" on the design page), the app's is `src/game/hud.rs`; spec sections 3 and F16 say what it does.

## The test for a mark

1. Does the player ask this at this moment, and would they play differently for the answer?
2. Does League already show it? Then leave it out.
3. Is there a gap where the eyes already go? If not, it waits for Tab.
4. When does it leave?

## Moment by moment

| Moment | What you want to know | Verdict | Smallest form | Gone |
|---|---|---|---|---|
| Loading | Who are they? | **Show** | On each card: rank with its crest, and one fact. How much they win only when there's no better fact. League shows the rank only as a border, and only from Silver ([wiki](https://wiki.leagueoflegends.com/en-us/Loading_Screen)) | When the game starts |
| Loading | What does my opponent do to me? | **Show** | One line with the two ability icons and their keys: Hold (E) until (W) is used | Same |
| In lane | Can I fight? | **Show** | The app's own curve with a dot at your level, and "Careful until level 12" | At the last turn, or 14:00 |
| Level up | Which one? | **Show** | An outline on League's own button. The others stay as they are: darkening them would cover League's HUD | On pressing it |
| Any time | What am I saving for? | **Show** | The next item, faint, in its place, with the gold missing and a line for how far you are | With a full inventory |
| Farming | Am I behind? | **Only with Tab** | "+9" under your own minion number, only from 5 away. You look this up, you don't need it told. There's also no room for "+12" before League's clock | On letting go of Tab |
| Holding Tab | Who's ahead, and where? | **Show** | A line from the middle towards whoever is ahead, as long as the lead, with the gold | On letting go of Tab |
| Jungling | What's next to take? | **Only for junglers** | The next two epic monsters under the kills and your own score, a block of four with them: "Dragon 3 min", seconds in the last minute, then "up" on a thin line | When both are gone |
| Shop | What next? | **Nothing** | Our item set is in League's shop | – |
| Fighting | Nothing | **Nothing new** | After 14:00 only the next item is left, inside League's inventory | – |

So a laner has at most two marks while playing, three for the second they level up, and one after 14:00. A jungler has the timers on top of that.

**Why the objectives are only for junglers.** Since patch 25.17 League shows the exact time of every epic monster on the minimap, always, and at the top of the screen with Tab ([wiki, V25.17](https://wiki.leagueoflegends.com/en-us/V25.17), [Jungling](https://wiki.leagueoflegends.com/en-us/Jungling)). But above two minutes it only says "2m+", and a clear takes longer than that to plan. A laner has no use for the difference. The user asked for them, as Blitz has.

**Blue, red and the other camps** are League's own numbers on the minimap ("Enable All Camp Timers"), but only where your team saw the camp cleared, or sees its spot shortly before it's back: a minute for blue and red, 10 seconds for the others ([wiki](https://wiki.leagueoflegends.com/en-us/Jungling)). So an enemy camp taken out of sight most likely has no timer; the wiki says nothing of the enemy jungle or the scuttle crab by name. A jungler who has them off gets a button for it before the game (F16). We don't draw on the minimap: League's numbers are there.

Why we don't time them ourselves:

- Riot's API doesn't say when a camp dies.
- Other apps get it from inside the game. Blitz loads its own code there, which names League's list of camp respawns (`NeutralMinionTimers_respawns` in `blitz_league.dll` 3.0.41); whether it shows camps nobody saw isn't known. Overwolf tells its apps about every camp, and whether you had vision ([Overwolf](https://dev.overwolf.com/ow-native/live-game-data-gep/supported-games/league-of-legends/)).
- Riot blocks reading the game's memory: since 6 October 2026 for unknown apps, from April 2027 for approved ones too ([Riot](https://support.riotgames.com/en-us/riot/performance/game-memory-access-removed-for-third-party-apps)).
- A timer on a camp nobody saw gives back what Riot took out of its own in patch 25.18 ([notes](https://www.leagueoflegends.com/en-us/news/game-updates/patch-25-18-notes/)).

**Left out, though others have it:** a live table of statistics against your rank, ward and trinket reminders, win chance. Each is one more thing to watch, and none changes the next ten seconds.

**Teammates' ultimate timers** were asked for, but we have no source for them. Blitz shows the seconds on each teammate's portrait, with the same code inside the game. Overwolf gives its apps that number (`ult_cd`); Riot's API says nothing about a teammate's abilities ([sample](https://static.developer.riotgames.com/docs/lol/liveclientdata_sample.json)), not even that one was used, so there's no moment to count from. We read neither memory nor the screen. League itself shows whether it's ready, by the light on the portrait.

## Where there's room

Measured on frames of player-view videos from 2026 ([1](https://www.youtube.com/watch?v=-e4TdHx_Tlk), [2](https://www.youtube.com/watch?v=RhN2NbRQnz0), [3](https://www.youtube.com/watch?v=NEN2gVQcYCg), [4](https://www.youtube.com/watch?v=MYKz9DYHWq8), the last on patch 16.11). Our grid for the lower HUD fits them to a few pixels.

- **Taken:** score, minions and clock at the top right, with frame rate and ping under them; kill feed below that at the right edge; the vote on an objective in the middle of the right edge; teammates above the minimap, and dead enemies above them; announcements at the top middle; the enemy you clicked at the top left; chat at the lower left; buffs right above the abilities, which move up when a level button shows; the role quest right of the inventory.
- **Free:** above your portrait, left of the buffs, whether the stats panel is open or not. Left of the score, and under it as far as the frame rate. Between the rows of the scoreboard.
- **Settings:** HUD, minimap, chat and shop each have their own size; the minimap and teammates can be on the left ([wiki, Settings](https://wiki.leagueoflegends.com/en-us/Settings)).
- **The score bar** doesn't follow the HUD size: two players with different sizes have it in the same place.
- **Sides and colours:** the blue side is on the left for everyone, and your own team is blue for you. A player on the red side has a red number on the left and a blue one on the right ([1](https://www.youtube.com/watch?v=-e4TdHx_Tlk), [2](https://www.youtube.com/watch?v=RhN2NbRQnz0)).

## The look: one thin line

White Barlow and one thin line that touches what it speaks about, as in the app's curve and rune paths. No box, logo or name.

| | |
|---|---|
| Text | Barlow SemiBold, white (the objective timers grey, like the score above them), while playing never under 15 px on screen at any HUD size: with its line that's the 18 px Microsoft asks for on a PC ([XAG 101](https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/101)) |
| On any background | A dark edge around every line and letter, not a box: outlines and shadows are the advice where a plain background isn't possible ([Game Accessibility Guidelines](https://gameaccessibilityguidelines.com/provide-high-contrast-between-text-ui-and-background/)) |
| Colour | Green and red only for good and bad, blue and red only for the teams. Never alone: the curve goes up or down, a lead grows left or right, numbers have a sign |
| Theme | Changes only the light colour: the outline on the button, the saving line, the key badges and "up". Text, green, red and dark edges stay |
| Motion | None. Marks come and go at once |
| Cost | Lines, text and icons, drawn once per change. No blur. A timer is drawn once a minute until its last one |

**Why not League's look:** Riot's rules say products can't "closely resemble Riot's games or products in style or function" ([general policies](https://developer.riotgames.com/policies/general)). A mark that passes for League's own argues against us when registering.

**Turned down:** *small cards* put a dark box over the scoreboard's spell icons and hide the art on the loading screen; *words only* looks like any app.

## How others do it

- **Blitz:** a see-through table with its logo, about five rows of statistics; gold leads as an arrow and a number on the scoreboard's middle line, partly over the items; timers on the minimap; the next skill lit with an arrow above it ([pictures](https://blitz.gg/lol/overlays)).
- **OP.GG:** dark rounded panels for statistics and gold, timers on the minimap ([pictures](https://op.gg/desktop/en/overlays/lol)).
- **Porofessor:** a wide panel over the middle of the game, and a table of live statistics ([pictures](https://www.overwolf.com/app/trebonius-porofessor.gg)).
- **What we take:** Blitz's places, on the HUD part they belong to. **What we don't:** panels of statistics.
- Found by the research helpers, not opened by us: complaints are mostly about ads, frame rate and overlays that can't be switched off.

## Riot's rules that touch this

From [League's developer page](https://developer.riotgames.com/docs/lol): overlays may show "static data that is available prior to the game", and not "game-session-specific information that would be previously unknown to the player" or "dictate player decisions". The loading tip, the curve and the item order are known before the game. Gold leads, minions and the next skill are worked out from the game itself; spec section 9 has the decision to keep them.

## Not verified

- Nothing was tried in a running League. The loading screen, playing and levelling up were checked against real frames; the scoreboard only against Blitz's picture, so its size at another HUD setting is open, and that the blue side is on the left there too is taken from the score.
- Minimap or teammates on the left, 16:10 and 21:9.
- Whether the line is noticed in time at a level-up.
