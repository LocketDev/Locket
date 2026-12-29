//! A build outside champ select: a champion looked up, or the game that is on.

use super::*;

impl Engine {
    /// Show a champion's build outside champ select, against `foe` where that's known. Nothing goes into League.
    pub(super) fn show(self: &Arc<Self>, look: Look, champion: i64, lane: &str, foe: Option<i64>, foes: Vec<i64>) {
        self.show_in(if lane.is_empty() && look == Look::Game { "aram" } else { "ranked" }, look, champion, lane, foe, foes)
    }

    fn show_in(self: &Arc<Self>, mode: &str, look: Look, champion: i64, lane: &str, foe: Option<i64>, foes: Vec<i64>) {
        self.change(|i| {
            i.asked += 1;
            (i.chosen, i.chosen_enemy, i.versus, i.partner, i.chances, i.curious) = (None, foe, None, None, vec![], false);
            (i.enemies, i.board) = (foes, Board::default());
            i.never.clear();
            i.view = View { look, mode: mode.into(), pick: Pick { champion, position: lane.into(), ..Default::default() }, ..i.view.afresh() };
        });
        self.fetch();
        self.face(true);
    }

    /// A second one, to look champions up with while this one stays with the draft. It never talks to League.
    pub fn book(&self, tell: impl Fn(View) + Send + Sync + 'static) -> Arc<Engine> {
        let opgg = OpGg { agent: self.opgg.agent.clone(), url: self.opgg.url.clone(), limit: self.opgg.limit, shared: self.opgg.shared.clone(), resting: Default::default() };
        Arc::new(Engine::new(self.lock().settings, opgg, self.web.clone(), self.home.clone(), self.matchups, Box::new(tell)))
    }

    /// Look a champion up with it, by itself or against `foe`: for ARAM while `main` is there, and with the `foes` of its draft to choose from.
    pub fn look_up(self: &Arc<Self>, main: &Engine, champion: i64, lane: &str, foe: i64, foes: Vec<i64>) {
        let (settings, tier, lanes, demo, view) = { let i = main.lock(); (i.settings, i.tier, i.lanes.clone(), i.demo, i.view.clone()) };
        {
            let mut i = self.lock();
            (i.settings, i.tier, i.demo, i.lanes) = (settings, tier, demo, lanes.or(i.lanes.take()));
            i.view = View { phase: Phase::Idle, two: vec![], timers: None, ..view.afresh() };
        }
        if view.mode == "aram" { return self.show_in("aram", Look::Browse, champion, "", None, vec![]) }
        if foes.contains(&foe) && foe != champion { return self.show(Look::Browse, champion, lane, Some(foe), foes) }
        self.browse(champion, lane, foe)
    }

    /// Back to one that was looked up before, as it was left.
    pub fn reopen(self: &Arc<Self>, v: View, foe: i64) {
        self.change(|i| {
            i.asked += 1;
            i.chosen = Some(v.position.clone()).filter(|p| !p.is_empty());
            (i.chosen_enemy, i.versus, i.partner, i.chances, i.curious) = (Some(foe).filter(|f| *f > 0), None, None, vec![], false);
            (i.enemies, i.board) = (v.advice.enemies.clone(), Board::default());
            i.never.clear();
            i.view = View { ready: i.view.ready.clone(), added: i.view.added, ..v };
        });
        // It was left before its build came.
        if self.lock().view.build.is_none() { self.fetch() }
        self.face(true);
    }

    /// Look a champion up by itself, or against `foe`, with others from that lane to choose from.
    pub(super) fn browse(self: &Arc<Self>, champion: i64, lane: &str, foe: i64) {
        if foe <= 0 || foe == champion { return self.show(Look::Browse, champion, lane, None, vec![]) }
        let mut foes = self.common(champion, lane, 5);
        foes.retain(|c| *c != foe);
        foes.insert(0, foe);
        foes.truncate(5);
        self.show(Look::Browse, champion, lane, Some(foe), foes)
    }

    /// Back to the first screen. A champ select that's running stays.
    pub fn leave(self: &Arc<Self>) {
        let mut left = false;
        self.change(|i| if i.view.phase != Phase::Select {
            left = true;
            i.asked += 1; i.enemies.clear(); (i.versus, i.partner, i.chances) = (None, None, vec![]); i.curious = false; i.view = i.view.afresh();
        });
        if left { self.clear_parsed() }
    }

    /// What was decided in the last champ select, unless its game must be over by now.
    pub(super) fn plan(&self) -> Option<Plan> {
        let fresh = std::fs::metadata(self.home.join("plan.json")).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d < Duration::from_secs(90 * 60));
        if !fresh { return None }
        Plan::load(&self.home).filter(|p| p.champion > 0)
    }

    /// In a game without having seen its champ select: show what was decided there, or else the build for what League says you play.
    /// `sure`: the plan is taken for this game's also when League doesn't say.
    pub(super) fn resume(self: &Arc<Self>, sure: bool) {
        let lcu = self.lock().lcu.clone();
        let said = lcu.and_then(|l| self.said(&l));
        // TFT, say.
        if said.as_ref().is_some_and(|s| s.0.is_empty()) { return }
        if let Some(p) = self.plan().filter(|p| said.as_ref().map_or(sure, |s| s.1.0 == p.champion)) {
            self.show(Look::Game, p.champion, &p.lane, Some(p.enemy).filter(|e| *e > 0), first(p.foes, p.enemy));
        } else if let Some((mode, (champion, lane), _)) = said { self.show_in(mode, Look::Game, champion, &lane, None, vec![]) }
        self.meet();
    }

    /// The game that's on, as League's client has it.
    fn said(&self, lcu: &Lcu) -> Option<Met> {
        let flow = lcu.get("/lol-gameflow/v1/session").ok()?;
        let mode = mode(flow["gameData"]["queue"]["gameMode"].as_str().unwrap_or("CLASSIC"));
        if mode.is_empty() { return Some((mode, Default::default(), vec![])) }
        let (mine, foes) = players::dealt(&flow, &puuid(lcu))?;
        Some((mode, mine, foes))
    }

    /// Find out whom you really face: champ select shows nobody in a custom game, and can only guess who goes where in others.
    pub(super) fn meet(self: &Arc<Self>) {
        { let mut i = self.lock(); if i.meeting || i.demo || i.view.look == Look::Game && i.view.mode != "ranked" { return } i.meeting = true }
        let me = self.clone();
        std::thread::spawn(move || { me.look_round(); me.lock().meeting = false });
    }

    /// The client knows it first, the game itself for certain. Nothing is asked any more once that has said it.
    fn look_round(self: &Arc<Self>) {
        let mut told = false;
        while self.lock().view.phase == Phase::Game {
            let now = self.statics().ok().and_then(|st| self.game.now(&st));
            let on = now.is_some();
            let lcu = self.lock().lcu.clone().filter(|_| !told && !on);
            let met = now.map(|n| (mode(&n.mode), (n.champion, n.lane), n.foes)).or_else(|| self.said(&lcu?));
            if let Some((mode, mine, foes)) = met {
                if mode.is_empty() { return }
                told |= !foes.is_empty();
                self.faced(mode, &mine, &foes);
                if on && !foes.is_empty() { return }
            }
            // Alone in the Practice Tool, a bot can still join.
            std::thread::sleep(if on { 2 * RETRY } else { RETRY / 2 });
        }
    }

    /// You play this against these: show it, and leave it for the marks and the result.
    fn faced(self: &Arc<Self>, mode: &str, mine: &(i64, String), foes: &[(i64, String)]) {
        let v = self.lock().view.clone();
        if mine.0 <= 0 || v.phase != Phase::Game || v.look == Look::Browse { return }
        let other = v.look != Look::Game || v.pick.champion != mine.0;
        if other { self.show_in(mode, Look::Game, mine.0, &mine.1, None, vec![]) }
        let lanes = self.known_lanes().map(|l| l.0).unwrap_or_default();
        let plan = || {
            self.settle();
            let (v, chosen) = { let i = self.lock(); (i.view.clone(), i.chosen_enemy) };
            if v.phase != Phase::Game || v.look != Look::Game || v.pick.champion != mine.0 { return None }
            let mut p = plan_of(&v);
            // Its build can't be reached: what was decided before still counts.
            if v.build.is_none() && let Some(old) = self.plan().filter(|p| p.champion == mine.0) { p = old }
            if p.enemy == 0 { p.enemy = chosen.unwrap_or(0) }
            let before = (p.enemy, p.foes.clone());
            p.facing(foes, &lanes);
            let new = p.enemy != before.0 || !lcu::same(&p.foes, &before.1);
            Some((v, p, new))
        };
        let Some((_, p, new)) = plan() else { return };
        if !other && !new { return }
        { let mut i = self.lock(); (i.chosen_enemy, i.enemies) = (Some(p.enemy).filter(|e| *e > 0), first(p.foes, p.enemy)) }
        self.face(true);
        let Some((v, p, _)) = plan() else { return };
        p.save(&self.home);
        self.note_enemy(&v, p.enemy);
    }

    /// Wait for the build and the matchup that are being asked for, but not for ever.
    fn settle(&self) {
        for _ in 0..300 {
            { let i = self.lock(); if !(i.view.loading || i.working || i.studying || i.curious) { return } }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// The mode, you with your lane, and the enemies with theirs. A mode without builds has no name.
type Met = (&'static str, (i64, String), Vec<(i64, String)>);

/// Your opponent before the others.
fn first(mut foes: Vec<i64>, enemy: i64) -> Vec<i64> { foes.sort_by_key(|&c| c != enemy); foes }

/// Your account, by which the client tells who is who.
pub(super) fn puuid(lcu: &Lcu) -> String { lcu.get("/lol-summoner/v1/current-summoner").unwrap_or_default()["puuid"].as_str().unwrap_or("").to_string() }
