//! Runes, items and spells into League, and the choices that change them.

use super::*;

/// Said when an automatic import left the player's own version of the page alone.
pub const KEPT: &str = "Kept your changes to the rune page";

/// How long after the last change to your own build it goes into League: each time there the page is written anew.
const PAUSE: Duration = Duration::from_millis(if cfg!(test) { 60 } else { 600 });

/// How much of the build to import. `Auto` leaves alone what the player changed; the rest are asked for.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Import { Auto, Runes, Items, /** Another style: runes and items. */ Style, /** Only what failed last time; what went in is left alone. */ Retry }

/// What still has to go into League, and why it didn't. Only good while the same build is asked for.
#[derive(Clone, Default)]
pub(super) struct Undone { pub(super) asked: u64, /** The player asked for these runes, so their own changes to the page don't stop them. */ pub(super) force: bool, pub(super) parts: Vec<(&'static str, String)>, /** What already went in, in the order runes, items, spells. */ pub(super) done: Vec<&'static str>, /** The player's own rune page was left alone. */ pub(super) kept: bool }

impl Engine {
    /// Use this rune page with the items that go with it, or with `None` the build's own, and import it if you're locked in.
    pub fn set_page(self: &Arc<Self>, page: Option<Page>) {
        self.choose(page.as_ref().map(|p| Chosen::Page(p.primary.first().copied().unwrap_or(0), p.sub_style)));
        let mut what = Import::Runes;
        self.change(|i| {
            let had = shown_items(&i.view);
            i.view.choose(page.map_or(Way::Usual, Way::Page));
            // What you put in the place of an item belonged to the other build.
            if shown_items(&i.view) != had { (i.view.swaps, what) = (vec![], Import::Style) }
        });
        self.advise();
        self.put(what);
    }

    /// Bring a change you made here into League, if there's a pick of yours to change.
    fn put(self: &Arc<Self>, what: Import) {
        let (locked, lobby) = { let i = self.lock(); (i.view.pick.locked, i.view.look == Look::Lobby) };
        if locked { self.import_later(what) } else if lobby { self.fill_two(true) }
    }

    /// Put the rune page back as it's shown, over what the player changed on it.
    pub fn import_again(self: &Arc<Self>) {
        self.change(|i| i.view.hand = None);
        if self.lock().view.pick.locked { self.import_later(Import::Runes) }
    }

    /// Play the build you made for this champion and lane.
    pub fn set_own(self: &Arc<Self>) {
        self.choose(Some(Chosen::Yours));
        self.change(|i| { let styles = i.view.advice.styles.clone(); i.view.take_own(&styles); (i.view.hand, i.view.swaps) = (None, vec![]) });
        self.advise();
        self.put(Import::Style);
    }

    /// Your own build as it is now, while you make or change it. It's kept at once and goes into League when you pause.
    pub fn change_own(self: &Arc<Self>, own: Own) {
        let (at, page) = { let v = &self.lock().view; ((v.pick.champion, v.position.clone()), v.play.own().map(|o| o.page.clone())) };
        if at.0 == 0 || at.1.is_empty() { return }
        // First on disk: whoever works out the advice meanwhile reads it from there.
        styles::keep(&self.home, at.0, &at.1, Some(&own));
        self.choose(Some(Chosen::Yours));
        let other = page.as_ref() != Some(&own.page);
        self.change(|i| {
            let had = shown_items(&i.view);
            (i.tuned, i.tuning, i.view.hand) = (i.tuned + 1, true, None);
            i.view.set_own(Some(own));
            let styles = i.view.advice.styles.clone();
            i.view.take_own(&styles);
            if shown_items(&i.view) != had { i.view.swaps.clear() }
        });
        let n = self.lock().tuned;
        if other { self.advise() }
        let me = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(PAUSE);
            { let mut i = me.lock(); if i.tuned != n { return } i.tuning &= i.view.pick.locked }
            me.put(Import::Style)
        });
    }

    /// Delete it. If it was the one you play, the popular build is again.
    pub fn drop_own(self: &Arc<Self>) {
        let (at, mine) = { let mut i = self.lock(); (i.tuned, i.tuning) = (i.tuned + 1, false); ((i.view.pick.champion, i.view.position.clone()), i.view.play.mine()) };
        styles::keep(&self.home, at.0, &at.1, None);
        if mine { self.choose(None) }
        self.change(|i| i.view.set_own(None));
        self.advise();
        self.put(if mine { Import::Style } else { Import::Items });
    }

    /// Play it this way, or with `None` the popular way, and import it if you're locked in.
    pub fn set_style(self: &Arc<Self>, style: Option<Style>) {
        self.choose(style.as_ref().map(|s| Chosen::Style(s.name.into())));
        self.change(|i| { i.view.choose(style.map_or(Way::Usual, Way::Style)); i.view.swaps.clear() });
        self.advise();
        self.put(Import::Style);
    }

    /// Buy another item in the place of one, also in the item set if you're locked in.
    pub fn set_item(self: &Arc<Self>, from: i64, to: i64) {
        self.change(|i| i.view.swaps.push((from, to)));
        self.put(Import::Items);
    }

    /// Remember the choice for the next game with this champion.
    fn choose(&self, what: Option<Chosen>) {
        let (champion, lane, mode) = { let i = self.lock(); (i.view.pick.champion, i.view.position.clone(), i.view.mode.clone()) };
        if champion > 0 && mode == "ranked" { styles::choose(&self.home, champion, &lane, what) }
    }

    /// What failed, such as runes with every page taken, is tried again by itself until it works or
    /// champ select ends, and what went in is left alone. After a swap that goes for the new champion.
    pub(super) fn import_later(self: &Arc<Self>, what: Import) {
        let me = self.clone();
        std::thread::spawn(move || {
            let known = |me: &Self| me.lock().view.advice.clone();
            let before = known(&me);
            me.import(what);
            // The enemy's items and pages came while that was going on.
            let now = known(&me);
            if what != Import::Items && (&before.good, &before.pages, &before.styles) != (&now.good, &now.pages, &now.styles) && { let i = me.lock(); i.view.phase == Phase::Select && i.view.pick.locked } { me.import(Import::Items) }
            let failed = |i: &Inner| i.view.phase == Phase::Select && i.view.pick.locked && i.view.build.is_some() && matches!(i.view.note, Some((false, _))) && i.undone.asked == i.asked && !i.undone.parts.is_empty();
            { let mut i = me.lock(); if i.retrying || !failed(&i) { return } i.retrying = true }
            loop {
                std::thread::sleep(RETRY);
                { let mut i = me.lock(); if !failed(&i) { i.retrying = false; return } }
                me.import(Import::Retry);
            }
        });
    }

    pub(super) fn import(&self, what: Import) {
        let by_hand = matches!(what, Import::Runes | Import::Style);
        let _one = self.importing.lock().unwrap_or_else(|p| p.into_inner());
        let mut sp = span("engine.import");
        sp.set("what", match what { Import::Auto => "auto", Import::Runes => "runes", Import::Items => "items", Import::Style => "style", Import::Retry => "retry" });
        let (lcu, mut view, settings, map, spelled, asked, before) = {
            let mut i = self.lock();
            // A retry that won't write the runes leaves a pending edit alone; the others always settle it.
            if what == Import::Retry {
                let runes = i.undone.asked == i.asked && i.undone.parts.iter().any(|p| p.0 == "runes");
                i.tuning &= !(runes && i.settings.runes && i.view.hand.is_none());
            } else { i.tuning &= what == Import::Items; }
            (i.lcu.clone(), i.view.clone(), i.settings, i.map, i.spelled.clone(), i.asked, i.undone.clone())
        };
        let before = if before.asked == asked { before } else { Undone::default() };
        if what == Import::Retry && before.parts.is_empty() { return }
        let force = by_hand || before.force;
        // A retry puts in only what failed last time.
        let redo = |part: &'static str| what != Import::Retry || before.parts.iter().any(|p| p.0 == part);
        if self.lock().demo { return self.change(|i| (i.view.note, i.landed) = (Some((true, "Runes, items and spells imported".into())), true)) }
        // A page of the player's own that they selected in League stays selected, beside the build it's played with.
        let hand = view.hand.take().is_some();
        let slots = view.slots();
        let (Some(lcu), Some(b), Some(st)) = (lcu, view.shown(), view.statics.clone()) else { return };
        let ranked = view.mode == "ranked";
        let lane = if ranked { view.position.as_str() } else { view.mode.as_str() };
        let title = title(st.champion(view.pick.champion), lane);
        let (key, at) = (view.key(), (view.pick.champion, view.position.clone()));
        let there = {
            let mut i = self.lock();
            if i.league.at != at { i.league = sync::There { at: at.clone(), ..Default::default() } }
            if by_hand { i.league.dropped.retain(|k| *k != key) }
            i.league.clone()
        };
        // A build keeps the page it's on, also once another one was selected in League.
        let named = |key: &str, usual: String| there.pages.iter().find(|p| !by_hand && p.key == key).map_or(usual, |p| p.name.clone());
        let own = view.play.own().cloned().filter(|_| ranked);
        // Given a name without ours in League, it's the player's page: it's selected and never written.
        let theirs = own.as_ref().filter(|_| settings.runes).and_then(|o| lcu.pages().ok()?.into_iter().find(|p| !p.ours && !p.name.starts_with(lcu::BLITZ) && lcu::same(&p.perks, &styles::runes(&o.page))));
        let own_name = |usual: String| match (&theirs, &own) { (Some(p), _) => p.name.clone(), (_, Some(o)) if !o.name.is_empty() => format!("{TAG}: {}", o.name), _ => named(YOURS, usual) };
        let main = if view.play.mine() { own_name(title.clone()) } else { named(&key, title.clone()) };
        let a = &view.advice;
        let extra: Vec<i64> = a.versus.as_ref().filter(|_| !a.good.is_empty()).map(|_| a.good.iter().map(|g| g.item).collect()).unwrap_or_default();
        let quest = view.quest();
        // Every build there is to choose from, so that League's own menus have them too.
        let mut others: Vec<(String, View, Build)> = vec![];
        for (name, v) in if ranked { view.others() } else { vec![] } {
            let (Some(b), k) = (v.shown(), v.key()) else { continue };
            let usual = format!("{TAG}: {} {name}", st.champion(view.pick.champion));
            let name = if v.play.mine() { own_name(usual) } else { named(&k, usual) };
            if !there.dropped.contains(&k) && name != main && !others.iter().any(|o| o.0 == name) { others.push((name, v, b)) }
        }
        let shop = |name: &str| if name.starts_with(TAG) { name.to_string() } else { format!("{TAG}: {name}") };
        let set = || with_others(item_set(&shop(&main), view.pick.champion, map, &b, &extra, &slots, &st, quest), others.iter().map(|(name, v, b)| {
            let extra: Vec<i64> = if v.play.style().is_some() || view.play.style().is_some() { vec![] } else { let times = v.times(v.chosen()); extra.iter().copied().filter(|i| times.allows(*i)).collect() };
            item_set(&shop(name), view.pick.champion, map, b, &extra, &v.slots(), &st, quest)
        }));
        // What we last put on the pages, to see whether the player changed them.
        let file = self.home.join("page.json");
        let last: Value = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let names: Vec<String> = others.iter().map(|o| o.0.clone()).collect();
        // One that doesn't fit is no failure: the build you play is there.
        let spares = |note: &mut Value| {
            let want: Vec<lcu::Spare> = others.iter().filter(|o| !(o.1.play.mine() && theirs.is_some())).map(|(name, _, b)| lcu::Spare { name: name.clone(), primary: b.primary_style, sub: b.sub_style, perks: perks(b, &st), ours: last["spares"][name].as_array().map(|_| lcu::ids(&last["spares"][name])) }).filter(|s| s.perks.len() == 9).collect();
            if let Ok(all) = lcu.set_spares(&main, &want) { note["spares"] = json!(all.into_iter().collect::<HashMap<_, _>>()); let _ = cache::write(&file, &note.to_string()); }
        };
        let look = || if ranked { self.note_pages(&lcu, at.clone(), &[(key.clone(), main.clone())].into_iter().chain(others.iter().map(|o| (o.1.key(), o.0.clone()))).collect::<Vec<_>>()) };
        let (mut done, mut failed, mut kept) = match what {
            Import::Retry => (before.done.clone(), vec![], before.kept && !redo("runes")),
            Import::Items => (before.done.clone(), vec![], before.kept),
            _ => (vec![], vec![], false),
        };
        let mut tally = |what: &'static str, r: Result<(), String>| { let ok = r.is_ok(); match r { Ok(()) => done.push(what), Err(e) => failed.push((what, e)) } ok };
        // Only the block for this enemy or another build is new, so there is nothing to report unless items fail or recover.
        if what == Import::Items {
            let had = before.parts.iter().any(|f| f.0 == "items");
            let ok = if settings.items { tally("items", put_items(&lcu, set())) } else { true };
            if settings.runes && last["title"] == main.as_str() { spares(&mut last.clone()); look() }
            if ok && !had { return }
            if !ok { done.retain(|p| *p != "items") }
        } else {
            if settings.runes && !hand && redo("runes") {
                let ours: Option<Vec<i64>> = (!force && last["title"] == main.as_str()).then(|| last["perks"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect());
                let put = match &theirs {
                    Some(p) if view.play.mine() => lcu.use_page(p.id).map(|_| Some(p.perks.clone())),
                    _ => lcu.set_runes(&main, b.primary_style, b.sub_style, &perks(&b, &st), ours.as_deref(), &names),
                };
                match put {
                    Ok(Some(perks)) => {
                        let mut note = json!({"title": main, "perks": perks});
                        let _ = cache::write(&file, &note.to_string());
                        spares(&mut note);
                        tally("runes", Ok(()));
                    }
                    Ok(None) => { spares(&mut last.clone()); kept = true }
                    Err(e) => { tally("runes", Err(e)); }
                }
                look();
            }
            if settings.items && what != Import::Runes && redo("items") { tally("items", put_items(&lcu, set())); }
            if settings.spells && !by_hand && !b.spells.is_empty() && spelled != title && redo("spells") && tally("spells", lcu.set_spells(&b.spells, view.pick.spells)) { self.lock().spelled = title }
        }
        // What this import didn't try is still missing.
        failed.extend(before.parts.into_iter().filter(|f| match f.0 {
            "runes" => what == Import::Items,
            "items" => settings.items && what == Import::Runes,
            "spells" => settings.spells && (by_hand || what == Import::Items),
            _ => false,
        }));
        done.sort_by_key(|p| ["runes", "items", "spells"].iter().position(|x| x == p).unwrap_or(3));
        done.dedup();
        let undone = Undone { asked, force: force && failed.iter().any(|f| f.0 == "runes"), parts: failed.clone(), done: done.clone(), kept };
        let fine = failed.is_empty();
        let mut said = vec![];
        if !done.is_empty() { said.push(capital(&format!("{} imported", list(&done)))) }
        if kept { said.push(KEPT.into()) }
        while let Some((_, e)) = failed.first().cloned() {
            let (these, rest): (Vec<_>, Vec<_>) = failed.into_iter().partition(|f| f.1 == e);
            said.push(format!("Couldn't import {}: {e}", list(&these.iter().map(|f| f.0).collect::<Vec<_>>())));
            failed = rest;
        }
        let note = (!said.is_empty()).then(|| (fine, said.join(". ")));
        self.change(|i| if i.view.pick.champion == view.pick.champion {
            i.landed |= kept || !undone.done.is_empty();
            i.undone = undone;
            // A retry with nothing left to try clears what failed: nothing is missing any more.
            i.view.note = note.map(|(fine, n)| (fine, match &i.old { Some(old) if fine => format!("{n}. {old}"), _ => n }));
        });
    }
}

/// What a rune page and item set are called in League: `Locket: Ahri Mid`.
pub(super) fn title(champion: &str, lane: &str) -> String {
    let lane = match lane { "adc" => "Bot".into(), "aram" => "ARAM".into(), l => capital(l) };
    format!("{TAG}: {champion} {lane}")
}

pub(super) fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }

/// `runes, items and spells`
pub(super) fn list(words: &[&str]) -> String {
    match words { [] => String::new(), [one] => one.to_string(), [first @ .., last] => format!("{} and {last}", first.join(", ")) }
}

/// The items a view shows, to tell whether a change moved them.
fn shown_items(v: &View) -> Option<(Vec<i64>, Vec<i64>, [Vec<i64>; 3])> { v.shown().map(|b| (b.core, b.boots, b.late)) }

/// The nine ids the client takes: keystone tree, second tree, shards.
pub(super) fn perks(b: &Build, s: &Statics) -> Vec<i64> {
    [s.by_row(&b.primary), s.by_row(&b.secondary), b.shards.clone()].concat()
}

/// Put our item sets in, and once they're there take out those Blitz left behind.
pub(super) fn put_items(lcu: &Lcu, sets: Vec<Value>) -> Result<(), String> {
    lcu.set_items(sets)?;
    // The tests have no League folder of their own, and must leave the real one alone.
    if !cfg!(test) { clear_blitz(&lcu::install_dir()) }
    Ok(())
}

/// Blitz's item sets show for every champion until its next import, so its last build would stand above ours.
/// Only a file with both its name and its title goes.
pub(super) fn clear_blitz(league: &std::path::Path) {
    let Ok(files) = std::fs::read_dir(league.join("Config/Global/Recommended")) else { return };
    for f in files.flatten().filter(|f| f.file_name().to_string_lossy().trim_start_matches('!').starts_with("blitz-")) {
        let set: Value = std::fs::read_to_string(f.path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        if set["title"].as_str().is_some_and(|t| t.starts_with(lcu::BLITZ)) { let _ = std::fs::remove_file(f.path()); }
    }
}

/// The set of the build you play first, then those of the others that buy something else.
pub(super) fn with_others(first: Value, others: impl Iterator<Item = Value>) -> Vec<Value> {
    let mut all = vec![first];
    for s in others { if !all.iter().any(|a| a["blocks"] == s["blocks"]) { all.push(s) } }
    all
}

#[allow(clippy::too_many_arguments)]
pub(super) fn item_set(title: &str, champion: i64, map: i64, b: &Build, extra: &[i64], slots: &[Vec<(i64, i64)>], st: &Statics, quest: Option<i64>) -> Value {
    // Six places, and a support's own item takes one.
    let (mut main_ids, places) = (live::path(&b.core, &b.boots, extra, &b.late), if quest.is_some() { 5 } else { 6 });
    let over = main_ids.split_off(main_ids.len().min(places));
    // The same item twice is one with a count.
    let counted = |ids: &[i64]| {
        let mut all: Vec<(i64, i64)> = vec![];
        for &id in ids { if let Some(s) = all.iter_mut().find(|s| s.0 == id) { s.1 += 1 } else { all.push((id, 1)) } }
        all.into_iter().map(|(id, count)| json!({"id": id.to_string(), "count": count})).collect::<Vec<_>>()
    };
    // The first three as they're bought: what each is made of, then the item itself.
    let order: Vec<Value> = main_ids.iter().take(3).flat_map(|&id| [counted(st.parts(id)), counted(&[id])].concat()).collect();
    // The main build, with a support's free upgrade when boots do.
    let mut core_ids = main_ids.clone();
    if let Some(q) = quest.filter(|_| !core_ids.is_empty()) { core_ids.insert(core_ids.len().min(2), q) }
    // Everything else suggested, without the main build or its components.
    let mut alt_ids: Vec<i64> = vec![];
    let fresh = |id: i64, alt: &[i64]| !main_ids.contains(&id) && !alt.contains(&id) && !main_ids.iter().any(|&m| st.parts(m).contains(&id));
    for &id in extra.iter().chain(&over) { if fresh(id, &alt_ids) { alt_ids.push(id) } }
    for slot in slots.iter().take(b.core.len()) {
        let mut n = 0;
        for &(id, games) in slot {
            if games >= 30 && fresh(id, &alt_ids) && !b.boots.contains(&id) { alt_ids.push(id); n += 1; if n == 2 { break } }
        }
    }
    for l in &b.late {
        let mut n = 0;
        for &id in l.iter().skip(1) {
            if fresh(id, &alt_ids) { alt_ids.push(id); n += 1; if n == 2 { break } }
        }
    }
    let block = |name: &str, items: Vec<Value>| (!items.is_empty()).then(|| json!({
        "type": name, "hideIfSummonerSpell": "", "showIfSummonerSpell": "", "items": items
    }));
    // Blitz's own blocks and titles, which players know.
    let blocks: Vec<Value> = [
        block("Starting Items", counted(&b.starter)),
        block("Core Build Order", order),
        block("Core Final Build", counted(&core_ids)),
        block("Situational items that are also good", counted(&alt_ids[..alt_ids.len().min(7)])),
        block("Boots Options", counted(&b.boots[..b.boots.len().min(3)])),
    ].into_iter().flatten().collect();
    json!({"uid": set_uid(title), "title": title, "type": "custom", "map": "any", "mode": "any", "sortrank": 0, "startedFrom": "blank",
        "associatedChampions": [champion], "associatedMaps": [map], "preferredItemSlots": [], "blocks": blocks})
}

/// A fresh UUID for each import: the client expects the usual 8-4-4-4-12 form.
fn set_uid(title: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let mut h: u64 = 0xcbf29ce484222325;
    for b in title.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    let h = h ^ t.rotate_left(17) ^ N.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9e3779b97f4a7c15);
    format!("{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}", h as u32, (h >> 32) as u16, (h >> 48) & 0xfff, (h >> 4) & 0xfff, h & 0xffff_ffff_ffff)
}

