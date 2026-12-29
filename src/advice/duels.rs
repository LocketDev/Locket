//! What to do about each ability of the enemy laner with your own kit, decided before the game (F8).
//! Worked out in `design/duels.js` first; `duels.txt` holds what every champion can do, and is written by `design/duels-build.js`.

use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone { /** Your ability beats theirs. */ Beat, /** Hold something back. */ Wait, In, Out }

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub tone: Tone,
    /// "Parry it"
    pub head: String,
    /// "Your W stuns them instead"
    pub say: String,
    /// The ability of theirs this is about, and yours to use on it, in order.
    pub theirs: &'static Threat,
    pub yours: Vec<&'static Tool>,
    /// You hit from a distance.
    pub far: bool,
    /// How `play` acts it out: `PLAIN` when nothing of yours helps.
    pub scene: &'static str,
    score: i32,
}

#[derive(Debug, PartialEq)]
pub struct Tool { pub key: char, does: &'static str, pub shape: &'static str, cd: u32, flies: bool }

/// `story` is what happens to it, `what` what it looks like, or how many it stacks.
#[derive(Debug, PartialEq)]
pub struct Threat { pub key: char, pub back: u32, flies: bool, extra: bool, pub story: &'static str, pub what: &'static str, is: Vec<&'static str>, when: &'static str, /** "the 4th shot", and words of its own; empty for most. */ it: &'static str, head: &'static str, line: &'static str }

impl Threat {
    pub fn is(&self, kind: &str) -> bool { self.is.contains(&kind) }
    /// They've just used it: that's a row of its own beside the danger before it.
    fn after(&self) -> bool { !self.head.is_empty() && ["over", "spent", "barin"].contains(&self.story) }
}

struct Kit { far: bool, casts: bool, tools: Vec<Tool>, threats: Vec<Threat> }

fn read(line: &'static str) -> Option<(i64, Kit)> {
    let mut p = line.split('|');
    let id = p.next()?.split(' ').next()?.parse().ok()?;
    let how = p.next()?;
    let tools = p.next()?.split(';').filter(|t| !t.is_empty()).map(|t| {
        let mut w = t.split(' ');
        Some(Tool { key: w.next()?.chars().next()?, does: w.next()?, shape: w.next()?, cd: w.next()?.parse().ok()?, flies: w.next()? == "1" })
    }).collect::<Option<_>>()?;
    let threats = p.next()?.split(';').map(|t| {
        let mut w = t.splitn(8, ' ');
        let (key, back, flies, extra) = (w.next()?.chars().next()?, w.next()?.parse().ok()?, w.next()? == "1", w.next()? == "1");
        let (story, what, is, mut say) = (w.next()?, w.next()?, w.next()?.split('+').collect(), w.next()?.split('>'));
        let mut next = || say.next().unwrap_or("");
        Some(Threat { key, back, flies, extra, story, what, is, when: next(), it: next(), head: next(), line: next() })
    }).collect::<Option<_>>()?;
    Some((id, Kit { far: how.starts_with("far"), casts: how.ends_with("casts"), tools, threats }))
}

fn kit(champion: i64) -> Option<&'static Kit> {
    static ALL: OnceLock<HashMap<i64, Kit>> = OnceLock::new();
    ALL.get_or_init(|| include_str!("duels.txt").lines().filter_map(read).collect()).get(&champion)
}

/// Nobody says "your P".
fn spell(say: &str) -> String {
    use std::borrow::Cow;
    let mut last = "";
    let words: Vec<Cow<str>> = say.split(' ').map(|w| {
        let passive = w.trim_end_matches(',') == "P" && ["", "your", "Your", "their", "Their", "No"].contains(&last);
        let out = if passive { Cow::Owned(w.replace('P', if last.is_empty() { "Passive" } else { "passive" })) } else { Cow::Borrowed(w) };
        last = w;
        out
    }).collect();
    words.join(" ")
}

/// The answers to one ability, collected with the best not yet first.
struct Found { theirs: &'static Threat, far: bool, cc: bool, big: bool, all: Vec<Answer> }

impl Found {
    fn add(&mut self, scene: &'static str, score: i32, tone: Tone, head: impl Into<String>, say: impl AsRef<str>, yours: &[&'static Tool]) {
        let score = score + if self.cc { 4 } else { 0 };
        let score = if self.big { score.max(80) + 4 } else { score };
        self.all.push(Answer { tone, head: head.into(), say: spell(say.as_ref()), theirs: self.theirs, yours: yours.to_vec(), far: self.far, scene, score });
    }
}

fn options(me: &'static Kit, enemy: i64, foe: &Kit, t: &'static Threat) -> Vec<Answer> {
    use Tone::*;
    let is = |w: &str| t.is(w);
    let (cc, k, only) = (is("cc"), t.key, t.key == 'R' && t.it.is_empty());
    let it = if t.it.is_empty() { format!("their {k}") } else { t.it.to_string() };
    let soon = |x: &Tool| x.cd * 10 <= t.back * 22;
    // No long cooldown for a small poke.
    let worth = |x: &Tool| (x.key != 'R' || only) && (cc || only || t.back == 0 || soon(x));
    let own = |uses: &[&str]| -> Vec<&'static Tool> { uses.iter().flat_map(|u| me.tools.iter().filter(move |x| x.does == *u)).collect() };
    let one = |uses: &[&str]| own(uses).into_iter().find(|x| worth(x));
    let basic = |uses: &[&str]| own(uses).into_iter().find(|x| x.key != 'R');
    let (poke, aim) = (basic(&["poke"]), basic(&["catch", "grab"]));
    let any = aim.or_else(|| own(&["catch", "grab"]).first().copied());
    let mut f = Found { theirs: t, far: me.far, cc, big: is("key"), all: vec![] };

    let defend = |f: &mut Found| {
        if let Some(x) = one(&["shield"]) { f.add("shield", 88, Beat, "Shield it", format!("Your {} soaks up {it}", x.key), &[x]) }
        if let Some(x) = one(&["wall"]).filter(|_| !is("dash") && t.flies) { f.add("wall", 87, Beat, "Block it", format!("Your {} stops {it}", x.key), &[x]) }
        if let Some(x) = one(&["parry"]) { f.add("parry", 86, Beat, "Parry it", if cc { format!("Your {} stuns them instead", x.key) } else { format!("T{} does nothing", &it[1..]) }, &[x]) }
        if let Some(x) = one(&["hop"]) { f.add("hop", 84, Beat, "Dodge it", format!("Your {} avoids {it}", x.key), &[x]) }
        if let Some(x) = one(&["free"]).filter(|_| cc) { f.add("free", 80, Beat, "Shrug it off", format!("Your {} ignores {it}", x.key), &[x]) }
        if let Some(x) = one(&["brace"]).filter(|_| !cc && !is("dash")) { f.add("brace", 78, Beat, "Brace for it", format!("Your {} blocks {it}", x.key), &[x]) }
    };
    let hit = |f: &mut Found| {
        if let Some(x) = one(&["wall"]).filter(|_| t.flies) { f.add("wall", 87, Beat, "Block it", format!("Your {} stops {it}", x.key), &[x]) }
        if let Some(x) = one(&["parry"]) { f.add("parry", 86, Beat, "Parry it", if cc { format!("Your {} stuns them instead", x.key) } else { format!("Your {} stops {it}", x.key) }, &[x]) }
        if let Some(x) = one(&["hop"]) { f.add("hop", 84, Beat, "Dodge it", format!("Your {} avoids {it}", x.key), &[x]) }
        if let Some(x) = one(&["dodge"]) { f.add(if foe.far { "brace" } else { "miss" }, 82, Beat, "Make it miss", format!("Your {} dodges {it}", x.key), &[x]) }
        if let Some(x) = one(&["brace"]) { f.add("brace", 78, Beat, "Brace for it", format!("Your {} blocks {it}", x.key), &[x]) }
    };
    let slowed = |f: &mut Found| if let Some(x) = one(&["push", "grab", "catch", "slow"]).filter(|_| !foe.far) { f.add("holdoff", 62, Beat, "Hold them off", format!("Your {}, then step out", x.key), &[x]) };
    let kite = |f: &mut Found, say: String| if me.far && !foe.far { f.add("range", 58, In, "Hit from range", say, &[]) };

    if is("channel") {
        let mut all = own(&["stop", "push", "grab", "catch"]);
        all.sort_by_key(|x| x.key == 'R');
        if let Some(x) = all.first() { f.add("cancel", 90, Beat, "Cancel it", if t.it.is_empty() { format!("Your {} ends their {k}", x.key) } else { format!("Save your {} for {it}", x.key) }, &[x]) }
    }
    if is("shot") || is("channel") && !t.extra && t.it.is_empty() {
        defend(&mut f);
        if !is("aimed") {
            if let Some(x) = one(&["dash"]) { f.add("dash", 66, Beat, "Dash aside", format!("Save your {} for {it}", x.key), &[x]) }
            if let Some(x) = aim.filter(|x| x.key != 'P' && t.back >= 8 && soon(x)) { f.add("after", 56, In, format!("Sidestep, then {}", x.key), format!("T{} is gone for {}s", &it[1..], t.back), &[x]) }
        }
    }
    if is("dash") {
        if cc { defend(&mut f) }
        let stops = !is("blink") && !is("unstoppable");
        if let Some(x) = one(&["field"]).filter(|_| stops) { f.add("field", 85, Beat, "Stop the dash", format!("They can't {k} into your {}", x.key), &[x]) }
        if let Some(x) = one(&["stop"]).filter(|_| stops && !is("fast")) { f.add("stop", 84, Beat, "Stop the dash", format!("Your {} as they {k}", x.key), &[x]) }
        if let Some(x) = one(&["push"]).filter(|_| !is("unstoppable")) { f.add("push", 76, Beat, "Throw them off", format!("Your {} once they land", x.key), &[x]) }
        if let Some(x) = one(&["grab", "catch"]) { f.add("land", 70, Beat, "Catch the landing", format!("Your {} right after their {k}", x.key), &[x]) }
        if let Some(x) = one(&["dash"]).filter(|_| me.far) { f.add("retreat", 64, Beat, "Dash out, hit back", format!("Your {} after their {k}", x.key), &[x]) }
    }
    if is("hit") { hit(&mut f) }
    if let Some(x) = one(&["dash"]).filter(|_| is("leave")) { f.add("out", 66, Beat, "Dash out in time", format!("Save your {} for {it}", x.key), &[x]) }
    if is("reach") {
        if let Some(x) = one(&["push", "grab", "catch", "slow"]).filter(|_| !foe.far) { f.add("holdoff", 62, Beat, "Hold them off", format!("Save your {} for {it}", x.key), &[x]) }
        kite(&mut f, format!("Keep away from {it}"));
    }
    if let Some(x) = aim.filter(|_| is("firststun")) { f.add("pop", 80, Wait, format!("Land your {} twice", x.key), "Their P shrugs off the first", &[x, x]) }
    if let Some(x) = any.filter(|_| is("away")) { f.add("keep", 75, Wait, format!("Hold your {}", x.key), format!("Until their {k} is used"), &[x]) }
    if is("buff") {
        if let Some(x) = one(&["dodge"]) { f.add("miss", 82, Beat, "Make them miss", format!("Your {} dodges the hits", x.key), &[x]) }
        if let Some(x) = one(&["parry"]) { f.add("miss", 80, Beat, "Parry the hit", format!("Your {} into their {k}", x.key), &[x]) }
        slowed(&mut f);
        kite(&mut f, format!("While their {k} is up"));
    }
    if is("big") {
        if !is("unstoppable") { slowed(&mut f) }
        kite(&mut f, if t.when.starts_with(k) { format!("Stay out of reach in their {k}") } else { "Stay out of reach until it ends".into() });
    }
    if is("around") { kite(&mut f, format!("Stay out of their {k}")) }
    if is("stacks") {
        kite(&mut f, if !t.it.is_empty() { format!("Keep away from {it}") } else { format!("Don't let them stack {}", t.when.split_once(' ').filter(|w| w.0.bytes().all(|b| b.is_ascii_digit())).map_or(t.when, |w| w.1)) });
        if t.head.is_empty() { f.add("trade", 54, Out, "Hit, then step out", format!("Leave at {}", t.when), &[]) } else { f.add("trade", 54, Out, t.head, t.line, &[]) }
    }
    if is("wall") {
        let p = me.tools.iter().find(|y| y.does == "poke" && y.flies);
        let c = own(&["catch"]).into_iter().find(|y| y.flies && p.is_none_or(|p| p.key != y.key));
        match (p, c, poke) {
            (Some(p), Some(c), _) => f.add("bait", 82, Wait, "Bait the block", format!("{} first, {} once their {k} ends", p.key, c.key), &[p, c]),
            (_, Some(c), _) => f.add("hold", 80, Wait, format!("Hold your {}", c.key), format!("Until their {k} is gone"), &[c]),
            (_, _, Some(x)) if !x.flies && me.casts => f.add("through", 72, Beat, "Hit through it", format!("Their {k} can't block your {}", x.key), &[x]),
            _ if !me.far => f.add("walk", 68, In, "Fight through it", format!("Their {k} only stops shots"), &[]),
            _ => f.add("wait", 70, Wait, "Wait it out", format!("Their {k} eats your shots"), &[]),
        }
    }
    if is("spellshield") {
        match (poke, any) {
            (Some(p), Some(a)) if p.key != a.key => f.add("pop", 82, Wait, "Pop the shield", format!("{} first, then {}", p.key, a.key), &[p, a]),
            (_, Some(a)) => f.add("hold", 78, Wait, format!("Hold your {}", a.key), format!("Until their {k} is gone"), &[a]),
            _ if k == 'P' => f.add("walk", 66, In, "Break the shield", "Any hit takes it down", &[]),
            _ if !me.casts => f.add("walk", 66, In, "Attack through it", format!("Their {k} only blocks abilities"), &[]),
            _ => {}
        }
    }
    if let Some(a) = any.filter(|_| is("parry")) {
        match poke.filter(|p| p.key != a.key) {
            Some(p) => f.add("pop", 84, Wait, "Bait the parry", format!("Your {} only after their {k}", a.key), &[p, a]),
            None => f.add("hold", 84, Wait, format!("Hold your {}", a.key), format!("Until their {k} is gone"), &[a]),
        }
    }
    if is("noattacks") {
        const JAX: i64 = 24;
        if let Some(x) = own(&["parry"]).first().filter(|_| enemy == JAX) { f.add("parryspin", 90, Beat, "Parry the stun", "Jax gets stunned instead", &[x]) }
        let blind = t.what == "daze";
        match poke.or(any).filter(|_| me.casts) {
            Some(c) => f.add("spells", 76, Beat, "Keep casting", if blind { "Only your attacks miss" } else { "Only attacks are dodged" }, &[c]),
            None => f.add("wait", 74, Wait, "Wait it out", if blind { format!("Your attacks miss after their {k}") } else { format!("Your attacks miss in their {k}") }, &[]),
        }
    }
    if let Some(a) = any.filter(|_| is("gone")) { f.add("hold", 76, Wait, format!("Hold your {}", a.key), format!("Until their {k} ends"), &[a]) }
    if let Some(a) = any.filter(|_| is("back")) { f.add("hold", 78, Wait, "Aim at the body", format!("Your {} where they snap back", a.key), &[a]) }
    if is("nodash") {
        let d = me.tools.iter().find(|y| y.key != 'R' && ["dash", "catch", "grab"].contains(&y.does) && ["dash", "leap", "charge", "recoil"].contains(&y.shape));
        if let Some(d) = d { f.add("nodash", 72, Wait, "Keep your dash", if t.it.is_empty() { format!("Your {} fails in their {k}", d.key) } else { format!("Your {} fails against {it}", d.key) }, &[d]) }
    }
    f.all.sort_by_key(|a| -a.score);
    f.all.push(plain(me.far, foe, t));
    f.all
}

pub const PLAIN: &str = "";

/// Nothing of yours helps: what to do about the ability itself.
fn plain(far: bool, foe: &Kit, t: &'static Threat) -> Answer {
    use Tone::*;
    let (k, back) = (t.key, t.back);
    let both = foe.threats.iter().any(|o| !std::ptr::eq(o, t) && o.key == k && o.story == "over");
    let (score, tone, head, say) = match (t.story, t.what) {
        // Up close the moment after is what you wait for; from range it's the one before.
        (_, what) if !t.head.is_empty() => (if !t.is("key") { 51 } else if !t.after() { 83 } else if far || k == 'R' { 82 } else { 84 }, if t.after() { In } else if ["shield", "mist"].contains(&what) { Wait } else { Out }, t.head, t.line.into()),
        ("miss", _) => (50, In, "Sidestep, go in", if back > 0 { format!("Their {k} is gone for {back}s") } else { format!("Their {k} missed") }),
        ("take", _) => (48, In, "Take it, hit back", format!("Their {k} is gone for {back}s")),
        ("used", _) => (49, In, "Hit them now", if back > 0 { format!("No {k} for {back}s") } else { format!("Their {k} is used") }),
        ("over", _) => (47, Wait, "Wait, then go in", format!("Once their {k} ends")),
        ("barin", _) => (46, In, "Go in", "They overheat when it is full".into()),
        ("bar", _) => (45, Out, "Leave before it fills", if t.when.starts_with('P') { "Their bar, not their health".into() } else { format!("Their {k} is ready then") }),
        ("stack", _) => (46, Out, "Step out in time", format!("At {}", t.when)),
        _ if both => (40, Out, "Step out", format!("While their {k} is up")),
        (_, "shield" | "mist") => (42, Wait, "Save your damage", format!("Their {k} takes it now")),
        (_, "thorns") => (44, Wait, "Stop hitting", format!("Their {k} hurts you back")),
        (_, "hide" | "smoke") => (43, Out, "Back off", format!("Their {k} hides them")),
        (_, "clone") if t.is("away") => (43, Out, "Watch the shadow", format!("They can swap to it after {k}")),
        (_, "clone") => (43, Wait, "One is a fake", "Look before you use anything".into()),
        (_, "grow" | "aura") => (44, Out, "Keep your distance", format!("Until their {k} ends")),
        (_, "strike" | "ready") => (45, Out, "Step out", if k == 'P' { "Their next hit hurts".into() } else { format!("Their next hit in {k} hurts") }),
        (_, "cage" | "circle" | "mines" | "keg") => (45, Out, "Stay off that spot", format!("Their {k} is there")),
        (_, "bomb") => (45, Out, "Step away", format!("Their {k} on you is about to blow")),
        _ => (44, Out, "Step out", format!("Their {k} is ready")),
    };
    Answer { tone, head: head.into(), say: spell(&say), theirs: t, yours: vec![], far, scene: PLAIN, score }
}

/// Every champion there's something to say about.
#[cfg(test)]
pub fn everyone() -> Vec<i64> { include_str!("duels.txt").lines().filter(|l| !l.starts_with('#')).map(|l| read(l).unwrap_or_else(|| panic!("{l}")).0).collect() }

/// What to do in this matchup, the most useful first: at most three.
pub fn answers(me: i64, enemy: i64) -> Vec<Answer> {
    let (Some(mine), Some(foe)) = (kit(me), kit(enemy)) else { return vec![] };
    let mut found: Vec<_> = foe.threats.iter().map(|t| (t, options(mine, enemy, foe, t))).collect();
    found.sort_by_key(|f| -f.1[0].score);
    let (mut used, mut out): (Vec<char>, Vec<Answer>) = (vec![], vec![]);
    for (t, all) in found {
        // One row per ability, unless there's more to say.
        if out.iter().any(|o| o.theirs.key == t.key && o.theirs.after() == t.after() && (all[0].scene == PLAIN || o.scene == all[0].scene)) { continue }
        let Some(a) = all.into_iter().find(|a| a.yours.first().is_none_or(|x| !used.contains(&x.key))) else { continue };
        if a.scene == PLAIN && t.head.is_empty() && (t.extra || t.is("nodash") && !out.is_empty()) { continue }
        used.extend(a.yours.first().map(|x| x.key));
        out.push(a);
    }
    out.sort_by_key(|a| -a.score);
    out.truncate(3);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const AHRI: i64 = 103;
    const FIORA: i64 = 114;
    const JAX: i64 = 24;
    const THRESH: i64 = 412;
    const YASUO: i64 = 157;
    const SIVIR: i64 = 15;

    fn first(me: i64, enemy: i64) -> (String, char, Vec<char>) { let a = answers(me, enemy).remove(0); (format!("{}. {}", a.head, a.say), a.theirs.key, a.yours.iter().map(|t| t.key).collect()) }

    #[test]
    fn the_answer_comes_from_both_kits() {
        assert_eq!(first(FIORA, THRESH), ("Parry it. Your W stuns them instead".into(), 'Q', vec!['W']));
        assert_eq!(first(SIVIR, THRESH), ("Shield it. Your E soaks up their Q".into(), 'Q', vec!['E']));
        assert_eq!(first(FIORA, JAX).0, "Parry the stun. Jax gets stunned instead");
        assert_eq!(first(AHRI, YASUO), ("Bait the block. Q first, E once their W ends".into(), 'W', vec!['Q', 'E']));
        assert!(answers(AHRI, 0).is_empty());
    }

    /// A meter goes first with your own kit, unless you have a surer counter to something else.
    #[test]
    fn a_meter_that_decides_when_they_fight_goes_first() {
        const GAREN: i64 = 86;
        const JHIN: i64 = 202;
        const SAMIRA: i64 = 360;
        const VLADIMIR: i64 = 8;
        const CAITLYN: i64 = 51;
        assert_eq!(first(AHRI, JHIN).0, "Back off at 3 shots. The 4th always crits");
        assert_eq!(first(GAREN, JHIN).0, "Go in as they reload. They can't shoot until it's done", "up close you wait for the moment after");
        assert_eq!(first(YASUO, JHIN), ("Block it. Your W stops the 4th shot".into(), 'P', vec!['W']));
        assert_eq!(first(CAITLYN, VLADIMIR), ("Dash out in time. Save your E for the red Q".into(), 'Q', vec!['E']));
        assert_eq!(first(AHRI, SAMIRA), ("Cancel it. Save your E for their S grade".into(), 'R', vec!['E']));
        assert_eq!(first(GAREN, SAMIRA).0, "Leave before S grade. Their R only works at S");
        assert_eq!(first(SIVIR, JHIN).0, "Shield it. Your E soaks up their W");
        // The danger and the moment after it are two rows of the same ability.
        assert_eq!(answers(GAREN, VLADIMIR).iter().map(|a| a.theirs.key).collect::<String>(), "QQW");
    }

    /// Every pair, written down so it can be laid beside what `design/duels-build.js` says.
    #[test]
    fn every_pair_has_something_short_to_say() {
        let ids = everyone();
        assert_eq!(ids.len(), 173);
        let mut lines = vec![];
        for &me in &ids { for &enemy in ids.iter().filter(|e| **e != me) {
            let all = answers(me, enemy);
            assert!((1..=3).contains(&all.len()), "{me} into {enemy}");
            let key = |a: &Answer, i: usize| a.yours.get(i).map_or('-', |t| t.key);
            lines.push(std::iter::once(format!("{me}|{enemy}")).chain(all.iter().map(|a| {
                assert!(a.head.len() <= 23 && a.say.len() <= 40, "{a:?}");
                format!("{}/{}/{}/{}/{}/{}", a.theirs.key, if a.tone == Tone::Beat { "answer".into() } else { format!("{:?}", a.tone).to_lowercase() }, a.head, a.say, key(a, 0), key(a, 1))
            })).collect::<Vec<_>>().join("|"));
        } }
        lines.sort();
        std::fs::create_dir_all("target/x").unwrap();
        std::fs::write("target/x/answers.txt", lines.join("\n")).unwrap();
    }
}
