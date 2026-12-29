//! Short combos per champion: the keys to press once you're in range.
//! The combos are in `combos.txt`, so that a person can check them; each line is one champion.

use std::collections::HashMap;
use std::sync::OnceLock;

pub struct Combo { pub name: &'static str, /** The keys in order: QWER, A to attack, F to flash. */ pub steps: Vec<char>, pub why: &'static str }

const NAMES: [&str; 7] = ["Trade", "Poke", "Quick", "Gank", "Engage", "Protect", "All in"];

fn combo(text: &'static str) -> Option<Combo> {
    let p: Vec<&str> = text.split('>').map(str::trim).collect();
    let &[name, keys, why] = p.as_slice() else { return None };
    if !NAMES.contains(&name) { return None }
    let steps: Vec<char> = keys.split_whitespace().map(|s| { let mut c = s.chars(); match (c.next(), c.next()) { (Some(k), None) if "QWERAF".contains(k) => Some(k), _ => None } }).collect::<Option<_>>()?;
    let words = why.split_whitespace().count();
    if !(2..=7).contains(&steps.len()) || !(2..=7).contains(&words) || why.chars().any(|c| matches!(c, '|' | '>' | '.')) { return None }
    Some(Combo { name, steps, why })
}

fn row(line: &'static str) -> Option<(i64, &'static str, Vec<Combo>)> {
    let p: Vec<&str> = line.split('|').map(str::trim).collect();
    let (&head, rest) = p.split_first()?;
    let (id, name) = head.split_once(' ')?;
    let id: i64 = id.parse().ok()?;
    let name = name.trim();
    if name.is_empty() || !(1..=2).contains(&rest.len()) { return None }
    let combos = rest.iter().map(|c| combo(*c)).collect::<Option<Vec<_>>>()?;
    Some((id, name, combos))
}

fn read(text: &'static str) -> HashMap<i64, Vec<Combo>> {
    let mut all = HashMap::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some((id, _, combos)) = row(line) { all.insert(id, combos); }
    }
    all
}

fn all() -> &'static HashMap<i64, Vec<Combo>> {
    static ALL: OnceLock<HashMap<i64, Vec<Combo>>> = OnceLock::new();
    ALL.get_or_init(|| read(include_str!("combos.txt")))
}

/// The combos for a champion, the short one first. Empty when it isn't known.
pub fn of(champion: i64) -> &'static [Combo] { all().get(&champion).map_or(&[][..], |c| c.as_slice()) }

#[cfg(test)]
mod tests {
    use super::*;

    fn card_list() -> Vec<(i64, &'static str)> {
        include_str!("cards.txt").lines().filter_map(|l| {
            let (id, name) = l.trim().split_once(' ')?;
            if !id.starts_with(|c: char| c.is_ascii_digit()) { return None }
            Some((id.parse().ok()?, name.split('|').next()?.trim()))
        }).collect()
    }

    /// Combos are written by hand, so a typing mistake must fail here with its line.
    #[test]
    fn every_combo_reads() {
        let (mut ids, mut lines) = (std::collections::HashSet::new(), vec![]);
        for (n, line) in include_str!("combos.txt").lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') { continue }
            let (id, name, combos) = row(line).unwrap_or_else(|| panic!("line {}: {line}", n + 1));
            assert!(ids.insert(id), "line {}: twice: {line}", n + 1);
            assert!((1..=2).contains(&combos.len()), "line {}: {line}", n + 1);
            for c in &combos {
                assert!(NAMES.contains(&c.name), "line {}: {line}", n + 1);
                assert!((2..=7).contains(&c.steps.len()) && c.steps.iter().all(|k| "QWERAF".contains(*k)), "line {}: {line}", n + 1);
                let words = c.why.split_whitespace().count();
                assert!((2..=7).contains(&words) && !c.why.contains('.'), "line {}: {line}", n + 1);
                assert!(!matches!(c.name, "Trade" | "Poke") || !c.steps.contains(&'R'), "line {}: an ultimate in a small trade: {line}", n + 1);
            }
            lines.push((id, name));
        }
        assert_eq!(lines, card_list());
        assert_eq!(all().len(), lines.len());
    }

    #[test]
    fn unknown_champions_have_no_combo() {
        assert!(of(-1).is_empty());
        assert!(of(0).is_empty());
        assert!(of(999_999).is_empty());
        assert_eq!(of(103).len(), 2);
        assert_eq!(of(103)[0].name, "Trade");
    }
}
