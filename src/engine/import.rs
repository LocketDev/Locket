//! Runes, items and spells into League, and the choices that change them.

use super::*;

/// Said when an automatic import left the player's own version of the page alone.
pub const KEPT: &str = "Kept your changes to the rune page";

/// How much of the build to import. `Auto` leaves alone what the player changed; the rest are asked for.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Import { Auto, Runes, Items, /** Another style: runes and items. */ Style }

/// What still has to go into League, and why it didn't. Only good while the same build is asked for.
#[derive(Clone, Default)]
pub(super) struct Undone { asked: u64, /** The player asked for these runes, so their own changes to the page don't stop them. */ force: bool, parts: Vec<(&'static str, String)> }

impl Engine {
    /// Use this rune page with the items that go with it, or with `None` the build's own, and import it if you're locked in.
    pub fn set_page(self: &Arc<Self>, page: Option<Page>) {
        self.choose(page.as_ref().map(|p| Chosen::Page(p.primary.first().copied().unwrap_or(0), p.sub_style)));
        let items = |v: &View| v.shown().map(|b| (b.core, b.boots, b.late));
        let mut what = Import::Runes;
        self.change(|i| {
            let had = items(&i.view);
            (i.view.page, i.view.style) = (page, None);
            // What you put in the place of an item belonged to the other build.
            if items(&i.view) != had { (i.view.swaps, what) = (vec![], Import::Style) }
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
    pub fn import_again(self: &Arc<Self>) { if self.lock().view.pick.locked { self.import_later(Import::Runes) } }

    /// Play it this way, or with `None` the popular way, and import it if you're locked in.
    pub fn set_style(self: &Arc<Self>, style: Option<Style>) {
        self.choose(style.as_ref().map(|s| Chosen::Style(s.name.into())));
        self.change(|i| (i.view.page, i.view.style, i.view.swaps) = (None, style, vec![]));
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
    /// champ select ends. After a swap that goes for the new champion.
    pub(super) fn import_later(self: &Arc<Self>, what: Import) {
        let me = self.clone();
        std::thread::spawn(move || {
            me.import(what);
            let failed = |i: &Inner| i.view.phase == Phase::Select && i.view.pick.locked && i.view.build.is_some() && matches!(i.view.note, Some((false, _)));
            { let mut i = me.lock(); if i.retrying || !failed(&i) { return } i.retrying = true }
            loop {
                std::thread::sleep(RETRY);
                { let mut i = me.lock(); if !failed(&i) { i.retrying = false; return } }
                me.import(Import::Auto);
            }
        });
    }

    pub(super) fn import(&self, what: Import) {
        let by_hand = matches!(what, Import::Runes | Import::Style);
        let _one = self.importing.lock().unwrap_or_else(|p| p.into_inner());
        let (lcu, view, settings, map, spelled, asked, before) = { let i = self.lock(); (i.lcu.clone(), i.view.clone(), i.settings, i.map, i.spelled.clone(), i.asked, i.undone.clone()) };
        let before = if before.asked == asked { before } else { Undone::default() };
        let force = by_hand || before.force;
        if self.lock().demo { return self.change(|i| i.view.note = Some((true, "Runes, items and spells imported".into()))) }
        let slots = view.slots();
        let (Some(lcu), Some(b), Some(st)) = (lcu, view.shown(), view.statics.clone()) else { return };
        let lane = if view.mode == "ranked" { view.position.as_str() } else { view.mode.as_str() };
        let title = title(st.champion(view.pick.champion), lane);
        let a = &view.advice;
        let extra: Vec<i64> = a.versus.as_ref().filter(|_| !a.good.is_empty()).map(|_| a.good.iter().map(|g| g.item).collect()).unwrap_or_default();
        let quest = view.quest();
        let set = || vec![item_set(&title, view.pick.champion, map, &b, &extra, &slots, &st, quest)];
        // Only the block for this enemy is new, so there is nothing to report.
        if what == Import::Items { if settings.items { let _ = lcu.set_items(set()); } return }
        let (mut done, mut failed, mut kept) = (vec![], vec![], false);
        let mut tally = |what: &'static str, r: Result<(), String>| { let ok = r.is_ok(); match r { Ok(()) => done.push(what), Err(e) => failed.push((what, e)) } ok };
        if settings.runes {
            // What we last put on the page, to see whether the player changed it.
            let file = self.home.join("page.json");
            let last: Value = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            let ours: Option<Vec<i64>> = (!force && last["title"] == title.as_str()).then(|| last["perks"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect());
            match lcu.set_runes(&title, b.primary_style, b.sub_style, &perks(&b, &st), ours.as_deref()) {
                Ok(Some(perks)) => { let _ = cache::write(&file, &json!({"title": title, "perks": perks}).to_string()); tally("runes", Ok(())); }
                Ok(None) => kept = true,
                Err(e) => { tally("runes", Err(e)); }
            }
        }
        if settings.items && what != Import::Runes { tally("items", lcu.set_items(set())); }
        if settings.spells && !by_hand && !b.spells.is_empty() && spelled != title && tally("spells", lcu.set_spells(&b.spells, view.pick.spells)) { self.lock().spelled = title }
        // What this import didn't try is still missing.
        failed.extend(before.parts.into_iter().filter(|f| match f.0 { "items" => settings.items && what == Import::Runes, "spells" => settings.spells && by_hand, _ => false }));
        let undone = Undone { asked, force: force && failed.iter().any(|f| f.0 == "runes"), parts: failed.clone() };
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
            i.undone = undone;
            i.view.note = note.map(|(fine, n)| (fine, match &i.old { Some(old) if fine => format!("{n}. {old}"), _ => n }));
        });
    }
}

/// What a rune page and item set are called in League: `Hexlite: Ahri Mid`.
pub(super) fn title(champion: &str, lane: &str) -> String {
    let lane = match lane { "adc" => "Bot".into(), "aram" => "ARAM".into(), l => capital(l) };
    format!("{TAG}: {champion} {lane}")
}

pub(super) fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }

/// `runes, items and spells`
pub(super) fn list(words: &[&str]) -> String {
    match words { [] => String::new(), [one] => one.to_string(), [first @ .., last] => format!("{} and {last}", first.join(", ")) }
}

/// The nine ids the client takes: keystone tree, second tree, shards.
pub(super) fn perks(b: &Build, s: &Statics) -> Vec<i64> {
    [s.by_row(&b.primary), s.by_row(&b.secondary), b.shards.clone()].concat()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn item_set(title: &str, champion: i64, map: i64, b: &Build, extra: &[i64], slots: &[Vec<(i64, i64)>], st: &Statics, quest: Option<i64>) -> Value {
    let mut ids: Vec<i64> = vec![];
    // The main build first, without starting items, then every other suggested item.
    for id in live::path(&b.core, &b.boots, extra, &b.late) { push(&mut ids, id) }
    // A support's free upgrade comes about when boots do.
    if let Some(q) = quest.filter(|_| !ids.is_empty()) { ids.insert(ids.len().min(2), q) }
    for &id in extra { push(&mut ids, id) }
    let fresh = |id: i64, ids: &[i64]| !ids.contains(&id) && !ids.iter().any(|&l| st.parts(l).contains(&id));
    for &id in b.boots.iter().skip(1).take(2) { if fresh(id, &ids) { ids.push(id) } }
    for slot in slots.iter().take(b.core.len()) {
        let mut n = 0;
        for &(id, games) in slot {
            if games >= 30 && fresh(id, &ids) && !b.boots.contains(&id) { ids.push(id); n += 1; if n == 2 { break } }
        }
    }
    for l in &b.late {
        let mut n = 0;
        for &id in l.iter().skip(1) {
            if fresh(id, &ids) { ids.push(id); n += 1; if n == 2 { break } }
        }
    }
    let blocks: Vec<Value> = (!ids.is_empty()).then(|| json!({
        "type": "Buy, in order", "hideIfSummonerSpell": "", "showIfSummonerSpell": "",
        "items": ids.iter().map(|id| json!({"id": id.to_string(), "count": 1})).collect::<Vec<_>>()
    })).into_iter().collect();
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

fn push(ids: &mut Vec<i64>, id: i64) { if !ids.contains(&id) { ids.push(id) } }
