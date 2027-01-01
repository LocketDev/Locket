//! What the engine tells the window, and the settings.

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase { #[default] NoClient, Idle, Select, Game }

/// Why the window shows a build outside champ select.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Look { #[default] No, /** You opened a champion yourself. */ Browse, /** One of the two you bring to Swiftplay, while you're in its lobby. */ Lobby, /** The game you're in. */ Game }

impl Look {
    /// Whether it's about a champion with nobody to play against.
    pub(super) fn alone(self, enemy: Option<i64>) -> bool { self == Look::Lobby || self == Look::Browse && enemy.is_none() }
}

/// League's own camp timers on the minimap: turned off in its settings, just turned on, or it wouldn't.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Timers { Off, On, Stuck }

/// Whose games builds come from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Rank { #[default] Emerald, Mine, All }

/// What to import, whether League and champ select open the window (`popup`), and whose builds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings { pub runes: bool, pub items: bool, pub spells: bool, pub popup: bool, /** Accept matches for the player: off until they turn it on. */ pub accept: bool, pub rank: Rank, /** The marks over the game. */ pub show: bool, /** How large League's HUD is; 0 goes by League's settings. */ pub hud: f32, /** Which of the marks show, by `MARKS`. */ pub marks: [bool; 6], /** A place in `THEMES`. */ pub theme: usize }

pub const MARKS: [&str; 6] = ["loading", "fight", "item", "minions", "leads", "objectives"];
pub const THEMES: [&str; 6] = ["graphite", "black", "navy", "ice", "violet", "pink"];

impl Default for Settings { fn default() -> Settings { Settings { runes: true, items: true, spells: true, popup: true, accept: false, rank: Rank::Emerald, show: true, hud: 0.0, marks: [true; 6], theme: 0 } } }

/// Settings with the modification time of the file they came from, so an unchanged file isn't read and parsed again.
pub(super) type Loaded = Mutex<Option<(SystemTime, Settings)>>;
static LOADED: Loaded = Mutex::new(None);

impl Settings {
    pub fn load() -> Settings { Settings::load_from(&statics::dir().join("settings.json"), &LOADED) }

    pub(super) fn load_from(path: &Path, loaded: &Loaded) -> Settings {
        let mut loaded = loaded.lock().unwrap_or_else(|p| p.into_inner());
        let at = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        if let Some((t, s)) = *loaded && Some(t) == at { return s }
        // One that can't be read just now is tried again next time: the defaults it gives must not stay.
        let text = std::fs::read_to_string(path);
        let s = Settings::read(text.as_deref().unwrap_or_default());
        *loaded = at.filter(|_| text.is_ok()).map(|t| (t, s));
        s
    }

    /// Marks a file from an older Locket doesn't name start on, so a newer one only ever adds.
    pub(super) fn read(text: &str) -> Settings {
        let v: Value = serde_json::from_str(text).unwrap_or_default();
        let on = |k: &str| v[k].as_bool().unwrap_or(true);
        Settings { runes: on("runes"), items: on("items"), spells: on("spells"), popup: on("popup"), accept: v["accept"] == true, show: on("show"), hud: v["hud"].as_f64().unwrap_or(0.0) as f32, marks: MARKS.map(|m| v["marks"][m].as_bool().unwrap_or(true)), theme: THEMES.iter().position(|t| v["theme"] == *t).unwrap_or(if v["theme"] == "gold" { 2 } else { 0 }), rank: match v["rank"].as_str() { Some("mine") => Rank::Mine, Some("all") => Rank::All, _ => Rank::Emerald } }
    }
    pub fn save(&self) {
        let _ = cache::write(&statics::dir().join("settings.json"), &json!({"runes": self.runes, "items": self.items, "spells": self.spells, "popup": self.popup, "accept": self.accept, "show": self.show, "hud": self.hud, "marks": MARKS.iter().zip(self.marks).collect::<HashMap<_, _>>(), "theme": THEMES[self.theme], "rank": match self.rank { Rank::Emerald => "emerald", Rank::Mine => "mine", Rank::All => "all" }}).to_string());
        // A load after this reads the file again, so the save takes effect at once.
        *LOADED.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }
}

/// What's known about this draft beyond the build.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Advice {
    pub versus: Option<Versus>,
    /// In a bot lane, the other one you'll face. It can be known before your own opponent is.
    pub partner: Option<i64>,
    /// The enemies locked in so far, from top to support as far as that can be told, and their damage.
    pub enemies: Vec<i64>,
    /// While it isn't clear who's in your lane: how likely each enemy is to be, the likeliest first. Empty when nobody is.
    pub chances: Vec<(i64, f64)>,
    pub team: Team,
    /// Rune pages played into this enemy, the most played first.
    pub pages: Vec<Page>,
    /// Items for this enemy. When not `compared`, they're only popular, not special to it.
    pub good: Vec<Good>,
    pub compared: bool,
    /// The ways to play this champion, or empty where there's only one.
    pub styles: Vec<Style>,
    /// Your own games with this champion into this enemy.
    pub record: Record,
    /// Your champions for this lane, best first, each with your record into the enemy laner.
    pub choices: Vec<(Choice, Record)>,
    /// Every champion of the role, best first, with the chance to win and what speaks for it. Champ select only.
    pub odds: Vec<Odds>,
    /// None of your champions is played in this lane, so these are others that are.
    pub filled: bool,
    /// About how many games you have on each champion.
    pub played: HashMap<i64, i64>,
    /// Your champions that can take hits, while nobody on your team can.
    pub tough: Vec<i64>,
    /// A safer champion of yours, while this one is better picked late.
    pub late: Option<i64>,
    /// Champ select as it stands, and whom League lets you pick where it says.
    pub board: Board,
    pub own: Option<Vec<i64>>,
    /// You still have a ban to make.
    pub banning: bool,
    pub bans: Vec<Ban>,
    /// ARAM: your champion and the bench with games and share won, the best first.
    pub bench: Vec<(i64, i64, f64)>,
    /// What your teammates picked or want to play, from top to support. Those in `sure` are locked in.
    pub mates: Vec<i64>,
    pub sure: Vec<i64>,
    /// The same by their places in the team; 0 is yours, or hasn't shown anything.
    pub beside: [i64; 5],
    /// How your champions do into everyone in this lane.
    pub tables: Tables,
    /// The saved builds of your champions, to compare them before you pick.
    pub builds: HashMap<i64, Arc<Build>>,
    /// What's bought first, second and so on into this enemy, with how many games.
    pub slots: styles::Slots,
    /// Boots bought into this enemy, with how many games.
    pub shoes: Vec<(i64, i64)>,
}

/// What's known about you, from this PC and the client.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct You { pub me: Me, pub records: HashMap<i64, Record>, pub beats: Vec<history::Beat>, /** Your usual first big item in each lane, in seconds. */ pub first: HashMap<String, i64>, /** How your last games with the champion you play most went, the newest last. */ pub form: Vec<bool>, /** Before there are games to go by: whom that champion does worst against, with games and wins. */ pub hard: Vec<(i64, i64, i64)>, /** Today's games: wins and losses, average CS a minute, and KDA. */ pub session: history::Session }

/// What you had League do from here: it's on its way, or League said `no`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sent { pub act: Act, pub champion: i64, pub no: bool }

/// What the build you made is called until you name it.
pub const YOURS: &str = "Yours";

/// How the usual build is played: as it is, with another rune page, or, for the few champions that have two, the other way.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Way { #[default] Usual, Page(Page), Style(Style) }

/// The build that's chosen. The one you made can only be on while there is one.
#[derive(Clone, Debug, PartialEq)]
pub enum Play { /** A usual one, and yours beside it if you made one. */ Usual(Way, Option<Own>), /** Yours, with the style its items come from once that's known. */ Yours(Own, Option<Style>) }

impl Default for Play { fn default() -> Play { Play::Usual(Way::Usual, None) } }

impl Play {
    /// The build you made for this champion and lane.
    pub fn own(&self) -> Option<&Own> { match self { Play::Usual(_, o) => o.as_ref(), Play::Yours(o, _) => Some(o) } }
    /// Whether that's the one chosen.
    pub fn mine(&self) -> bool { matches!(self, Play::Yours(..)) }
    /// The rune page chosen instead of the build's own.
    pub fn page(&self) -> Option<&Page> { match self { Play::Usual(Way::Page(p), _) => Some(p), Play::Yours(o, None) => Some(&o.page), _ => None } }
    /// The way to play chosen instead.
    pub fn style(&self) -> Option<&Style> { match self { Play::Usual(Way::Style(s), _) | Play::Yours(_, Some(s)) => Some(s), _ => None } }
    /// Nothing but the usual build is chosen.
    pub fn usual(&self) -> bool { matches!(self, Play::Usual(Way::Usual, _)) }
}

/// Everything the window shows.
#[derive(Clone, Default)]
pub struct View {
    pub phase: Phase,
    pub pick: Pick,
    /// The lane the build is for.
    pub position: String,
    /// `ranked`, `aram`, … as OP.GG names them; empty where it has no builds.
    pub mode: String,
    pub build: Option<Arc<Build>>,
    pub loading: bool,
    /// What the last import did, or what went wrong: (fine, message).
    pub note: Option<(bool, String)>,
    pub statics: Option<Arc<Statics>>,
    pub advice: Arc<Advice>,
    /// Which build is chosen, and the one you made for this champion and lane.
    pub play: Play,
    /// A rune page of your own that you selected in League, with its name. The items stay those of the build.
    pub hand: Option<(String, Page)>,
    /// Your champions with their lane, and how each does as an early pick, where that's known.
    pub ready: Arc<Vec<(i64, String, Option<Blind>)>>,
    /// How many of those you added yourself.
    pub added: usize,
    /// Your last games, the newest first.
    pub recent: Arc<Vec<history::Game>>,
    pub you: Arc<You>,
    /// Where every champion is played, and how it does there.
    pub lanes: Option<Arc<Lanes>>,
    /// Items you put in the place of others: (this one, by that).
    pub swaps: Vec<(i64, i64)>,
    pub look: Look,
    /// Your two champions for Swiftplay with their lanes; empty in every other queue.
    pub two: Vec<(i64, String)>,
    /// For a jungler. `None` when there's nothing to say about them.
    pub timers: Option<Timers>,
    pub sent: Option<Sent>,
    /// The five enemies of a running game, with their visible names and ranks. Empty outside a game.
    pub scouts: Vec<crate::players::EnemyScout>,
    /// The player page that's open, with everything worked out from their games. `None` when none is.
    pub profile: Option<Arc<PlayerProfile>>,
    /// A player page is being read from the client.
    pub profile_loading: bool,
    /// The searched `Name#Tag` that found nobody.
    pub profile_miss: Option<String>,
    /// Who was searched for while League is closed, and on which server.
    pub asked: Option<(String, &'static str)>,
}

/// A player page as the window shows it: who they are, and what their games say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerProfile {
    /** "Name#Tag"; empty when hidden. */
    pub name: String,
    pub icon: i64,
    pub level: i64,
    pub solo: crate::advice::profile::RankSummary,
    pub flex: crate::advice::profile::RankSummary,
    /** The split's highest rank, when a full tier above the current. */
    pub peak: String,
    /** The champion they're on in this game; 0 from Search. */
    pub champion: i64,
    /** That one first, then those they play most. */
    pub plays: Vec<crate::advice::profile::Plays>,
    pub last_games: Vec<crate::advice::profile::LastGame>,
    /** Their lane in this game, or else the one they usually play; empty while nobody knows. The numbers beside their games suit it. */
    pub lane: String,
    pub habits: crate::advice::habits::Habits,
    /** True when this page was opened from a live game, not Search. */
    pub live: bool,
}

impl View {
    /// There's a champion's build to work on: in champ select, or opened outside it.
    pub(super) fn open(&self) -> bool { self.phase == Phase::Select || self.look != Look::No }
    /// What stays when a draft begins or ends.
    pub(super) fn afresh(&self) -> View { View { phase: self.phase, statics: self.statics.clone(), ready: self.ready.clone(), added: self.added, recent: self.recent.clone(), you: self.you.clone(), lanes: self.lanes.clone(), two: self.two.clone(), timers: self.timers, scouts: self.scouts.clone(), ..View::default() } }

    /// What a support's World Atlas should become.
    pub fn quest(&self) -> Option<i64> {
        let me = self.pick.champion;
        (me > 0 && self.mode == "ranked" && self.position == "support").then(|| counter::quest(me, self.statics.as_ref().is_some_and(|s| s.tanks.contains(&me))))
    }

    /// How much more or less items are bought with this page than usual.
    pub(super) fn times(&self, page: Option<(i64, i64)>) -> styles::Times {
        match page { Some(p) if self.play.style().is_none() && self.mode == "ranked" => styles::times(self.pick.champion, &self.position, &self.advice.pages, p), _ => Default::default() }
    }
    pub(super) fn chosen(&self) -> Option<(i64, i64)> { self.play.page().map(|p| (p.primary.first().copied().unwrap_or(0), p.sub_style)) }

    /// What's bought first, second and so on with these runes. A style has its own items only.
    pub fn slots(&self) -> styles::Slots {
        let own = self.build.as_deref().map(|b| (b.primary.first().copied().unwrap_or(0), b.sub_style));
        let styles = &self.advice.styles;
        if let (Some(b), false) = (self.build.as_deref(), styles.is_empty()) {
            let now = self.play.style().or_else(|| styles::popular(styles, own.map_or(0, |o| o.0), &b.core).map(|n| &styles[n]));
            let other = |i: &i64| !now.is_some_and(|s| s.items.contains(i)) && (self.play.style().is_some() || styles.iter().any(|s| s.items.contains(i)));
            return self.advice.slots.iter().map(|s| s.iter().filter(|x| !other(&x.0)).copied().collect()).collect();
        }
        let times = self.times(self.chosen().or(own));
        let mut all = styles::weigh(&self.advice.slots, &times);
        // Where the pages buy different things, only what belongs to this one can take an item's place.
        let pages: Vec<_> = [None].into_iter().chain(self.advice.pages.iter().cloned().map(Some)).collect();
        if times != Default::default() && self.signs(&pages).is_some() { for s in &mut all { s.retain(|x| times.suits(x.0)) } }
        all
    }

    /// One item for each page (`None` is the build's own) that tells them apart, or nothing where they all buy the same.
    pub fn signs(&self, pages: &[Option<Page>]) -> Option<Vec<i64>> {
        let cores: Vec<Vec<i64>> = pages.iter().map(|p| Some(View { play: Play::Usual(p.clone().map_or(Way::Usual, Way::Page), None), swaps: vec![], ..self.clone() }.shown()?.core)).collect::<Option<_>>()?;
        let n = (0..cores.iter().map(Vec::len).min()?).find(|&n| cores.iter().any(|c| c[n] != cores[0][n]))?;
        Some(cores.iter().map(|c| c[n]).collect())
    }

    /// The ways to play, each with what choosing it sets: `None` for the one the popular build already is.
    pub fn ways(&self) -> Vec<(Option<Style>, Style)> {
        let (Some(b), all) = (self.build.as_deref(), &self.advice.styles) else { return vec![] };
        let usual = styles::popular(all, b.primary.first().copied().unwrap_or(0), &b.core);
        let mut list: Vec<_> = all.iter().enumerate().map(|(i, s)| ((Some(i) != usual).then(|| s.clone()), s.clone())).collect();
        list.sort_by_key(|w| w.0.is_some());
        list
    }

    /// Up to two other rune pages that are played into this enemy.
    pub fn alt_pages(&self) -> Vec<Page> {
        let Some(b) = self.build.as_deref() else { return vec![] };
        let key = |primary: &[i64], sub: i64| (primary.first().copied().unwrap_or(0), sub);
        let mut seen = vec![key(&b.primary, b.sub_style)];
        self.advice.pages.iter().filter(|p| { let k = key(&p.primary, p.sub_style); let new = !seen.contains(&k); seen.push(k); new }).take(2).cloned().collect()
    }

    /// Games and wins with the build's own runes: into this enemy once there is one, like those of the other pages, else into everyone.
    /// `None` until this enemy's are there, no games when hardly anyone plays them into him.
    pub fn usual_won(&self) -> Option<(i64, i64)> {
        let b = self.build.as_deref()?;
        if self.advice.versus.is_none() { return Some((b.rune_games, b.rune_wins)) }
        if self.advice.pages.is_empty() { return None }
        Some(self.advice.pages.iter().find(|p| p.primary.first() == b.primary.first() && p.sub_style == b.sub_style).map_or((0, 0), |p| (p.games, p.wins)))
    }

    /// Choose the build you made, with the items it belongs to among `styles`.
    pub fn take_own(&mut self, styles: &[Style]) {
        let Some(o) = self.play.own().cloned() else { return };
        let style = o.style.as_ref().and_then(|n| styles.iter().find(|s| s.name == *n)).cloned();
        self.play = Play::Yours(o, style);
    }

    /// Choose a usual build. Yours stays beside it, and a page selected in League makes way.
    pub fn choose(&mut self, way: Way) { (self.play, self.hand) = (Play::Usual(way, self.play.own().cloned()), None) }

    /// The build you made, as it is now. Without one the usual build is on, and what was put in the place of an item goes too.
    pub fn set_own(&mut self, own: Option<Own>) {
        self.play = match (std::mem::take(&mut self.play), own) {
            (Play::Usual(way, _), own) => Play::Usual(way, own),
            (Play::Yours(_, style), Some(o)) => Play::Yours(o, style),
            (Play::Yours(..), None) => { self.swaps.clear(); Play::default() }
        }
    }

    /// What was chosen the last time, as far as it's among these.
    pub(super) fn recall(&mut self, last: &Chosen, styles: &[Style], pages: &[Page]) {
        let way = match last {
            Chosen::Yours => return self.take_own(styles),
            Chosen::Style(name) => styles.iter().find(|s| s.name == name).cloned().map(Way::Style),
            // Chosen before its builds had names.
            Chosen::Page(key, sub) if !styles.is_empty() => styles::with(styles, *key, *sub).map(Way::Style),
            Chosen::Page(key, sub) => pages.iter().find(|p| p.primary.first() == Some(key) && p.sub_style == *sub).cloned().map(Way::Page),
        };
        if let Some(w) = way { self.play = Play::Usual(w, self.play.own().cloned()) }
    }

    /// Whether a build of your own can be made or changed here: during the game it's too late for this one.
    pub fn makes(&self) -> bool { self.mode == "ranked" && self.pick.champion > 0 && !self.position.is_empty() && self.look != Look::Game && self.build.is_some() }

    /// The build that's shown as one of your own, to change from there.
    pub fn copy(&self) -> Option<Own> {
        let (b, key) = (self.shown()?, self.key());
        let page = styles::own_page(b.primary_style, b.sub_style, &import::perks(&b, self.statics.as_ref()?)).filter(|_| self.makes())?;
        Some(Own { name: String::new(), page, style: self.advice.styles.iter().find(|s| s.name == key).map(|s| s.name.into()) })
    }

    /// Which of the champion's builds is chosen, the same word for as long as it's that one.
    pub(super) fn key(&self) -> String {
        if self.play.mine() { return YOURS.into() }
        if let Some(n) = self.play.style().map(|s| s.name).or_else(|| self.ways().first().map(|w| w.1.name)) { return n.into() }
        View { hand: None, ..self.clone() }.shown().map_or(String::new(), |b| format!("{}/{}", b.primary.first().unwrap_or(&0), b.sub_style))
    }

    /// The other builds there are to choose from, each as it would be with that one chosen, and its name. Yours comes first.
    pub(super) fn others(&self) -> Vec<(String, View)> {
        let mut all = vec![];
        if let Play::Usual(_, Some(o)) = &self.play {
            let mut v = View { swaps: vec![], hand: None, ..self.clone() };
            v.take_own(&self.advice.styles);
            all.push((if o.name.is_empty() { YOURS.into() } else { o.name.clone() }, v));
        }
        let Some(st) = &self.statics else { return all };
        let with = |way: Way| { let mut v = View { swaps: vec![], ..self.clone() }; v.choose(way); v };
        let (ways, mine) = (self.ways(), self.play.mine());
        if !ways.is_empty() {
            let now = self.play.style().map(|s| s.name);
            all.extend(ways.into_iter().filter(|(set, way)| mine || now.map_or(set.is_some(), |n| n != way.name)).map(|(set, way)| (way.name.to_string(), with(set.map_or(Way::Usual, Way::Style)))));
            return all
        }
        let name = |id: i64| st.runes.get(&id).map_or("", |r| r.0.as_str());
        let key = |v: &View| v.shown().map(|b| (b.primary.first().copied().unwrap_or(0), b.sub_style));
        let mut seen: Vec<(i64, i64)> = if mine { vec![] } else { key(&View { hand: None, ..self.clone() }).into_iter().collect() };
        for way in [Way::Usual].into_iter().chain(self.alt_pages().into_iter().map(Way::Page)) {
            let v = with(way);
            let Some(k) = key(&v).filter(|k| !seen.contains(k)) else { continue };
            // The same keystone twice: the second tree tells them apart.
            let words = if seen.iter().any(|s| s.0 == k.0) { format!("{} {}", name(k.0), name(k.1)) } else { name(k.0).to_string() };
            seen.push(k);
            if !words.trim().is_empty() { all.push((words, v)) }
        }
        all
    }

    /// The build as it will be imported: with the style or rune page the player chose, and the items that go with it.
    pub fn shown(&self) -> Option<Build> {
        let mut b = self.build.as_deref()?.clone();
        if let Some(s) = self.play.style().cloned() {
            // Other runes than the build's own mean another start as well.
            if let Some(p) = s.page.as_ref().filter(|p| p.primary.first() != b.primary.first()) { styles::times(self.pick.champion, &self.position, &self.advice.pages, (p.primary.first().copied().unwrap_or(0), p.sub_style)).begin(&mut b.starter) }
            (b.core, b.late) = (s.core, s.late);
            if !s.boots.is_empty() { b.boots = s.boots }
        } else if self.play.page().is_some() {
            styles::suit(&mut b, &self.advice.slots, &self.advice.shoes, &self.times(self.chosen()));
        }
        for &(from, to) in &self.swaps { b.swap(from, to) }
        // OP.GG leaves out what every support starts with.
        if self.quest().is_some() && !b.starter.contains(&counter::ATLAS) { b.starter.insert(0, counter::ATLAS) }
        if !self.two.is_empty() && self.look != Look::Browse { for i in &mut b.starter { *i = counter::swift(*i) } }
        let page = self.hand.as_ref().map(|h| &h.1).or(match &self.play { Play::Yours(o, _) => Some(&o.page), Play::Usual(Way::Style(s), _) => s.page.as_ref(), Play::Usual(Way::Page(p), _) => Some(p), Play::Usual(Way::Usual, _) => None });
        Some(match page.cloned() {
            Some(p) => Build { primary_style: p.primary_style, sub_style: p.sub_style, primary: p.primary, secondary: p.secondary, shards: p.shards, rune_games: p.games, rune_wins: p.wins, ..b },
            None => b,
        })
    }
}
