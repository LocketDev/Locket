//! Player pages and in-game enemy scouting: reading profiles from the client, in memory only.

use super::*;
use crate::advice::{habits::{self, Habits}, profile as agg};
use crate::{away, players};

/// Your account, by which the client tells who is who.
fn my_puuid(lcu: &Lcu) -> String { lcu.get("/lol-summoner/v1/current-summoner").unwrap_or_default()["puuid"].as_str().unwrap_or("").to_string() }

impl Engine {
    /// Read the five enemies of a running game, with their visible names and ranks.
    /// Names come only from the client's own session, only in game, and never in champ select.
    pub fn refresh_scouts(self: &Arc<Self>) {
        let (Some(lcu), me) = (self.lock().lcu.clone(), self.clone()) else { return };
        if self.lock().view.phase != Phase::Game { return }
        std::thread::spawn(move || {
            let _sp = span("engine.scouts");
            let puuid = my_puuid(&lcu);
            let mut all = players::enemies(&lcu, &puuid);
            if all.is_empty() { return }
            me.change(|i| i.view.scouts = all.clone());
            let statics = me.statics().ok();
            let name = move |c: i64| statics.as_ref().map_or(String::new(), |s| s.champion(c).to_string());
            // `tell` gets a snapshot to publish; no lock is held across the call, so no nested locking.
            let tell = { let me = me.clone(); move |snap: &[players::EnemyScout]| me.change(|i| i.view.scouts = snap.to_vec()) };
            players::scout(&lcu, &name, &mut all, &tell);
            me.change(|i| i.view.scouts = all);
        });
    }

    /// Open a player page by PUUID, from a live enemy or a searched name.
    /// `champion` and `lane` are what they're on in this game; 0 and empty from Search. Nothing is written to disk.
    pub fn open_profile(self: &Arc<Self>, puuid: &str, champion: i64, lane: &str, live: bool) {
        self.turn_to(puuid, champion, lane, live, None)
    }

    /// The same, but when it's the answer to a search only while that search's page, `of`, is still open.
    pub(super) fn turn_to(self: &Arc<Self>, puuid: &str, champion: i64, lane: &str, live: bool, of: Option<u64>) {
        if puuid.is_empty() { return }
        let mut open = None;
        self.change(|i| if of.is_none_or(|p| p == i.page) {
            i.page += 1;
            (i.view.profile_loading, i.view.profile_miss, i.view.asked) = (i.lcu.is_some(), None, None);
            if i.lcu.is_none() { i.view.profile_miss = Some("League isn't running".into()) }
            open = i.lcu.clone().map(|l| (l, i.page));
        });
        let (Some((lcu, page)), me) = (open, self.clone()) else { return };
        let (puuid, lane) = (puuid.to_string(), lane.to_string());
        std::thread::spawn(move || {
            let found = players::profile(&lcu, &puuid);
            let games = found.as_ref().map_or(vec![], |p| p.games.clone());
            // Another page was opened, or this one closed, while the client was answering.
            let mut wanted = false;
            let mut shown = found.map(|p| PlayerProfile {
                name: p.name, icon: p.icon, level: p.level, solo: p.solo, flex: p.flex, peak: p.peak, champion,
                plays: agg::plays(&p.games, champion, 4), last_games: agg::last_games(&p.games, 20),
                lane: if lane.is_empty() { agg::lane_guess(&p.games).into() } else { lane.clone() }, habits: Habits::Reading, live,
            });
            me.change(|i| if i.page == page {
                wanted = true;
                i.view.profile_loading = false;
                if shown.is_none() { i.view.profile_miss = Some("Name hidden".into()) }
                i.view.profile = shown.clone().map(Arc::new);
            });
            let Some(p) = shown.as_mut().filter(|_| wanted) else { return };
            // Who they are comes first. How they play takes a few seconds more: it's read from each game minute by minute.
            let known = me.lock().tracks.get(&puuid).cloned().unwrap_or_default();
            let mut all = players::tracks(&lcu, &games, &known);
            p.habits = habits::habits(&all, &lane);
            if matches!(p.habits, Habits::Known("support", _)) {
                players::add_vision(&lcu, &mut all);
                p.habits = habits::habits(&all, &lane);
            }
            if let (Habits::Known(l, _), true) = (&p.habits, lane.is_empty()) { p.lane = l.to_string() }
            me.change(|i| if i.page == page {
                if i.tracks.len() > 9 { i.tracks.clear() }
                i.tracks.insert(puuid, all);
                i.view.profile = shown.clone().map(Arc::new);
            });
        });
    }

    /// Look a player up by `Name#Tag` while League is closed, on `server` or wherever they seem to play. The page lacks how they play.
    /// The name goes to OP.GG, and is kept only while the page is open.
    pub fn lookup_away(self: &Arc<Self>, riot_id: &str, server: Option<&'static str>) {
        let (riot_id, home, mut page) = (riot_id.trim().to_string(), away::home(&install_dir()), 0);
        self.change(|i| { i.page += 1; page = i.page; i.view.profile = None; i.view.profile_loading = true; i.view.profile_miss = None; i.view.asked = Some((riot_id.clone(), server.unwrap_or(home))); });
        let me = self.clone();
        std::thread::spawn(move || {
            let (found, at) = match away::find(&me.opgg, &riot_id, home, server) { Ok((f, at)) => (Ok(f), at), Err(_) => (Err(()), server.unwrap_or(home)) };
            me.change(|i| if i.page == page {
                i.view.profile_loading = false;
                i.view.asked = Some((riot_id.clone(), at));
                match found {
                    Ok(Some(f)) => i.view.profile = Some(Arc::new(PlayerProfile {
                        plays: if f.plays.is_empty() { agg::plays(&f.profile.games, 0, 4) } else { f.plays }, last_games: agg::last_games(&f.profile.games, 20),
                        name: f.profile.name, icon: f.profile.icon, level: f.profile.level, solo: f.profile.solo, flex: f.profile.flex, peak: f.profile.peak, champion: 0, lane: f.lane, habits: Habits::Closed, live: false,
                    })),
                    Ok(None) => i.view.profile_miss = Some(format!("No player {riot_id} on {at}")),
                    Err(()) => i.view.profile_miss = Some("Couldn't look them up just now".into()),
                }
            });
        });
    }

    /// League was opened with such a page up: how they play can be read now. The client takes a while to sign in, and knows nobody before that.
    pub(super) fn complete_profile(self: &Arc<Self>, lcu: &Lcu) {
        let (Some((riot_id, _)), page) = ({ let i = self.lock(); (i.view.asked.clone(), i.page) }) else { return };
        let (me, lcu) = (self.clone(), lcu.clone());
        std::thread::spawn(move || for _ in 0..20 {
            let there = { let i = me.lock(); i.page == page && i.lcu.is_some() };
            if !there { return }
            if let Some(p) = players::lookup(&lcu, &riot_id) { return me.turn_to(&p, 0, "", false, Some(page)) }
            std::thread::sleep(RETRY);
        });
    }

    /// Look a player up by `Name#Tag` through the running client, and open their page. While League is closed OP.GG is asked instead.
    /// The name is used for this one call and never kept.
    pub fn lookup_player(self: &Arc<Self>, riot_id: &str) {
        let (Some(lcu), me) = (self.lock().lcu.clone(), self.clone()) else { return self.lookup_away(riot_id, None) };
        let mut page = 0;
        self.change(|i| { i.page += 1; page = i.page; i.view.profile_loading = true; i.view.profile_miss = None; i.view.asked = None; });
        let riot_id = riot_id.to_string();
        std::thread::spawn(move || {
            match players::lookup(&lcu, &riot_id) {
                Some(p) => me.turn_to(&p, 0, "", false, Some(page)),
                None => me.nobody(&riot_id, page),
            }
        });
    }

    /// Said only on the page that asked. Looked at in the same moment as it's said, or a page closed in between would come back.
    pub(super) fn nobody(&self, riot_id: &str, page: u64) {
        self.change(|i| if i.page == page { i.view.profile_loading = false; i.view.profile_miss = Some(format!("No player {riot_id}")); });
    }

    /// Close the player page and go back to what's behind it.
    pub fn close_profile(self: &Arc<Self>) {
        self.change(|i| { i.page += 1; i.view.profile = None; i.view.profile_loading = false; i.view.profile_miss = None; i.view.asked = None; });
    }

    /// Set a live enemy as your lane opponent, from the player page or the scouting row.
    pub fn set_lane_opponent(self: &Arc<Self>, champion: i64) {
        self.change(|i| i.chosen_enemy = Some(champion).filter(|c| *c > 0));
        self.face(true);
    }
}
