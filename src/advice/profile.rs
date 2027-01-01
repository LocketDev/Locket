//! A player's profile, worked out from their recent games. Pure rules and tables: no network, no window.
//! Everything here is read in memory from the local League client and never written to disk.

/// One finished game as the client lists it, before filtering. Only what the profile shows is kept.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawGame {
    pub id: i64,
    /** Their place among the ten, from 0. */
    pub me: usize,
    pub champion: i64,
    pub won: bool,
    /** Seconds; remakes under five minutes don't count. */
    pub seconds: f64,
    /** Riot's queue id; 0 and custom games don't count. */
    pub queue: i64,
    pub game_mode: String,
    /** Kills, deaths, assists. */
    pub score: [i64; 3],
    /** Minions and jungle monsters killed. */
    pub cs: f64,
    pub control_wards: i64,
    /** Damage to champions. */
    pub damage: i64,
    pub gold: i64,
    pub vision: f64,
    pub items: [i64; 6],
    pub spells: [i64; 2],
    pub keystone: i64,
    /** Seconds since the game ended. */
    pub age: u64,
}

/// Whether a game counts toward a player's profile at all: not a custom game, not against bots, not a remake.
pub fn counts(g: &RawGame) -> bool {
    // Coop vs AI and tutorials: the queue ids and modes Riot uses for bot games.
    if g.queue == 0 || matches!(g.queue, 32 | 33 | 52 | 830..=890 | 930..=932) { return false }
    if matches!(g.game_mode.as_str(), "CUSTOM_GAME" | "PRACTICETOOL" | "COOP_VS_AI" | "TUTORIAL") { return false }
    g.seconds >= 300.0
}

/// Swiftplay games are listed in Last games but don't enter averages.
pub fn swiftplay(g: &RawGame) -> bool { g.game_mode == "SWIFTPLAY" || matches!(g.queue, 480 | 490) }

/// Played on Summoner's Rift, where there are lanes.
pub fn on_rift(g: &RawGame) -> bool { counts(g) && (g.game_mode == "CLASSIC" || swiftplay(g)) }

/// A game as it stands on the profile's Last games list.
#[derive(Clone, Debug, PartialEq)]
pub struct LastGame {
    pub champion: i64,
    pub won: bool,
    pub queue_label: String,
    /** "42 min ago", "Yesterday", "2 days ago". */
    pub age: String,
    /** "29 min". */
    pub duration: String,
    pub cs_min: f64,
    pub score: [i64; 3],
    pub damage_per_min: f64,
    pub gold_per_min: f64,
    pub vision: f64,
    pub pinks: i64,
    pub spells: [i64; 2],
    pub keystone: i64,
    pub items: [i64; 6],
}

/// Riot's queue id as a short label.
pub fn queue_label(queue: i64, mode: &str) -> String {
    match (queue, mode) {
        (420, _) => "Solo".into(),
        (440, _) => "Flex".into(),
        (450, _) => "ARAM".into(),
        (400, _) => "Normal".into(),
        (430, _) => "Normal".into(),
        (480, _) | (490, _) => "Swiftplay".into(),
        (_, "CHERRY") => "Arena".into(),
        (_, "ARAM") => "ARAM".into(),
        (_, "SWIFTPLAY") => "Swiftplay".into(),
        _ => "Normal".into(),
    }
}

/// How long ago a game ended, in the few words the list has room for.
pub fn age_words(seconds: u64) -> String {
    let min = seconds / 60;
    if min < 60 { return format!("{min}m ago") }
    let hours = min / 60;
    if hours < 24 { return if hours == 1 { "1h ago".into() } else { format!("{hours}h ago") } }
    let days = hours / 24;
    if days == 1 { return "Yesterday".into() }
    format!("{days}d ago")
}

/// "29 min" for a game's length.
pub fn duration_words(seconds: f64) -> String { format!("{} min", (seconds / 60.0).round() as i64) }

/// The Last games list: newest first, customs, bots and remakes out, Swiftplay in but marked.
pub fn last_games(raw: &[RawGame], limit: usize) -> Vec<LastGame> {
    raw.iter().filter(|g| counts(g)).take(limit).map(|g| LastGame {
        champion: g.champion,
        won: g.won,
        queue_label: queue_label(g.queue, &g.game_mode),
        age: age_words(g.age),
        duration: duration_words(g.seconds),
        cs_min: if g.seconds > 0.0 { g.cs / (g.seconds / 60.0) } else { 0.0 },
        score: g.score,
        damage_per_min: if g.seconds > 0.0 { g.damage as f64 / (g.seconds / 60.0) } else { 0.0 },
        gold_per_min: if g.seconds > 0.0 { g.gold as f64 / (g.seconds / 60.0) } else { 0.0 },
        vision: g.vision,
        pinks: g.control_wards,
        spells: g.spells,
        keystone: g.keystone,
        items: g.items,
    }).collect()
}

/// The games that enter averages: like Last games but without Swiftplay.
fn averaged<'a>(raw: &'a [RawGame]) -> impl Iterator<Item = &'a RawGame> {
    raw.iter().filter(|g| counts(g) && !swiftplay(g))
}

/// A guess at their lane until their games have been looked at, going by Smite and minions; empty for a carry.
pub fn lane_guess(raw: &[RawGame]) -> &'static str {
    const SMITE: i64 = 11;
    let all: Vec<&RawGame> = raw.iter().filter(|g| on_rift(g)).collect();
    let more = |f: &dyn Fn(&RawGame) -> bool| !all.is_empty() && all.iter().filter(|g| f(g)).count() * 2 > all.len();
    if more(&|g| g.spells.contains(&SMITE)) { "jungle" } else if more(&|g| g.cs / (g.seconds / 60.0) < 2.5) { "support" } else { "" }
}

/// A champion they play: games, wins and K/D/A. No games: not played lately.
#[derive(Clone, Debug, PartialEq)]
pub struct Plays {
    pub champion: i64,
    pub games: u32,
    pub wins: u32,
    pub kda: f64,
}

/// The champions they play, the one they're on now first, then by games.
pub fn plays(raw: &[RawGame], now: i64, limit: usize) -> Vec<Plays> {
    let mut all: Vec<Plays> = vec![];
    if now > 0 { all.push(Plays { champion: now, games: 0, wins: 0, kda: 0.0 }) }
    for g in averaged(raw) { if !all.iter().any(|p| p.champion == g.champion) { all.push(Plays { champion: g.champion, games: 0, wins: 0, kda: 0.0 }) } }
    for p in &mut all {
        let on: Vec<&RawGame> = averaged(raw).filter(|g| g.champion == p.champion).collect();
        let sum = |i: usize| on.iter().map(|g| g.score[i]).sum::<i64>() as f64;
        (p.games, p.wins, p.kda) = (on.len() as u32, on.iter().filter(|g| g.won).count() as u32, (sum(0) + sum(2)) / sum(1).max(1.0));
    }
    all.sort_by_key(|p| (p.champion != now, std::cmp::Reverse(p.games)));
    all.truncate(limit);
    all
}

/// A rank as it stands on the profile hero: tier, division, LP, and the record behind it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RankSummary {
    /** "Emerald IV". Empty when unranked. */
    pub name: String,
    pub points: i64,
    pub wins: u32,
    pub losses: u32,
}

impl RankSummary {
    pub fn record_words(&self) -> String {
        // The client often says nobody else ever lost.
        if self.losses == 0 { return String::new() }
        format!("{:.0}% of {}", 100.0 * self.wins as f64 / (self.wins + self.losses) as f64, self.wins + self.losses)
    }
}

/// Whether one tier is a full tier above another, for the past-peak line.
pub fn tier_above(past: &str, now: &str) -> bool {
    const TIERS: [&str; 10] = ["iron", "bronze", "silver", "gold", "platinum", "emerald", "diamond", "master", "grandmaster", "challenger"];
    let at = |name: &str| TIERS.iter().position(|t| name.to_lowercase().starts_with(t));
    match (at(past), at(now)) { (Some(p), Some(n)) => p > n, _ => false }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(champion: i64, won: bool, queue: i64, mode: &str, seconds: f64) -> RawGame {
        RawGame { champion, won, queue, game_mode: mode.into(), seconds, score: [5, 3, 7], cs: 210.0, control_wards: 1, damage: 20000, gold: 12000, vision: 30.0, items: [1; 6], spells: [4, 14], keystone: 8112, age: 3600, ..Default::default() }
    }

    #[test]
    fn customs_bots_and_remades_are_filtered_out() {
        let all = vec![
            game(103, true, 420, "CLASSIC", 1800.0),
            game(103, true, 0, "CUSTOM_GAME", 1800.0),
            game(103, true, 830, "COOP_VS_AI", 1800.0),
            game(103, true, 420, "CLASSIC", 200.0),
            game(103, true, 480, "SWIFTPLAY", 900.0),
            game(103, true, 450, "ARAM", 900.0),
        ];
        assert_eq!(last_games(&all, 10).len(), 3, "custom, bot and remake are out; Solo, Swiftplay and ARAM stay listed");
        assert_eq!(all.iter().filter(|g| on_rift(g)).count(), 2, "ARAM has no lanes");
        assert_eq!(averaged(&all).filter(|g| g.queue == 480).count(), 0, "Swiftplay stays out of averages");
    }

    #[test]
    fn last_games_are_newest_first_with_words() {
        let mut all = vec![game(103, true, 420, "CLASSIC", 1800.0), game(238, false, 440, "CLASSIC", 1500.0)];
        all[0].age = 42 * 60;
        all[1].age = 26 * 3600;
        let list = last_games(&all, 10);
        assert_eq!((list[0].age.as_str(), list[1].age.as_str()), ("42m ago", "Yesterday"));
        assert_eq!((list[0].queue_label.as_str(), list[1].queue_label.as_str()), ("Solo", "Flex"));
        assert_eq!(list[0].duration, "30 min");
        assert!((list[0].cs_min - 7.0).abs() < 0.01 && (list[0].gold_per_min - 400.0).abs() < 0.01 && (list[0].damage_per_min - 20000.0 / 30.0).abs() < 0.01);
    }

    #[test]
    fn the_champion_they_are_on_comes_first_even_if_never_played() {
        let mut all = vec![game(103, true, 420, "CLASSIC", 1800.0)];
        for won in [true, true, false] { all.push(game(157, won, 420, "CLASSIC", 1800.0)); }
        let list = plays(&all, 238, 4);
        assert_eq!(list.iter().map(|p| (p.champion, p.games, p.wins)).collect::<Vec<_>>(), [(238, 0, 0), (157, 3, 2), (103, 1, 1)]);
        assert!((list[1].kda - 4.0).abs() < 0.01, "(5+7)/3");
        assert_eq!(plays(&all, 0, 1)[0].champion, 157, "from Search, by games alone");
    }

    #[test]
    fn smite_and_few_minions_tell_a_lane_before_the_games_are_read() {
        let mut all = vec![game(103, true, 420, "CLASSIC", 1800.0); 3];
        assert_eq!(lane_guess(&all), "");
        for g in &mut all[..2] { g.spells = [4, 11]; }
        assert_eq!(lane_guess(&all), "jungle");
        for g in &mut all { (g.spells, g.cs) = ([4, 3], 30.0); }
        assert_eq!(lane_guess(&all), "support");
        assert_eq!(lane_guess(&[]), "");
    }

    #[test]
    fn a_full_tier_higher_shows_as_past_peak() {
        assert!(tier_above("Diamond II", "Emerald IV") && tier_above("Master", "Diamond I"));
        assert!(!tier_above("Emerald II", "Emerald IV"), "same tier, another division");
        assert!(!tier_above("Gold I", "Emerald IV") && !tier_above("", "Emerald IV"));
    }

    #[test]
    fn a_record_without_losses_is_not_believed() {
        let r = RankSummary { name: "Emerald IV".into(), points: 42, wins: 180, losses: 131 };
        assert_eq!(r.record_words(), "58% of 311");
        assert_eq!(RankSummary { losses: 0, ..r }.record_words(), "");
    }
}
