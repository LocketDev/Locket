//! The build for a pick: the saved one at once, then OP.GG with one worker.

use super::*;

pub(super) struct Saved { pub(super) lane: String, pub(super) build: Build, pub(super) fresh: bool, pub(super) old: Option<String> }

#[cfg(test)]
/// The rank is in the name so that a choice of rank won't mix them up.
pub(super) fn key(champion: i64, mode: &str, lane: &str) -> String { key_for(champion, mode, lane, TIER) }
fn key_for(champion: i64, mode: &str, lane: &str, tier: &str) -> String { format!("{mode}-{champion}-{lane}-{tier}") }

/// Fewer games than this and a wider rank group is used.
const ENOUGH: i64 = 100;

fn rank_name(tier: &str) -> String { match tier { TIER => "Emerald+".into(), "all" => "All ranks".into(), t => capital(t) } }

impl Engine {
    /// The rank group to ask OP.GG for.
    pub(super) fn tier(&self, mode: &str) -> &'static str {
        let i = self.lock();
        match i.settings.rank { _ if mode != "ranked" => TIER, Rank::Emerald => TIER, Rank::All => "all", Rank::Mine => i.tier.unwrap_or("all") }
    }

    pub(super) fn patch(&self) -> String { self.lock().view.statics.as_ref().map_or(String::new(), |s| s.version.clone()) }

    /// Show the saved build at once, then ask OP.GG if it is missing or old.
    pub(super) fn fetch(self: &Arc<Self>) {
        let _sp = span("engine.fetch");
        let (asked, champion, mode, lane, ask) = {
            let mut i = self.lock();
            i.asked += 1;
            (i.old, i.tries, i.landed) = (None, 0, false);
            let ask = i.view.pick.champion > 0 && !i.view.mode.is_empty() && i.view.open();
            let lane = i.lane();
            i.view = View { build: None, play: Play::default(), hand: None, swaps: vec![], note: None, loading: ask, position: lane.clone(), ..i.view.clone() };
            // Known before anything is imported, also when you lock in without hovering first.
            if ask && i.view.mode == "ranked" {
                let own = styles::own(&self.home, i.view.pick.champion, &lane);
                i.view.set_own(own);
                if styles::chosen(&self.home, i.view.pick.champion, &lane) == Some(Chosen::Yours) { i.view.take_own(&[]) }
            }
            (i.asked, i.view.pick.champion, i.view.mode.clone(), lane, ask)
        };
        let saved = if ask { self.saved(champion, &mode, &lane) } else { None };
        if saved.is_some() { self.look_ahead(asked) }
        let mut import = false;
        self.change(|i| if i.asked == asked && let Some(s) = saved {
            // In a game nothing is refreshed: what's saved is what you went in with, or close to it.
            i.view.loading = !s.fresh && i.view.phase != Phase::Game;
            i.view.position = s.lane;
            i.view.build = Some(Arc::new(s.build));
            i.old = s.old;
            if i.view.phase == Phase::Game && let Some(old) = &i.old { i.view.note = Some((false, old.clone())) }
            import = i.view.pick.locked && i.view.phase == Phase::Select;
        });
        if import { self.import_later(Import::Auto) }
        self.work();
    }

    /// One worker asks for one build at a time, always the newest one wanted, and one looks into the matchup once the build is there.
    /// They're apart so that a new pick's build never waits for a slow matchup. Each ends when there is nothing left to ask.
    pub(super) fn work(self: &Arc<Self>) {
        let (build, study) = {
            let mut i = self.lock();
            // The build comes first; it's what gets imported.
            let (build, study) = (i.view.loading && !i.working, !i.view.loading && !i.studying && std::mem::take(&mut i.curious));
            i.working |= build;
            i.studying |= study;
            (build, study)
        };
        if study { let me = self.clone(); std::thread::spawn(move || { me.study(); me.lock().studying = false; me.work() }); }
        if !build { return }
        let me = self.clone();
        std::thread::spawn(move || loop {
            let (asked, hovering) = { let i = me.lock(); (i.asked, i.view.loading && !i.view.pick.locked && i.last_ask.is_some_and(|t| t.elapsed() < SOON)) };
            // Hovering over champions shouldn't ask for each one. The first is asked for at once, and so is your pick.
            if hovering { std::thread::sleep(Duration::from_millis(80)) }
            let (champion, mode, lane) = {
                let mut i = me.lock();
                if i.asked != asked { continue }
                if !i.view.loading { i.working = false; drop(i); return me.work() }
                i.last_ask = Some(Instant::now());
                (i.view.pick.champion, i.view.mode.clone(), i.lane())
            };
            let got = me.ask_build(champion, &mode, &lane, &|| me.lock().asked == asked);
            let (got, wait) = match got { Ok(b) => (Ok(b), None), Err(Fail::Later(e, wait)) => (Err(e), Some(wait.unwrap_or(0))), Err(Fail::Never(e)) => (Err(e), None) };
            let mut import = false;
            me.change(|i| {
                if i.asked != asked { return }
                i.view.loading = false;
                match got {
                    Ok((lane, b)) => {
                        // The saved build is up to date after all, so the import's note needn't say it's old.
                        if let (Some(old), Some((true, n))) = (i.old.take(), &mut i.view.note) { *n = n.replace(&format!(". {old}"), "") }
                        if i.view.build.as_deref() == Some(&b) && i.view.position == lane { return }
                        (i.view.position, i.view.build, i.view.note, i.landed) = (lane, Some(Arc::new(b)), None, false);
                        // Once the game is on nothing goes in any more.
                        import = i.view.pick.locked && i.view.phase == Phase::Select;
                    }
                    Err(e) if i.view.build.is_none() => i.view.note = Some((false, e)),
                    Err(e) => if let (Some(old), None) = (&i.old, &i.view.note) { i.view.note = Some((false, format!("{e}. {old}"))) },
                }
            });
            if import { me.import_later(Import::Auto) }
            if let Some(wait) = wait { me.ask_again(asked, Duration::from_secs(wait)) }
            me.look_ahead(asked);
            me.face(true); // The main lane may only be known now.
        });
    }

    /// OP.GG didn't answer and nothing is saved: without this the pick would go into the game without runes, however soon
    /// OP.GG is back. Asked again after 4, 8 and then every 16 seconds, or as long as OP.GG says, until champ select ends.
    fn ask_again(self: &Arc<Self>, asked: u64, wait: Duration) {
        let missing = move |i: &Inner| i.asked == asked && i.view.phase == Phase::Select && i.view.build.is_none() && !i.view.loading;
        let wait = { let mut i = self.lock(); if !missing(&i) { return } i.tries += 1; wait.max(RETRY * (1 << (i.tries - 1).min(2))) };
        let me = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(wait);
            { let mut i = me.lock(); if !missing(&i) { return } i.view.loading = true }
            me.work();
        });
    }

    pub(super) fn saved(&self, champion: i64, mode: &str, lane: &str) -> Option<Saved> {
        let lane = match (mode, lane) { ("ranked", "") => self.usual_lane(champion).or_else(|| self.saved_lane(champion))?, (_, "") => "mid".into(), _ => lane.into() };
        let tier = self.tier(mode);
        let read = |tier: &str| { let s = cache::load(&self.home, &key_for(champion, mode, &lane, tier))?; let b = Build::read(&s.text)?; Some((s, b)) };
        let (mut s, mut build) = read(tier)?;
        build.rank = rank_name(tier);
        // Too few games, and the wider group was never asked: that's still to do.
        let mut whole = true;
        if let Some(w) = wider(mode, tier) && build.rune_games < ENOUGH {
            match read(w) { Some((ws, mut wb)) => if wb.rune_games > build.rune_games { wb.rank = instead(w, tier); (s, build) = (ws, wb) }, None => whole = false }
        }
        if mode != "ranked" { build.rank.clear() }
        let same = self.lock().view.statics.as_ref().is_none_or(|st| st.version == s.patch);
        let old = (!same || s.age >= 24 * 3600).then(|| format!("Build saved {}, patch {}", cache::ago(s.age), s.patch.splitn(3, '.').take(2).collect::<Vec<_>>().join(".")));
        let fresh = same && s.age < FRESH && whole && build.sound();
        Some(Saved { lane, build, fresh, old })
    }

    /// Ask OP.GG, once more if it may help, and save the answer. Everything has to fit in `opgg.limit`.
    pub(super) fn refresh(&self, champion: i64, mode: &str, lane: &str, wanted: &dyn Fn() -> bool) -> Result<(String, Build), String> { self.ask_build(champion, mode, lane, wanted).map_err(Fail::said) }

    /// The same, and whether asking again later could help.
    fn ask_build(&self, champion: i64, mode: &str, lane: &str, wanted: &dyn Fn() -> bool) -> Result<(String, Build), Fail> {
        let _sp = span("engine.ask_build");
        let later = |e: String| Fail::Later(e, None);
        let mut statics = self.statics().map_err(later)?;
        if statics.champion(champion).is_empty() { statics = self.newer_statics().map_err(later)?.unwrap_or(statics) }
        let name = statics.champion(champion);
        if name.is_empty() { return Err(Fail::Never("This champion is newer than Riot's published game data".into())) }
        let until = Instant::now() + self.opgg.limit;
        let ask = || {
            let lane = match (mode, lane) {
                ("ranked", "") => match self.usual_lane(champion) { Some(l) => l, None => self.main_lane(champion, name, &statics.version, until)? },
                (_, "") => "mid".into(), // Other modes have no lanes, but OP.GG still wants one named.
                _ => lane.to_string(),
            };
            let tier = self.tier(mode);
            let get = |tier: &str| { let (b, text) = self.opgg.build(name, mode, &lane, tier, until)?; cache::save(&self.home, &key_for(champion, mode, &lane, tier), &statics.version, &text); Ok(b) };
            let mut b = get(tier)?;
            b.rank = if mode == "ranked" { rank_name(tier) } else { String::new() };
            // Few games are better than none, should the wider group not come.
            if let Some(w) = wider(mode, tier) && b.rune_games < ENOUGH && let Ok(mut all) = get(w) && all.rune_games > b.rune_games { all.rank = instead(w, tier); b = all }
            Ok((lane, b))
        };
        match ask() {
            Err(Fail::Later(e, wait)) => {
                // Not everyone who got an error should come back at the same moment.
                let odd = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_micros() as u64 % 400);
                let pause = wait.map_or(Duration::from_millis(300), Duration::from_secs) + Duration::from_millis(odd);
                if until.saturating_duration_since(Instant::now()) < pause.saturating_add(Duration::from_millis(500)) { return Err(Fail::Later(e, wait)) }
                std::thread::sleep(pause);
                if !wanted() { return Err(Fail::Later(e, wait)) }
                ask()
            }
            r => r,
        }
    }

    /// Main lanes hardly move, so a saved one is good for a week, and longer when OP.GG can't be reached.
    fn main_lane(&self, champion: i64, name: &str, patch: &str, until: Instant) -> Result<String, Fail> {
        let key = format!("lane-{champion}");
        let saved = cache::load(&self.home, &key);
        if let Some(s) = &saved && s.age < 7 * 24 * 3600 { return Ok(s.text.clone()) }
        match (self.opgg.main_position(name, until), saved) {
            (Ok(lane), _) => { cache::save(&self.home, &key, patch, &lane); Ok(lane) }
            (Err(_), Some(s)) => Ok(s.text),
            (Err(e), None) => Err(e),
        }
    }
}

/// The rank group to use when this one has too few games, as on the first days of a patch. Only ranked games have ranks.
fn wider(mode: &str, tier: &str) -> Option<&'static str> { match tier { _ if mode != "ranked" => None, "all" => None, TIER => Some("all"), _ => Some(TIER) } }

fn instead(wide: &str, tier: &str) -> String { format!("{}, not enough {} games", rank_name(wide), rank_name(tier)) }
