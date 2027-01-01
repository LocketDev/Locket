//! Every state of the window as a named scene: `./x.cmd snap <scene> [size]`.

use super::*;
use crate::advice::habits;
use crate::counter::{self, Good, Reason};
use crate::engine::{Advice, Play, Timers, You};
use super::settings::Part;
use crate::history::{Beat, Filter, Game};
use crate::matchup::{Matchup, Versus};
use crate::opgg::Build;
use crate::statics::Statics;
use crate::draft::{Act, Board, Lanes};
use crate::history::Record;
use crate::lcu::Pick;
use crate::picks::{self, Ban, Blind, Choice, Odds, Why};
use crate::styles;

pub const SCENES: &[(&str, fn(&mut State))] = &[
    ("ready", ready),
    ("closed", closed),
    ("no-games", no_games),
    ("few-games", few_games),
    ("locking", |s| locking(s, 0.05)),
    ("locking-runes", |s| locking(s, 0.5)),
    ("locking-play", locking_play),
    ("arriving", |s| arriving(s, 0.12)),
    ("arrived", |s| arriving(s, 0.42)),
    ("arriving-play", arriving_play),
    ("find", find),
    ("typed", typed),
    ("past", past_games),
    ("past-matchup", past_matchup),
    ("past-none", past_none),
    ("pick-no-lane", pick_no_lane),
    ("waiting", waiting),
    ("settings", settings),
    ("settings-new", |s| { first_run(s); s.settings_open = true }),
    ("settings-select", |s| part(s, Part::Select)),
    ("settings-game", |s| part(s, Part::Game)),
    ("settings-game-pick", |s| { jungle(s); (s.settings_open, s.part) = (true, Part::Game) }),
    ("settings-about",|s| part(s, Part::About)),
    ("bans", bans),
    ("bans-none", bans_none),
    ("act-ban", |s| { bans(s); act(s, Act::Ban, |_| {}) }),
    ("act-ban-sure", |s| { bans(s); act(s, Act::Ban, |_| {}); sure(s) }),
    ("act-ban-twice", |s| { bans(s); act(s, Act::Ban, |b| b.aimed = vec![KATARINA]); s.aim = KATARINA }),
    ("act-ban-yours", |s| { bans(s); act(s, Act::Ban, |b| b.shown = KATARINA); s.aim = KATARINA; sure(s) }),
    ("act-ban-wanted", |s| { bans(s); s.aim = KATARINA; act(s, Act::Ban, |_| {}); s.aim = KATARINA; act(s, Act::Ban, |b| b.wanted.push(KATARINA)) }),
    ("act-declare", |s| { pick_start(s); act(s, Act::Declare, |_| {}) }),
    ("act-declared", |s| { pick_start(s); act(s, Act::Declare, |b| b.shown = AHRI) }),
    ("act-lock", |s| { pick(s); act(s, Act::Lock, |_| {}) }),
    ("act-lock-sure", |s| { pick(s); act(s, Act::Lock, |_| {}); sure(s) }),
    ("act-lock-wanted", |s| { pick(s); act(s, Act::Lock, |b| b.wanted.push(AHRI)); sure(s) }),
    ("act-lost", |s| { pick(s); act(s, Act::Lock, |b| b.shown = AHRI); act(s, Act::Lock, |b| b.banned.push(AHRI)) }),
    ("act-not-owned", |s| { pick(s); act(s, Act::Lock, |_| {}); let mut a = (*s.view.advice).clone(); a.own = Some(vec![XERATH]); s.view.advice = Arc::new(a) }),
    ("act-no", |s| { pick(s); act(s, Act::Lock, |_| {}); s.view.sent = Some(crate::engine::Sent { act: Act::Lock, champion: AHRI, no: true }) }),
    ("pick-unknown", pick_unknown),
    ("pick", pick),
    ("pick-maybe", pick_maybe),
    ("pick-full", pick_full),
    ("picking", picking),
    ("pick-drawer", |s| { pick(s); s.drawer = Some(true) }),
    ("pick-drawer-early", |s| { pick_maybe(s); s.drawer = Some(true) }),
    ("pick-start", pick_start),
    ("pick-typed", |s| { pick(s); s.find = Some("mf".into()) }),
    ("pick-look", pick_look),
    ("build", build),
    ("build-own", |s| own(s, false)),
    ("build-own-page", |s| own(s, true)),
    ("build-own-edit", |s| { own(s, false); s.edit = true }),
    ("build-own-name", |s| { own(s, false); (s.edit, s.naming) = (true, Some("Zed killer".into())) }),
    ("build-own-delete", |s| { own(s, false); (s.sure, s.until) = (true, std::time::Instant::now() + std::time::Duration::from_secs(60)) }),
    ("build-maybe", build_maybe),
    ("build-first", build_first),
    ("build-late", build_late),
    ("design-pick", design_pick),
    ("design-build", design_build),
    ("build-styles", build_styles),
    ("build-items", |s| build_items(s, false)),
    ("build-items-ap", |s| build_items(s, true)),
    ("build-runes", build_runes),
    ("build-other-runes", build_other_runes),
    ("build-few-games", build_few_games),
    ("build-loading", build_loading),
    ("build-failed", build_failed),
    ("build-old", build_old),
    ("build-imported", build_imported),
    ("build-kept", build_kept),
    ("build-kept-failed", build_kept_failed),
    ("build-aram", build_aram),
    ("aram-look", aram_look),
    ("long-names", long_names),
    ("game", game),
    ("no-plan", no_plan),
    ("full-screen", full_screen),
    ("settings-full-screen", settings_full_screen),
    ("settings-odd-key", |s| { part(s, Part::Game); s.odd_key = true }),
    ("settings-delete", settings_delete),
    ("update", |s| update(s, Update::No)),
    ("update-getting", |s| update(s, Update::Getting(45))),
    ("update-failed", |s| update(s, Update::Failed)),
    ("update-back", |s| { update(s, Update::No); s.update = Some("0.0.9".into()) }),
    ("champion", champion),
    ("champion-new", champion_new),
    ("browse", browse),
    ("no-lane", no_lane),
    ("first-run", first_run),
    ("tip-item", tip_item),
    ("tip-atlas", tip_atlas),
    ("tip-rune", tip_rune),
    ("tip-page", |s| tip_page(s, true)),
    ("tip-page-wide", |s| tip_page(s, false)),
    ("tip-ability", tip_ability),
    ("tip-lane", tip_lane),
    ("tip-game", |s| tip_game(s, 3)),
    ("tip-game-lane", |s| tip_game(s, 50)),
    ("duel", duel),
    ("jungle", jungle),
    ("jungle-maybe", jungle_maybe),
    ("bot", bot),
    ("bot-partner", bot_partner),
    ("support", support),
    ("autofill", autofill),
    ("autofill-bans", autofill_bans),
    ("swiftplay", swiftplay),
    ("swiftplay-home", |s| { ready(s); s.view.two = vec![(254, "jungle".into()), (AHRI, "mid".into())] }),
    ("player-live", player_live),
    ("over", over),
    ("over-champion", over_champion),
    ("over-champion-hover", |s| { over_champion(s); s.hot = true }),
    ("over-player", |s| { over(s); let v = View { profile: Some(Arc::new(sample_profile(true))), scouts: sample_scouts(), ..s.view.clone() }; show(s, v) }),
    ("over-find", |s| { over(s); s.find = Some(String::new()) }),
    ("over-settings", |s| { over(s); s.settings_open = true }),
    ("player-search", player_search),
    ("player-top", |s| player_as(s, DARIUS, habits::sample("top", [62, 44, 71, -12]))),
    ("player-jungle", |s| player_as(s, 254, habits::sample("jungle", [66, 38, 57, -49]))),
    ("player-bot", |s| player_as(s, 222, habits::sample("adc", [-64, 22, 58, 35]))),
    ("player-support", |s| player_as(s, SORAKA, habits::sample("support", [73, 52, -10, 46]))),
    ("player-reading", |s| player_as(s, ZED, habits::Habits::Reading)),
    ("player-few", |s| player_as(s, ZED, habits::Habits::Few)),
    ("player-closed", player_closed),
    ("player-nobody", player_nobody),
    ("build-game-scouting", build_game_scouting),
];

const AHRI: i64 = 103;
const ZED: i64 = 238;
const YASUO: i64 = 157;
const SYNDRA: i64 = 134;
const KATARINA: i64 = 55;
const SORAKA: i64 = 16;
const DARIUS: i64 = 122;
const LISSANDRA: i64 = 127;
const VEX: i64 = 711;
const VEIGAR: i64 = 45;
const XERATH: i64 = 101;

/// `LOCKET_THEME=2` draws any scene in that theme.
fn defaults() -> Settings { Settings { theme: std::env::var("LOCKET_THEME").ok().and_then(|t| t.parse().ok()).unwrap_or(0), ..Settings::default() } }
/// With the usual settings, not the ones on this PC.
fn show(s: &mut State, v: View) { s.settings = defaults(); s.show(v) }
/// A ranked draft in mid, without your own games.
fn select(pick: Pick, build: Build, advice: Advice) -> View { View { build: Some(Arc::new(build)), you: Default::default(), lanes: None, ..mid(pick, advice) } }
fn statics() -> Arc<Statics> { let st = Statics::load(&statics::web()).unwrap(); st.load_items(&statics::web()); Arc::new(st) }
fn p(champion: i64, locked: bool, position: &str) -> Pick { Pick { champion, locked, position: position.into(), spells: (4, 14), skin: 0 } }
fn skills() -> Vec<String> { "QEWQQRQEQERWWEE".chars().map(String::from).collect() }

fn ahri_build() -> Build {
    Build {
        position: "mid".into(), primary_style: 8100, sub_style: 8200, primary: vec![8112, 8139, 8137, 8106], secondary: vec![8226, 8210],
        shards: vec![5008, 5008, 5001], rune_games: 48210, rune_wins: 24780, spells: vec![4, 14], starter: vec![1056, 2003, 2003], boots: vec![3020, 3158, 3111],
        core: vec![3118, 4645, 3157], late: [vec![3089, 3135, 4628], vec![3135, 3089], vec![3135]], skills: "WQEQQRQEQEREEWW".chars().map(String::from).collect(), rank: "Emerald+".into(),
        ..Default::default()
    }
}

fn yasuo_build() -> Build {
    Build {
        position: "mid".into(), primary_style: 8000, sub_style: 8400, primary: vec![8010, 9111, 9105, 8299], secondary: vec![8453, 8473],
        shards: vec![5008, 5008, 5001], rune_games: 18240, rune_wins: 9010, spells: vec![4, 14], starter: vec![1055, 2003], boots: vec![3047],
        core: vec![6692, 6610, 6333], late: [vec![6333, 3053, 3156], vec![3026, 2517, 3065], vec![3026]], skills: skills(), rank: "Emerald+".into(),
        ..Default::default()
    }
}

fn ahri_pages() -> Vec<Page> {
    vec![
        Page { primary_style: 8200, sub_style: 8100, primary: vec![8229, 8226, 8210, 8237], secondary: vec![8139, 8106], shards: vec![5008, 5008, 5001], games: 304, wins: 151 },
        Page { primary_style: 8100, sub_style: 8300, primary: vec![8112, 8139, 8137, 8106], secondary: vec![8304, 8347], shards: vec![5008, 5008, 5001], games: 223, wins: 100 },
    ]
}

/// The build's own runes into one enemy.
fn ahri_usual(games: i64, wins: i64) -> Page { let b = ahri_build(); Page { primary_style: b.primary_style, sub_style: b.sub_style, primary: b.primary, secondary: b.secondary, shards: b.shards, games, wins } }

fn ahri_advice(enemies: Vec<i64>, foe: i64) -> Advice {
    Advice {
        versus: Some(Versus {
            enemy: foe,
            matchup: Some(Matchup::new(4119, 2104, Some(0.513), Some(0.490))),
            tip: Some("Made-up tip: stand away from your wave so he can't dash (E) through it to you. Trade with [Q] when his wall is down, and keep [E] for when he comes in.".into()),
        }),
        team: counter::team(&enemies),
        enemies,
        pages: [ahri_usual(2372, 1186)].into_iter().chain(ahri_pages()).collect(),
        good: vec![Good { item: 3157, games: 5045, reason: Some(Reason::Armour) }],
        compared: true,
        record: Record { wins: 3, losses: 1 },
        slots: slots(),
        tables: tables(),
        ..Advice::default()
    }
}

/// Caitlyn, Vi, Darius and Nami with Zed.
fn against_zed() -> Advice { ahri_advice(vec![DARIUS, 254, ZED, 51, 267], ZED) }

/// What's bought at each point, with made-up counts.
fn slots() -> styles::Slots { vec![vec![(3118, 2100), (6655, 640), (2503, 90)], vec![(4645, 900), (3100, 410), (3089, 300)], vec![(3157, 800), (3100, 350), (4628, 220)]] }

/// Made-up results, near the real ones.
fn tables() -> crate::picks::Tables {
    let row = |all: &[(i64, i64, f64)]| all.iter().map(|&(c, n, w)| (c, n, (n as f64 * w) as i64)).collect::<Vec<_>>();
    [
        (AHRI, row(&[(893, 2100, 0.476), (KATARINA, 3300, 0.483), (4, 2900, 0.487), (99, 2600, 0.489), (ZED, 4119, 0.511), (YASUO, 3843, 0.511), (112, 2700, 0.505), (LISSANDRA, 1200, 0.518), (268, 900, 0.531), (7, 1500, 0.524)])),
        (LISSANDRA, row(&[(112, 1500, 0.479), (910, 1300, 0.482), (ZED, 2947, 0.507), (AHRI, 1200, 0.482)])),
        (VEX, row(&[(112, 1400, 0.474), (245, 1100, 0.481), (ZED, 920, 0.511)])),
        (VEIGAR, row(&[(KATARINA, 1000, 0.462), (245, 900, 0.470), (ZED, 916, 0.502)])),
        (XERATH, row(&[(3, 800, 0.472), (AHRI, 1335, 0.480), (ZED, 1335, 0.534)])),
    ].into()
}

/// The lanes as last saved on this PC, or a few made-up ones.
fn lanes() -> Option<Arc<Lanes>> {
    let saved = crate::cache::load(&statics::dir(), "lanes").and_then(|s| Lanes::load(&s.text));
    Some(Arc::new(saved.unwrap_or_else(|| Lanes([(AHRI, 900, 461), (ZED, 800, 392), (YASUO, 900, 447), (KATARINA, 700, 356), (LISSANDRA, 300, 152), (VEX, 300, 157), (XERATH, 300, 153), (VEIGAR, 400, 200), (SYNDRA, 500, 244), (4, 650, 331), (893, 400, 203), (99, 600, 304)].into_iter().map(|(c, n, w)| (c, [(0, 0), (n * 100, w * 100), (0, 0), (0, 0), (0, 0)])).collect()))))
}

/// Everyone for mid in this draft, with made-up results into the enemy laner (0 is nobody yet).
fn role(a: &Advice, foe: i64) -> Vec<Odds> {
    let lanes = lanes().unwrap();
    let total: i64 = lanes.0.values().map(|l| l[1].0).sum();
    let all: Vec<i64> = lanes.0.iter().filter(|(c, l)| l[1].0 * 200 >= total && !a.mates.contains(c) && !a.enemies.contains(c)).map(|l| *l.0).collect();
    let mut tables = a.tables.clone();
    for c in &a.choices { if let Some(m) = c.0.matchup { tables.entry(c.0.champion).or_default().retain(|t| t.0 != foe); tables.entry(c.0.champion).or_default().push((foe, m.games, m.wins)) } }
    tables.insert(foe, all.iter().map(|&c| { let n = 420 + c * 37 % 2600; (c, n, n * (455 + c * 7919 % 85) / 1000) }).collect());
    let chances = if foe > 0 { vec![(foe, 1.0)] } else { a.chances.clone() };
    picks::odds(&all, &picks::Facing { lane: 1, lanes: &lanes, tables: &tables, laner: (foe > 0).then_some(foe), chances: &chances, foes: &a.enemies, mates: &[], pairs: &Default::default() })
}
fn ranked(mut a: Advice, foe: i64) -> Advice {
    a.odds = role(&a, foe);
    // With nobody there yours are by how safe they are.
    if !a.enemies.is_empty() { let at = |c: i64| a.odds.iter().position(|o| o.champion == c); a.choices.sort_by_key(|c| at(c.0.champion)) }
    a
}

/// A made-up player.
fn me() -> crate::me::Me {
    crate::me::Me { name: "Moonpetal".into(), level: 214, icon: 4568, rank: Some(crate::lcu::Rank { tier: "gold", division: "II".into(), points: 64 }), mastery: [(AHRI, 10), (LISSANDRA, 7), (VEX, 6), (VEIGAR, 5)].into(),
        skins: [(AHRI, 103_027), (LISSANDRA, 127_001), (VEX, 711_001), (XERATH, 101_005), (VEIGAR, 45_004)].into(), session_day: crate::cache::day(crate::cache::now()), session_lp: Some(1460) }
}

fn you() -> Arc<You> {
    let r = |wins, losses| Record { wins, losses };
    let beat = |enemy, lost, games| Beat { enemy, lane: "mid".into(), lost, games, with: AHRI };
    Arc::new(You { me: me(), form: vec![true, false, true, true, true, false, true], hard: vec![], records: [(AHRI, r(5, 2)), (LISSANDRA, r(3, 2)), (VEX, r(2, 2)), (VEIGAR, r(1, 0)), (XERATH, r(1, 1))].into(), beats: vec![beat(KATARINA, 3, 4), beat(YASUO, 2, 3)], first: [("mid".into(), 630)].into(), session: crate::history::Session { wins: 1, losses: 1, cs: Some(6.8), kda: Some(2.2) } })
}

/// Your champions while the enemy is hidden, and what the rest of the team plays.
fn five() -> Advice {
    let choice = |champion, chance| (Choice { champion, matchup: None, blind: blind(chance, 1.2, vec![ZED, KATARINA]) }, Record::default());
    Advice { choices: vec![choice(AHRI, 0.05), choice(LISSANDRA, 0.08), choice(VEX, 0.12), choice(VEIGAR, 0.2), choice(XERATH, 0.22)], mates: vec![266, 64, 222, 412], beside: [266, 64, 0, 222, 412], tables: tables(), builds: [(AHRI, Arc::new(ahri_build()))].into(), ..Advice::default() }
}

/// A draft in mid with this advice.
fn mid(pick: Pick, advice: Advice) -> View {
    View { phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick, statics: Some(statics()), advice: Arc::new(advice), you: you(), lanes: lanes(), ..View::default() }
}

fn blind(chance: f64, spread: f64, fears: Vec<i64>) -> Option<Blind> { Some(Blind { chance, spread, fears }) }

fn played(champion: i64, enemy: i64, won: bool, hours: u64) -> Game { Game { id: hours as i64, at: crate::cache::now() - hours * 3600, champion, lane: "mid".into(), enemy, won, score: Some(if won { [8, 3, 7] } else { [2, 6, 4] }), cs: Some(if won { 7.4 } else { 6.1 }), ..Game::default() } }

/// The same with what a newer Locket keeps: the build, the first item's second and who killed you early.
fn kept(items: &[i64], first: i64, minutes: i64, early: usize, g: Game) -> Game { Game { keystone: 8112, first: Some((items[0], first)), items: items.to_vec(), minutes: Some(minutes), early: Some(vec![g.enemy; early]), ..g } }

fn update(s: &mut State, far: Update) { ready(s); (s.update, s.updating) = (Some("0.2.0".into()), far) }

fn ready(s: &mut State) {
    let pool = vec![
        (AHRI, "mid".into(), blind(0.05, 1.2, vec![ZED])),
        (LISSANDRA, "mid".into(), None),
        (VEX, "mid".into(), None),
        (XERATH, "mid".into(), None),
        (VEIGAR, "mid".into(), None),
        (SORAKA, "support".into(), None),
        (266, "top".into(), blind(0.04, 1.4, vec![122])),
    ];
    show(s, View { phase: Phase::Idle, statics: Some(statics()), ready: Arc::new(pool), you: you(), lanes: lanes(), recent: Arc::new(vec![
        kept(&[3118, 3020, 3157, 4645, 3089, 3135], 560, 31, 0, played(AHRI, ZED, true, 2)),
        kept(&[3118, 3020, 3157, 1058], 730, 24, 3, Game { cs: Some(5.3), ..played(AHRI, YASUO, false, 3) }),
        kept(&[6655, 3020, 3157, 4645], 610, 27, 1, played(LISSANDRA, AHRI, true, 26)),
        kept(&[6655, 3020, 4645, 3157, 3089], 650, 34, 0, Game { cs: Some(5.9), score: Some([12, 10, 14]), ..played(VEX, 4, true, 27) }),
        // Kept by an older Locket. Ekko is measured by the lane.
        Game { cs: Some(6.0), minutes: Some(15), ..played(245, 136, false, 50) },
        // From League's own list, which doesn't know when the first item was there.
        Game { items: vec![3118, 3020, 3157, 4645], keystone: 8112, minutes: Some(29), ..played(AHRI, KATARINA, true, 51) },
        Game { items: vec![6655, 3020, 3157], keystone: 8112, minutes: Some(22), ..played(LISSANDRA, KATARINA, false, 73) },
        Game { items: vec![3118, 3020, 4645, 3157, 3089], keystone: 8112, minutes: Some(35), ..played(AHRI, SYNDRA, true, 75) },
        Game { items: vec![6655, 3020, 4645], keystone: 8112, minutes: Some(26), ..played(XERATH, 99, false, 98) },
        Game { items: vec![3118, 3020, 3157, 4645], keystone: 8112, minutes: Some(30), ..played(VEIGAR, 4, true, 122) },
    ]), ..View::default() });
}

/// Looking for a champion, and with a few letters typed.
fn find(s: &mut State) { ready(s); s.find = Some(String::new()) }
fn typed(s: &mut State) { ready(s); s.find = Some("ka".into()) }

const PAST_CHAMPS: [i64; 6] = [AHRI, LISSANDRA, VEX, VEIGAR, XERATH, SYNDRA];
const PAST_FOES: [i64; 20] = [ZED, YASUO, KATARINA, DARIUS, SYNDRA, LISSANDRA, VEX, VEIGAR, XERATH, 4, 99, 245, 61, 69, 112, 105, 84, 91, 3, 13];

/// About sixty games over three patches, mostly mid, for the past games screen.
fn past_played() -> Vec<Game> {
    (0..60usize).map(|i| {
        let mut g = played(PAST_CHAMPS[i % PAST_CHAMPS.len()], PAST_FOES[i % PAST_FOES.len()], i % 3 != 1, 300 + i as u64 * 9);
        if i % 11 == 0 { (g.champion, g.enemy) = (AHRI, ZED) }
        g.lane = match i % 10 { 0..=6 => "mid", 7 => "top", 8 => "jungle", 9 if i % 2 == 0 => "adc", _ => "support" }.into();
        g.patch = match i { 0..24 => "16.24", 24..46 => "16.23", _ => "16.9" }.into();
        if i % 2 == 0 { kept(&[3118, 3020, 3157, 4645], 560 + (i % 5) as i64 * 30, 24 + (i % 7) as i64, i % 3, g) } else { g }
    }).collect()
}

fn past_screen(s: &mut State, filter: Filter) {
    ready(s);
    s.past = Some(past::Past { games: Arc::new(past_played()), filter, shown: 30, open: None });
    s.news += 1;
}

fn past_games(s: &mut State) { past_screen(s, Filter::default()) }
fn past_matchup(s: &mut State) { past_screen(s, Filter { champion: AHRI, enemy: ZED, ..Filter::default() }) }
fn past_none(s: &mut State) { past_screen(s, Filter { champion: AHRI, enemy: AHRI, ..Filter::default() }) }

/// League is closed, with everything known from before.
fn closed(s: &mut State) { ready(s); s.view.phase = Phase::NoClient }

/// The first days with Locket: League knows you, and there's nothing kept yet.
fn no_games(s: &mut State) {
    ready(s);
    let mut pool = (*s.view.ready).clone();
    pool.extend([(89, "support".into(), None), (111, "support".into(), None)]);
    let hard = vec![(893, 2100, 1000), (KATARINA, 3300, 1594), (4, 2900, 1412), (99, 2600, 1271)];
    let v = View { ready: Arc::new(pool), recent: Default::default(), you: Arc::new(You { me: crate::me::Me { rank: None, ..me() }, hard, ..You::default() }), ..s.view.clone() };
    show(s, v);
}

/// Four games kept, and nobody has beaten you twice.
fn few_games(s: &mut State) {
    ready(s);
    let recent = Arc::new(s.view.recent[..s.view.recent.len().min(4)].to_vec());
    no_games(s);
    let v = View { recent, ..s.view.clone() };
    show(s, v);
}

/// So many seconds into locking in, and into the enemy showing up.
fn locking(s: &mut State, at: f32) { build_first(s); s.beat = Some((Moment::Lock, at)) }
fn arriving(s: &mut State, at: f32) { build(s); (s.loop_at, s.beat) = (Some(0.0), Some((Moment::Foe, at))) }
fn locking_play(s: &mut State) { build_first(s); s.moment = Some(Happening { what: Moment::Lock, asked: None, began: None }) }
fn arriving_play(s: &mut State) { build(s); s.loop_at = Some(0.0); s.moment = Some(Happening { what: Moment::Foe, asked: None, began: None }) }

fn waiting(s: &mut State) {
    show(s, View { phase: Phase::NoClient, ..View::default() });
}

fn settings(s: &mut State) {
    ready(s);
    (s.settings_open, s.delete) = (true, Delete::Idle);
}

fn part(s: &mut State, p: Part) { settings(s); s.part = p }

/// It's your turn for this, and champ select stands like that. Whom nobody can have any more is in neither list, as in the real app.
fn act(s: &mut State, act: Act, change: fn(&mut Board)) {
    let mut a = (*s.view.advice).clone();
    a.board.act = Some(act);
    change(&mut a.board);
    let b = a.board.clone();
    a.bans.retain(|x| b.snag(Act::Ban, x.champion, None).is_none_or(|n| !n.stops(Act::Ban)));
    a.choices.retain(|c| !b.banned.contains(&c.0.champion));
    let v = View { advice: Arc::new(a), ..s.view.clone() };
    show(s, v);
}
fn sure(s: &mut State) { (s.arm, s.until) = (draft::aim(s), Instant::now() + Duration::from_secs(600)) }

fn bans(s: &mut State) {
    let advice = Advice {
        banning: true,
        bans: vec![
            Ban { champion: KATARINA, why: Why::BeatYou { lost: 3, games: 4 } },
            Ban { champion: ZED, why: Why::KillsYou { deaths: 2.0, usual: 0.8 } },
            Ban { champion: 4, why: Why::HardFor(AHRI) },
        ],
        ..five()
    };
    show(s, mid(p(0, false, "mid"), advice));
}

/// Filled into a lane you don't play, so there's nothing to go on.
fn bans_none(s: &mut State) {
    show(s, View { position: "support".into(), ..mid(p(0, false, "support"), Advice { banning: true, ..Default::default() }) });
}

fn pick_unknown(s: &mut State) {
    show(s, mid(p(0, false, "mid"), ranked(five(), 0)));
}

/// The first seconds: two of your team show what they want, and nobody has picked.
fn pick_start(s: &mut State) {
    show(s, mid(p(0, false, "mid"), ranked(Advice { mates: vec![266, 222], beside: [266, 0, 0, 222, 0], ..five() }, 0)));
}

/// Somebody looked up on top of what's going on.
fn look(s: &mut State, v: View) { s.under = Some(s.view.clone()); s.put(View { phase: Phase::Idle, look: Look::Browse, note: None, ..v }) }

/// From the drawer: Katarina into the Zed of this draft.
fn pick_look(s: &mut State) {
    pick(s);
    let matchup = s.view.advice.odds.iter().find(|o| o.champion == KATARINA).and_then(|o| o.matchup);
    let v = View { pick: p(KATARINA, false, "mid"), advice: Arc::new(Advice { record: Record::default(), versus: Some(Versus { enemy: ZED, matchup, tip: None }), ..against_zed() }), ..s.view.clone() };
    look(s, v);
}

/// Soraka on the bench, while you have Syndra.
fn aram_look(s: &mut State) {
    build_aram(s);
    let build = s.view.build.as_deref().map(|b| Arc::new(Build { overall: Some((48210, 0.50)), ..b.clone() }));
    let v = View { pick: p(SORAKA, false, ""), advice: Default::default(), build, ..s.view.clone() };
    look(s, v);
}

/// The lane isn't known either, and nothing is saved for the champion on top.
fn pick_no_lane(s: &mut State) {
    show(s, View { position: String::new(), ..mid(p(0, false, ""), Advice { builds: Default::default(), ..five() }) });
}

fn pick(s: &mut State) {
    let row = |champion, games, wins, r| (Choice { champion, matchup: Some(Matchup::new(games, wins, None, None)), blind: None }, r);
    let none = Record::default();
    let choices = vec![row(XERATH, 1335, 713, none), row(AHRI, 4119, 2104, Record { wins: 3, losses: 1 }), row(VEX, 920, 470, none), row(LISSANDRA, 2947, 1494, none), row(VEIGAR, 61, 31, none)];
    show(s, View { build: Some(Arc::new(ahri_build())), ..mid(p(AHRI, false, "mid"), ranked(Advice { choices, mates: vec![266, 64, 222, 412], beside: [266, 64, 0, 222, 412], ..against_zed() }, ZED)) });
}

/// Nobody can say yet which of these is in your lane.
fn unclear(enemies: Vec<i64>, advice: Advice) -> Advice {
    let lanes = lanes().unwrap();
    let enemies = crate::draft::seated(&enemies, None, &lanes);
    let mut chances: Vec<(i64, f64)> = enemies.iter().copied().zip(crate::draft::chances(&enemies, 1, &lanes)).collect();
    chances.sort_by(|a, b| b.1.total_cmp(&a.1));
    Advice { team: counter::team(&enemies), enemies, chances, ..advice }
}

fn pick_maybe(s: &mut State) {
    let advice = unclear(vec![254, YASUO, 80], five());
    show(s, View { build: Some(Arc::new(ahri_build())), ..mid(p(AHRI, false, "mid"), ranked(advice, 0)) });
}

/// Zed locks in after Darius, Vi, Caitlyn and Nami. How far into it: `LOCKET_BEAT=0.15`.
fn picking(s: &mut State) {
    pick(s);
    let at = std::env::var("LOCKET_BEAT").ok().and_then(|t| t.parse().ok()).unwrap_or(0.15);
    s.was = Rows { theirs: [DARIUS, 254, 0, 51, 267], ours: [266, 64, AHRI, 222, 412], ring: 0, fresh: vec![ZED] };
    s.beat = Some((Moment::Pick, at));
}

/// You pick last, and their whole team is there without anyone knowing who's in your lane.
fn pick_full(s: &mut State) {
    let advice = unclear(vec![YASUO, 517, 50, SYNDRA, 3], five());
    show(s, View { build: Some(Arc::new(ahri_build())), ..mid(p(AHRI, false, "mid"), ranked(advice, 0)) });
}

/// Locked in, and their whole team is there, but it could still be any of them.
fn build_maybe(s: &mut State) {
    show(s, View { build: Some(Arc::new(ahri_build())), note: Some((true, "Runes, items and spells imported".into())), ..mid(p(AHRI, true, "mid"), unclear(vec![YASUO, 517, 50, SYNDRA, 3], Advice { tables: tables(), ..Advice::default() })) });
}

/// Locked in before anyone on their side.
fn build_first(s: &mut State) {
    show(s, View { build: Some(Arc::new(ahri_build())), ..mid(p(AHRI, true, "mid"), Advice { tables: tables(), ..Advice::default() }) });
}

fn build(s: &mut State) {
    show(s, View { build: Some(Arc::new(ahri_build())), ..mid(p(AHRI, true, "mid"), against_zed()) });
}

/// The build you made is on, or a page of your own that you selected in League.
fn own(s: &mut State, hand: bool) {
    build(s);
    let page = styles::own_page(8100, 8200, &[8112, 8126, 8140, 8106, 8226, 8237, 5008, 5008, 5001]).unwrap();
    let mut v = s.view.clone();
    v.set_own(Some(styles::Own { name: "Zed killer".into(), page, style: None }));
    if !hand { v.take_own(&[]) }
    if hand { v.hand = styles::own_page(8200, 8100, &[8229, 8226, 8210, 8237, 8139, 8106, 5008, 5008, 5001]).map(|p| ("My old poke page".into(), p)) }
    show(s, v);
}

/// Any lane at any moment of it: `LOCKET_DUEL=114-412-0-0.3` is Fiora into Thresh, the first answer, at 30% of the loop.
fn duel(s: &mut State) {
    let all = std::env::var("LOCKET_DUEL").unwrap_or_else(|_| "114-412".into());
    let mut want = all.split('-');
    let mut id = || want.next().and_then(|w| w.parse::<i64>().ok());
    let (me, foe, answer) = (id().unwrap_or(114), id().unwrap_or(412), id().unwrap_or(0));
    build(s);
    let advice = ahri_advice(vec![foe, 254, 51], foe);
    let v = View { pick: p(me, true, "mid"), advice: Arc::new(advice), ..s.view.clone() };
    show(s, v);
    (s.answer, s.loop_at) = (answer as usize, want.next().and_then(|w| w.parse().ok()));
}

fn in_lane(lane: &str, champion: i64, build: Build, advice: Advice) -> View {
    View { position: lane.into(), build: Some(Arc::new(Build { position: lane.into(), ..build })), ..mid(p(champion, true, lane), advice) }
}

fn vi_build() -> Build { Build { primary_style: 8000, sub_style: 8300, primary: vec![8010, 9111, 9104, 8299], secondary: vec![8304, 8347], spells: vec![4, 11], starter: vec![1102, 2003], boots: vec![3047, 3111], core: vec![6692, 3071, 6333], late: [vec![3053], vec![3026], vec![3065]], skills: "QWEQQRQEQEREEWW".chars().map(String::from).collect(), ..ahri_build() } }
fn jinx_build() -> Build { Build { primary_style: 8000, sub_style: 8200, primary: vec![8008, 9111, 9104, 8014], secondary: vec![8233, 8236], spells: vec![4, 7], starter: vec![1055, 2003], boots: vec![3006], core: vec![6672, 3085, 3031], late: [vec![3036], vec![3072], vec![3026]], skills: "QWEQQRQWQWRWWEE".chars().map(String::from).collect(), ..ahri_build() } }
fn thresh_build() -> Build { Build { primary_style: 8400, sub_style: 8300, primary: vec![8439, 8463, 8473, 8242], secondary: vec![8306, 8347], spells: vec![4, 14], starter: vec![2003, 2003], boots: vec![3158, 3009], core: vec![3190, 3109, 3050], late: [vec![3110], vec![3075], vec![3065]], skills: "EQWQQRQEQEREEWW".chars().map(String::from).collect(), ..ahri_build() } }

/// `foe` in your lane, with the rest of their team and the partner in a bot lane.
fn into(foe: i64, partner: Option<i64>, enemies: Vec<i64>) -> Advice {
    Advice { versus: Some(Versus { enemy: foe, matchup: Some(Matchup::new(3120, 1511, Some(0.504), Some(0.512))), tip: None }), partner, team: counter::team(&enemies), enemies, ..Advice::default() }
}

/// Vi into Lee Sin, without League's own camp timers.
fn jungle(s: &mut State) { show(s, View { timers: Some(Timers::Off), ..in_lane("jungle", 254, vi_build(), into(64, None, vec![DARIUS, 64, ZED, 51, 267])) }) }
fn jungle_maybe(s: &mut State) {
    let mut advice = Advice { enemies: vec![64, ZED, 5], chances: vec![(64, 0.55), (5, 0.4)], ..Advice::default() };
    advice.team = counter::team(&advice.enemies);
    show(s, in_lane("jungle", 254, vi_build(), advice));
}
/// Jinx into Caitlyn and Leona, and before Caitlyn is there.
fn bot(s: &mut State) { show(s, in_lane("adc", 222, jinx_build(), into(51, Some(89), vec![DARIUS, 64, ZED, 51, 89]))) }
fn bot_partner(s: &mut State) { show(s, in_lane("adc", 222, jinx_build(), Advice { versus: None, ..into(0, Some(89), vec![DARIUS, 89]) })) }
fn support(s: &mut State) { show(s, in_lane("support", 412, thresh_build(), into(89, Some(51), vec![DARIUS, 64, ZED, 51, 89]))) }

/// Yours are all for mid, and League made you support.
fn fill_in() -> Advice {
    let choice = |champion, chance, fears| (Choice { champion, matchup: None, blind: blind(chance, 1.2, fears) }, Record::default());
    Advice { choices: vec![choice(99, 0.05, vec![53, 555]), choice(XERATH, 0.08, vec![53, 111]), choice(16, 0.1, vec![53, 63]), choice(117, 0.12, vec![111, 555]), choice(89, 0.14, vec![25, 117])], filled: true, played: [(99, 12), (XERATH, 60), (16, 0), (117, 0), (89, 0)].into(), mates: vec![266, 64, AHRI, 222], beside: [266, 64, AHRI, 222, 0],..Advice::default() }
}
fn autofill(s: &mut State) { show(s, View { position: "support".into(), ..mid(p(0, false, "support"), fill_in()) }) }
fn autofill_bans(s: &mut State) {
    let bans = vec![Ban { champion: 53, why: Why::Strong { rate: 0.523 } }, Ban { champion: 555, why: Why::Strong { rate: 0.519 } }, Ban { champion: 111, why: Why::Strong { rate: 0.514 } }];
    show(s, View { position: "support".into(), ..mid(p(0, false, "support"), Advice { banning: true, bans, ..fill_in() }) });
}

/// Two champions ready in the lobby.
fn swiftplay(s: &mut State) {
    let v = in_lane("jungle", 254, vi_build(), Advice { pages: ahri_pages(), ..Advice::default() });
    show(s, View { phase: Phase::Idle, look: Look::Lobby, pick: p(254, false, "jungle"), two: vec![(254, "jungle".into()), (AHRI, "mid".into())], timers: Some(Timers::Off), note: Some((true, "Runes and spells imported".into())), ..v });
}

fn tip_lane(s: &mut State) { build(s); s.tip = Some(tip::Tip { at: "how to play it".into(), note: s.view.advice.versus.as_ref().unwrap().tip.clone().unwrap(), ..Default::default() }) }
fn tip_page(s: &mut State, below: bool) { build(s); s.tip = Some(tip::Tip { at: "page-1".into(), note: "Poke".into(), more: "Arcane Comet and Domination".into(), choice: Some(below), ..Default::default() }) }
fn tip_game(s: &mut State, id: i64) { ready(s); s.tip = Some(tip::Tip { at: format!("game-{id}"), game: Some(id), ..Default::default() }) }

fn tip(s: &mut State, what: What, place: &str) { build(s); s.tip = Some(tip::Tip { what: Some(what), at: format!("{place} {what:?}"), ..Default::default() }) }
fn tip_item(s: &mut State) { tip(s, What::Item(3157), "buy") }
/// The support's start: World Atlas, whose words Riot never wrote (words.rs, written()).
fn tip_atlas(s: &mut State) {
    show(s, in_lane("support", 412, Build { starter: vec![3865, 2003], ..thresh_build() }, into(89, Some(51), vec![DARIUS, 64, ZED, 51, 89])));
    s.tip = Some(tip::Tip { what: Some(What::Item(3865)), at: format!("start {:?}", What::Item(3865)), ..Default::default() });
}
fn tip_rune(s: &mut State) { tip(s, What::Rune(8112), "rune") }
fn tip_ability(s: &mut State) { tip(s, What::Ability(ZED, 'W'), "theirs") }

fn build_late(s: &mut State) {
    let advice = Advice { late: Some(AHRI), ..Advice::default() };
    show(s, select(p(YASUO, false, "mid"), yasuo_build(), advice));
}

/// The mockup's own draft with its numbers, to lay beside `design/ui.html`: Enemy shown, and Locked in.
fn design(champion: i64, choices: Vec<(Choice, Record)>) -> View {
    let enemies = vec![DARIUS, 254, AHRI, 145, SORAKA];
    let advice = Advice {
        versus: Some(Versus { enemy: DARIUS, matchup: Some(Matchup::new(2480, 1221, None, None)), tip: None }),
        team: counter::team(&enemies), enemies, choices, played: [(164, 24), (266, 142), (82, 61)].into(), tough: vec![82],
        pages: vec![
            Page { primary_style: 8000, sub_style: 8400, primary: vec![8010, 9111, 9105, 8299], secondary: vec![8453, 8473], shards: vec![5008, 5008, 5001], games: 2391, wins: 1183 },
            Page { primary_style: 8200, sub_style: 8400, primary: vec![8230, 8275, 8210, 8237], secondary: vec![8453, 8473], shards: vec![5008, 5008, 5001], games: 192, wins: 100 },
        ],
        good: vec![Good { item: 3123, games: 600, reason: Some(Reason::AntiHeal) }], compared: true, ..Advice::default()
    };
    let build = Build { position: "top".into(), ..yasuo_build() };
    View { phase: Phase::Select, mode: "ranked".into(), position: "top".into(), pick: p(champion, champion > 0, "top"), build: (champion > 0).then(|| Arc::new(build)), advice: Arc::new(advice), statics: Some(statics()), ..View::default() }
}

fn design_pick(s: &mut State) {
    let row = |champion, games, wins| (Choice { champion, matchup: Some(Matchup::new(games, wins, None, None)), blind: None }, Record::default());
    show(s, design(0, vec![row(266, 2482, 1224), row(164, 1839, 899), row(82, 1994, 965)]));
}

fn design_build(s: &mut State) {
    show(s, design(266, vec![]));
}

/// Red Kayn chosen over the popular Blue.
fn build_styles(s: &mut State) {
    let page = |primary_style, sub_style, primary: [i64; 4], secondary: [i64; 2]| Some(Page { primary_style, sub_style, primary: primary.into(), secondary: secondary.into(), shards: vec![5008, 5008, 5001], games: 900, wins: 450 });
    let blue = Style { name: "Blue", page: page(8100, 8300, [8128, 8143, 8140, 8105], [8304, 8347]), core: vec![6699, 6696, 3814], boots: vec![3158], late: [vec![6694, 6695], vec![3026], vec![3142]], played: Some((3094, 1554)), items: &[] };
    let red = Style { name: "Red", page: page(8000, 8200, [8010, 9111, 9105, 8299], [8234, 8236]), core: vec![6692, 3071, 6333], boots: vec![3047], late: [vec![3065, 2517], vec![3026], vec![3161]], played: Some((2772, 1389)), items: &[] };
    let build = Build { position: "jungle".into(), primary_style: 8100, sub_style: 8300, primary: vec![8128, 8143, 8140, 8105], core: vec![6699, 3071, 6696], boots: vec![3158], spells: vec![4, 11], starter: vec![1102], ..ahri_build() };
    show(s, View {
        phase: Phase::Select, mode: "ranked".into(), position: "jungle".into(), pick: p(141, true, "jungle"),
        build: Some(Arc::new(build)), play: Play::Usual(Way::Style(red.clone()), None), advice: Arc::new(Advice { styles: vec![blue, red], ..Advice::default() }), statics: Some(statics()), ..View::default()
    });
}

/// Jax with OP.GG's numbers of 27 December 2026: the same runes, and other items.
fn build_items(s: &mut State, ap: bool) {
    let page = Page { primary_style: 8000, sub_style: 8400, primary: vec![8008, 9111, 9104, 8299], secondary: vec![8444, 8242], shards: vec![5005, 5008, 5001], games: 1204, wins: 611 };
    let bruiser = Style { name: "Bruiser", page: Some(page.clone()), core: vec![3078, 6610, 6333], boots: vec![3047], late: [vec![3053, 6333], vec![3026], vec![3065]], played: Some((1477, 756)), items: &[] };
    let magic = Style { name: "AP", page: Some(page.clone()), core: vec![2510, 4633, 3157], boots: vec![], late: [vec![3146], vec![8020], vec![]], played: Some((624, 307)), items: &[] };
    let build = Build { position: "top".into(), primary_style: 8000, sub_style: 8400, primary: page.primary, secondary: page.secondary, shards: page.shards, core: vec![3078, 6610, 6333], boots: vec![3047, 3111], late: [vec![3053], vec![3026], vec![]], starter: vec![1055, 2003], ..ahri_build() };
    show(s, View {
        phase: Phase::Select, mode: "ranked".into(), position: "top".into(), pick: p(24, true, "top"),
        build: Some(Arc::new(build)), play: Play::Usual(if ap { Way::Style(magic.clone()) } else { Way::Usual }, None), advice: Arc::new(Advice { styles: vec![bruiser, magic], ..Advice::default() }), statics: Some(statics()), ..View::default()
    });
}

/// Katarina into Ahri with OP.GG's numbers of 25 December 2026. Electrocute buys ability power, Conqueror doesn't.
fn katarina(s: &mut State, chosen: Option<usize>) {
    let page = |primary_style, sub_style, primary: [i64; 4], secondary: [i64; 2], games, wins| Page { primary_style, sub_style, primary: primary.into(), secondary: secondary.into(), shards: vec![5008, 5008, 5001], games, wins };
    let pages = vec![
        page(8100, 8000, [8112, 8143, 8140, 8105], [8014, 9111], 1673, 852),
        page(8000, 8100, [8010, 9111, 9104, 8014], [8105, 8143], 420, 209),
        page(8100, 8000, [8128, 8143, 8140, 8105], [8014, 9111], 119, 62),
    ];
    let slots = vec![
        vec![(3100, 4549), (6672, 1401), (3146, 970), (3115, 202), (3153, 46)], vec![(4645, 4208), (3153, 645), (3302, 589), (3100, 273), (3041, 261)],
        vec![(3157, 1645), (3089, 1028), (4645, 514), (3302, 448), (6333, 325), (3041, 267)], vec![(3089, 675), (3157, 634), (3135, 252), (3041, 139), (6333, 132), (6665, 69), (3073, 59)],
        vec![(3135, 192), (3089, 127), (3157, 90), (3041, 52), (3102, 52), (6665, 24), (6333, 20)],
    ];
    let build = Build {
        primary: pages[0].primary.clone(), secondary: pages[0].secondary.clone(), primary_style: 8100, sub_style: 8000, rune_games: 1673, rune_wins: 852,
        boots: vec![3020, 3111], core: vec![3100, 4645, 3157], late: [vec![3089, 3135], vec![3135, 3089], vec![3102]], skills: "QEWQQRQEQEREEWW".chars().map(String::from).collect(), ..ahri_build()
    };
    let shoes = vec![(3020, 4720), (3111, 1014), (3008, 523), (3047, 164)];
    let firsts = vec![vec![(3100, 4549, 2334), (6672, 1401, 682), (3146, 970, 498), (3115, 202, 103), (3153, 46, 22)]];
    let buys: Vec<_> = shoes.iter().map(|&(item, games)| counter::Buy { item, games, share: 0.5 }).collect();
    let styles = styles::of(KATARINA, "mid", &slots, &firsts, &buys, &pages);
    let advice = Advice { good: vec![], pages, slots, shoes, styles, ..ahri_advice(vec![DARIUS, 254, AHRI, 51, 267], AHRI) };
    show(s, View { play: Play::Usual(chosen.map_or(Way::Usual, |n| Way::Style(advice.styles[n].clone())), None), ..select(p(KATARINA, true, "mid"), build, advice) });
}

fn build_runes(s: &mut State) { katarina(s, None) }
fn build_other_runes(s: &mut State) { katarina(s, Some(1)) }

fn build_few_games(s: &mut State) {
    let b = ahri_build();
    let mut advice = against_zed();
    advice.pages = vec![ahri_usual(41, 24)];
    advice.good.clear();
    advice.record = Record::default();
    if let Some(v) = advice.versus.as_mut() { v.matchup = Some(Matchup::new(61, 30, None, None)) }
    show(s, select(p(AHRI, true, "mid"), b, advice));
}

fn build_loading(s: &mut State) {
    show(s, View { loading: true, build: None, ..select(p(AHRI, false, "mid"), Build::default(), Advice::default()) });
}

fn build_failed(s: &mut State) {
    show(s, View { note: Some((false, "All your rune pages are in use. Delete one and Locket will use that slot from then on.".into())), ..select(p(AHRI, true, "mid"), ahri_build(), against_zed()) });
}

fn build_old(s: &mut State) {
    show(s, View { note: Some((false, "Couldn't refresh the build. Build saved 2 days ago, patch 16.23".into())), ..select(p(AHRI, true, "mid"), ahri_build(), against_zed()) });
}

fn build_imported(s: &mut State) { build(s); s.view.note = Some((true, "Runes, items and spells imported. Build saved 2 days ago, patch 16.23".into())) }

fn build_kept_failed(s: &mut State) { build(s); s.view.note = Some((false, format!("Spells imported. {}. Couldn't import items: the League client didn't answer", crate::engine::KEPT))) }
fn build_kept(s: &mut State) { build(s); s.view.note = Some((true, format!("Items and spells imported. {}", crate::engine::KEPT))) }

fn build_aram(s: &mut State) {
    let mut b = ahri_build();
    b.rank.clear();
    b.rune_games = 18320;
    b.rune_wins = 9650;
    b.overall = Some((66384, 0.53));
    let advice = Advice { bench: vec![(SYNDRA, 66384, 0.53), (AHRI, 51200, 0.51), (SORAKA, 48210, 0.50), (KATARINA, 22100, 0.48)], ..Advice::default() };
    show(s, View {
        phase: Phase::Select, mode: "aram".into(), position: "mid".into(), pick: p(SYNDRA, true, ""),
        build: Some(Arc::new(b)), advice: Arc::new(advice), statics: Some(statics()), ..View::default()
    });
}

fn long_names(s: &mut State) {
    let b = Build {
        position: "mid".into(), primary_style: 8300, sub_style: 8400, primary: vec![8360, 8306, 8352, 8410], secondary: vec![8429, 8242],
        shards: vec![5008, 5008, 5001], rune_games: 123456, rune_wins: 60000, spells: vec![4, 14], starter: vec![1056, 2003], boots: vec![3047, 3111],
        core: vec![3157, 3165, 3089], late: [vec![3135, 3118, 3036], vec![3065, 3156], vec![]], skills: skills(), rank: "Emerald+".into(),
        ..Default::default()
    };
    let advice = Advice {
        versus: Some(Versus {
            enemy: SORAKA,
            matchup: Some(Matchup::new(312, 140, None, None)),
            tip: Some("Stand apart from your wave.".into()),
        }),
        team: counter::team(&[SORAKA]),
        enemies: vec![SORAKA],
        pages: [(8400, vec![8437, 8401, 8429, 8451]), (8200, vec![8230, 8226, 8210, 8237])].map(|(primary_style, primary)| Page { primary_style, sub_style: 8300, primary, secondary: vec![8304, 8347], shards: vec![5008, 5008, 5001], games: 12820, wins: 6410 }).into(),
        good: vec![
            Good { item: 3157, games: 5045, reason: Some(Reason::Armour) },
            Good { item: 3111, games: 890, reason: Some(Reason::MagicResist) },
            Good { item: 3165, games: 2230, reason: Some(Reason::AntiHeal) },
        ],
        compared: true,
        record: Record { wins: 12, losses: 3 },
        ..Advice::default()
    };
    show(s, select(p(AHRI, true, "mid"), b, advice));
}

/// The enemy team of the approved mockup, while the game runs.
fn game(s: &mut State) {
    design_build(s);
    let v = View { phase: Phase::Game, look: Look::Game, ..s.view.clone() };
    show(s, v);
}

fn no_plan(s: &mut State) {
    ready(s);
    s.view.phase = Phase::Game;
}

fn full_screen(s: &mut State) {
    ready(s);
    s.covered = true;
}

fn settings_full_screen(s: &mut State) {
    part(s, Part::Game);
    s.covered = true;
}

fn settings_delete(s: &mut State) { part(s, Part::About); s.delete = super::Delete::Confirm }

/// A champion looked up by itself: one of yours, and one you've never played.
fn champion(s: &mut State) {
    ready(s);
    let advice = Advice { pages: ahri_pages(), slots: slots(), shoes: vec![(3020, 4000), (3158, 700), (3111, 500)], tables: tables(), ..Advice::default() };
    let v = View { look: Look::Browse, mode: "ranked".into(), position: "mid".into(), pick: p(AHRI, false, "mid"), build: Some(Arc::new(ahri_build())), advice: Arc::new(advice), ..s.view.clone() };
    show(s, v);
}
fn champion_new(s: &mut State) {
    champion(s);
    let v = View { pick: p(254, false, "jungle"), position: "jungle".into(), build: Some(Arc::new(vi_build())), advice: Default::default(), ..s.view.clone() };
    show(s, v);
}

fn browse(s: &mut State) {
    build(s);
    let v = View { phase: Phase::Idle, look: Look::Browse, note: None, ready: Arc::new(vec![(AHRI, "mid".into(), None)]), pick: p(AHRI, false, "mid"), advice: Arc::new(ahri_advice(vec![YASUO, 112, ZED, 777], YASUO)), ..s.view.clone() };
    show(s, v);
}

/// A custom game: League names no lane, and nothing is known about the draft.
fn no_lane(s: &mut State) {
    ready(s);
    let v = View { phase: Phase::Select, mode: "ranked".into(), ..s.view.clone() };
    show(s, v);
}

fn first_run(s: &mut State) {
    show(s, View { phase: Phase::Idle, statics: Some(statics()), lanes: lanes(), ..View::default() });
}

/// A running game for the strip over another page, of any two: `LOCKET_OVER=222-51` is Jinx into Caitlyn. `103027-238` has you in a skin.
fn over(s: &mut State) {
    let want = std::env::var("LOCKET_OVER").unwrap_or_else(|_| "103027-238".into());
    let (you, foe) = want.split_once('-').and_then(|(a, b)| Some((a.parse::<i64>().ok()?, b.parse().ok()?))).unwrap_or((103_027, ZED));
    let (champion, skin) = if you > 1999 { (you / 1000, you) } else { (you, you * 1000) };
    build(s);
    let v = View { phase: Phase::Game, look: Look::Game, pick: Pick { skin, ..p(champion, true, "mid") }, advice: Arc::new(ahri_advice(vec![foe, 254, 51], foe)), ..s.view.clone() };
    show(s, v);
}
/// Lissandra looked up during it.
fn over_champion(s: &mut State) {
    over(s);
    let advice = Advice { pages: ahri_pages(), slots: slots(), shoes: vec![(3020, 4000), (3158, 700), (3111, 500)], tables: tables(), ..Advice::default() };
    let v = View { pick: p(LISSANDRA, false, "mid"), advice: Arc::new(advice), ..s.view.clone() };
    look(s, v);
}

/// A player page opened from a live enemy during a game.
fn player_live(s: &mut State) {
    game(s);
    let profile = sample_profile(true);
    let scouts = sample_scouts();
    let v = View { profile: Some(Arc::new(profile)), scouts, ..s.view.clone() };
    show(s, v);
}

/// The same for somebody else of the five, or before their games have been read.
fn player_as(s: &mut State, champion: i64, habits: habits::Habits) {
    player_live(s);
    let mut p = sample_profile(true);
    if let habits::Habits::Known(lane, _) = habits { p.lane = lane.into() }
    if champion != p.champion { p.plays.insert(0, crate::advice::profile::Plays { champion, games: 0, wins: 0, kda: 0.0 }); p.plays.truncate(4) }
    (p.champion, p.habits) = (champion, habits);
    if let Some(e) = s.view.scouts.iter_mut().find(|e| e.champion == champion) { e.name.clone_from(&p.name) }
    let v = View { profile: Some(Arc::new(p)), ..s.view.clone() };
    show(s, v);
}

/// A player page opened from Search with `Name#Tag`.
fn player_search(s: &mut State) {
    ready(s);
    let profile = sample_profile(false);
    let v = View { profile: Some(Arc::new(profile)), ..s.view.clone() };
    show(s, v);
}

/// The same while League is closed: everything but how they play.
fn player_closed(s: &mut State) {
    ready(s);
    let mut p = sample_profile(false);
    p.habits = habits::Habits::Closed;
    let v = View { phase: Phase::NoClient, profile: Some(Arc::new(p)), asked: Some(("Shadowstep#EUW".into(), "EUW")), ..s.view.clone() };
    show(s, v);
}
fn player_nobody(s: &mut State) {
    ready(s);
    let v = View { phase: Phase::NoClient, profile_miss: Some("No player Shadowstep#123 on EUNE".into()), asked: Some(("Shadowstep#123".into(), "EUNE")), ..s.view.clone() };
    show(s, v);
}

/// The build screen during a game, with the enemy scouting row under Buy in order.
fn build_game_scouting(s: &mut State) {
    game(s);
    let v = View { scouts: sample_scouts(), ..s.view.clone() };
    show(s, v);
}

/// A realistic sample profile for the demo scenes.
fn sample_profile(live: bool) -> crate::engine::PlayerProfile {
    use crate::advice::profile as agg;
    #[allow(clippy::too_many_arguments)]
    let game = |champion: i64, won: bool, queue: i64, mode: &str, seconds: f64, age: u64, score: [i64; 3], cs: f64, damage: i64, gold: i64, wards: i64, vision: f64, items: [i64; 6]| agg::RawGame {
        champion, won, queue, game_mode: mode.into(), seconds, score, cs, control_wards: wards, damage, gold, vision, items, spells: [4, 14], keystone: 8112, age, ..Default::default()
    };
    let zed = [3078, 3026, 3031, 3033, 3072, 3111];
    let yasuo = [3078, 3031, 3026, 3033, 3072, 3111];
    let kayn = [3074, 3071, 3033, 3026, 3072, 3111];
    let games = vec![
        game(ZED, true, 420, "CLASSIC", 1740.0, 3600, [9, 2, 4], 224.0, 24300, 13200, 1, 28.0, zed),
        game(ZED, true, 420, "CLASSIC", 1860.0, 7900, [7, 3, 5], 211.0, 21800, 12600, 2, 31.0, zed),
        game(ZED, false, 420, "CLASSIC", 1620.0, 12400, [4, 6, 3], 197.0, 17400, 11400, 0, 24.0, [3078, 3026, 3031, 0, 0, 3111]),
        game(ZED, true, 420, "CLASSIC", 1980.0, 17000, [12, 4, 6], 237.0, 28900, 14100, 1, 35.0, zed),
        game(ZED, false, 420, "CLASSIC", 1500.0, 21500, [2, 7, 4], 183.0, 12100, 10200, 1, 19.0, [3078, 3026, 0, 0, 0, 3111]),
        game(YASUO, true, 420, "CLASSIC", 1680.0, 26000, [8, 2, 3], 219.0, 22600, 12900, 0, 26.0, yasuo),
        game(YASUO, false, 420, "CLASSIC", 1920.0, 30500, [5, 5, 2], 204.0, 19800, 12200, 1, 29.0, yasuo),
        game(YASUO, true, 440, "CLASSIC", 1560.0, 35000, [6, 1, 4], 228.0, 20400, 12800, 2, 27.0, yasuo),
        game(141, true, 420, "CLASSIC", 1440.0, 39500, [7, 3, 9], 152.0, 18200, 11600, 1, 42.0, kayn),
        game(141, false, 420, "CLASSIC", 1700.0, 44000, [3, 6, 7], 138.0, 14900, 10800, 0, 36.0, [3074, 3071, 0, 0, 0, 3111]),
        game(AHRI, true, 480, "SWIFTPLAY", 900.0, 48000, [8, 2, 6], 121.0, 15600, 9800, 0, 21.0, [3078, 3026, 3089, 0, 0, 3111]),
        game(AHRI, false, 420, "CLASSIC", 1800.0, 52000, [4, 4, 5], 208.0, 17200, 11900, 1, 25.0, [3078, 3026, 3089, 0, 0, 3111]),
    ];

    crate::engine::PlayerProfile {
        name: "Shadowstep#EUW".into(), icon: 4568, level: 186,
        solo: agg::RankSummary { name: "Emerald IV".into(), points: 42, wins: 180, losses: 131 },
        flex: agg::RankSummary { name: "Gold I".into(), points: 10, wins: 20, losses: 10 },
        peak: "Diamond II".into(),
        champion: if live { ZED } else { 0 },
        plays: agg::plays(&games, if live { ZED } else { 0 }, 4),
        last_games: agg::last_games(&games, 20),
        lane: "mid".into(),
        habits: habits::sample("mid", [56, 40, 68, 24]),
        live,
    }
}

/// Five enemies with visible names, one hidden and one a bot, for the demo scenes.
/// The first is the laner the design build faces, so the hero's scouting pill has someone to show.
fn sample_scouts() -> Vec<crate::players::EnemyScout> {
    use crate::players::EnemyScout;
    vec![
        EnemyScout { champion: DARIUS, puuid: "a".into(), name: "TopLane#EUW".into(), lane: "top".into(), rank: "Gold II".into(), form: "Won 52% of 200".into(), fact: String::new(), bot: false },
        EnemyScout { champion: 254, puuid: "b".into(), name: "Jungler#EUW".into(), lane: "jungle".into(), rank: "Platinum IV".into(), form: "Won 49% of 150".into(), fact: String::new(), bot: false },
        EnemyScout { champion: ZED, puuid: "c".into(), name: "Shadowstep#EUW".into(), lane: "mid".into(), rank: "Emerald IV".into(), form: "Won 58% of 311".into(), fact: "Zed main".into(), bot: false },
        EnemyScout { champion: 222, puuid: "d".into(), name: String::new(), lane: "adc".into(), rank: String::new(), form: String::new(), fact: String::new(), bot: false },
        EnemyScout { champion: SORAKA, puuid: String::new(), name: String::new(), lane: "support".into(), rank: String::new(), form: String::new(), fact: String::new(), bot: true },
    ]
}
