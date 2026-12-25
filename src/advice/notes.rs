//! One or two short sentences for a matchup, made from both champions' cards before the game (F8).
//! They say what the two cue drawings can't: what to do with your own abilities against this one.

use crate::cards::{Act, Cue, Scene, card};

/// The ability that takes them somewhere. After it they can't get out of the way.
fn moves(c: &Cue) -> bool { c.key != 'R' && c.key != 'P' && (c.scene == Scene::Rush || c.scene == Scene::Ghost && (c.when.ends_with("is out") || c.when.ends_with("comes out"))) }

fn misses(c: &Cue) -> bool { c.act == Act::In && c.when.ends_with("misses") }

/// What to do about them, from their own card.
fn answer(them: &str, c: &Cue) -> String {
    let k = c.key;
    // "E is over" after the name reads "Jax's E is over"; "Bar full" needs turning round.
    let state = match c.when { "Bar full" => "bar is full".into(), "Half bar" => "bar is half full".into(), w if k == 'P' && w.starts_with("P ") => format!("passive {}", &w[2..]), w => w.to_string() };
    match c.act {
        Act::In if misses(c) => format!("Dodge {them}'s {k}, then go in."),
        Act::In if c.when.ends_with("is used") => format!("Go in after {them} uses {k}."),
        Act::In => format!("Go in once {them}'s {state}."),
        Act::Out if matches!(c.scene, Scene::Stack(_)) => format!("Back off at {}.", c.when),
        Act::Out if c.when.ends_with("shields") => format!("Wait out {them}'s {k} shield."),
        Act::Out if c.when.ends_with("spirit") => format!("Get away when {them} dies."),
        Act::Out => format!("Stay back while {them}'s {state}."),
    }
}

/// `None` without a card for either; every champion has one today.
pub fn note(me: i64, enemy: i64, name: &str) -> Option<String> {
    let (mine, theirs) = (card(me), card(enemy));
    let first = theirs.iter().find(|c| c.act == Act::In).or(theirs.first())?;
    let hold = mine.iter().find(|c| c.stops && c.key != 'R');
    let mut say = vec![];
    match (hold, theirs.iter().find(|c| moves(c))) {
        (Some(h), Some(m)) => say.push(format!("Keep your {} until {name} uses {}.", h.key, m.key)),
        _ => say.push(answer(name, first)),
    }
    // Something you can throw again in a few seconds isn't worth a warning.
    if let Some(c) = mine.iter().find(|c| misses(c) && c.key != 'R' && c.back >= 8) { say.push(format!("If your {} misses, back off.", c.key)) }
    Some(say.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [(i64, &str); 7] = [(103, "Ahri"), (122, "Darius"), (238, "Zed"), (24, "Jax"), (30, "Karthus"), (157, "Yasuo"), (68, "Rumble")];

    fn into(me: &str, enemy: &str) -> String {
        let id = |n: &str| NAMES.iter().find(|x| x.1 == n).unwrap().0;
        note(id(me), id(enemy), enemy).unwrap()
    }

    #[test]
    fn it_uses_both_kits() {
        assert_eq!(into("Ahri", "Zed"), "Keep your E until Zed uses W. If your E misses, back off.");
        assert_eq!(into("Ahri", "Darius"), "Dodge Darius's E, then go in. If your E misses, back off.");
        assert_eq!(into("Zed", "Ahri"), "Dodge Ahri's E, then go in.");
        assert_eq!(into("Zed", "Jax"), "Go in once Jax's E is over.");
        assert_eq!(into("Zed", "Karthus"), "Get away when Karthus dies.");
        assert_eq!(into("Zed", "Rumble"), "Go in once Rumble's bar is full.");
    }

    /// Every pair, with the names from the cards themselves.
    #[test]
    fn every_pair_gets_a_short_note() {
        let all: Vec<(i64, &str)> = include_str!("cards.txt").lines().filter(|l| l.starts_with(|c: char| c.is_ascii_digit()))
            .map(|l| { let (id, rest) = l.split_once(' ').unwrap(); (id.parse().unwrap(), rest.split(" | ").next().unwrap()) }).collect();
        let mut seen = std::collections::HashSet::new();
        for (me, _) in &all { for (enemy, name) in all.iter().filter(|e| e.0 != *me) {
            let n = note(*me, *enemy, name).unwrap();
            assert!(n.chars().count() <= 90 && n.ends_with('.') && !n.contains("  "), "{n}");
            seen.insert(n);
        } }
        std::fs::create_dir_all("target/x").unwrap();
        let mut list: Vec<_> = seen.into_iter().collect();
        list.sort();
        std::fs::write("target/x/notes.txt", list.join("\n")).unwrap();
    }
}
