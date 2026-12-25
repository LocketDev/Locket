//! Every state of the window as a named scene: `./x.cmd snap <scene> [size]`.

use super::*;
use crate::counter::{self, Good, Reason};
use crate::engine::{Advice, Rank};
use crate::history::Game;
use crate::matchup::{Matchup, Versus};
use crate::opgg::Build;
use crate::statics::Statics;
use crate::draft::Laner;
use crate::history::Record;
use crate::lcu::Pick;
use crate::picks::{Ban, Blind, Choice, Why};

pub const SCENES: &[(&str, fn(&mut State))] = &[
    ("ready", ready),
    ("waiting", waiting),
    ("settings", settings),
    ("bans", bans),
    ("pick-unknown", pick_unknown),
    ("pick", pick),
    ("pick-maybe", pick_maybe),
    ("build", build),
    ("build-late", build_late),
    ("design-pick", design_pick),
    ("design-build", design_build),
    ("build-styles", build_styles),
    ("build-few-games", build_few_games),
    ("build-loading", build_loading),
    ("build-failed", build_failed),
    ("build-old", build_old),
    ("build-aram", build_aram),
    ("long-names", long_names),
    ("game", game),
    ("no-plan", no_plan),
    ("browse", browse),
    ("no-lane", no_lane),
    ("first-run", first_run),
    ("tip-item", tip_item),
    ("tip-rune", tip_rune),
    ("tip-ability", tip_ability),
    ("tip-lane", tip_lane),
];

const AHRI: i64 = 103;
const ZED: i64 = 238;
const YASUO: i64 = 157;
const SYNDRA: i64 = 134;
const KATARINA: i64 = 55;
const SORAKA: i64 = 16;
const DARIUS: i64 = 122;

fn defaults() -> Settings { Settings { runes: true, items: true, spells: true, popup: true, rank: Rank::Emerald, show: false, live: false } }
fn statics() -> Arc<Statics> { let st = Statics::load(&statics::web()).unwrap(); st.load_items(&statics::web()); Arc::new(st) }
fn p(champion: i64, locked: bool, position: &str) -> Pick { Pick { champion, locked, position: position.into(), spells: (4, 14) } }
fn skills() -> Vec<String> { "QEWQQRQEQERWWEE".chars().map(String::from).collect() }

fn ahri_build() -> Build {
    Build {
        position: "mid".into(), primary_style: 8200, sub_style: 8100, primary: vec![8229, 8226, 8210, 8237], secondary: vec![8139, 8106],
        shards: vec![5008, 5008, 5001], rune_games: 32980, rune_wins: 16124, spells: vec![4, 14], starter: vec![1056, 2003], boots: vec![3047],
        core: vec![6655, 4645, 3157], late: [vec![3089, 3135, 3111], vec![3047, 3156, 3065], vec![2503]], skills: skills(), rank: "Emerald+".into(),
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
        Page { primary_style: 8100, sub_style: 8200, primary: vec![8112, 8139, 8137, 8106], secondary: vec![8226, 8210], shards: vec![5008, 5008, 5001], games: 1180, wins: 590 },
        Page { primary_style: 8300, sub_style: 8000, primary: vec![8351, 8304, 8352, 8347], secondary: vec![9111, 8014], shards: vec![5008, 5008, 5001], games: 420, wins: 210 },
    ]
}

fn ahri_advice() -> Advice {
    let enemies = vec![DARIUS, ZED, KATARINA];
    Advice {
        versus: Some(Versus {
            enemy: Laner { champion: DARIUS, likely: true }, partner: None,
            matchup: Some(Matchup::new(4119, 2104, Some(0.513), Some(0.490))),
            tip: Some("Made-up tip: stay behind your wave so his pull (E) can't reach you, and buy boots early to keep the distance. Trade with [Q] whenever he walks up to a minion.".into()),
        }),
        team: counter::team(&enemies),
        enemies,
        pages: ahri_pages(),
        good: vec![
            Good { item: 3157, games: 5045, reason: Some(Reason::Armour) },
            Good { item: 3165, games: 2230, reason: Some(Reason::AntiHeal) },
        ],
        compared: true,
        record: Record { wins: 3, losses: 1 },
        note: None,
        ..Advice::default()
    }
}

fn blind(chance: f64, spread: f64, fears: Vec<i64>) -> Option<Blind> { Some(Blind { chance, spread, fears }) }

fn played(champion: i64, enemy: i64, won: bool, hours: u64) -> Game { Game { id: hours as i64, at: crate::cache::now() - hours * 3600, champion, lane: "mid".into(), enemy, won, keystone: 0, patch: String::new(), early: None } }

fn ready(s: &mut State) {
    s.settings = defaults();
    let pool = vec![
        (AHRI, "mid".into(), blind(0.05, 1.2, vec![ZED])),
        (YASUO, "mid".into(), blind(0.42, 2.6, vec![SYNDRA, KATARINA])),
        (SYNDRA, "mid".into(), blind(0.18, 1.5, vec![YASUO])),
        (KATARINA, "mid".into(), blind(0.07, 1.3, vec![ZED])),
        (SORAKA, "support".into(), None),
        (ZED, "mid".into(), blind(0.11, 1.7, vec![AHRI])),
        (266, "top".into(), blind(0.04, 1.4, vec![122])),
    ];
    s.show(View { phase: Phase::Idle, statics: Some(statics()), ready: Arc::new(pool), recent: Arc::new(vec![played(AHRI, ZED, true, 1), played(AHRI, YASUO, false, 3), played(SYNDRA, KATARINA, true, 26)]), ..View::default() });
}

fn waiting(s: &mut State) {
    s.settings = defaults();
    s.show(View { phase: Phase::NoClient, ..View::default() });
}

fn settings(s: &mut State) {
    s.settings = defaults();
    s.settings_open = true;
    s.delete = Delete::Idle;
    s.show(View { phase: Phase::Idle, ..View::default() });
}

fn bans(s: &mut State) {
    s.settings = defaults();
    let choices = vec![
        (Choice { champion: AHRI, matchup: None, blind: blind(0.05, 1.2, vec![ZED, KATARINA]) }, Record::default()),
        (Choice { champion: YASUO, matchup: None, blind: blind(0.42, 2.6, vec![SYNDRA]) }, Record::default()),
        (Choice { champion: SYNDRA, matchup: None, blind: blind(0.15, 1.5, vec![YASUO, ZED]) }, Record::default()),
    ];
    let advice = Advice {
        choices, banning: true,
        bans: vec![
            Ban { champion: KATARINA, why: Why::BeatYou { lost: 3, games: 4 } },
            Ban { champion: ZED, why: Why::KillsYou { deaths: 2.0, usual: 0.8 } },
            Ban { champion: SYNDRA, why: Why::HardFor(AHRI) },
        ],
        ..Advice::default()
    };
    s.show(View { phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(0, false, "mid"), statics: Some(statics()), advice: Arc::new(advice), ..View::default() });
}

fn pick_unknown(s: &mut State) {
    s.settings = defaults();
    let choices = vec![
        (Choice { champion: AHRI, matchup: None, blind: blind(0.05, 1.2, vec![ZED, KATARINA]) }, Record::default()),
        (Choice { champion: YASUO, matchup: None, blind: blind(0.42, 2.6, vec![SYNDRA, ZED]) }, Record::default()),
        (Choice { champion: SYNDRA, matchup: None, blind: blind(0.15, 1.5, vec![YASUO]) }, Record::default()),
    ];
    let advice = Advice { choices, ..Advice::default() };
    s.show(View { phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(0, false, ""), statics: Some(statics()), advice: Arc::new(advice), ..View::default() });
}

fn pick(s: &mut State) {
    s.settings = defaults();
    let choices = vec![
        (Choice { champion: AHRI, matchup: Some(Matchup::new(1089, 600, None, None)), blind: None }, Record { wins: 3, losses: 1 }),
        (Choice { champion: YASUO, matchup: Some(Matchup::new(612, 250, None, None)), blind: None }, Record::default()),
        (Choice { champion: SYNDRA, matchup: Some(Matchup::new(68, 36, None, None)), blind: None }, Record::default()),
    ];
    let advice = Advice {
        versus: Some(Versus {
            enemy: Laner { champion: ZED, likely: true }, partner: None,
            matchup: Some(Matchup::new(4119, 2104, Some(0.513), Some(0.490))),
            tip: Some("Save Charm until Zed uses Living Shadow.".into()),
        }),
        enemies: vec![ZED, KATARINA, SORAKA],
        choices,
        ..Advice::default()
    };
    s.show(View { phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(0, false, "mid"), statics: Some(statics()), advice: Arc::new(advice), ..View::default() });
}

fn pick_maybe(s: &mut State) {
    s.settings = defaults();
    let even = Matchup::new(176, 77, Some(0.5136), Some(0.5080));
    let choices = vec![
        (Choice { champion: AHRI, matchup: Some(even), blind: None }, Record { wins: 2, losses: 0 }),
        (Choice { champion: YASUO, matchup: Some(Matchup::new(1800, 1000, None, None)), blind: None }, Record::default()),
        (Choice { champion: SYNDRA, matchup: Some(Matchup::new(24, 12, None, None)), blind: None }, Record::default()),
    ];
    let advice = Advice {
        versus: Some(Versus { enemy: Laner { champion: SYNDRA, likely: false }, partner: None, matchup: Some(even), tip: None }),
        enemies: vec![SYNDRA, ZED, KATARINA],
        choices,
        ..Advice::default()
    };
    s.show(View { phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(0, false, "mid"), statics: Some(statics()), advice: Arc::new(advice), ..View::default() });
}

fn build(s: &mut State) {
    s.settings = defaults();
    s.show(View {
        phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(AHRI, true, "mid"),
        build: Some(Arc::new(ahri_build())), advice: Arc::new(ahri_advice()), statics: Some(statics()), ..View::default()
    });
}

fn tip_lane(s: &mut State) { build(s); s.tip = Some(tip::Tip { what: None, at: "how to play it".into(), note: s.view.advice.versus.as_ref().unwrap().tip.clone().unwrap() }) }

fn tip(s: &mut State, what: What, place: &str) { build(s); s.tip = Some(tip::Tip { what: Some(what), at: format!("{place} {what:?}"), note: String::new() }) }
fn tip_item(s: &mut State) { tip(s, What::Item(3157), "buy") }
fn tip_rune(s: &mut State) { tip(s, What::Rune(8229), "rune") }
fn tip_ability(s: &mut State) { tip(s, What::Ability(DARIUS, 'E'), "cue0") }

fn build_late(s: &mut State) {
    s.settings = defaults();
    let advice = Advice { late: Some(AHRI), ..Advice::default() };
    s.show(View {
        phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(YASUO, false, "mid"),
        build: Some(Arc::new(yasuo_build())), advice: Arc::new(advice), statics: Some(statics()), ..View::default()
    });
}

/// The mockup's own draft with its numbers, to lay beside `design/ui.html`: Enemy shown, and Locked in.
fn design(champion: i64, choices: Vec<(Choice, Record)>) -> View {
    let enemies = vec![DARIUS, 254, AHRI, 145, SORAKA];
    let advice = Advice {
        versus: Some(Versus { enemy: Laner { champion: DARIUS, likely: true }, partner: None, matchup: Some(Matchup::new(2480, 1221, None, None)), tip: None }),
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
    s.settings = defaults();
    let row = |champion, games, wins| (Choice { champion, matchup: Some(Matchup::new(games, wins, None, None)), blind: None }, Record::default());
    s.show(design(0, vec![row(266, 2482, 1224), row(164, 1839, 899), row(82, 1994, 965)]));
}

fn design_build(s: &mut State) {
    s.settings = defaults();
    s.show(design(266, vec![]));
}

/// Red Kayn chosen over the popular Blue.
fn build_styles(s: &mut State) {
    s.settings = defaults();
    let page = |primary_style, sub_style, primary: [i64; 4], secondary: [i64; 2]| Some(Page { primary_style, sub_style, primary: primary.into(), secondary: secondary.into(), shards: vec![5008, 5008, 5001], games: 900, wins: 450 });
    let blue = Style { name: "Blue", page: page(8100, 8300, [8128, 8143, 8140, 8105], [8304, 8347]), core: vec![6699, 6696, 3814], boots: vec![3158], late: [vec![6694, 6695], vec![3026], vec![3142]] };
    let red = Style { name: "Red", page: page(8000, 8200, [8010, 9111, 9105, 8299], [8234, 8236]), core: vec![6692, 3071, 6333], boots: vec![3047], late: [vec![3065, 2517], vec![3026], vec![3161]] };
    let build = Build { position: "jungle".into(), primary_style: 8100, sub_style: 8300, primary: vec![8128, 8143, 8140, 8105], core: vec![6699, 3071, 6696], boots: vec![3158], spells: vec![4, 11], starter: vec![1102], ..ahri_build() };
    s.show(View {
        phase: Phase::Select, mode: "ranked".into(), position: "jungle".into(), pick: p(141, true, "jungle"),
        build: Some(Arc::new(build)), style: Some(red.clone()), advice: Arc::new(Advice { styles: vec![blue, red], ..Advice::default() }), statics: Some(statics()), ..View::default()
    });
}

fn build_few_games(s: &mut State) {
    s.settings = defaults();
    let mut b = ahri_build();
    b.rune_games = 41;
    b.rune_wins = 24;
    let mut advice = ahri_advice();
    advice.pages.clear();
    advice.good.clear();
    advice.note = None;
    advice.record = Record::default();
    if let Some(v) = advice.versus.as_mut() { v.matchup = Some(Matchup::new(61, 30, None, None)) }
    s.show(View {
        phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(AHRI, true, "mid"),
        build: Some(Arc::new(b)), advice: Arc::new(advice), statics: Some(statics()), ..View::default()
    });
}

fn build_loading(s: &mut State) {
    s.settings = defaults();
    s.show(View {
        phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(AHRI, false, "mid"),
        loading: true, statics: Some(statics()), ..View::default()
    });
}

fn build_failed(s: &mut State) {
    s.settings = defaults();
    s.show(View {
        phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(AHRI, true, "mid"),
        build: Some(Arc::new(ahri_build())), note: Some((false, "All your rune pages are in use. Delete one and hexlite will use that slot from then on.".into())),
        advice: Arc::new(ahri_advice()), statics: Some(statics()), ..View::default()
    });
}

fn build_old(s: &mut State) {
    s.settings = defaults();
    s.show(View {
        phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(AHRI, true, "mid"),
        build: Some(Arc::new(ahri_build())), note: Some((false, "Couldn't refresh the build. Build saved 2 days ago, patch 16.23".into())),
        advice: Arc::new(ahri_advice()), statics: Some(statics()), ..View::default()
    });
}

fn build_aram(s: &mut State) {
    s.settings = defaults();
    let mut b = ahri_build();
    b.rank.clear();
    b.rune_games = 18320;
    b.rune_wins = 9650;
    b.overall = Some((66384, 0.53));
    let advice = Advice { bench: vec![(SYNDRA, 66384, 0.53), (AHRI, 51200, 0.51), (SORAKA, 48210, 0.50), (KATARINA, 22100, 0.48)], ..Advice::default() };
    s.show(View {
        phase: Phase::Select, mode: "aram".into(), position: "mid".into(), pick: p(SYNDRA, true, ""),
        build: Some(Arc::new(b)), advice: Arc::new(advice), statics: Some(statics()), ..View::default()
    });
}

fn long_names(s: &mut State) {
    s.settings = defaults();
    let b = Build {
        position: "mid".into(), primary_style: 8300, sub_style: 8400, primary: vec![8360, 8306, 8352, 8410], secondary: vec![8429, 8242],
        shards: vec![5008, 5008, 5001], rune_games: 123456, rune_wins: 60000, spells: vec![4, 14], starter: vec![1056, 2003], boots: vec![3047, 3111],
        core: vec![3157, 3165, 3089], late: [vec![3135, 3118, 3036], vec![3065, 3156], vec![]], skills: skills(), rank: "Emerald+".into(),
        ..Default::default()
    };
    let advice = Advice {
        versus: Some(Versus {
            enemy: Laner { champion: SORAKA, likely: true }, partner: None,
            matchup: Some(Matchup::new(312, 140, None, None)),
            tip: Some("Stand apart from your wave.".into()),
        }),
        team: counter::team(&[SORAKA]),
        enemies: vec![SORAKA],
        pages: vec![Page { primary_style: 8300, sub_style: 8400, primary: vec![8351, 8304, 8352, 8347], secondary: vec![8429, 8242], shards: vec![5008, 5008, 5001], games: 820, wins: 410 }],
        good: vec![
            Good { item: 3157, games: 5045, reason: Some(Reason::Armour) },
            Good { item: 3111, games: 890, reason: Some(Reason::MagicResist) },
            Good { item: 3165, games: 2230, reason: Some(Reason::AntiHeal) },
        ],
        compared: true,
        record: Record { wins: 12, losses: 3 },
        note: Some("Respect level 6 and her silence".into()),
        ..Advice::default()
    };
    s.show(View {
        phase: Phase::Select, mode: "ranked".into(), position: "mid".into(), pick: p(AHRI, true, "mid"),
        build: Some(Arc::new(b)), advice: Arc::new(advice), statics: Some(statics()), ..View::default()
    });
}

/// The enemy team of the approved mockup, while the game runs.
fn game(s: &mut State) {
    design_build(s);
    let v = View { phase: Phase::Game, look: Look::Game, ..s.view.clone() };
    s.show(v);
}

fn no_plan(s: &mut State) {
    ready(s);
    s.view.phase = Phase::Game;
}

fn browse(s: &mut State) {
    build(s);
    let v = View { phase: Phase::Idle, look: Look::Browse, note: None, pick: p(AHRI, false, "mid"), ..s.view.clone() };
    s.show(v);
}

/// A custom game: League names no lane, and nothing is known about the draft.
fn no_lane(s: &mut State) {
    ready(s);
    let v = View { phase: Phase::Select, mode: "ranked".into(), ..s.view.clone() };
    s.show(v);
}

fn first_run(s: &mut State) {
    s.settings = defaults();
    s.show(View { phase: Phase::Idle, statics: Some(statics()), ..View::default() });
}
