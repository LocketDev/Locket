//! Made-up drafts for `--demo`.

use super::*;

/// A made-up draft: your lane, champions you could play with the picked one first, and the enemies with yours first.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft { pub lane: String, pub pool: Vec<i64>, pub foes: Vec<i64>, pub mates: Vec<i64> }

/// The moments of a draft, for `--demo`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step { Ban, Pick, Enemy, Locked, Game, Aram }

impl Engine {
    /// An engine that never looks at League and keeps its files apart from the real ones.
    pub fn demo(tell: impl Fn(View) + Send + Sync + 'static) -> Arc<Engine> {
        let web = statics::web();
        let settings = Settings { rank: Rank::Emerald, ..Settings::load() };
        let e = Arc::new(Engine::new(settings, OpGg::new(web.clone()), web, statics::dir().join("demo"), true, Box::new(tell)));
        e.lock().demo = true;
        e
    }

    /// A usual draft: a random lane and champions that are really played there. Needs OP.GG the first time.
    pub fn draw(&self) -> Result<Draft, String> {
        let statics = self.statics()?;
        statics.load_items(&self.web);
        if self.known_lanes().is_none() { self.ask_lanes(&statics, Instant::now() + self.opgg.limit).map_err(Fail::said)? }
        let mut seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1;
        let mut dice = move |n: usize| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 20) as usize % n.max(1) };
        let lane = dice(5);
        let mut taken: Vec<i64> = vec![];
        let mut take = |l: usize, taken: &mut Vec<i64>| { let all: Vec<i64> = self.common(0, draft::LANES[l], 20).into_iter().filter(|c| !taken.contains(c)).collect(); if let Some(&c) = all.get(dice(all.len())) { taken.push(c) } };
        for _ in 0..5 { take(lane, &mut taken) }
        let pool = taken.clone();
        for l in [lane].into_iter().chain((0..5).filter(|l| *l != lane)) { take(l, &mut taken) }
        let foes = taken.split_off(pool.len());
        taken.extend(&foes);
        let known = taken.len();
        for l in (0..5).filter(|l| *l != lane) { take(l, &mut taken) }
        Ok(Draft { lane: draft::LANES[lane].into(), foes, mates: taken.split_off(known), pool })
    }

    /// Show one moment of a made-up draft.
    pub fn play(self: &Arc<Self>, d: &Draft, step: Step) {
        let me = d.pool.first().copied().unwrap_or(0);
        let picked = matches!(step, Step::Locked | Step::Game | Step::Aram);
        self.change(|i| {
            i.asked += 1;
            (i.chosen, i.chosen_enemy, i.versus, i.partner, i.chances, i.curious, i.pickable) = (None, None, None, None, vec![], false, None);
            i.never.clear();
            i.enemies = if picked && step != Step::Aram { d.foes.clone() } else { vec![] };
            i.turn += 1;
            i.pool = d.pool.iter().map(|&c| (c, d.lane.clone())).collect();
            i.played = d.pool.iter().copied().zip([142, 61, 24, 8, 0]).collect();
            let spots = d.mates.iter().copied().zip((0..5).filter(|l| draft::LANES[*l] != d.lane)).collect();
            let act = match step { Step::Ban => Some(Act::Ban), Step::Pick => Some(Act::Declare), Step::Enemy => Some(Act::Lock), _ => None };
            i.board = Board { act, banning: step == Step::Ban, wanted: d.mates.clone(), spots, bench: if step == Step::Aram { d.pool.get(1..).unwrap_or(&[]).to_vec() } else { vec![] }, ..Default::default() };
            let (mode, lane) = if step == Step::Aram { ("aram", "") } else { ("ranked", d.lane.as_str()) };
            i.view = View { phase: if step == Step::Game { Phase::Game } else { Phase::Select }, look: if step == Step::Game { Look::Game } else { Look::No }, mode: mode.into(),
                pick: Pick { champion: if picked { me } else { 0 }, locked: picked, position: lane.into(), ..Default::default() }, ..i.view.afresh() };
        });
        self.fetch();
        self.face(true);
        if picked { return }
        if step == Step::Enemy { self.pick_in_turn(d) }
        // The real app has these from before champ select.
        let (me, d) = (self.clone(), d.clone());
        std::thread::spawn(move || {
            let (Ok(statics), Some(lane)) = (me.statics(), draft::lane(&d.lane)) else { return };
            let Some(&foe) = d.foes.first() else { return };
            for &c in &d.pool {
                if me.table(c, lane).is_none() && me.ask_guide(&statics, c, foe, lane, Instant::now() + me.opgg.limit).is_err() { return }
                if me.saved(c, "ranked", &d.lane).is_none() { let _ = me.refresh(c, "ranked", &d.lane, &|| true); }
                me.face(false);
            }
        });
    }

    /// Both teams of a made-up draft lock in one after another, your opponent near the end.
    fn pick_in_turn(self: &Arc<Self>, d: &Draft) {
        let (me, d, turn) = (self.clone(), d.clone(), self.lock().turn);
        std::thread::spawn(move || for (n, (theirs, at)) in [(false, 1), (true, 2), (true, 1), (false, 0), (false, 3), (true, 3), (true, 0), (false, 2), (true, 4)].into_iter().enumerate() {
            std::thread::sleep(Duration::from_millis(800));
            {
                let mut i = me.lock();
                if i.turn != turn { return }
                let Some(&c) = (if theirs { &d.foes } else { &d.mates }).get(at) else { continue };
                if theirs { i.enemies.push(c) } else { i.board.wanted.retain(|w| *w != c); i.board.allies.push(c) }
                i.board.taken.push(c);
            }
            me.face(n == 8);
        });
    }
}
