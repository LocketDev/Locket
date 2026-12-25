//! One card per champion: what to watch for in lane and what you can do about it, decided before
//! the game (F8, F16). The cards are in `cards.txt`, so that a person can check them.

use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act { /** Your chance. */ In, /** Back off. */ Out }

/// The little drawing that explains a cue. `Stack` is how many marks, `Bar` how full in percent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scene { Hook, Stack(u8), Rush, Ghost, Back, Stance, Up, Bar(u8) }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    /// P, Q, W, E or R.
    pub key: char,
    /// "E misses"
    pub when: &'static str,
    pub act: Act,
    pub scene: Scene,
    /// One more sentence, or empty.
    pub why: &'static str,
    /// The ability's image file at Riot.
    pub icon: &'static str,
    /// Seconds until it can be used again at its first rank; 0 when that says nothing.
    pub back: u16,
    /// It stuns, roots or drags, so it's worth keeping until they've moved.
    pub stops: bool,
}

struct Card { respect: char, cues: Vec<Cue> }

fn scene(text: &str) -> Option<Scene> {
    let (kind, n) = text.split_once(' ').unwrap_or((text, "0"));
    let n = n.parse().ok()?;
    Some(match kind { "hook" => Scene::Hook, "stack" => Scene::Stack(n), "rush" => Scene::Rush, "ghost" => Scene::Ghost, "back" => Scene::Back, "stance" => Scene::Stance, "up" => Scene::Up, "bar" => Scene::Bar(n), _ => return None })
}

fn cue(line: &'static str) -> Option<Cue> {
    let mut p = line.split('|').map(str::trim);
    let key = p.next()?.chars().next()?;
    let when = p.next()?;
    let act = match p.next()? { "in" => Act::In, "out" => Act::Out, _ => return None };
    Some(Cue { key, when, act, scene: scene(p.next()?)?, why: p.next()?, icon: p.next()?, back: p.next()?.parse().ok()?, stops: p.next() == Some("stops") })
}

fn read(text: &'static str) -> HashMap<i64, Card> {
    let mut all = HashMap::new();
    let mut last = 0;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if line.starts_with(|c: char| c.is_ascii_digit()) {
            last = line.split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
            all.insert(last, Card { respect: line.rsplit('|').next().and_then(|r| r.trim().chars().next()).unwrap_or(' '), cues: vec![] });
        } else if let (Some(card), Some(cue)) = (all.get_mut(&last), cue(line)) { card.cues.push(cue) }
    }
    all
}

fn all() -> &'static HashMap<i64, Card> {
    static ALL: OnceLock<HashMap<i64, Card>> = OnceLock::new();
    ALL.get_or_init(|| read(include_str!("cards.txt")))
}

/// Up to two cues for the lane against this champion; none when it has no card.
pub fn card(champion: i64) -> &'static [Cue] { all().get(&champion).map_or(&[], |c| &c.cues) }

/// The one ability to respect in a team fight.
pub fn respect(champion: i64) -> Option<char> { all().get(&champion).map(|c| c.respect).filter(|c| "QWER".contains(*c)) }

/// Where Riot keeps the icon of an ability that's on a card.
pub fn icon(version: &str, champion: i64, key: char) -> Option<String> {
    let file = card(champion).iter().find(|c| c.key == key)?.icon;
    Some(format!("cdn/{version}/img/{}/{file}", if key == 'P' { "passive" } else { "spell" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cards are written by hand, so a typing mistake must fail here and not silently drop a cue.
    #[test]
    fn every_card_reads_and_fits_the_panel() {
        let (mut champions, mut cues, mut names) = (0, 0, std::collections::HashSet::new());
        for (n, line) in include_str!("cards.txt").lines().enumerate().filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
            if line.starts_with(|c: char| c.is_ascii_digit()) {
                champions += 1;
                assert!(names.insert(line.split(' ').next()), "line {}: twice: {line}", n + 1);
                continue;
            }
            cues += 1;
            let c = cue(line).unwrap_or_else(|| panic!("line {}: {line}", n + 1));
            assert!("PQWER".contains(c.key) && c.icon.ends_with(".png"), "line {}: {line}", n + 1);
            assert!(!c.when.is_empty() && c.when.chars().count() <= 14, "line {}: too long for the panel: {}", n + 1, c.when);
            assert!(c.why.chars().count() <= 60, "line {}: too long: {}", n + 1, c.why);
        }
        assert_eq!((all().len(), all().values().map(|c| c.cues.len()).sum::<usize>()), (champions, cues));
        assert!(all().values().all(|c| c.cues.len() <= 2 && "QWER".contains(c.respect)));
    }

    #[test]
    fn darius_shows_his_hook_and_his_bleeds() {
        let c = card(122);
        assert_eq!((c[0].when, c[0].act, c[0].scene), ("E misses", Act::In, Scene::Hook));
        assert_eq!((c[1].when, c[1].act, c[1].scene), ("3 bleeds", Act::Out, Scene::Stack(3)));
        assert_eq!(icon("16.24.1", 122, 'E').unwrap(), "cdn/16.24.1/img/spell/DariusAxeGrabCone.png");
        assert_eq!((c[0].back, c[1].back), (26, 0));
        assert!(icon("16.24.1", 122, 'P').unwrap().contains("/passive/"));
        assert!(card(-1).is_empty() && respect(-1).is_none());
    }
}
