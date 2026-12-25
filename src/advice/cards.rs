//! One card per champion: the abilities to watch for in lane, and the one to respect in fights.
//! The cards are in `cards.txt`, so that a person can check them; the design pages use the rest of each line.

use std::collections::HashMap;
use std::sync::OnceLock;

struct Card { respect: char, /** Ability and its image file at Riot. */ icons: Vec<(char, &'static str)> }

fn cue(line: &'static str) -> Option<(char, &'static str)> {
    let p: Vec<&str> = line.split('|').map(str::trim).collect();
    let &[key, _, "in" | "out", _, _, icon, back, ..] = p.as_slice() else { return None };
    back.parse::<u16>().ok()?;
    Some((key.chars().next()?, icon))
}

fn read(text: &'static str) -> HashMap<i64, Card> {
    let mut all = HashMap::new();
    let mut last = 0;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if line.starts_with(|c: char| c.is_ascii_digit()) {
            last = line.split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
            all.insert(last, Card { respect: line.rsplit('|').next().and_then(|r| r.trim().chars().next()).unwrap_or(' '), icons: vec![] });
        } else if let (Some(card), Some(cue)) = (all.get_mut(&last), cue(line)) { card.icons.push(cue) }
    }
    all
}

fn all() -> &'static HashMap<i64, Card> {
    static ALL: OnceLock<HashMap<i64, Card>> = OnceLock::new();
    ALL.get_or_init(|| read(include_str!("cards.txt")))
}

/// The one ability to respect in a team fight.
pub fn respect(champion: i64) -> Option<char> { all().get(&champion).map(|c| c.respect).filter(|c| "QWER".contains(*c)) }

/// Where Riot keeps the icon of an ability that's on a card.
pub fn icon(version: &str, champion: i64, key: char) -> Option<String> {
    let file = all().get(&champion)?.icons.iter().find(|c| c.0 == key)?.1;
    Some(format!("cdn/{version}/img/{}/{file}", if key == 'P' { "passive" } else { "spell" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cards are written by hand, so a typing mistake must fail here and not silently drop a cue.
    #[test]
    fn every_card_reads() {
        let (mut champions, mut cues, mut names) = (0, 0, std::collections::HashSet::new());
        for (n, line) in include_str!("cards.txt").lines().enumerate().filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
            if line.starts_with(|c: char| c.is_ascii_digit()) {
                champions += 1;
                assert!(names.insert(line.split(' ').next()), "line {}: twice: {line}", n + 1);
                continue;
            }
            cues += 1;
            let c = cue(line).unwrap_or_else(|| panic!("line {}: {line}", n + 1));
            assert!("PQWER".contains(c.0) && c.1.ends_with(".png"), "line {}: {line}", n + 1);
        }
        assert_eq!((all().len(), all().values().map(|c| c.icons.len()).sum::<usize>()), (champions, cues));
        assert!(all().values().all(|c| "QWER".contains(c.respect)));
    }

    #[test]
    fn darius_has_his_hook_and_his_bleeds() {
        assert_eq!(icon("16.24.1", 122, 'E').unwrap(), "cdn/16.24.1/img/spell/DariusAxeGrabCone.png");
        assert!(icon("16.24.1", 122, 'P').unwrap().contains("/passive/"));
        assert!(icon("16.24.1", -1, 'Q').is_none() && respect(-1).is_none());
    }
}
