# Local experiments, rerun and corrected by the coordinator (25 December 2026)

**This file replaces the numbers and conclusions in `experiments.md` wherever they differ.** Problems found in `experiments.md`:
- Its test games were partly inside its training counts: 222 of the test games were in `target/x/fits/all.jsonl` (whole games of ten rows). They are removed here.
- It reports 2,724 "players"; the new games come from 251 followed players. Folds and intervals here use the right player.
- Its "can be 95% sure" column (about 84%) could not be repeated. Here the figure is 34-38%, because the claim is counted at every stage of the draft, not only with five shown.
- It did not finish the pairwise, context and neural models. They are done here. Gradient boosted trees were NOT tried by anyone.
- Its "30% of teams have a rare lane" used OP.GG's list, where unlisted lanes count as zero. With real counts it is 13.2%.

## Setup
- 4,021 different ranked solo games (8,042 teams), late November to 25 December 2026, EUW, NA, KR, EUNE; about two thirds Master and up, one third Diamond, under 1% Emerald. From OP.GG's MCP server, with real positions. No names kept.
- Extra training games: 2,590 whole games from the build sample, after removing the 222 that are also test games.
- 5 folds by followed player; settings tuned on a different fold; intervals (95%) from a paired bootstrap over players.
- "Turn" weighs the draft as it is when it's your pick: 0,2,2,4,4 enemies shown on blue, 1,1,3,3,5 on red, lanes random in the order (assumption: no public data on which lanes pick late since pick order swaps).
- "Enemy teams only" tests just the team facing the followed player. It gives the same gain, so followed players' habits don't cause it.

## Results, all teams
| Method | Right, all five shown | Right at your turn, laner shown | Log loss | Against the app: right, five shown |
|---|---|---|---|---|
| The app today: OP.GG list, 0.3% for unlisted lanes | 87.38% | 90.68% | 0.4468 | |
| OP.GG list, 1% for unlisted lanes | 87.84% | 90.91% | 0.4053 | +0.46 [+0.34, +0.60] |
| OP.GG rates for Master and up, 1% | 88.07% | 91.08% | 0.3936 | +0.67 [+0.41, +0.97] |
| **OP.GG list, unlisted lanes filled from counted games** | **89.89%** | **92.63%** | **0.3466** | **+2.50 [+2.16, +2.85]** |
| Counted games, pulled toward OP.GG | 89.95% | 92.69% | 0.3431 | +2.56 [+2.21, +2.93] |
| + learned score per champion and lane | 89.97% | 92.68% | 0.3433 | +2.58 |
| + learned pairs of teammates | 89.92% | 92.66% | 0.3433 | +2.54 |
| + your team's champions and lanes, and enemy bans | 89.94% | 92.67% | 0.3431 | +2.55 |
| Small neural net over the shown champions | 89.98% | 92.69% | 0.3433 | +2.59 |
| All of these together | 89.95% | 92.67% | 0.3430 | +2.56 |
| Average of three models | 89.94% | 92.67% | 0.3432 | +2.55 |

- Every trained model against plain counting: difference within about 0.1 points and every interval includes zero. **No trained model beats counting.**
- The context model was even given all five allied champions, more than you know at your turn.
- Enemy teams only: app 88.06%, counting 90.32% (+2.24 [+1.86, +2.67]).

## Can the trained models learn at all? (controls)
- Slopes checked against small numeric steps on 200 weights: worst difference 1.7e-5.
- With all lane rates hidden, learned lane scores bring log loss from 1.155 to 0.392, and teammate pairs alone to 0.506.
- With a planted pattern between bot and support, the pairs model finds it (0.532 to 0.460). So the lack of gain on real games means there is little such pattern to use, not that the training is broken.

## Where the gain comes from
OP.GG's lane list leaves out lanes a champion is rarely played in (Ahri is listed only in mid). People do play them: in 13.2% of teams someone is in a lane that makes up under 5% of their champion's games, in 2.9% under 1%. Keeping OP.GG's numbers and filling only the missing lanes gives almost the whole gain (+2.50 of +2.56).

## Other ranks
- Diamond and Emerald games, with counts from Master games only: 89.19% to 91.30% (+2.10 [+1.61, +2.74]). Filling the gaps that way: 91.34% (+2.15 [+1.67, +2.72]). So the gain carries over one rank step.
- Starting from OP.GG's GOLD rates on the same high-rank games, filling the gaps gives 86.26% to 89.59%.
- NOT tested: real games below Emerald. No source of such players was found, as the leaderboards start at Master.

## Would more games help?
Right with five shown, by share of the training games used: 10% 89.31, 25% 89.64, 50% 89.87, 100% 89.95. Nearly flat: about 600 games already give most of it.

## What it is worth when choosing a champion
Pool of five mids, matchup win rates from OP.GG, scored against the real opponent. Win rate lost compared with knowing the opponent:
| How the guess is used | All moments | When it's unclear |
|---|---|---|
| Always the safest pick | 0.505 | 0.491 |
| The app today: bet on the likeliest from 40% | 0.357 | 0.445 |
| Only when 80% sure | 0.373 | 0.491 |
| Weigh every enemy, today's rates | 0.323 | 0.357 |
| **Weigh every enemy, new rates** | **0.316** | **0.343** |
The new way gains 0.041 points of win rate over the app today [0.034, 0.048]. Real but tiny. The larger benefit is naming the right opponent, so the right matchup advice shows.

## What is left
With the new rates, teams without a very rare lane (under 5%) are right 93.8% of the time, teams with one 64.8%.

## To repeat
In `target/x/laner` (not in git): `node train.js <0-4>`, `node table.js`, `node control.js 0 1 control`, `node ship.js source|gold|rank|choose|ceiling`, learning curve `node train.js <0-4> 0.1 counts` then `node table.js -0.1`.

## Correction to earlier advice
Earlier on 25 December the user was told about 87% was the ceiling because rare lanes can't be predicted. That was wrong: the list itself was missing those lanes.
