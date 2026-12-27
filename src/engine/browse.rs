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
        self.change(|i| if i.view.phase != Phase::Select { i.asked += 1; i.enemies.clear(); (i.versus, i.partner, i.chances) = (None, None, vec![]); i.curious = false; i.view = i.view.afresh() });
    }

    /// Opened during a game: show what was decided in champ select, unless that was another game.
    pub(super) fn resume(self: &Arc<Self>) {
        let fresh = std::fs::metadata(self.home.join("plan.json")).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d < Duration::from_secs(90 * 60));
        let Some(p) = Plan::load(&self.home).filter(|p| fresh && p.champion > 0) else { return };
        let mut foes = p.foes.clone();
        foes.sort_by_key(|&c| c != p.enemy);
        self.show(Look::Game, p.champion, &p.lane, Some(p.enemy).filter(|e| *e > 0), foes);
    }
}
