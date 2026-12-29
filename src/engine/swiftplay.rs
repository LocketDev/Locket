//! Swiftplay: two champions chosen in the lobby, and the game deals one of them.

use super::*;

impl Engine {
    /// The lobby changed. For Swiftplay it's where you choose: two champions, each with a lane.
    pub(super) fn lobby(self: &Arc<Self>, lobby: &Value) {
        let slots = Slot::all(lobby);
        let two: Vec<(i64, String)> = slots.iter().map(|s| (s.champion, s.lane.clone())).collect();
        let (old, look, shown) = {
            let mut i = self.lock();
            // It also ends when the game begins, and then the two still count.
            if i.demo || i.view.phase != Phase::Idle || slots.is_empty() && !matches!(i.flow.as_str(), "" | "None" | "Lobby") { return }
            i.slots = slots;
            (i.view.two.clone(), i.view.look, (i.view.pick.champion, i.view.pick.position.clone()))
        };
        if two.is_empty() {
            let _ = std::fs::remove_file(self.home.join(SLOTS));
            if !old.is_empty() { self.change(|i| { (i.view.two, i.view.timers) = (vec![], None); if i.view.look == Look::Lobby { i.asked += 1; i.view = i.view.afresh() } }) }
            return
        }
        if old != two {
            self.change(|i| i.view.two = two.clone());
            let on = if look == Look::Lobby && two.contains(&shown) { shown.clone() } else { two.iter().find(|t| !old.contains(t)).unwrap_or(&two[0]).clone() };
            if look == Look::No || look == Look::Lobby && on != shown { self.show_slot(on.0, &on.1) }
            if old.is_empty() { self.look_at_timers() }
            self.fill_two(false);
        }
        self.tick();
    }

    /// Show one of the two Swiftplay champions.
    pub fn show_slot(self: &Arc<Self>, champion: i64, lane: &str) { self.show(Look::Lobby, champion, lane, None, vec![]); self.tick() }

    /// League says itself which runes are in the slot, so that's what the tick goes by.
    fn tick(&self) {
        self.change(|i| {
            let (Look::Lobby, Some(b), Some(st)) = (i.view.look, i.view.shown(), i.view.statics.as_ref()) else { return };
            let (me, lane, p) = (i.view.pick.champion, &i.view.pick.position, perks(&b, st));
            let there = i.slots.iter().any(|s| s.champion == me && s.lane == *lane && lcu::same(&s.perks, &p));
            if there { i.view.note = Some((true, "Runes and spells imported".into())) } else if matches!(i.view.note, Some((true, _))) { i.view.note = None }
        });
    }

    /// A champion's build outside a draft, with the rune page or style you last chose for it.
    fn prepared(&self, champion: i64, lane: &str, build: Build) -> View {
        let mut v = { let i = self.lock(); View { mode: "ranked".into(), position: lane.into(), pick: Pick { champion, position: lane.into(), ..Default::default() }, build: Some(Arc::new(build)), ..i.view.afresh() } };
        let Some((l, e)) = draft::lane(lane).and_then(|l| Some((l, self.guide(champion, l)?))) else { return v };
        let styles = styles::of(champion, draft::LANES[l], &e.slots, &e.firsts, &e.buys, &e.pages);
        v.own = styles::own(&self.home, champion, lane);
        match styles::chosen(&self.home, champion, lane) {
            Some(Chosen::Yours) => v.take_own(&styles),
            Some(Chosen::Style(name)) => v.style = styles.iter().find(|s| s.name == name).cloned(),
            Some(Chosen::Page(key, sub)) if !styles.is_empty() => v.style = styles::with(&styles, key, sub),
            Some(Chosen::Page(key, sub)) => v.page = e.pages.iter().find(|p| p.primary.first() == Some(&key) && p.sub_style == sub).cloned(),
            None => {}
        }
        v.advice = Arc::new(Advice { shoes: styles::shoes(&e.buys), pages: e.pages.clone(), slots: e.slots.clone(), styles, ..Default::default() });
        v
    }

    /// The build for a slot: as it's shown, or as it would be.
    fn slot_view(&self, s: &Slot) -> Option<View> {
        let v = self.lock().view.clone();
        if v.look == Look::Lobby && v.build.is_some() && (v.pick.champion, &v.pick.position) == (s.champion, &s.lane) { return Some(v) }
        let saved = self.saved(s.champion, "ranked", &s.lane)?;
        Some(self.prepared(s.champion, &saved.lane, saved.build))
    }

    /// Runes, spells and items for both Swiftplay champions, each in its own place. What you changed there yourself
    /// stays, unless you `asked` for the one that's shown.
    pub(super) fn fill_two(self: &Arc<Self>, asked: bool) {
        let me = self.clone();
        std::thread::spawn(move || {
            // Someone going through champions doesn't want each one.
            std::thread::sleep(Duration::from_millis(250));
            let slots = me.lock().slots.clone();
            for s in &slots {
                let there = || me.lock().slots.iter().any(|x| (x.champion, &x.lane) == (s.champion, &s.lane));
                let shown = || { let i = me.lock(); i.view.look == Look::Lobby && (i.view.pick.champion, &i.view.pick.position) == (s.champion, &s.lane) && i.view.loading };
                // The one on screen is being asked for already.
                while shown() { std::thread::sleep(Duration::from_millis(100)) }
                if there() && me.saved(s.champion, "ranked", &s.lane).is_none_or(|b| !b.fresh) { let _ = me.refresh(s.champion, "ranked", &s.lane, &there); }
            }
            let mut said = None;
            for _ in 0..3 {
                said = me.fill_now(asked).err();
                if said.is_none() { break }
                std::thread::sleep(RETRY);
            }
            if let Some(e) = said { if me.lock().flow == "Lobby" { me.change(|i| if i.view.look == Look::Lobby { i.view.note = Some((false, format!("Couldn't import runes: {e}"))) }) } } else { me.tick() }
        });
    }

    pub(super) fn fill_now(&self, asked: bool) -> Result<(), String> {
        let _one = self.importing.lock().unwrap_or_else(|p| p.into_inner());
        let (lcu, settings, slots, st, shown) = { let i = self.lock(); (i.lcu.clone(), i.settings, i.slots.clone(), i.view.statics.clone(), (i.view.pick.champion, i.view.pick.position.clone())) };
        let (Some(lcu), Some(st)) = (lcu, st) else { return Ok(()) };
        // No window opens for a lobby, so the import isn't left to one.
        let settings = if settings.popup { Settings::load() } else { settings };
        // What went into the slots of this lobby. The tray and the window share it.
        let file = self.home.join(SLOTS);
        let mut put: Value = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
        let key = |s: &Slot| format!("{}-{}", s.champion, s.lane);
        // One that was taken out and comes back starts over.
        if let Some(p) = put.as_object_mut() { p.retain(|k, _| k == "sets" || slots.iter().any(|s| key(s) == *k)) }
        let (mut want, mut sets) = (vec![], vec![]);
        for s in &slots {
            let Some((v, b)) = self.slot_view(s).and_then(|v| { let b = v.shown()?; Some((v, b)) }) else { continue };
            let (last, p) = (put[key(s)].as_array().map(|_| lcu::ids(&put[key(s)])), perks(&b, &st));
            let theirs = last.as_ref().is_some_and(|l| !lcu::same(l, &s.perks)) && !(asked && (shown.0, shown.1.as_str()) == (s.champion, s.lane.as_str()));
            if !theirs { want.push(Fill { champion: s.champion, lane: s.lane.clone(), runes: (settings.runes && p.len() == 9 && b.sound()).then_some((b.primary_style, b.sub_style, p)), spells: if settings.spells && last.is_none() { b.spells.clone() } else { vec![] } }) }
            let set = |name: &str, v: &View, b: &Build| item_set(name, s.champion, 11, b, &[], &v.slots(), &st, v.quest());
            sets.extend(with_others(set(&title(st.champion(s.champion), &v.position), &v, &b), v.others().iter().filter_map(|(name, v)| Some(set(&format!("{}: {} {name}", lcu::TAG, st.champion(s.champion)), v, &v.shown()?)))));
        }
        if settings.items {
            let what = json!(sets.iter().map(|s| (&s["title"], &s["blocks"])).collect::<Vec<_>>());
            if put["sets"] != what { put_items(&lcu, sets)?; put["sets"] = what }
        }
        if !want.is_empty() {
            let now = lcu.fill_slots(&want)?;
            for s in now.iter().filter(|s| want.iter().any(|w| (w.champion, &w.lane) == (s.champion, &s.lane))) { put[key(s)] = json!(s.perks) }
            self.lock().slots = now.into_iter().filter(|s| s.champion > 0).collect();
        }
        let _ = cache::write(&file, &put.to_string());
        Ok(())
    }

    /// A Swiftplay game starts, and which of the two it's for isn't known yet: leave a plan for each.
    pub(super) fn plan_two(&self) {
        let slots = self.lock().slots.clone();
        let views: Vec<View> = slots.iter().filter_map(|s| self.slot_view(s)).collect();
        let Some(first) = views.first() else { return };
        self.leave_note(first, 0);
        Plan::save_all(&views.iter().map(plan_of).collect::<Vec<_>>(), &self.home);
    }

    /// Which of the two champions it is, and against whom, from the game that's loading.
    pub(super) fn dealt(self: &Arc<Self>, lcu: &Lcu) {
        let me = browse::puuid(lcu);
        for _ in 0..15 {
            let found = lcu.get("/lol-gameflow/v1/session").ok().and_then(|f| players::dealt(&f, &me)).filter(|d| !d.1.is_empty());
            if let Some(((champion, lane), foes)) = found {
                let skin = self.lock().slots.iter().find(|s| s.champion == champion).map_or(0, |s| s.skin);
                let skin = if skin % 1000 == 0 { skin } else { me::arts(lcu, champion).get(&skin).copied().unwrap_or(skin) };
                self.know(|m| m.wear(skin));
                self.play_one(champion, &lane, &foes);
                // The window had one of the two up, or neither.
                return if self.lock().view.phase == Phase::Game { self.resume(true) }
            }
            std::thread::sleep(Duration::from_secs(2));
            if self.lock().view.phase != Phase::Game { return }
        }
        self.meet()
    }

    fn play_one(&self, champion: i64, lane: &str, foes: &[(i64, String)]) {
        let slots = self.lock().slots.clone();
        let Some(slot) = slots.iter().find(|s| s.champion == champion && s.lane == lane).or_else(|| slots.iter().find(|s| s.champion == champion)) else { return };
        let Some(mut v) = self.slot_view(slot) else { return };
        // The lane League gave you, even where it wasn't the one you asked for.
        if !lane.is_empty() { v.position = lane.into() }
        let all: Vec<i64> = foes.iter().map(|f| f.0).collect();
        let lanes = self.known_lanes();
        let at = |l: usize| foes.iter().find(|f| f.1 == draft::LANES[l]).map(|f| f.0).or_else(|| draft::laner(&all, l, &lanes.as_ref()?.0));
        let here = draft::lane(&v.position);
        let enemy = here.and_then(at).unwrap_or(0);
        let partner = here.and_then(draft::partner_lane).and_then(at).filter(|p| *p != enemy).unwrap_or(0);
        let edge = here.and_then(|l| self.table(champion, l)).and_then(|t| t.into_iter().find(|t| t.0 == enemy)).map_or(0.0, |t| Matchup::new(t.1, t.2, None, None).edge());
        pool::add(&self.home, champion, &v.position, cache::now());
        self.leave_note(&v, enemy);
        Plan { enemy, partner, edge, foes: all, ..plan_of(&v) }.save(&self.home);
    }
}
