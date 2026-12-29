//! Showing whom you want, banning and locking in, in League. Only ever because the player pressed for it just now.

use super::*;

const SESSION: &str = "/lol-champ-select/v1/session";
/// How long League gets to show that it did it.
const SHOWS: Duration = Duration::from_millis(if cfg!(test) { 100 } else { 2500 });

/// Whether champ select shows that it happened.
fn done(b: &Board, locked: bool, act: Act, champion: i64) -> bool {
    match act { Act::Declare => b.shown == champion, Act::Ban => b.banned.contains(&champion), Act::Lock => locked && b.shown == champion }
}

impl Engine {
    /// `knew` is what the player was told stands in the way: anything else that does stops it.
    pub fn act(self: &Arc<Self>, act: Act, champion: i64, knew: Option<Snag>) {
        let (lcu, demo) = {
            let mut i = self.lock();
            if i.view.phase != Phase::Select || i.view.sent.is_some_and(|s| !s.no) { return }
            i.view.sent = Some(Sent { act, champion, no: false });
            (i.lcu.clone(), i.demo)
        };
        self.change(|_| {});
        if demo { return self.pretend(act, champion) }
        let me = self.clone();
        std::thread::spawn(move || {
            let no = lcu.is_none_or(|l| !me.put_in(&l, act, champion, knew));
            me.change(|i| if i.view.sent == Some(Sent { act, champion, no: false }) { i.view.sent = no.then_some(Sent { act, champion, no }) });
        });
    }

    /// False when League refused.
    fn put_in(self: &Arc<Self>, lcu: &Lcu, act: Act, champion: i64, knew: Option<Snag>) -> bool {
        // As it is now, not as it was when it was drawn.
        let Ok(s) = lcu.get(SESSION) else { return false };
        let (b, own) = (draft::board(&s), self.lock().pickable.clone());
        let snag = b.snag(act, champion, own.as_deref());
        // The turn is over, or something is in the way that the player hasn't seen: nothing is sent, and the screen says what.
        let Some((_, entry)) = draft::turn(&s).filter(|t| t.0 == act && snag == knew && !snag.is_some_and(|s| s.stops(act))) else { self.session(&s); return true };
        let took = lcu.act(entry, champion, act != Act::Declare);
        // An answer can get lost after it was done, so champ select has the last word.
        let until = Instant::now() + if took.is_ok() { SHOWS } else { SHOWS / 5 };
        while Instant::now() < until {
            { let i = self.lock(); if i.view.phase != Phase::Select || done(&i.board, i.view.pick.locked, act, champion) { return true } }
            std::thread::sleep(Duration::from_millis(20));
        }
        let Ok(s) = lcu.get(SESSION) else { return self.lock().view.phase != Phase::Select };
        let ok = done(&draft::board(&s), Pick::from_session(&s).is_some_and(|p| p.locked), act, champion);
        if ok { self.session(&s) }
        ok
    }

    /// Bought during champ select, or free this week: asked again as each turn begins.
    pub(super) fn look_whom_you_own(self: &Arc<Self>) {
        let (Some(lcu), me) = (self.lock().lcu.clone(), self.clone()) else { return };
        std::thread::spawn(move || if let Some(own) = lcu.pickable() {
            { let mut i = me.lock(); if i.pickable.as_ref() == Some(&own) { return } i.pickable = Some(own) }
            me.face(false)
        });
    }

    /// In a made-up draft it just happens.
    fn pretend(self: &Arc<Self>, act: Act, champion: i64) {
        let mut p = {
            let mut i = self.lock();
            let p = i.view.pick.clone();
            i.view.sent = None;
            match act { Act::Ban => { i.board.banned.push(champion); (i.board.banning, i.board.act) = (false, None) } Act::Declare => i.board.shown = champion, Act::Lock => (i.board.shown, i.board.act) = (champion, None) }
            p
        };
        if act != Act::Ban { (p.champion, p.locked) = (champion, act == Act::Lock) }
        self.picked(p);
        self.face(true);
    }
}
