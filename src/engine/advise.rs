//! Who you're up against, what's known about it, and the advice put together from that.

use super::*;

pub(super) fn counters_key(champion: i64, lane: usize) -> String { format!("vs-{champion}-{}", draft::LANES[lane]) }

/// Tip, items and rune pages for one enemy. The lane comes first, so that all enemies in it can be listed.
pub(super) fn guide_key(champion: i64, enemy: i64, lane: usize) -> String { format!("guide-{champion}-{}-{enemy}", draft::LANES[lane]) }

/// A locked teammate's commonest partners in your lane.
fn pairs_key(ally: i64, ally_lane: usize, lane: usize) -> String { format!("pairs-{ally}-{}-{}", draft::LANES[ally_lane], draft::LANES[lane]) }

/// One thing this draft still needs for the whole role's odds.
enum Want { /** An enemy's own table, asked with his commonest opponent so the shared cache is hit. */ Table(i64, usize), /** A locked teammate's partners in this lane. */ Pairs(i64, usize, usize) }

impl Want { fn key(&self) -> String { match *self { Want::Table(e, lane) => counters_key(e, lane), Want::Pairs(a, al, lane) => pairs_key(a, al, lane) } } }

/// When a saved file last changed, and how large it was.
type Changed = (SystemTime, u64);

/// What's read from disk for the advice, kept parsed while a file's time and size are unchanged, so that
/// hovering does not read and parse the same files again (the settings cache's key: stat, reuse while unchanged).
#[derive(Default)]
pub(super) struct Parsed {
    counters: HashMap<String, (Changed, Arc<Vec<(i64, i64, i64)>>)>,
    extras: HashMap<String, (Changed, String, Arc<Extra>)>,
    meta: HashMap<String, (Changed, u64, String)>,
    lanes: Option<(Changed, u64, String, Arc<Lanes>)>,
}

impl Engine {
    /// Drop what was read for this draft; the next one reads it fresh.
    pub(super) fn clear_parsed(&self) { *self.parsed.lock().unwrap_or_else(|p| p.into_inner()) = Parsed::default(); }

    #[cfg(test)]
    pub(super) fn cached(&self) -> usize { let p = self.parsed.lock().unwrap_or_else(|p| p.into_inner()); p.lanes.is_some() as usize + p.counters.len() + p.extras.len() + p.meta.len() }

    /// What's saved about a champion into the first of its common opponents that anything is known about.
    pub(super) fn guide(&self, champion: i64, lane: usize) -> Option<Arc<Extra>> {
        self.common(champion, draft::LANES[lane], 5).into_iter().find_map(|e| self.extra(&guide_key(champion, e, lane)).map(|(_, e)| e))
    }

    /// The champions met most in a lane.
    pub(super) fn common(&self, but: i64, lane: &str, n: usize) -> Vec<i64> {
        let (Some(lane), Some((lanes, _))) = (draft::lane(lane), self.known_lanes()) else { return vec![] };
        // By games in the lane, which is the same order as by share: the total is the same for all.
        let total = lanes.total(lane);
        let games = |c: i64| lanes.0.get(&c).map_or(0, |l| l[lane].0);
        let mut all: Vec<i64> = lanes.0.keys().copied().filter(|&c| c != but && total > 0 && games(c) > 0).collect();
        all.sort_by(|a, b| games(*b).cmp(&games(*a)).then(a.cmp(b)));
        all.truncate(n);
        all
    }

    pub(super) fn table(&self, champion: i64, lane: usize) -> Option<Vec<(i64, i64, i64)>> { self.counters(&counters_key(champion, lane)).map(|rows| (*rows).clone()) }

    /// A counters table, parsed again only when its file changed.
    fn counters(&self, key: &str) -> Option<Arc<Vec<(i64, i64, i64)>>> {
        let at = cache::modified(&self.home, key);
        let mut kept = self.parsed.lock().unwrap_or_else(|p| p.into_inner());
        let Some(at) = at else { kept.counters.remove(key); return None };
        if let Some((t, rows)) = kept.counters.get(key) && *t == at { return Some(rows.clone()) }
        let Some(rows) = cache::load(&self.home, key).and_then(|s| matchup::load_counters(&s.text)) else { kept.counters.remove(key); return None };
        let rows = Arc::new(rows);
        kept.counters.insert(key.to_string(), (at, rows.clone()));
        Some(rows)
    }

    /// A guide and the patch it was saved under, parsed again only when its file changed.
    fn extra(&self, key: &str) -> Option<(String, Arc<Extra>)> {
        let at = cache::modified(&self.home, key);
        let mut kept = self.parsed.lock().unwrap_or_else(|p| p.into_inner());
        let Some(at) = at else { kept.extras.remove(key); return None };
        if let Some((t, patch, e)) = kept.extras.get(key) && *t == at { return Some((patch.clone(), e.clone())) }
        let Some((patch, e)) = cache::load(&self.home, key).and_then(|s| Extra::load(&s.text).map(|e| (s.patch, e))) else { kept.extras.remove(key); return None };
        let e = Arc::new(e);
        kept.extras.insert(key.to_string(), (at, patch.clone(), e.clone()));
        Some((patch, e))
    }

    /// A saved answer's own time and patch, read again only when its file changed.
    fn meta(&self, key: &str) -> Option<(u64, String)> {
        let at = cache::modified(&self.home, key);
        let mut kept = self.parsed.lock().unwrap_or_else(|p| p.into_inner());
        let Some(at) = at else { kept.meta.remove(key); return None };
        if let Some((t, saved, patch)) = kept.meta.get(key) && *t == at { return Some((*saved, patch.clone())) }
        let Some(s) = cache::load(&self.home, key) else { kept.meta.remove(key); return None };
        let (saved, patch) = (cache::now().saturating_sub(s.age), s.patch);
        kept.meta.insert(key.to_string(), (at, saved, patch.clone()));
        Some((saved, patch))
    }

    /// Whether a saved answer is from this patch and less than a day old. In a game any will do: only what's missing is asked for then.
    pub(super) fn fresh(&self, key: &str, patch: Option<&str>) -> bool {
        let playing = self.lock().view.phase == Phase::Game;
        self.meta(key).is_some_and(|(saved, at)| playing || cache::now().saturating_sub(saved) < FRESH_LANES && Some(at.as_str()) == patch)
    }

    /// Whether to ask for the lane list: it's missing, or old and there's no game on.
    pub(super) fn lanes_due(&self, lanes: Option<&(Arc<Lanes>, bool)>) -> bool { lanes.is_none_or(|l| !l.1 && self.lock().view.phase != Phase::Game) }

    /// The lane list, parsed again only when its file changed.
    fn lanes(&self) -> Option<(Arc<Lanes>, bool)> {
        let (at, mine) = (cache::modified(&self.home, "lanes"), self.patch());
        let mut kept = self.parsed.lock().unwrap_or_else(|p| p.into_inner());
        let Some(at) = at else { kept.lanes = None; return None };
        if let Some((t, saved, patch, lanes)) = &kept.lanes && *t == at {
            return Some((lanes.clone(), cache::now().saturating_sub(*saved) < FRESH_LANES && *patch == mine))
        }
        let Some(s) = cache::load(&self.home, "lanes") else { kept.lanes = None; return None };
        let Some(lanes) = Lanes::load(&s.text) else { kept.lanes = None; return None };
        let (saved, patch, lanes) = (cache::now().saturating_sub(s.age), s.patch, Arc::new(lanes));
        let fresh = cache::now().saturating_sub(saved) < FRESH_LANES && patch == mine;
        kept.lanes = Some((at, saved, patch, lanes.clone()));
        Some((lanes, fresh))
    }

    #[cfg(test)]
    pub(super) fn versus(&self) -> Option<Arc<Versus>> { self.lock().versus.clone() }

    /// The player says who they're up against.
    pub fn set_enemy(self: &Arc<Self>, champion: i64) {
        // Another enemy has its own pages; what you chose is found again among them.
        { let mut i = self.lock(); i.chosen_enemy = Some(champion); if !i.view.pick.locked && let Play::Usual(way @ Way::Page(_), _) = &mut i.view.play { *way = Way::Usual } }
        self.face(true);
    }

    pub(super) fn drafted(self: &Arc<Self>, enemies: Vec<i64>, board: Board) {
        let (turned, new) = {
            let mut i = self.lock();
            if i.enemies == enemies && i.board == board { return }
            let (turned, new) = (i.board.act != board.act, i.enemies != enemies && !enemies.is_empty());
            // What came of the last turn says nothing about this one.
            if turned { i.view.sent = None }
            (i.enemies, i.board) = (enemies, board);
            (turned && i.board.act.is_some(), new)
        };
        self.face(true);
        if new { let me = self.clone(); std::thread::spawn(move || me.get_foes()); }
        if turned { self.look_whom_you_own() }
    }

    /// Work out the lane opponent from what's saved, and with `ask` have the worker get the rest.
    pub(super) fn face(self: &Arc<Self>, ask: bool) {
        if !self.matchups { return }
        let _sp = span("engine.face");
        let (champion, lane, enemies, chosen, lanes, on, patch) = {
            let i = self.lock();
            (i.view.pick.champion, draft::lane(&i.view.position), i.enemies.clone(), i.chosen_enemy, i.lanes.clone(),
                i.view.mode == "ranked" && i.view.open(), i.view.statics.as_ref().map(|s| s.version.clone()))
        };
        let (Some(lane), true) = (lane, on) else {
            let missing = self.unknown_on_bench().is_some();
            { let mut i = self.lock(); (i.versus, i.partner, i.chances) = (None, None, vec![]); i.curious |= ask && missing }
            self.advise();
            return if ask && missing { self.work() }
        };
        let lanes = lanes.or_else(|| self.known_lanes());
        // Before the enemy shows, lanes only help to rank the pool.
        let look = self.lock().view.look;
        let alone = champion > 0 && look.alone(chosen);
        let mut missing = self.lanes_due(lanes.as_ref()) && (!enemies.is_empty() || alone || !self.lock().pool.is_empty());
        // Rune pages and items to choose from come with a guide, also while there's nobody to play against.
        missing |= alone && self.guide(champion, lane).is_none();
        // Whom it beats is most of what a champion's own screen says, so that has to be of this patch.
        missing |= alone && look == Look::Browse && self.common(champion, draft::LANES[lane], 1).first().is_some_and(|&e| !self.has_guide(champion, e, lane, patch.as_deref()));
        // Named only when it's clear or the player says so: until then nothing in the build may lean on a guess.
        let enemy = chosen.filter(|c| enemies.contains(c)).or_else(|| draft::laner(&enemies, lane, &lanes.as_ref()?.0));
        // Locked in before the enemy shows: the champion's usual other pages go into League until his are known.
        missing |= champion > 0 && enemy.is_none() && self.lock().view.pick.locked && self.guide(champion, lane).is_none();
        let mut chances: Vec<(i64, f64)> = match &lanes { Some((l, _)) if enemy.is_none() => enemies.iter().copied().zip(draft::chances(&enemies, lane, l)).collect(), _ => vec![] };
        chances.sort_by(|a, b| b.1.total_cmp(&a.1));
        if chances.first().is_none_or(|c| c.1 < draft::MAYBE) { chances.clear() }
        // The likeliest one's guide is fetched ahead, and with it how this champion does into all of them.
        if let (Some(c), true) = (chances.first(), champion > 0) { missing |= !self.has_guide(champion, c.0, lane, patch.as_deref()) }
        // The whole role is ranked against both teams: the laner's table, likely laners' while unclear, then pairs.
        missing |= self.want(lane, patch.as_deref(), enemy, &chances).is_some();
        // While looking a champion up, the enemies are only those to choose from.
        let partner = draft::partner_lane(lane).filter(|_| self.lock().view.look != Look::Browse).and_then(|l| draft::laner(&enemies, l, &lanes.as_ref()?.0)).filter(|p| Some(*p) != enemy);
        let versus = lanes.zip(enemy).map(|((lanes, _), enemy)| {
            let (table, tip) = if champion > 0 {
                missing |= !self.has_guide(champion, enemy, lane, patch.as_deref());
                (self.counters(&counters_key(champion, lane)), self.extra(&guide_key(champion, enemy, lane)).map(|(_, e)| e.tip.clone()))
            } else { (None, None) };
            let matchup = table.and_then(|c| c.iter().copied().find(|c| c.0 == enemy))
                .map(|(_, games, wins)| Matchup::new(games, wins, lanes.win_rate(champion, lane), lanes.win_rate(enemy, lane)));
            Arc::new(Versus { enemy, matchup, tip: tip.filter(|t| !t.is_empty()) })
        });
        {
            let mut i = self.lock();
            // Someone picked in the meantime; their own call has the answer.
            if i.enemies != enemies || i.view.pick.champion != champion || i.chosen_enemy != chosen { return }
            i.curious |= ask && missing;
            (i.versus, i.partner, i.chances) = (versus, partner, chances);
        }
        self.advise();
        if ask && self.unstudied().is_some() { self.lock().curious = true }
        if ask { self.work() }
    }

    /// Autofilled: a champion offered for this lane that nothing is known about, as it's none of yours. Nobody waits for it once you've picked.
    fn unstudied(&self) -> Option<i64> {
        let (a, lane) = { let i = self.lock(); if i.view.phase != Phase::Select || i.view.pick.locked { return None } (i.view.advice.clone(), draft::lane(&i.view.position)?) };
        a.choices.iter().filter(|_| a.filled).map(|c| c.0.champion).find(|&c| self.table(c, lane).is_none())
    }

    /// Everything about this lane is saved, from this patch and not too old.
    fn has_guide(&self, champion: i64, enemy: i64, lane: usize, patch: Option<&str>) -> bool {
        [counters_key(champion, lane), guide_key(champion, enemy, lane)].iter().all(|k| self.fresh(k, patch))
    }

    /// What this draft still needs for the whole role's odds, the first one: the enemy laner's table, while
    /// it's unclear each likely laner's (three at most), then each locked teammate's pairs. None when all is fresh.
    /// Only in champ select, ranked, and while the player hasn't locked in.
    fn want(&self, lane: usize, patch: Option<&str>, laner: Option<i64>, chances: &[(i64, f64)]) -> Option<Want> {
        let fresh = |key: &str| self.fresh(key, patch);
        let (likely, roles, never) = {
            let i = self.lock();
            if i.view.phase != Phase::Select || i.view.pick.locked || i.view.mode != "ranked" { return None }
            let likely: Vec<i64> = match laner { Some(e) => vec![e], None => chances.iter().filter(|c| c.1 >= draft::MAYBE).take(3).map(|c| c.0).collect() };
            (likely, i.board.roles.clone(), i.never.clone())
        };
        for e in likely {
            let w = Want::Table(e, lane);
            if fresh(&w.key()) || never.contains(&w.key()) { continue }
            if self.common(e, draft::LANES[lane], 1).first().is_none() { continue }
            return Some(w)
        }
        for &(ally, al) in &roles {
            let w = Want::Pairs(ally, al, lane);
            if fresh(&w.key()) || never.contains(&w.key()) { continue }
            return Some(w)
        }
        None
    }

    /// ARAM: the champions to choose from, yours first. Empty when there's nothing to swap with.
    pub(super) fn bench(&self) -> Vec<i64> {
        let i = self.lock();
        if i.view.mode != "aram" || i.view.phase != Phase::Select || i.view.pick.champion <= 0 || i.board.bench.is_empty() { return vec![] }
        let me = i.view.pick.champion;
        [me].into_iter().chain(i.board.bench.iter().copied().filter(|c| *c != me)).collect()
    }

    fn unknown_on_bench(&self) -> Option<i64> { self.bench().into_iter().find(|&c| self.saved(c, "aram", "").is_none_or(|s| !s.fresh || s.build.overall.is_none())) }

    pub(super) fn known_lanes(&self) -> Option<(Arc<Lanes>, bool)> {
        if let Some(l) = self.lock().lanes.clone().filter(|l| l.1) { return Some(l) }
        let l = self.lanes()?;
        self.lock().lanes = Some(l.clone());
        Some(l)
    }

    /// Put together what's saved about this draft. Asks nothing, so it's quick enough for every change.
    pub(super) fn advise(self: &Arc<Self>) {
        if !self.matchups { return }
        let _sp = span("advice.advise");
        let (view, versus, partner, chances, enemies, board, pool, pickable, lanes, played) = { let i = self.lock();
            (i.view.clone(), i.versus.clone(), i.partner, i.chances.clone(), i.enemies.clone(), i.board.clone(), i.pool.clone(), i.pickable.clone(), i.lanes.clone(), i.played.clone()) };
        let me = view.pick.champion;
        let from = (versus.clone(), enemies.clone());
        let mut a = Advice { versus: versus.as_deref().cloned(), partner, ..Default::default() };
        if view.phase == Phase::Select && view.mode == "ranked" { (a.board, a.own) = (board.clone(), pickable.clone()) }
        if let (Some(lane), "ranked", true) = (draft::lane(&view.position), view.mode.as_str(), view.open()) {
            let games = history::load(&self.home);
            let enemy = versus.as_ref().map(|v| v.enemy);
            let styled = styles::styled(me, draft::LANES[lane]);
            // The guides saved for this champion and lane, listed once and used for the items into him and for the styles.
            let mut keys = if me > 0 && (enemy.is_some() || styled) { cache::keys(&self.home, &format!("guide-{me}-{}-", draft::LANES[lane])) } else { vec![] };
            // While browsing, the enemies are only those to choose from, not a team.
            let facing: Vec<i64> = if view.look == Look::Browse { enemy.into_iter().collect() } else { enemies.clone() };
            (a.team, a.banning) = (counter::team(&facing), board.banning);
            a.mates = board.allies.clone();
            for c in &board.wanted { if !a.mates.contains(c) { a.mates.push(*c) } }
            let gone = |c: &i64| board.banned.contains(c) || board.taken.contains(c);
            let can = |c: &i64| !gone(c) && pickable.as_ref().is_none_or(|p| p.contains(c));
            // Yours are for other lanes when you're autofilled. Then it's what you know that fits here, and what's strong.
            a.filled = view.phase == Phase::Select && !pool.is_empty() && lanes.is_some() && !pool.iter().any(|(c, l)| draft::lane(l) == Some(lane) && can(c));
            let pool: Vec<i64> = match &lanes {
                Some((l, _)) if a.filled => picks::fill(lane, &played, l, &|c| can(&c) && !board.wanted.contains(&c), 5),
                _ => pool.iter().filter(|(c, l)| draft::lane(l) == Some(lane) && can(c)).map(|p| p.0).collect(),
            };
            let tables: Tables = pool.iter().chain(&[me]).filter_map(|&c| Some((c, self.table(c, lane)?))).collect();
            if let Some((lanes, _)) = &lanes {
                // The whole role, best first: every champion of the lane that can be picked, plus your own, minus
                // what teammates want. Only in champ select, and not while banning.
                let mut odds = Vec::new();
                if view.phase == Phase::Select && !board.banning {
                    let _sp = span("advice.odds");
                    let total: i64 = lanes.0.values().map(|l| l[lane].0).sum();
                    let mut candidates: Vec<i64> = lanes.0.keys().copied().filter(|&c| total > 0 && lanes.0[&c][lane].0 * 200 >= total && can(&c)).collect();
                    for &c in pool.iter().chain(&[me]) { if !candidates.contains(&c) { candidates.push(c) } }
                    candidates.retain(|&c| !board.wanted.contains(&c) || pool.contains(&c) || c == me);
                    // The laner's and likely laners' own tables, turned round for every candidate, and each teammate's pairs.
                    let mut all = tables.clone();
                    for &e in enemy.iter().chain(chances.iter().map(|c| &c.0)) { if let Some(t) = self.table(e, lane) { all.entry(e).or_insert(t); } }
                    let mut pairs: HashMap<i64, Vec<(i64, i64, i64)>> = HashMap::new();
                    for &(ally, al) in &board.roles {
                        if let Some(rows) = self.counters(&pairs_key(ally, al, lane)) { pairs.insert(ally, (*rows).clone()); }
                    }
                    let seen: Vec<(i64, f64)> = match enemy { Some(e) => vec![(e, 1.0)], None => chances.clone() };
                    odds = picks::odds(&candidates, &picks::Facing { lane, lanes, tables: &all, laner: enemy, chances: &seen, foes: &facing, mates: &board.roles, pairs: &pairs });
                }
                let mut list = match enemy { Some(e) => picks::against(&pool, e, lane, &tables, lanes), None => picks::early(&pool, lane, &tables, lanes) };
                // One of yours without a table of its own is in the enemy laner's.
                for c in list.iter_mut().filter(|c| enemy.is_some() && c.matchup.is_none()) { c.matchup = odds.iter().find(|o| o.champion == c.champion).and_then(|o| o.matchup) }
                if enemy.is_none() && chances.is_empty() && me > 0 && !view.pick.locked { a.late = picks::early(&[me], lane, &tables, lanes).first().and_then(|c| picks::late_pick(c, &list)) }
                // Once the laner is known or likely, the order fits the numbers shown; before that, blind-pick safety.
                let chance_of = |c: i64| odds.iter().find(|o| o.champion == c).map(|o| o.chance);
                let score = |c: &Choice| match enemy {
                    Some(e) => c.matchup.filter(|m| m.verdict.is_some()).and_then(|m| chance_of(c.champion).or(Some(matchup::adjusted(m.games, m.wins, lanes.win_rate(c.champion, lane), lanes.win_rate(e, lane))))),
                    None if !chances.is_empty() => chance_of(c.champion).or_else(|| picks::weighed(c.champion, &chances, lane, &tables, lanes)),
                    None => c.blind.as_ref().map(|b| 1.0 - b.chance / 2.0),
                };
                if enemy.is_some() || !chances.is_empty() { list.sort_by(|a, b| score(b).unwrap_or(0.0).total_cmp(&score(a).unwrap_or(0.0))) }
                picks::known_first(&mut list, &played, &score);
                // The one you're on is in the laner's table too, before its own guide is there.
                if let Some(v) = a.versus.as_mut().filter(|v| v.matchup.is_none()) { v.matchup = odds.iter().find(|o| o.champion == me).and_then(|o| o.matchup) }
                a.odds = odds;
                // Said only once most of the team has picked; before that a tank may still come.
                if let Some(st) = view.statics.as_ref().filter(|s| board.allies.len() >= 3 && !board.allies.iter().any(|c| s.tanks.contains(c))) { a.tough = list.iter().map(|c| c.champion).filter(|c| st.tanks.contains(c)).collect() }
                a.played = list.iter().filter_map(|c| Some((c.champion, played.get(&c.champion).copied().or(a.filled.then_some(0))?))).collect();
                a.choices = list.into_iter().map(|c| { let r = history::record(&games, c.champion, enemy.unwrap_or(0)); (c, r) }).collect();
                if board.banning {
                    // What's strong is offered to you when you're autofilled, so it isn't to be banned as well.
                    let skip = [&board.banned[..], &board.taken, &board.wanted, if a.filled { &pool } else { &[] }].concat();
                    a.bans = picks::bans(me, if a.filled { &[] } else { &pool }, lane, &tables, lanes, &history::beaten_by(&games, draft::LANES[lane]), &history::killers(&games, draft::LANES[lane]), &skip);
                    if a.filled { a.bans = picks::fill_bans(a.bans, lane, lanes, &[&skip[..], &[me]].concat()) }
                }
            }
            if (view.look.alone(enemy) || view.pick.locked && enemy.is_none()) && let Some(e) = self.guide(me, lane) { (a.shoes, a.pages, a.slots) = (styles::shoes(&e.buys), e.pages.clone(), e.slots.clone()) }
            if let (Some(enemy), true) = (enemy, me > 0) {
                a.record = history::record(&games, me, enemy);
                let guide = guide_key(me, enemy, lane);
                if let Some((_, e)) = self.extra(&guide) {
                    let patch = self.patch();
                    let others: Vec<_> = keys.iter().filter(|k| k.as_str() != guide.as_str()).filter_map(|k| self.extra(k))
                        .filter(|(p, _)| *p == patch).map(|(_, e)| e.buys.clone()).collect();
                    let have: Vec<i64> = view.shown().iter().flat_map(|b| b.core.iter().chain(&b.boots).chain(&b.starter)).copied().collect();
                    let tags = view.statics.as_ref().and_then(|s| s.item_tags.get());
                    let reason = |item: i64| counter::reason(item, tags.and_then(|t| t.get(&item)).map_or(&[][..], |t| t), counter::damage(enemy), &a.team);
                    (a.good, a.compared) = counter::good_into(&e.buys, &others, &have, &reason);
                    // Not one that hardly anyone buys with these runes.
                    let times = view.times(view.chosen());
                    a.good.retain(|g| times.allows(g.item));
                    a.shoes = styles::shoes(&e.buys);
                    (a.pages, a.slots) = (e.pages.clone(), e.slots.clone());
                }
            }
            if view.phase == Phase::Select && !view.pick.locked {
                a.builds = a.choices.iter().take(6).filter_map(|(c, _)| Some((c.champion, view.advice.builds.get(&c.champion).cloned().or_else(|| Some(Arc::new(self.saved(c.champion, "ranked", draft::LANES[lane])?.build)))?))).collect();
            }
            a.tables = tables;
            // Both teams stand from top to support, like in the game. While browsing, the enemies are all from one lane.
            a.enemies = match &lanes { Some((l, _)) if view.look != Look::Browse => draft::seated(&enemies, enemy.map(|e| (e, lane)), l), _ => enemies };
            a.chances = chances;
            let spot = |c: &i64| board.spots.iter().find(|s| s.0 == *c).map(|s| draft::place(s.1));
            a.mates.sort_by_key(|c| spot(c).unwrap_or(5));
            a.beside = draft::beside(&a.mates, &board.spots, draft::place(lane));
            a.sure = board.allies;
            // Any guide tells the styles apart; the enemy's own comes first. A champion with no styles needs no guide read.
            if styled {
                keys.sort_by_key(|k| Some(k.as_str()) != enemy.map(|e| guide_key(me, e, lane)).as_deref());
                a.styles = keys.iter().filter_map(|k| self.extra(k).map(|(_, e)| e))
                    .map(|e| styles::of(me, draft::LANES[lane], &e.slots, &e.firsts, &e.buys, &e.pages)).find(|s| !s.is_empty()).unwrap_or_default();
            }
        }
        a.bench = self.bench().into_iter().filter_map(|c| { let (games, won) = self.saved(c, "aram", "")?.build.overall?; Some((c, games, won)) }).collect();
        a.bench.sort_by(|a, b| b.2.total_cmp(&a.2));
        let again = styles::chosen(&self.home, me, &view.position).filter(|_| view.mode == "ranked");
        let (told, items, recalled) = {
            let mut i = self.lock();
            // Another pick, or an enemy who showed meanwhile: their own call has the answer.
            if i.view.pick.champion != me || i.view.position != view.position || (&i.versus, &i.enemies) != (&from.0, &from.1) { return }
            // Start with what you chose last time, unless something is in League already.
            let mut recalled = false;
            // Read only now, so that a change you make meanwhile isn't taken back.
            let own = if view.mode == "ranked" && me > 0 { styles::own(&self.home, me, &view.position) } else { None };
            // In the game you still play the one that was deleted since.
            let made = i.view.play.own() != own.as_ref() && !(own.is_none() && i.view.play.mine() && i.view.look == Look::Game);
            if made { i.view.set_own(own) }
            // The items it belongs to may only be known now.
            if matches!(i.view.play, Play::Yours(_, None)) { i.view.take_own(&a.styles) }
            if let Some(last) = &again && i.view.play.usual() && !(i.view.pick.locked && i.landed) {
                i.view.recall(last, &a.styles, &a.pages);
                recalled = !i.view.play.usual();
            }
            // Items for this enemy, or other builds, came after the import: add them. The runes you have on never change by themselves.
            let items = (i.view.advice.good != a.good || i.view.advice.pages != a.pages || i.view.advice.styles != a.styles) && i.view.pick.locked && i.landed && i.view.phase == Phase::Select;
            if *i.view.advice == a { (recalled || made, false, recalled) } else { i.view.advice = Arc::new(a); (true, items, recalled) }
        };
        // Items for this enemy are worked out beside the build that is there now.
        if recalled {
            self.advise();
            // An import that began before this puts the usual runes in: these go in after it.
            if { let i = self.lock(); i.view.pick.locked && i.view.phase == Phase::Select } { self.import_later(Import::Auto) }
        }
        if told { self.change(|_| {}) }
        if items { self.import_later(Import::Items) }
    }

    pub(super) fn ask_lanes(&self, statics: &Statics, until: Instant) -> Result<(), Fail> {
        let l = Lanes::read(&self.opgg.lanes(until)?, |n| statics.champion_id(n)).ok_or_else(|| Fail::Never("OP.GG sent no lanes".into()))?;
        cache::save(&self.home, "lanes", &statics.version, &l.save());
        let l = Arc::new(l);
        let mut i = self.lock();
        (i.view.lanes, i.lanes) = (Some(l.clone()), Some((l, true)));
        Ok(())
    }

    pub(super) fn ask_guide(&self, statics: &Statics, champion: i64, enemy: i64, lane: usize, until: Instant) -> Result<(), Fail> {
        let (me, them) = (statics.champion(champion), statics.champion(enemy));
        if me.is_empty() || them.is_empty() { return Err(Fail::Never("Unknown champion".into())) }
        let (g, text) = self.opgg.guide(me, them, draft::LANES[lane], until)?;
        cache::save(&self.home, &counters_key(champion, lane), &statics.version, &matchup::save_counters(&g.counters));
        let e = Extra { tip: g.tip, buys: counter::buys(&text).unwrap_or_default(), pages: counter::pages(&text), slots: styles::slots(&text), firsts: styles::firsts(&text) };
        cache::save(&self.home, &guide_key(champion, enemy, lane), &statics.version, &e.save());
        Ok(())
    }

    /// Ask OP.GG for whatever `face` was missing. A failure stays quiet: the build matters more, and it's asked for `again`.
    pub(super) fn study(self: &Arc<Self>) {
        let _sp = span("engine.study");
        // Its build comes along, so a swap shows it at once.
        if let Some(c) = self.unknown_on_bench() {
            if self.refresh(c, "aram", "", &|| self.bench().contains(&c)).is_ok() { self.face(true) }
            return
        }
        let Ok(statics) = self.statics() else { return };
        let until = || Instant::now() + self.opgg.limit;
        let lanes = self.lock().lanes.clone();
        if self.lanes_due(lanes.as_ref()) {
            if let Err(e) = self.ask_lanes(&statics, until()) { return self.again(e) }
            // Now it's known who the opponent is; ask about them next, unless a build is waiting.
            return self.face(true);
        }
        let (champion, enemy, lane, alone) = {
            let i = self.lock();
            let enemy = i.versus.as_ref().map(|v| v.enemy).or_else(|| i.chances.first().map(|c| c.0));
            let Some(lane) = draft::lane(&i.view.position) else { return };
            (i.view.pick.champion, enemy, lane, i.view.look.alone(i.chosen_enemy))
        };
        let usual = |c: i64| self.common(c, draft::LANES[lane], 1).first().copied();
        if champion > 0 && let Some(enemy) = enemy.or_else(|| if alone { usual(champion) } else { None }) {
            // Champions studied one by one bring us back here with this one answered.
            if !self.has_guide(champion, enemy, lane, Some(&statics.version)) {
                if let Err(e) = self.ask_guide(&statics, champion, enemy, lane, until()) { return self.again(e) }
                self.face(false);
            }
        }
        let blind = { let i = self.lock(); i.view.pick.locked && i.view.pick.champion == champion && i.versus.is_none() };
        if champion > 0 && blind && self.guide(champion, lane).is_none() && let Some(enemy) = usual(champion) {
            if let Err(e) = self.ask_guide(&statics, champion, enemy, lane, until()) { return self.again(e) }
            self.face(false);
        }
        // One at a time, and a pick made meanwhile goes first.
        if let Some(c) = self.unstudied() && let Some(enemy) = enemy.or_else(|| usual(c)) && self.ask_guide(&statics, c, enemy, lane, until()).is_ok() {
            // With its build, as your own champions have before you pick.
            let at = draft::LANES[lane];
            if self.saved(c, "ranked", at).is_none_or(|b| !b.fresh) { let _ = self.refresh(c, "ranked", at, &|| self.lock().view.pick.champion == champion); }
            // On to the next, unless this one couldn't be saved: it would be asked for again and again.
            self.face(self.table(c, lane).is_some())
        }
        // The whole role's odds, one request at a time and only while picking, after everything above: the laner's
        // table, likely laners' while it's unclear, then each locked teammate's pairs. A new pick's own guide goes first.
        let (laner, chances) = { let i = self.lock(); (i.versus.as_ref().map(|v| v.enemy), i.chances.clone()) };
        if let Some(w) = self.want(lane, Some(&statics.version), laner, &chances) {
            let key = w.key();
            let asked = match w {
                Want::Table(e, lane) => self.ask_guide(&statics, e, self.common(e, draft::LANES[lane], 1).first().copied().unwrap_or(0), lane, until()),
                Want::Pairs(ally, al, lane) => match statics.champion(ally) {
                    "" => Err(Fail::Never("Unknown champion".into())),
                    name => self.opgg.pairs(name, draft::LANES[al], draft::LANES[lane], until()).map(|rows| cache::save(&self.home, &pairs_key(ally, al, lane), &statics.version, &matchup::save_counters(&rows))),
                },
            };
            match asked {
                // The screen updates after each answer; on to the next unless the answer couldn't be saved.
                Ok(()) => self.face(cache::load(&self.home, &key).is_some()),
                Err(e @ Fail::Later(..)) => return self.again(e),
                Err(Fail::Never(_)) => { self.lock().never.insert(key); self.face(true) }
            }
        }
    }

    /// One slow answer shouldn't cost you the matchup: the enemy may be the last to pick, so nothing else would ask. Once for each draft as it stands.
    pub(super) fn again(self: &Arc<Self>, e: Fail) {
        let Fail::Later(_, wait) = e else { return };
        let now = |i: &Inner| (i.view.phase != Phase::Game).then(|| (i.view.pick.champion, i.enemies.clone()));
        let who = { let mut i = self.lock(); let who = now(&i); if who.is_none() || i.again == who { return } i.again = who.clone(); who };
        let me = self.clone();
        std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(wait.unwrap_or(1))); if now(&me.lock()) == who { me.face(true) } });
    }
}

/// What's kept of a guide besides the results: advice, items and rune pages for one enemy.
pub(super) struct Extra { pub(super) tip: String, pub(super) buys: Vec<counter::Buy>, pub(super) pages: Vec<Page>, pub(super) slots: styles::Slots, /** Empty in what an older Locket saved. */ pub(super) firsts: styles::Firsts }

impl Extra {
    pub(super) fn save(&self) -> String { json!([self.tip, counter::save_buys(&self.buys), counter::save_pages(&self.pages), self.slots, self.firsts]).to_string() }
    pub(super) fn load(text: &str) -> Option<Extra> {
        let v: Value = serde_json::from_str(text).ok()?;
        Some(Extra { tip: v[0].as_str()?.into(), buys: counter::load_buys(v[1].as_str()?)?, pages: counter::load_pages(v[2].as_str()?)?, slots: serde_json::from_value(v[3].clone()).unwrap_or_default(), firsts: serde_json::from_value(v[4].clone()).unwrap_or_default() })
    }
}
