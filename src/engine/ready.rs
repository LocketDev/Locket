//! The player's champions, and what is fetched for them while nothing is going on.

use super::*;

/// How many of a lane's commonest champions have their art fetched during a draft: 0.3 MB, the first time.
const MEETS: usize = 8;

impl Engine {
    /// The player's champions for this champ select, from the last look at them or else from the client.
    pub(super) fn know_pool(self: &Arc<Self>, lcu: &Lcu) {
        let _sp = span("engine.know_pool");
        let mut pool = self.saved_pool();
        let mastery = mastery(lcu);
        let lanes = self.known_lanes().map(|l| l.0);
        if pool.is_empty() { pool = pool::likely(&self.played(), &mastery, cache::now(), READY, lanes.as_deref()) }
        let played = mastery.as_array().into_iter().flatten().filter_map(|m| Some((m["championId"].as_i64()?, pool::games(m["championPoints"].as_i64()?)))).collect();
        let pool = self.yours(pool).into_iter().filter(|p| !p.1.is_empty()).collect();
        let pickable = lcu.pickable();
        { let mut i = self.lock(); (i.pool, i.pickable, i.played) = (pool, pickable, played) }
        self.face(true);
    }

    /// What the player really took into games.
    fn played(&self) -> Vec<pool::Played> { pool::real(pool::load(&self.home), &history::load(&self.home)) }

    /// The player's last games from the client's own list, also those from before Locket or while it wasn't running.
    /// The list doesn't say who the enemy was, so each new game is asked for once.
    pub(super) fn learn_games(&self, lcu: &Lcu, idle: &dyn Fn() -> bool) {
        let _sp = span("engine.learn_games");
        let Ok(list) = lcu.get("/lol-match-history/v1/products/lol/current-summoner/matches?begIndex=0&endIndex=19") else { return };
        let (picks, lanes) = (pool::load(&self.home), self.known_lanes().map(|l| l.0).unwrap_or_default());
        let mut all = vec![];
        let mut unknown = history::unknown(&self.home, &list).into_iter();
        // The whole of each game is its own question: a few at a time, in the order they're listed.
        loop {
            let chunk: Vec<_> = unknown.by_ref().take(4).collect();
            if chunk.is_empty() || !idle() { break }
            let wholes: Vec<Value> = std::thread::scope(|t| chunk.iter().map(|(g, _)| {
                let id = g.id;
                t.spawn(move || lcu.get(&format!("/lol-match-history/v1/games/{id}")).unwrap_or_default())
            }).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap_or_default()).collect());
            for ((mut g, team), whole) in chunk.into_iter().zip(wholes) {
                let start = g.at.saturating_sub(g.minutes.unwrap_or(0) as u64 * 60 + 600);
                let lane = picks.iter().rev().find(|p| p.champion == g.champion && (start..=g.at).contains(&p.at)).map_or("", |p| &p.lane);
                history::place(&mut g, team, lane, &whole, &lanes);
                all.push(g);
            }
        }
        history::merge(&self.home, all);
    }

    fn saved_pool(&self) -> Vec<(i64, String)> { cache::load(&self.home, "pool").and_then(|s| serde_json::from_str(&s.text).ok()).unwrap_or_default() }

    /// Each with its lane, where that's known.
    fn laned(&self, pool: Vec<(i64, String)>) -> Vec<(i64, String)> {
        pool.into_iter().map(|(c, lane)| (c, if lane.is_empty() { self.usual_lane(c).or_else(|| self.saved_lane(c)).unwrap_or_default() } else { lane })).collect()
    }

    /// These champions, with the ones the player added and without those taken off.
    fn yours(&self, pool: Vec<(i64, String)>) -> Vec<(i64, String)> { pool::yours(&self.laned(pool), &pool::own(&self.home), READY) }

    /// The player adds the champion being looked up to their own, in this lane, or takes it off.
    pub fn keep(&self, on: bool) {
        let (champion, lane) = { let i = self.lock(); (i.view.pick.champion, i.view.position.clone()) };
        if champion <= 0 || lane.is_empty() { return }
        pool::keep(&self.home, &self.laned(self.saved_pool()), champion, &lane, on, READY);
        self.list_ready();
    }

    /// The other engine added a champion to yours or took one off: this draft offers them from now on.
    pub fn yours_changed(self: &Arc<Self>) {
        self.list_ready();
        let pool = self.saved_pool();
        { let mut i = self.lock(); if i.demo || i.pool.is_empty() || pool.is_empty() { return } i.pool.clear() }
        let pool = self.yours(pool).into_iter().filter(|p| !p.1.is_empty()).collect();
        self.lock().pool = pool;
        self.face(true);
    }

    /// The champions for the Ready screen, each judged as an early pick in its own lane.
    pub(super) fn list_ready(&self) {
        let _sp = span("engine.list_ready");
        let lanes = self.known_lanes();
        let added = pool::own(&self.home).iter().filter(|o| o.2).count();
        let list: Vec<(i64, String, Option<Blind>)> = self.yours(self.saved_pool()).into_iter().map(|(c, lane)| {
            let blind = draft::lane(&lane).zip(lanes.as_ref()).and_then(|(l, lanes)| picks::blind(c, l, &self.table(c, l)?, &lanes.0));
            (c, lane, blind)
        }).collect();
        let mut recent = history::load(&self.home);
        let (records, beats, first) = (history::records(&recent), history::beats(&recent), history::usual_first(&recent));
        let session = history::session(&recent, cache::now());
        let main = list.first();
        let form = main.map_or(vec![], |m| history::form(&recent, m.0));
        let hard = main.filter(|_| beats.is_empty()).and_then(|m| { let l = draft::lane(&m.1)?; Some(picks::hardest(m.0, l, &self.table(m.0, l)?, &lanes.as_ref()?.0, 4)) }).unwrap_or_default();
        let me = Me::load(&self.home);
        recent.sort_by_key(|g| std::cmp::Reverse(g.at));
        recent.truncate(10);
        self.change(|i| {
            (i.view.ready, i.view.added, i.view.recent) = (Arc::new(list), added, Arc::new(recent));
            i.view.you = Arc::new(You { me, records, beats, first, form, hard, session });
            i.view.lanes = i.lanes.as_ref().map(|l| l.0.clone());
        });
    }

    /// Every kept game, the newest first.
    pub fn games(&self) -> Vec<history::Game> {
        let mut all = history::load(&self.home);
        all.sort_by_key(|g| std::cmp::Reverse(g.at));
        all
    }

    /// While nothing is going on, fetch the builds this player is likely to need that are a day old, from
    /// an older patch or not there yet. One at a time, and it stops for champ select, a game or an error.
    pub(super) fn get_ready(self: &Arc<Self>, pause: Duration) {
        {
            let mut i = self.lock();
            if i.view.phase != Phase::Idle || i.next_ready.is_none_or(|t| Instant::now() < t) { return }
            i.next_ready = None;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let idle = || me.lock().view.phase == Phase::Idle;
            let go = || -> Result<(), String> {
                std::thread::sleep(pause); // The client is busy just after it starts and after a game.
                if !idle() { return Ok(()) }
                // Pauses between what it asks, so most of it is waiting.
                let mut sp = span("engine.get_ready");
                sp.set("waits", true);
                let statics = me.statics()?; // Decides which patch counts as current.
                // First, as it saves most of the questions below.
                me.get_everything();
                let lcu = me.lock().lcu.clone();
                // A client that just started can take a while to know who you are, and the next look is ten minutes away.
                let list = lcu.as_ref().and_then(|l| (0..10).take_while(|_| idle()).find_map(|n| { if n > 0 { std::thread::sleep(pause) } Some(mastery(l)).filter(Value::is_array) })).unwrap_or_default();
                if let Some(l) = &lcu {
                    let rank = me.ranked(l);
                    me.know(|m| { m.meet(l, rank); m.master(&list) });
                    let worn = me.lock().view.you.me.skins.clone();
                    let skins = me::owned(l, &worn);
                    // Shown at once: the rest of getting ready can take minutes the first time.
                    if !skins.is_empty() { me.know(|m| m.own(&skins)); me.change(|_| {}) }
                    me.learn_games(l, &idle);
                }
                // Your champions' lanes come from the lane list: ask for it before lining them up.
                if me.matchups && me.known_lanes().is_none_or(|l| !l.1) {
                    if !idle() { return Ok(()) }
                    let _ = me.ask_lanes(&statics, Instant::now() + me.opgg.limit);
                }
                let lanes = me.known_lanes().map(|l| l.0);
                // Some more, to take the place of those the player took off.
                let pool = pool::likely(&me.played(), &list, cache::now(), READY + pool::own(&me.home).len(), lanes.as_deref());
                let patch = me.patch();
                cache::save(&me.home, "pool", &patch, &json!(pool).to_string());
                let pool = me.yours(pool);
                me.list_ready();
                for (champion, lane) in &pool {
                    if me.saved(*champion, "ranked", lane).is_some_and(|s| s.old.is_none()) { continue }
                    if !idle() { return Ok(()) }
                    me.refresh(*champion, "ranked", lane, &idle)?;
                    std::thread::sleep(pause / 5);
                }
                if me.matchups { me.study_pool(&pool, &patch, pause / 5, &idle)? }
                me.list_ready();
                Ok(())
            };
            let asked = go();
            // The pictures are Riot's: OP.GG being down is no reason to go without.
            let all = !me.matchups || !idle() || me.get_pictures(pause / 50, &idle);
            // Mostly there's nothing to fetch, so looking again is cheap. After an error, leave OP.GG alone for longer, unless
            // pictures stayed away too: then it's the line, which can be back in a moment.
            let wait = if !all { 120 } else if asked.is_ok() { 600 } else { 1800 };
            me.lock().next_ready = Some(Instant::now() + Duration::from_secs(wait));
        });
    }

    /// Every ranked build and table in one file, new once a day: about 110 KB. Not during a game, as its plan is made.
    pub(super) fn get_everything(self: &Arc<Self>) {
        if self.opgg.shared.is_empty() || !self.matchups { return }
        // Whoever comes second waits for the first, and then finds it there.
        let mut next = self.everything.lock().unwrap_or_else(|p| p.into_inner());
        let patch = self.patch();
        if ahead::have(&self.home).is_some_and(|(age, of)| age < FRESH_LANES && of == patch) || next.is_some_and(|t| Instant::now() < t) || self.lock().view.phase == Phase::Game { return }
        let came = ahead::renew(&self.web, &self.opgg.shared, &self.home);
        // There's a new one at the same hour each day, give or take. A line that's down can be back in a minute.
        *next = Some(Instant::now() + Duration::from_secs(if came.is_ok() { 3600 } else { 60 }));
        drop(next);
        if came != Ok(true) { return }
        self.list_ready();
        let (waits, select) = { let i = self.lock(); let v = &i.view; (v.phase == Phase::Select && v.pick.champion > 0 && v.build.is_none() && v.open(), v.phase == Phase::Select) };
        // Installed, and straight into a draft: whoever is picked there still waits for OP.GG.
        if waits { self.fetch() }
        if select { self.face(true) }
    }

    /// You stay on a champion: get the pictures its own screen has, so that they're there as you lock in. From then on the window gets them.
    pub(super) fn look_ahead(self: &Arc<Self>, asked: u64) {
        // The test client's champions have no pictures.
        if self.home != statics::dir() { return }
        let me = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(STAY);
            me.get_own(asked);
            // Then of whom you may meet there.
            if me.lock().asked == asked { me.get_foes() }
        });
    }

    fn get_own(&self, asked: u64) {
        let still_wanted = || { let i = self.lock(); i.asked == asked && i.view.phase == Phase::Select && i.view.mode == "ranked" && !i.view.pick.locked };
        let wanted = || { let i = self.lock(); (i.asked == asked && i.view.phase == Phase::Select && i.view.mode == "ranked" && !i.view.pick.locked).then(|| i.view.clone()) };
        let Some((v, st, b)) = wanted().and_then(|v| { let (st, b) = (v.statics.clone()?, v.build.clone()?); Some((v, st, b)) }) else { return };
        let mut seen = HashSet::new();
        let left: Vec<String> = drawn_with(&st, v.pick.champion, v.pick.skin, &b).into_iter().filter(|p| seen.insert(p.clone())).filter(|p| !statics::has_icon(p)).collect();
        if left.is_empty() { return }
        // Half of what the window may take: the matchup is being asked for too.
        let many = left.len().min(statics::AT_ONCE / 2);
        let left = Mutex::new(left);
        let next = || left.lock().unwrap_or_else(|p| p.into_inner()).pop();
        std::thread::scope(|t| for _ in 0..many { t.spawn(|| while still_wanted() && let Some(p) = next() { if statics::get_icon(&self.web, &p).is_err() { return } }); });
    }

    /// The enemies' art before their lane is on screen, one at a time so that nothing you wait for has to share the line with much.
    pub(super) fn get_foes(&self) {
        if self.home != statics::dir() { return }
        // Two calls can come close together; the second then finds what the first got.
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
        let mut tried = HashSet::new();
        // Asked anew each time, as the draft goes on meanwhile.
        while let Some(p) = self.next_foe(|p| !tried.contains(p) && !statics::has_icon(p)) {
            statics::give_way(&|| self.lock().view.phase == Phase::Select);
            if statics::get_icon(&self.web, &p).is_err() { return }
            tried.insert(p);
        }
    }

    /// The first of their arts that's still `wanted`.
    pub(super) fn next_foe(&self, wanted: impl Fn(&String) -> bool) -> Option<String> {
        let st = self.lock().view.statics.clone()?; // Let go of before the next line, which locks it again.
        self.may_meet().into_iter().filter_map(|c| st.art(c * 1000)).find(wanted)
    }

    /// Whose art the lane may need next: the enemies already there until you lock in, then whom your champion meets most.
    /// Nobody once the enemy in your lane stands on your screen, as the window gets that one itself.
    pub(super) fn may_meet(&self) -> Vec<i64> {
        let (mut all, taken, champion, lane) = {
            let i = self.lock();
            let (p, shown) = (&i.view.pick, i.versus.is_some());
            if i.view.phase != Phase::Select || i.view.mode != "ranked" || p.locked && shown { return vec![] }
            let there = if p.locked { vec![] } else { i.enemies.clone() };
            (there, i.enemies.iter().chain(&i.board.allies).copied().collect::<Vec<_>>(), if shown { 0 } else { p.champion }, i.view.position.clone())
        };
        if champion > 0 { all.extend(self.common(champion, &lane, MEETS).into_iter().filter(|c| !taken.contains(c))) }
        all
    }

    /// The pictures those builds are drawn with, so that a pick has them at once, also on a slow line: about 0.3 MB for a
    /// champion the first time. And the art of whom the first few meet most. After a patch, the icons again.
    /// False when some are still missing.
    pub(super) fn get_pictures(&self, pause: Duration, idle: &(dyn Fn() -> bool + Sync)) -> bool {
        // The test client's champions have no pictures.
        if self.home != statics::dir() { return true }
        let Ok(st) = self.statics() else { return false };
        statics::renew_icons(&self.web, &st.version, idle);
        let (pool, skins) = (self.yours(self.saved_pool()), self.lock().view.you.me.skins.clone());
        let mut whole = statics::icons_are_of(&st.version);
        // A few at a time, as the window fetches them: one at a time, a first run's 7 MB takes minutes.
        let mut get = |all: &mut dyn Iterator<Item = String>, many: usize| {
            let mut seen = HashSet::new();
            let paths = all.filter(|p| seen.insert(p.clone())).filter(|p| !statics::has_icon(p)).collect();
            let came = statics::get_ahead(paths, many, pause, idle, &|p| statics::get_icon(&self.web, p));
            whole &= came == Some(true);
            came.is_some()
        };
        let few = statics::AT_ONCE / 2;
        for (n,(champion, lane)) in pool.iter().enumerate() {
            let b = self.saved(*champion, "ranked", lane).map(|s| s.build).unwrap_or_default();
            let foes = self.common(*champion, lane, if n < 3 { 4 } else { 0 });
            let all = drawn_with(&st, *champion, skins.get(champion).copied().unwrap_or(0), &b);
            if !get(&mut all.into_iter().chain(foes.into_iter().flat_map(|f| [st.art(f * 1000), st.champion_icon(f)]).flatten()), few) { return false }
        }
        // Then what every page and every draft has: the board shows all runes of a tree, and everyone's champion has a face.
        // And every item, as those are most of what a champion you never picked is drawn with. Once, 7 MB.
        let mut faces: Vec<_> = st.champions.keys().copied().collect();
        faces.sort_unstable();
        if !get(&mut st.runes.keys().filter_map(|&r| st.rune_icon(r)).chain(faces.iter().filter_map(|&c| st.champion_icon(c))).chain(st.shop().into_iter().map(|i| st.item_icon(i))).chain(st.spells.keys().filter_map(|&s| st.spell_icon(s))), few) { return false }
        // Last everyone's art, so that no pick by anyone has to wait for the line: once, 6 MB from our own site. One at a time, as others may be using that line.
        if !crate::win::test() { get(&mut self.by_meeting(&pool, faces).into_iter().filter_map(|c| st.art(c * 1000)), 1); }
        whole
    }

    /// Everyone, with those your champions meet first, the commonest before the rest.
    pub(super) fn by_meeting(&self, pool: &[(i64, String)], everyone: Vec<i64>) -> Vec<i64> {
        let mut seen = HashSet::new();
        pool.iter().flat_map(|(c, lane)| self.common(*c, lane, usize::MAX)).chain(everyone).filter(|c| seen.insert(*c)).collect()
    }

    /// Matchups for the player's champions: a day old at most, and enough enemies of the first few to
    /// tell what's special about one. The same rules as for builds, which come first.
    pub(super) fn study_pool(&self, pool: &[(i64, String)], patch: &str, pause: Duration, idle: &dyn Fn() -> bool) -> Result<(), String> {
        let statics = self.statics()?;
        if self.known_lanes().is_none_or(|l| !l.1) {
            if !idle() { return Ok(()) }
            self.ask_lanes(&statics, Instant::now() + self.opgg.limit).map_err(Fail::said)?;
        }
        for (n, (champion, lane)) in pool.iter().enumerate() {
            let lane = if lane.is_empty() { self.saved_lane(*champion).unwrap_or_default() } else { lane.clone() };
            let Some(lane) = draft::lane(&lane) else { continue };
            let common = self.common(*champion, draft::LANES[lane], usize::MAX).into_iter().filter(|&c| !statics.champion(c).is_empty());
            for (m, enemy) in common.take(if n < 3 { 4 } else { 1 }).enumerate() {
                let have = cache::load(&self.home, &guide_key(*champion, enemy, lane)).is_some_and(|s| s.patch == patch);
                let table = m > 0 || cache::load(&self.home, &counters_key(*champion, lane)).is_some_and(|s| s.patch == patch && s.age < FRESH_LANES);
                if have && table { continue }
                if !idle() { return Ok(()) }
                match self.ask_guide(&statics, *champion, enemy, lane, Instant::now() + self.opgg.limit) { Err(Fail::Later(e, _)) => return Err(e), Err(Fail::Never(_)) => break, Ok(()) => {} }
                std::thread::sleep(pause);
            }
        }
        Ok(())
    }

    /// The lane for a champion when League didn't assign one: where this player plays it, else (`None`) where most do.
    pub(super) fn usual_lane(&self, champion: i64) -> Option<String> {
        let lanes = self.known_lanes().map(|l| l.0);
        pool::usual_lane(&self.played(), champion, cache::now(), lanes.as_deref())
    }

    /// Where most people play it, if that was asked before.
    pub(super) fn saved_lane(&self, champion: i64) -> Option<String> { cache::load(&self.home, &format!("lane-{champion}")).map(|s| s.text) }
}

/// Every picture a champion's own screen has, in this skin or with 0 as it comes.
pub(super) fn drawn_with(st: &Statics, champion: i64, skin: i64, b: &Build) -> Vec<String> {
    let items = [&b.starter, &b.boots, &b.core].into_iter().chain(&b.late).flatten().map(|&i| Some(st.item_icon(i)));
    let runes = [&b.primary, &b.secondary].into_iter().flatten().chain([&b.primary_style, &b.sub_style]).map(|&r| st.rune_icon(r));
    let art = st.art(if skin / 1000 == champion { skin } else { champion * 1000 });
    [art, st.champion_icon(champion)].into_iter().chain("PQWER".chars().map(|k| st.ability(champion, k))).chain(items).chain(runes).chain(b.spells.iter().map(|&s| st.spell_icon(s))).flatten().collect()
}

fn mastery(lcu: &Lcu) -> Value { lcu.get("/lol-champion-mastery/v1/local-player/champion-mastery").unwrap_or_default() }
