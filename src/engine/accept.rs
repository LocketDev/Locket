//! Accepting a match for the player, only where they turned that on in Settings.

use super::*;

/// How long the player has to answer first. League gives about ten seconds.
const WAIT: Duration = Duration::from_millis(if cfg!(test) { 100 } else { 3000 });

impl Engine {
    /// A match was found. What the player says in League always counts, and a refusal isn't tried again.
    pub(super) fn found(self: &Arc<Self>, lcu: &Lcu) {
        let match_ = { let mut i = self.lock(); i.found += 1; if !i.settings.accept || i.demo { return } i.found };
        let (me, lcu) = (self.clone(), lcu.clone());
        std::thread::spawn(move || {
            std::thread::sleep(WAIT);
            // It can be over, another one, or switched off by now.
            { let i = me.lock(); if i.found != match_ || i.flow != "ReadyCheck" || !i.settings.accept { return } }
            if lcu.unanswered() && let Err(e) = lcu.accept() { crate::report::log(&format!("Couldn't accept the match: {e}")) }
        });
    }
}
