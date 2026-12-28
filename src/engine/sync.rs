//! What the player does with rune pages in League's own menu during champ select, followed here: another build selected,
//! runes changed, a page renamed or deleted.

use super::*;

/// Moving between runes and saving comes as several changes; they're looked at together.
const CALM: Duration = Duration::from_millis(if cfg!(test) { 20 } else { 300 });

/// A page hexlite put in League, by which build it is.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Put { pub(super) id: i64, pub(super) key: String, pub(super) name: String, pub(super) perks: Vec<i64> }

/// All of them for one champion and lane.
#[derive(Clone, Default)]
pub(super) struct There { pub(super) at: (i64, String), pub(super) pages: Vec<Put>, /** Builds whose page the player deleted: not put back in this champ select. */ pub(super) dropped: Vec<String> }

impl Engine {
    /// League says something about rune pages is new. Often that's hexlite's own doing.
    pub(super) fn pages_changed(self: &Arc<Self>) {
        { let mut i = self.lock(); if i.looking || i.league.pages.is_empty() || i.view.phase != Phase::Select { return } i.looking = true }
        let me = self.clone();
        std::thread::spawn(move || { std::thread::sleep(CALM); me.lock().looking = false; me.follow(false) });
    }

    /// After an import: which page is which build, with the runes hexlite put there. What the player changed meanwhile, or while hexlite wasn't there, differs from those.
    pub(super) fn note_pages(&self, lcu: &Lcu, at: (i64, String), want: &[(String, String)]) {
        let Ok(now) = lcu.pages() else { return };
        let wrote: Value = std::fs::read_to_string(self.home.join("page.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let perks = |p: &lcu::RunePage| Some(lcu::ids(if wrote["title"] == p.name.as_str() { &wrote["perks"] } else { &wrote["spares"][&p.name] })).filter(|w| !w.is_empty()).unwrap_or_else(|| p.perks.clone());
        let pages: Vec<Put> = want.iter().filter_map(|(key, name)| now.iter().find(|p| p.name == *name && (p.ours || key == YOURS)).map(|p| Put { id: p.id, key: key.clone(), name: name.clone(), perks: perks(p) })).collect();
        let mut pages = pages;
        let mut i = self.lock();
        if i.league.at != at { return }
        // Renamed by the player during the import, so it wasn't found under its name: that's still to be followed.
        for p in &i.league.pages {
            if now.iter().any(|n| n.id == p.id && n.name != p.name && (!n.ours || !want.iter().any(|w| w.1 == n.name))) { pages.retain(|x| x.key != p.key); pages.push(p.clone()) }
        }
        i.league.pages = pages;
    }

    /// Not while a change made in hexlite is still on its way: League has the page as it was.
    /// Compare League's pages with what hexlite put there, and take over what the player changed. `last`: the game starts, so nothing goes into League any more.
    pub(super) fn follow(self: &Arc<Self>, last: bool) {
        // An import that's still going on isn't worth holding up a game for.
        let _one = if last { match self.importing.try_lock() { Ok(l) => l, Err(_) => return } } else { self.importing.lock().unwrap_or_else(|p| p.into_inner()) };
        let (lcu, view, mut there) = { let i = self.lock(); if i.tuning { return } (i.lcu.clone(), i.view.clone(), i.league.clone()) };
        let at = (view.pick.champion, view.position.clone());
        let Some(lcu) = lcu.filter(|_| view.phase == Phase::Select && view.mode == "ranked" && there.at == at && !there.pages.is_empty()) else { return };
        // League's own pages are always there: an empty list says nothing about what was deleted.
        let Some(now) = lcu.pages().ok().filter(|p| !p.is_empty()) else { return };

        let (mut own, mut pages, mut gone) = (view.own.clone(), vec![], false);
        for mut p in std::mem::take(&mut there.pages) {
            let Some(n) = now.iter().find(|n| n.id == p.id) else {
                gone = true;
                if p.key == YOURS { own = None } else { there.dropped.push(p.key) }
                continue
            };
            let (renamed, edited) = (n.name != p.name, n.valid && !lcu::same(&n.perks, &p.perks));
            if !renamed && !edited { pages.push(p); continue }
            // One they named stays: a rune changed on another build for one game isn't meant to replace it.
            let theirs = p.key == YOURS || own.as_ref().is_none_or(|o| o.name.is_empty());
            if let Some(page) = styles::own_page(n.primary, n.sub, &n.perks).filter(|_| theirs && n.valid) {
                let had = own.take().filter(|_| p.key == YOURS);
                // The items it goes with are those of the build it was made from.
                let style = if had.is_some() { had.as_ref().and_then(|o| o.style.clone()) } else { view.advice.styles.iter().find(|s| s.name == p.key).map(|s| s.name.into()) };
                let name = if renamed { bare(&n.name) } else { had.map_or(String::new(), |o| o.name) };
                own = Some(Own { name, page, style });
                pages.retain(|p: &Put| p.key != YOURS);
                p = Put { id: n.id, key: YOURS.into(), name: n.name.clone(), perks: n.perks.clone() };
            } else if n.ours { p.name = n.name.clone() } else { continue }
            pages.push(p);
        }
        // An older one of theirs that came later in the list has made way.
        if let Some(o) = &own { let r = styles::runes(&o.page); pages.retain(|p| p.key != YOURS || lcu::same(&p.perks, &r)) }

        let mut v = View { own: own.clone(), hand: None, ..view.clone() };
        if v.mine && own.is_none() { (v.mine, v.page, v.style) = (false, None, None) } else if v.mine { v.take_own(&view.advice.styles) }
        if let Some(c) = now.iter().find(|n| n.current) {
            let same = |p: &Put| lcu::same(&p.perks, &c.perks);
            let key = pages.iter().find(|p| p.id == c.id && same(p)).map(|p| p.key.clone())
                .or_else(|| own.as_ref().filter(|o| lcu::same(&styles::runes(&o.page), &c.perks)).map(|_| YOURS.into()));
            match key {
                Some(k) if k == YOURS => {
                    if !v.mine { v.take_own(&view.advice.styles) }
                    if !pages.iter().any(|p| p.key == YOURS) { pages.push(Put { id: c.id, key: k, name: c.name.clone(), perks: c.perks.clone() }) }
                }
                Some(k) => if v.key() != k && let Some((_, o)) = v.others().into_iter().find(|o| o.1.key() == k) { v = o },
                None => v.hand = styles::own_page(c.primary, c.sub, &c.perks).map(|p| (c.name.clone(), p)),
            }
        }

        let which = |v: &View| (v.mine, v.style.as_ref().map(|s| s.name), v.page.as_ref().filter(|_| !v.mine).cloned());
        let (other, new) = (which(&v) != which(&view), own != view.own);
        there.pages = pages;
        if new { styles::keep(&self.home, at.0, &at.1, own.as_ref()) }
        // League selects something by itself when a page is deleted. That's nobody's choice, unless it was the chosen one that went.
        if (other || new) && !(gone && !view.mine) {
            let what = if gone { None } else if v.mine { Some(Chosen::Yours) } else if let Some(s) = &v.style { Some(Chosen::Style(s.name.into())) } else { v.chosen().map(|p| Chosen::Page(p.0, p.1)) };
            styles::choose(&self.home, at.0, &at.1, what);
        }
        // So that the next import knows which page is which, and what on them is hexlite's.
        let main = there.pages.iter().find(|p| p.key == v.key());
        let rest: HashMap<_, _> = there.pages.iter().filter(|p| Some(*p) != main).map(|p| (&p.name, &p.perks)).collect();
        if other || new || gone { let _ = cache::write(&self.home.join("page.json"), &json!({"title": main.map(|p| &p.name), "perks": main.map(|p| &p.perks), "spares": rest}).to_string()); }
        let told = other || new || v.hand != view.hand;
        {
            let mut i = self.lock();
            // Another pick meanwhile has its own pages.
            if (i.view.pick.champion, &i.view.position) != (at.0, &at.1) { return }
            i.league = there;
            if told {
                if other { i.view.swaps.clear() }
                (i.view.own, i.view.mine, i.view.page, i.view.style, i.view.hand) = (v.own, v.mine, v.page, v.style, v.hand);
            }
        }
        if !told { return }
        self.advise();
        self.change(|_| {});
        // The shop's sets, and a page for the build that was changed into another.
        if (other || new) && !last { self.import_later(Import::Items) }
    }
}

/// What a page is called without hexlite's mark: `Hexlite: Zed killer` is the build "Zed killer".
fn bare(name: &str) -> String {
    let rest = match name.get(..TAG.len()) { Some(t) if t.eq_ignore_ascii_case(TAG) => name[TAG.len()..].trim_start_matches(':'), _ => name };
    rest.trim().chars().take(24).collect::<String>().trim_end().into()
}
