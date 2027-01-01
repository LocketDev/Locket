//! A player's page: who they are, how they play their lane, and their last games.
//! Opened from a live enemy in game, or from Search with `Name#Tag`.
//! Everything here was read in memory from the local League client and is never saved.

use super::State;
use super::kit::*;
use super::lane;
use crate::advice::habits::{self, Habit, Habits, LEANS};
use crate::advice::profile::{LastGame, Plays};
use crate::away;
use crate::engine::PlayerProfile;
use crate::farm;
use crate::statics::Statics;
use rune::{Color, El, LoopSpec, col, el, row};

/// Whose art and colour the page has: the champion they're on, or else the one they play most.
fn champion(p: &PlayerProfile) -> i64 { if p.champion > 0 { p.champion } else { p.plays.first().map_or(0, |a| a.champion) } }
pub fn on_top(s: &State) -> i64 { s.base().profile.as_ref().map_or(0, |p| champion(p) * 1000) }

pub fn view(s: &State, st: &Statics, room: Room, full_w: f32, width: f32) -> (El, El) {
    let v = s.base();
    let plain = |words: &str| (el(), col().w_full().gap(14.0)
        .child(row().w_full().pr(s.buttons.get()).gap(10.0).items_center().child(back_button()).child(label("Player", 20.0, 600.0, ink())))
        .child(label(words, 14.0, 400.0, dim())));
    if v.profile_loading { return plain(if v.asked.is_some() { "Looking them up…" } else { "Reading from League…" }) }
    if let Some(miss) = &v.profile_miss { let (head, page) = plain(miss); return (head, page.children(servers(s))) }
    let Some(p) = v.profile.as_ref() else { return (el(), el()) };
    let key = (s.news, s.px.get().to_bits(), room as u8, full_w.to_bits(), width.to_bits(), s.buttons.get().to_bits());
    (rune::memo("m-player-head", key, || banner(s, st, room, full_w, p)), rune::memo("m-player", key, || page(s, st, room, width, p)))
}

/// Where else the searched name can be: the same one is somebody else, or nobody, on another server. Only while League is closed, as it knows its own.
fn servers(s: &State) -> Option<El> {
    let (who, at) = s.base().asked.clone()?;
    Some(col().gap(6.0).children(away::SERVERS.chunks(5).map(|five| row().gap(6.0).children(five.iter().map(|&server| {
        let (on, who) = (server == at, who.clone());
        let b = button(row(), format!("server-{server}"), format!("Look on {server}")).size(54.0, 28.0).radius(9.0).center().a11y_selected(on).hover_fill(theme().indicator)
            .on_press(move |s: &mut State| if let Some(e) = &s.engine { e.lookup_away(&who, Some(server)) })
            .child(label(server, 12.5, if on { 600.0 } else { 500.0 }, if on { ink() } else { dim() }));
        if on { b.fill(theme().control_off).border(1.5, accent()) } else { b.fill(theme().control_off) }
    }).collect::<Vec<_>>())).collect::<Vec<_>>()))
}

/// Something `w` wide with its words at the right end, or in the middle.
fn right(w: f32, e: El) -> El { row().w(w).justify_end().child(e) }
fn middle(w: f32, e: El) -> El { row().w(w).justify_center().child(e) }

/// The top is the lane's: who they are on the left, how they play in the middle, their champion on the right.
fn banner(s: &State, st: &Statics, room: Room, w: f32, p: &PlayerProfile) -> El {
    let small = room == Room::Small;
    let pad = if small { 16.0 } else { 28.0 };
    let wide = Style::new(w);
    let (up, high) = wide.room(room);
    let c = champion(p);
    let top = row().absolute(if small { 10.0 } else { 12.0 }, 8.0).gap(8.0).items_center().child(back_button()).children((p.live && !s.base().scouts.is_empty()).then(|| roster(s, p)));
    let on = col().items_end().gap(0.0).child(label(st.champion(c), if small { 21.0 } else { 27.0 }, 600.0, ink()).max_lines(1))
        .child(label(if p.live { lane_name(&p.lane) } else { "Most played" }, 14.0, 400.0, dim()));
    let foot = row().absolute(pad, high - 78.0).size(w - 2.0 * pad, 70.0).items_end().child(who(s, st, room, p)).child(el().grow(1.0)).children((c > 0).then_some(on));
    let all = wide.all();
    let x = (w * match room { Room::Small => 0.44, Room::Half => 0.36, Room::Full => 0.46 } - all / 2.0).max(pad);
    el().w(w).h(high).child(lane::right_hero(s, c * 1000, w, high))
        .child(col().absolute(x, up).w(all).items_center().gap(3.0).children(style(s, st, room, &wide, p, c)))
        .child(foot).child(top)
}

/// How large the sliders are: they grow with the window, and every rail starts and ends at the same place whatever the words are.
struct Style { rail: f32, face: f32, words: f32, side: f32, gap: f32, line: f32 }
impl Style {
    fn new(w: f32) -> Style {
        let words = (11.0 + 0.005 * w).clamp(13.5, 19.0);
        Style { rail: (0.26 * w).clamp(150.0, 430.0).round(), face: (11.0 + 0.021 * w).clamp(25.0, 44.0).round(), words, side: (words * 6.7).round(), gap: (0.016 * w).clamp(12.0, 24.0).round(), line: (0.005 * w).clamp(5.0, 10.0).round() }
    }
    fn all(&self) -> f32 { self.rail + 2.0 * (self.side + self.gap) }
    /// Where the headline starts and how high the banner is. Only a wide window has room for the name beside the sliders; in others it goes under them.
    fn room(&self, room: Room) -> (f32, f32) {
        let up = match room { Room::Small => 46.0, Room::Half => 50.0, Room::Full => return (14.0, 366.0) };
        (up, (up + headline(room) * 1.25 + 40.0 + 4.0 * (self.face + 4.0 + self.line) + 9.0 + 80.0).round())
    }
}
fn headline(room: Room) -> f32 { match room { Room::Small => 22.0, Room::Half => 27.0, Room::Full => 30.0 } }

/// The headline and the four sliders, or why there are none.
fn style(s: &State, st: &Statics, room: Room, z: &Style, p: &PlayerProfile, champion: i64) -> Vec<El> {
    let (said, under, all) = match &p.habits {
        Habits::Reading => (None, "Reading how they play…".to_string(), None),
        Habits::Closed => (None, "Open League to see how they play".to_string(), None),
        Habits::Few => (None, "Too few games to say how".to_string(), None),
        Habits::Known(lane, all) => {
            let name = lane_name(lane).to_lowercase();
            // They're in a lane they rarely play, so this is about another one.
            (Some(habits::say(all)), if p.live && !p.lane.is_empty() && p.lane != *lane { format!("Rarely here, usually plays {name}") } else { format!("How they usually play {name}") }, Some(all))
        }
    };
    let size = headline(room);
    let mut e = vec![said.map_or_else(|| el().h(size * 1.25), |t| label(t, size, 600.0, ink()).max_lines(1)), label(under, 14.0, 400.0, dim()).max_lines(1).mb(z.line + 4.0)];
    if let Some(all) = all { e.extend(all.iter().enumerate().map(|(i, h)| slider(s, st, z, h, champion, i).mb(z.line))) }
    if p.habits == Habits::Closed { e.extend(servers(s)) }
    e
}

fn slider(s: &State, st: &Statics, z: &Style, h: &Habit, champion: i64, i: usize) -> El {
    let word = |n: usize| { let on = if n == 0 { h.far < -LEANS } else { h.far > LEANS }; label(h.ends[n], z.words, if on { 600.0 } else { 400.0 }, if on { ink() } else { dim() }).max_lines(1) };
    let (tall, far, edge) = (z.face + 4.0, z.rail / 2.0 * h.far as f32 / 100.0, accent());
    let (half, y) = (z.rail / 2.0, tall / 2.0);
    let side = |far: f32| half + far - tall / 2.0;
    let face = el().key(format!("style-{champion}-{i}")).absolute(side(far), 0.0).size(tall, tall).radius(tall / 2.0).fill(edge).shadow(0.0, 12.0, edge.alpha(0.4)).center().child(pic(s, st.champion_icon(champion), z.face, z.face / 2.0));
    // It slides there from the middle, once.
    let face = if rune::is_headless() || s.calm.get() || h.far == 0 { face } else { face.looping(LoopSpec::slide(0.45, [-far / tall, 0.0], [0.0, 0.0])).loop_times(1) };
    let rail = el().size(z.rail, tall)
        .child(el().absolute(0.0, y - 2.0).size(z.rail, 4.0).radius(2.0).fill(theme().indicator))
        .child(el().absolute(half - 1.0, y - 7.0).size(2.0, 14.0).radius(1.0).fill(dim()))
        .child(el().absolute(half + far.min(0.0), y - 2.0).size(far.abs(), 4.0).fill(edge))
        .child(face);
    row().w(z.all()).h(tall).gap(z.gap).items_center().role("img").label(format!("{} or {}", h.ends[0], h.ends[1])).help(h.counts).child(right(z.side, word(0))).child(rail).child(row().w(z.side).child(word(1)))
}

/// The five enemies of the running game, to switch between their pages. The lane comes out beside whoever is open.
fn roster(s: &State, p: &PlayerProfile) -> El {
    row().gap(5.0).items_center().children(s.base().scouts.iter().map(|e| {
        let on = e.champion == p.champion;
        let (puuid, champion, lane, sees) = (e.puuid.clone(), e.champion, e.lane.clone(), e.visible());
        let name = if sees { e.name.clone() } else { "Name hidden".to_string() };
        let b = row().h(32.0).px(3.0).gap(4.0).radius(9.0).items_center().child(bare(s, champion, 26.0))
            .children((on && !lane.is_empty()).then(|| row().gap(4.0).pr(5.0).items_center().child(mark(s, &format!("lane-{lane}"), 13.0)).child(label(lane_name(&lane), 12.0, 600.0, ink()))));
        if !sees { return b.opacity(0.45).help(name) }
        let b = button(b, format!("roster-{champion}"), name.clone()).a11y_selected(on).help(name).hover_fill(theme().control_off)
            .on_press(move |s: &mut State| if let Some(engine) = &s.engine { engine.open_profile(&puuid, champion, &lane, true) });
        if on { b.fill(theme().control_off).border(1.5, accent()) } else { b }
    }).collect::<Vec<_>>())
}

/// Their icon with the level on its edge, their Riot ID and their rank. Flex and a higher past rank are on hover.
fn who(s: &State, st: &Statics, room: Room, p: &PlayerProfile) -> El {
    let small = room == Room::Small;
    let z = if small { 48.0 } else { 60.0 };
    let level = row().absolute(0.0, z - 9.0).w(z).justify_center().child(row().h(18.0).px(7.0).radius(9.0).items_center().fill(accent()).child(label(p.level.to_string(), 12.0, 600.0, theme().bg)));
    let icon = el().size(z, z + 9.0).child(pic(s, Some(st.profile_icon(p.icon)), z, 15.0)).child(el().absolute(0.0, 0.0).size(z, z).radius(15.0).border(2.0, accent())).child(level);
    let (name, tag) = p.name.split_once('#').unwrap_or((&p.name, ""));
    let name = row().items_end().gap(6.0).child(label(name, if small { 21.0 } else { 25.0 }, 600.0, ink()).max_lines(1)).children((!tag.is_empty()).then(|| label(format!("#{tag}"), 15.0, 500.0, dim()).mb(2.0)));
    let ranked = |r: &str| !r.is_empty() && r != "Unranked";
    let mut rank = row().gap(6.0).items_center();
    if ranked(&p.solo.name) {
        let tier = p.solo.name.split(' ').next().unwrap_or("").to_lowercase();
        rank = rank.child(mark(s, &format!("rank-{tier}"), 20.0)).child(label(format!("{}, {} LP", p.solo.name, p.solo.points), 14.0, 500.0, ink()));
        if !small { rank = rank.child(label(p.solo.record_words(), 14.0, 400.0, dim())) }
    } else { rank = rank.child(label("Unranked", 14.0, 500.0, dim())) }
    if ranked(&p.flex.name) { rank = rank.help_row(format!("{} in Flex", p.flex.name)) }
    if !p.peak.is_empty() { rank = rank.help_row(format!("Was {}", p.peak)) }
    row().gap(14.0).items_end().child(icon).child(col().gap(1.0).pb(6.0).child(name).child(rank))
}

fn page(s: &State, st: &Statics, room: Room, width: f32, p: &PlayerProfile) -> El {
    let heading = if p.live { "Champions they play" } else { "Most played" };
    let gap = 8.0;
    if room == Room::Full {
        let left = (width * 0.22).clamp(250.0, 335.0);
        return row().w_full().items_start().gap(36.0)
            .child(col().w(left).gap(gap).child(title(heading)).children(p.plays.iter().map(|a| plays(s, st, room, left, p, a)).collect::<Vec<_>>()))
            .child(last_games(s, st, room, width - left - 36.0, p));
    }
    let each = ((width - 3.0 * gap) / 4.0).floor();
    col().w_full().gap(if room == Room::Small { 14.0 } else { 18.0 })
        .child(col().w_full().gap(gap).child(title(heading)).child(row().gap(gap).children(p.plays.iter().map(|a| plays(s, st, room, each, p, a)).collect::<Vec<_>>())))
        .child(last_games(s, st, room, width, p))
}

/// A champion they play. A press leaves only its games below, and a second one brings all back.
fn plays(s: &State, st: &Statics, room: Room, w: f32, p: &PlayerProfile, a: &Plays) -> El {
    let small = room == Room::Small;
    let (c, name, h, z) = (a.champion, p.name.clone(), if small { 46.0 } else { 52.0 }, if small { 30.0 } else { 36.0 });
    let on = s.player_filter == (p.name.clone(), c);
    let under = if a.games == 0 { row().child(label("Not lately", 13.0, 400.0, dim()).max_lines(1)) } else {
        let won = (100.0 * a.wins as f32 / a.games as f32).round();
        // Two games say nothing about somebody.
        let hue = if a.games < 3 || won == 50.0 { dim() } else if won > 50.0 { good() } else { bad() };
        row().gap(4.0).child(label(format!("{won}%"), 13.0, 600.0, hue)).child(label(format!("of {}", a.games), 13.0, 400.0, dim()))
    };
    let kda = (!small && a.games > 0).then(|| col().items_end().gap(0.0).help("Kills and assists for each death").child(label(format!("{:.1}", a.kda), 15.0, 600.0, ink())).child(label("KDA", 12.0, 400.0, dim())));
    let card = lit(s, w, h, if on { Some(accent()) } else { s.hue(c * 1000, z) }, on).px(if small { 8.0 } else { 10.0 }).gap(if small { 8.0 } else { 11.0 }).items_center()
        .child(sheen(w, h)).child(bare(s, c, z)).child(col().grow(1.0).min_w(0.0).gap(0.0).child(label(st.champion(c), 15.0, 600.0, ink()).max_lines(1)).child(under)).children(kda);
    button(card, format!("plays-{c}"), format!("Only games on {}", st.champion(c))).a11y_selected(on).on_press(move |s: &mut State| {
        s.player_filter = if s.player_filter == (name.clone(), c) { Default::default() } else { (name.clone(), c) };
        s.news += 1;
    })
}

/// How wide each column is. The headings and every game use the same, so a number is always under its name.
struct Columns { name: f32, kit: bool, item: f32, numbers: Vec<(&'static str, f32)>, k: f32 }

/// The numbers suit the lane: a support doesn't farm, a laner doesn't ward. Small windows keep only the last. Nobody but League has the vision score.
fn columns_of(room: Room, w: f32, lane: &str, vision: bool) -> Columns {
    let all = match lane { "jungle" if vision => ["Dmg/min", "Vision", "CS/min"], "support" => ["Dmg/min", if vision { "Vision" } else { "Gold/min" }, "Wards"], _ => ["Dmg/min", "Gold/min", "CS/min"] };
    let full = room == Room::Full;
    Columns { name: if full { 190.0 } else if room == Room::Half { 170.0 } else { 140.0 }, kit: full && w >= 880.0, item: if room == Room::Small { 24.0 } else { 26.0 }, numbers: all.into_iter().skip(if full { 0 } else { 2 }).map(|n| (n, 58.0)).collect(), k: if room == Room::Small { 26.0 } else { 30.0 } }
}

fn last_games(s: &State, st: &Statics, room: Room, w: f32, p: &PlayerProfile) -> El {
    let c = columns_of(room, w, &p.lane, p.habits != Habits::Closed);
    let only = if s.player_filter.0 == p.name { s.player_filter.1 } else { 0 };
    let shown: Vec<&LastGame> = p.last_games.iter().filter(|g| only == 0 || g.champion == only).collect();
    let mut head = line(w).h(18.0).child(row().w(c.name).child(title("Last games")));
    if c.kit { head = head.child(el().w(KIT)) }
    head = head.child(el().w(bag(&c)));
    for (n, wide) in &c.numbers { let t = title(*n); head = head.child(right(*wide, if *n == "Wards" { t.help("Control wards bought") } else { t })) }
    let head = head.child(row().children(["K", "D", "A"].map(|k| middle(c.k, title(k))))).child(el().w(WON));
    let none = shown.is_empty().then(|| label(if only > 0 { format!("No recent {} games", st.champion(only)) } else { "No games to show".into() }, 14.0, 400.0, dim()));
    col().w(w).gap(2.0).child(head.mb(4.0)).children(shown.into_iter().map(|g| game_row(s, st, w, &c, &p.lane, g)).collect::<Vec<_>>()).children(none)
}

/// The rune and the two spells, and the word at the end.
const KIT: f32 = 86.0;
const WON: f32 = 38.0;
fn bag(c: &Columns) -> f32 { 6.0 * c.item + 5.0 * 4.0 }
fn line(w: f32) -> El { row().w(w).pr(10.0).items_center().justify_between() }

fn game_row(s: &State, st: &Statics, w: f32, c: &Columns, lane: &str, g: &LastGame) -> El {
    let hue = if g.won { good() } else { bad() };
    let when = [Some(&g.queue_label).filter(|q| *q != "Solo"), Some(&g.age), Some(&g.duration).filter(|_| c.kit)].into_iter().flatten().cloned().collect::<Vec<_>>().join(", ");
    let small = |path: Option<String>, name: &str| icon(s, path, name, 26.0, 7.0);
    let mut e = line(w).h(48.0).radius(PRESS).hover_fill(card()).radial_gradient([0.0, 0.5], [190.0, 46.0], [(0.0, hue.alpha(0.13)), (1.0, hue.alpha(0.0))])
        .child(row().w(c.name).pl(10.0).gap(11.0).items_center().child(bare(s, g.champion, 34.0)).child(col().grow(1.0).min_w(0.0).gap(0.0).child(label(st.champion(g.champion), 15.0, 600.0, ink()).max_lines(1)).child(label(when, 12.5, 400.0, dim()).max_lines(1))));
    if c.kit {
        let spell = |id: i64| small(st.spell_icon(id), st.spells.get(&id).map_or("", |x| &x.0));
        e = e.child(row().w(KIT).gap(4.0).child(small(st.rune_icon(g.keystone), "")).child(spell(g.spells[0])).child(spell(g.spells[1])));
    }
    e = e.child(row().w(bag(c)).gap(4.0).children(g.items.iter().map(|&i| if i > 0 { icon(s, Some(st.item_icon(i)), st.item(i), c.item, 7.0) } else { el().size(c.item, c.item).radius(7.0).fill(Color::WHITE.alpha(0.05)) }).collect::<Vec<_>>()));
    for (n, wide) in &c.numbers {
        let (words, hue) = match *n {
            "Dmg/min" => (format!("{:.0}", g.damage_per_min), ink()),
            "Gold/min" => (format!("{:.0}", g.gold_per_min), ink()),
            "Vision" => (format!("{:.0}", g.vision), ink()),
            "Wards" => (g.pinks.to_string(), ink()),
            _ => (format!("{:.1}", g.cs_min), farm::farming(g.champion, lane, g.cs_min).map_or(ink(), |f| farmed(f.0))),
        };
        e = e.child(right(*wide, label(words, 15.0, 500.0, hue)));
    }
    e.child(row().children([0, 1, 2].map(|i| middle(c.k, label(g.score[i].to_string(), 15.0, 600.0, if i == 1 { dim() } else { ink() })))))
        .child(right(WON, label(if g.won { "Won" } else { "Lost" }, 15.0, 600.0, hue)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every window there is: the sliders fit beside the champion, and a game's columns in its row.
    #[test]
    fn everything_fits_at_every_width() {
        for w in (420..3840).step_by(10) { for h in [720.0, 1040.0, 1400.0] {
            let room = Room::of(w as f32, h);
            let width = w as f32 / room.zoom(w as f32, h);
            let z = Style::new(width);
            if w >= 640 { assert!(z.all() < width * 0.62, "{w}: {}", z.all()) }
            let inner = (width - if room == Room::Small { 32.0 } else { 56.0 }).min(1560.0);
            let table = if room == Room::Full { inner - (inner * 0.22).clamp(250.0, 335.0) - 36.0 } else { inner };
            let c = columns_of(room, table, "mid", true);
            let cells = c.name + if c.kit { KIT } else { 0.0 } + bag(&c) + c.numbers.iter().map(|n| n.1).sum::<f32>() + 3.0 * c.k + WON + 10.0;
            if w >= 640 { assert!(cells + 20.0 < table, "{w} x {h}: {cells} in {table}") }
        } }
    }
}
