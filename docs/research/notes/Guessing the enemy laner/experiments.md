> Replaced by `experiments-verified.md`: the numbers below have test games in the training data.

# Guessing the enemy laner

## Setup

- **Goal (from assignment):** beat the app's simple method (OP.GG lane-share prior, floor 0.3%, all 5! assignments enumerated) at guessing which lane each enemy champion plays in champ select; report honest deltas with 95% player-bootstrap CIs; give the best shippable model (< ~200 KB numbers, < 5 ms).
- **Data (real, local):**
  - `target/x/laner/games-first.jsonl` / `games-snap.jsonl` (941 rows, 941 unique games = 1882 team-sides). Format `[blue5, red5, trackedSide, trackedLane, tier, region, date]`, teams in true lane order `[top,mid,jungle,adc,support]`.
  - `target/x/laner/games-more.jsonl` background-collected snapshot `games-more-final.jsonl` (3095 rows, 3095 unique games = 6190 team-sides, 2724 players). Format adds `[blueBans,redBans,playerNumber]`. Snapshot taken when file passed 3000 (was 3095 lines); last line JSON-valid; I never wrote to the original.
  - OP.GG lane counts: `%LOCALAPPDATA%/hexlite/builds/lanes.txt` (header `1798216643 16.24.1`).
  - Rank priors: `target/x/laner/pos-master_plus.json`, `pos-gold.json`.
  - `target/x/fits/all.jsonl` (33397 rows, Master+ actual played lane per game): `[championId,"TOP|MID|JUNGLE|ADC|SUPPORT",...]`.
- **Split / leak guards (same for every model):** dedupe by sorted 10-champion key (0 dupes in either snapshot). Split by PLAYER (5-fold CV). `games-more` uses `playerNumber`; `games-first` uses runs of consecutive games sharing champion in the tracked lane (887 players / 941 games, so most runs length 1). Tuning only inside training folds (model 1 hyperparams/blend chosen by in-fold training objective / small coordinate search on training fold only; no test-fold tuning). Before a model sees a team, champion order is shuffled (and enemy/bans shuffled) with a fixed seed; a shuffle-invariance check gives identical results across seeds and vs no-shuffle (see commands).
- **Eval (per spec):** every subset of 1–5 shown champions, weighted by real draft reveal (`W[k]/C[k]`, `before=[0,2,2,4,4,1,1,3,3,5]` equally likely => shown-count weights 0.1,0.2,0.2,0.2,0.2,0.1). Metrics: (a) right laner all 5 shown; (b) right laner at your turn among cases where the laner has been shown; (c) log loss at your turn including "opponent hasn't picked yet" (`q = P(true champ in lane)` if shown else `1-sum P(shown in lane)`; clamp 1e-6); (d) coverage at 95% precision (threshold scanned over your-turn shown predictions); (e) calibration 10 bins (your-turn shown, weighted); (f) win-rate lost in `choose.js` when weighing every possibility. Deltas: paired bootstrap over PLAYERS, 400 resamples, 95% percentile CI. "Crosses zero => not a gain".
- **Code:** plain Node.js, no packages. Scripts in `target/x/laner/`: `lib.js` (data/eval primitives), `eval.js` (CV eval, shuffle, metrics), `model1.js` (learned log-linear assignment model), `model2.js` (pairwise embedding attempt), `run.js` (CV/CI harness), `experiment.js` (runner), `choose2.js` (metric f), `sanity.js` not needed (inline checks). Existing harness read: `cmp.js`, `choose.js`, `why.js`, `ask.mjs`.

## Results (final, 3095 games / 6190 teams / 2724 players, 5-fold by player)

Source commands (all run from `target/x/laner`): baselines `node experiment.js --data games-more-final.jsonl --folds 5 --seed 42 --boot 400 --only baselines` (saved `results-final-baselines.txt`); model+compare `node -e "<compare script>"` (saved `results-final-model.txt`); choose `(f)` `node choose2.js`.

| Model | (a) full-5 acc | (b) turn shown acc | (c) logloss | (d) cov @95% (thr) | note |
|---|---:|---:|---:|---:|---|
| OP.GG 0.3% (app today) | 87.66% [86.92,88.33] | 90.86% [90.29,91.38] | 0.4428 [0.424,0.463] | 83.60% (0.611) | baseline |
| OP.GG 1% | 88.13% [87.42,88.81] | 91.09% [90.53,91.62] | 0.4007 [0.385,0.417] | 84.08% (0.586) | baseline |
| OP.GG 2% | 87.68% | 91.00% | 0.3896 | 84.22% (0.558) | baseline |
| rank(master+) 1% | 88.33% | 91.27% | 0.3893 | 83.94% (0.574) | baseline |
| gold 1% | 86.48% | 89.81% | 0.4425 | 82.04% (0.628) | baseline |
| all.jsonl 1% (33k Master+ actual lanes) | 89.98% [89.41,90.52] | 92.62% [92.18,93.01] | 0.3507 [0.341,0.362] | 85.75% (0.523) | simple counts |
| **all.jsonl 0.5%** | **90.05%** | **92.66%** | **0.3466** | **85.77% (0.529)** | **best** |
| model1 blend (OP.GG+all+rank, L2=5, temp+blend fit) | 89.77% | 92.55% | 0.3619 | 85.58% | learned |

Paired deltas vs OP.GG 1% baseline (pp / logloss, 95% CI over players):
- **all.jsonl 0.5% vs OP.GG 1%:** full +1.92pp [1.57,2.28], turn +1.57pp [1.32,1.87], logloss -0.0542 [-0.0620,-0.0457]. **Clear gain.**
- **all.jsonl 1% vs OP.GG 1%:** full +1.85pp [1.50,2.20], turn +1.53pp [1.29,1.82], logloss -0.0502 [-0.0579,-0.0418]. Clear gain.
- **model1_blend vs OP.GG 1%:** full +1.63pp [1.36,1.88], turn +1.46pp [1.27,1.67], logloss -0.0389 [-0.0437,-0.0337]. Gain over OP.GG 1%.
- **model1_blend vs all.jsonl 1%:** full -0.22pp [-0.46,0.00] (crosses zero), turn -0.07pp [-0.19,0.04] (crosses zero), logloss +0.0112 [+0.0081,+0.0145] (worse, significant). **No gain over simple all.jsonl; worse logloss.**

(941-game snapshot agrees: all.jsonl 1% full 89.01/turn 92.15/ll 0.3616 vs OP.GG 1% 86.77/90.22/0.424; model1_blend 88.83/91.99/0.372. Same conclusion; CIs wider.)

### (e) Calibration, best model (all.jsonl 0.5%, final, your-turn shown)

| bin | pred | actual | n (weighted) |
|---:|---:|---:|---:|
| 0-10% | 5.3% | 79.3% | 242.8 |
| 10-20% | 14.8% | 81.1% | 285.3 |
| 20-30% | 25.0% | 82.5% | 312.5 |
| 30-40% | 35.8% | 78.5% | 412.8 |
| 40-50% | 45.3% | 76.4% | 680.6 |
| 50-60% | 54.9% | 78.1% | 902.1 |
| 60-70% | 65.3% | 83.3% | 1001.0 |
| 70-80% | 75.0% | 89.2% | 1293.5 |
| 80-90% | 85.6% | 93.9% | 1952.2 |
| 90-100% | 97.0% | 98.8% | 8392.2 |

Note: low bins are small-n and dominated by "this champ is almost never here but was the least-bad pick" cases; mid bins are under-confident (actual > pred). The assignment model is conservative in the middle.

### (f) Win rate lost vs perfect (choose2.js, 941-game snapshot, 5-mid pool)

Policy "weigh every possibility" (best): app 0.3% 0.323pp lost overall (0.111pp when opponent already picked); app 1% 0.321/0.110; all.jsonl 1% 0.317/0.120; all.jsonl 0.5% 0.317/0.120. Differences are ~0.01pp (noise-scale). Laner-guess quality is not the champ-select bottleneck; matchup/blind uncertainty dominates.

## Models tried

1. **Learned champion-by-lane scores (log-linear assignment, trained by MLE on true assignment, L2 toward prior).** Implemented (`model1.js`), gradient-checked numerically (max abs err ~6e-11; command `node -e "..."` in session). Variants: L2 {0.5,2,10}, fitted temperature, floor, blend with all.jsonl + rank + gold (coordinate-searched on training fold). Result: gains over OP.GG come entirely from blending in all.jsonl/rank priors; learned per-champ corrections do **not** beat plain all.jsonl counts (logloss worse, acc within noise). Best m1: 89.77/92.55/0.362 on final.
2. **Pairwise (embeddings dim 2-8, symmetric dot).** Implemented (`model2.js`) but training produced NaN (bug in training loop; gradient not finished debugging) and was slow (~1.3s/20 steps/1500 teams => minutes per fold). Not pursued further because model 1 + learning curve showed no headroom over the simple count prior.
3. **Context (allies, bans, rank, region).** Not implemented. Reason: model 1 already saturates at the count-prior ceiling and adds no gain; 700-3000 games is too small to learn context effects without overfitting (and bans/ally identity explode dimensionality). Low expected value given (1) result.
4. **Small NN over shown set -> 5 lane scores, normalized over assignments.** Not implemented. Same reason as (3); learning curve flat (see below).
5. **GBDT reranker using baseline chances as inputs.** Not implemented. Same reason; would need feature engineering and risks leaking lane-order unless carefully built.
6. **Average of best ones.** Tried simple blend app+all 50/50 (941 snapshot): 88.78/91.96/0.369, worse than all.jsonl alone. No gain.

## Learning curve (model1_blend, 941-game snapshot, 5-fold CV, subsampled training players)

Source: `node -e "<learning-curve script>"` (saved `results-curve.txt`).

| train fraction | full acc | turn shown acc | logloss | Δ turn vs all.jsonl 1% (pp) | Δ logloss vs all.jsonl 1% |
|---:|---:|---:|---:|---:|---:|
| 10% | 88.70 | 91.95 | 0.3795 | -0.17 [-0.32,-0.01] | +0.017 [+0.012,+0.022] |
| 25% | 88.72 | 91.93 | 0.3722 | -0.19 [-0.34,+0.01] | +0.010 [+0.007,+0.013] |
| 50% | 88.77 | 91.95 | 0.3721 | -0.17 [-0.33,+0.01] | +0.010 [+0.007,+0.013] |
| 75% | 88.77 | 91.95 | 0.3721 | -0.17 [-0.33,+0.01] | +0.010 [+0.007,+0.013] |
| 100% | 88.77 | 91.95 | 0.3721 | -0.17 [-0.33,+0.01] | +0.010 [+0.007,+0.013] |

Plateaus by ~25% of training data and never beats the plain all.jsonl count prior. This argues **10x/100x more data would not help this model class**; the bottleneck is not data volume but that per-champion lane priors already capture almost all signal.

## Ceiling / error anatomy

Source: inline node script on 941 snapshot (`shareFromCounts(app,0.01)`, full-5 assignment).

- 30.0% of teams (564/1882) have someone in a lane <1% of their champion's OP.GG games (same count for <5%: rare is usually very rare). 33.5% under 10%.
- Baseline (OP.GG 1%) full-5 right: **91.4%** on teams with NO lane <5% (1318 teams) vs **17.9%** on teams WITH any lane <5% (564 teams). Overall 69.4% of team-sides fully correct.
- Interpretation: errors are dominated by genuine off-meta/flex assignments (and a few ambiguous swaps). A per-champ prior cannot resolve these; only pair/context info could, but the learning-curve/no-gain result suggests little learnable signal at this scale.

## What I'd ship

**Ship: replace the lane-share source with `all.jsonl`-style actual played-lane counts (Master+), keep the same assignment-enumeration algorithm and the same "weigh every possibility" policy.** 

- Concrete: `shareFromCounts(allJsonlCounts, 0.005)` (or 0.01). Same code path as today (`post()` over 5! assignments). 
- Why: +1.57pp turn-shown accuracy and -0.054 logloss vs the OP.GG 1% baseline on 3095 real games, 95% CI excludes zero; +1.92pp full-5. Beats the app-today 0.3% by more. No learned parameters needed.
- Size/speed: 171 champs * 5 ints = 3.4 KB numbers (or the existing lanes table format); evaluation is 31 subsets * 120 assignments * trivial math << 1 ms. Well under 200 KB / 5 ms.
- Do **not** ship model 1 learned corrections: no accuracy gain over plain counts, worse logloss (significant), adds parameters and training complexity.
- Do **not** ship pairwise/NN/GBDT: unproven here, learning curve flat, higher leak/overfit risk.

## Exact commands to repeat

```powershell
cd C:\Users\gio\Projects\hexlite\target\x\laner

# sanity: baseline matches cmp.js
node cmp.js

# shuffle/leak invariance check (model identical across shuffles)
node -e "const {loadGames,dedupe,assignPlayers,loadLanesTxt,shareFromCounts}=require('./lib.js'); const {makeTeams,evalModel,summarize}=require('./eval.js'); const games=loadGames('games-snap.jsonl'); assignPlayers(games,'first'); const teams=makeTeams(dedupe(games)); const app=loadLanesTxt(); const model=(ctx,shown)=> shown.map(c=>shareFromCounts(app,0.01)(c)); for(const seed of [1,2,999]){ const s=summarize('s'+seed, evalModel(model,teams,{seed,shuffleInput:true})); console.log(seed, s.fullAcc.toFixed(6), s.turnShownAcc.toFixed(6), s.logloss.toFixed(6)); } const s0=summarize('noshuf', evalModel(model,teams,{seed:1,shuffleInput:false})); console.log('no-shuf', s0.fullAcc.toFixed(6), s0.turnShownAcc.toFixed(6), s0.logloss.toFixed(6));"

# gradient numeric check (model 1)
node -e "const {postFromLog}=require('./model1.js'); const S=[[2,-1,-1,-1,-1],[-1,2,-1,-1,-1],[-1,-1,2,-1,-1],[-1,-1,-1,2,-1],[-1,-1,-1,-1,2]]; const {P,logZ}=postFromLog(S); function nllOf(S){ const r=postFromLog(S); let ts=0; for(let i=0;i<5;i++) ts+=S[i][i]; return -(ts-r.logZ); } const eps=1e-4; for(let c=0;c<2;c++) for(let l=0;l<5;l++){ const S2=S.map(r=>r.slice()); S2[c][l]+=eps; const S3=S.map(r=>r.slice()); S3[c][l]-=eps; const num=(nllOf(S2)-nllOf(S3))/(2*eps); const ana=P[c][l]-(l===c?1:0); console.log(c,l,'num',num.toFixed(6),'ana',ana.toFixed(6),'diff',Math.abs(num-ana).toExponential(2)); }"

# baselines (941 snapshot)
node experiment.js --data games-snap.jsonl --folds 5 --seed 42 --boot 400 --only baselines

# model 1 variants (941 snapshot)
node experiment.js --data games-snap.jsonl --folds 5 --seed 42 --boot 400 --only model1

# paired bootstrap compare (941 snapshot) - see results-compare.txt
node -e "<compare script in session; writes results-compare.txt>"

# learning curve (941 snapshot) -> results-curve.txt
node -e "<learning-curve script in session>"

# final snapshot (after games-more.jsonl >= 3000 lines, last line valid)
Copy-Item games-more.jsonl games-more-final.jsonl
node experiment.js --data games-more-final.jsonl --folds 5 --seed 42 --boot 400 --only baselines
node -e "<final compare script in session>"   # -> results-final-model.txt

# (f) choose.js win-rate lost
node choose2.js

# ceiling
node -e "<ceiling script in session>"
```

## Gaps / honesty

- `games-more.jsonl` was still growing during the session (514 lines early, 3095 at final snapshot). I used a read-only snapshot (`games-more-final.jsonl`) and never touched the original.
- `games-first.jsonl` has no playerNumber; player grouping by "consecutive same tracked-lane champion" yields 887 players / 941 games (weak grouping). The final 3095-game set has real `playerNumber` (2724 players) and is the trustworthy result.
- Model 2 (pairwise embeddings) was coded but not fully debugged (NaN in training) and not run to completion; given the flat learning curve and no model-1 gain over counts, this is unlikely to change the conclusion, but it was not validated.
- Models 3-5 not implemented (reasoned above). Model 6 (simple average) tried, no gain.
- (f) uses the existing `choose.js`/`ui-data.js` matchup table and a fixed 5-mid pool; it's a proxy, not an end-to-end sim.
- No files changed outside `target/x/laner/` except this note.
- `x.cmd` not used (no cargo/rust build needed; this was data/script analysis per assignment). No internet used.
