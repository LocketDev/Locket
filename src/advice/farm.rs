//! How a finished game compares: your minions with the best players of the same champion, your first item with your usual.

use crate::draft;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark { Good, Fair, Bad }

/// Champion → minions and gold a minute, games, and 1 when it's farmed differently from lane to lane (`tools/farm.js`).
type Farm = HashMap<i64, (f64, f64, i64, i64)>;

fn all() -> &'static Farm {
    static ALL: OnceLock<Farm> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("../../assets/farm.json")).unwrap_or_default())
}

/// What the best players get. That number is for all lanes together, so it only counts where the champion is really played.
fn best(champion: i64, lane: &str) -> Option<f64> {
    let &(cs, _, _, mixed) = all().get(&champion)?;
    let here = draft::played_in(champion, draft::lane(lane).filter(|_| lane != "support")?);
    (cs >= 4.0 && here >= if mixed == 1 { 0.8 } else { 0.5 }).then_some(cs)
}

/// How good your farming was, and what the best players get.
pub fn farming(champion: i64, lane: &str, cs: f64) -> Option<(Mark, f64)> {
    let best = best(champion, lane)?;
    Some((if cs >= best * 0.85 { Mark::Good } else if cs < best * 0.7 { Mark::Bad } else { Mark::Fair }, best))
}

/// Your first item, a minute sooner or later than usual. Both in seconds.
pub fn pace(at: i64, usual: i64) -> Mark { if at <= usual - 60 { Mark::Good } else if at >= usual + 60 { Mark::Bad } else { Mark::Fair } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn farming_is_judged_by_the_best_players_where_that_is_fair() {
        assert!(all().len() > 170);
        let best = farming(103, "mid", 0.0).unwrap().1;
        assert_eq!([1.0, 0.8, 0.6].map(|x| farming(103, "mid", best * x).unwrap().0), [Mark::Good, Mark::Fair, Mark::Bad]);
        for (champion, lane) in [(103, "support"), (103, "jungle"), (16, "support"), (103, ""), (0, "mid")] { assert_eq!(farming(champion, lane, 6.0), None, "{champion} {lane}") }
        assert_eq!([540, 570, 660].map(|t| pace(t, 600)), [Mark::Good, Mark::Fair, Mark::Bad]);
    }
}
