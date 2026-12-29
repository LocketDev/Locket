//! What an item, rune, spell or ability does, in Riot's own words, for the card that shows on hover.

use super::statics::{Statics, fetch, saved, dir};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum What { Item(i64), Rune(i64), Spell(i64), /** A champion's `P`, `Q`, `W`, `E` or `R`. */ Ability(i64, char) }

/// One run of a line's words, and what colours them: Riot's tag, lowercased, or the `#rrggbb` of a `<font color>`.
#[derive(Clone, Debug, PartialEq)]
pub struct Run { pub words: String, pub tag: Option<String> }

#[derive(Clone, Debug, PartialEq)]
pub enum Line { /** `100 Ability Power` */ Stat(String), /** The name of an item's effect. */ Name(String), Text(Vec<Run>) }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told { pub name: String, pub icon: Option<String>, /** `9/8/7/6/5`, in seconds. */ pub cooldown: String, pub lines: Vec<Line> }

/// The `#rrggbb` of a `<font color='#…'>` tag, lowercased.
fn hex(body: &str) -> Option<String> {
    let rest = body.find("color").map(|i| &body[i + 5..])?.trim_start().strip_prefix('=')?.trim_start().trim_start_matches(['\'', '"']).trim_start_matches('#');
    let end = rest.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(rest.len());
    (end == 6).then(|| format!("#{}", rest[..6].to_lowercase()))
}

/// One run's words made readable: entities decoded, the numbers Riot fills in by itself
/// (`{{ this }}`, `@this@`) removed with any `+` left in front of one, whitespace collapsed.
fn tidy(words: &str) -> (String, bool) {
    let mut w = words.replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">");
    let mut found = false;
    for (open, close) in [("{{", "}}"), ("@", "@")] {
        while let Some(a) = w.find(open) {
            let Some(b) = w[a + open.len()..].find(close).map(|b| a + open.len() + b + close.len()) else { break };
            found = true;
            let before = w[..a].trim_end();
            w.replace_range(if before.ends_with('+') { before.len() - 1 } else { a }..b, "");
        }
    }
    let w = w.split_whitespace().collect::<Vec<_>>().join(" ");
    (w.replace(" .", ".").replace(" ,", ",").replace(" ;", ";").replace(" :", ":").replace("( ", "(").replace(" )", ")"), found)
}

/// Riot's text without its tags, a line at a time. The tags around the words stay on them as
/// runs, so the card can colour what each word changes.
pub fn lines(html: &str) -> Vec<Line> {
    let (mut all, mut now): (Vec<Line>, Vec<(String, Option<String>)>) = (vec![], vec![]);
    // A line that's only the name of an effect heads the text under it.
    let (mut stats, mut name, mut quiet, mut named) = (false, false, false, true);
    // The inline tags open around the words; the innermost one colours them.
    let (mut open, mut slotted): (Vec<(String, String)>, bool) = (vec![], false);
    let html = format!("{html}<br>");
    let mut rest = html.as_str();
    while !rest.is_empty() {
        let (words, raw, after) = match rest.split_once('<') {
            Some((w, r)) => { let (t, a) = r.split_once('>').unwrap_or((r, "")); (w, t, a) }
            None => (rest, "br", ""),
        };
        rest = after;
        if !quiet && !words.is_empty() {
            named &= name || words.trim().is_empty();
            now.push((words.to_string(), open.last().map(|(_, c)| c.clone())));
        }
        let closing = raw.starts_with('/');
        let body = if closing { &raw[1..] } else { raw };
        let tag = body.split([' ', '/']).find(|t| !t.is_empty()).unwrap_or("").to_lowercase();
        match (closing, tag.as_str()) {
            (_, "br" | "li" | "stats" | "maintext") => {
                // Runs made readable, joined with a space where a boundary had one, but never
                // before punctuation or after an opening bracket.
                let (mut runs, mut owed): (Vec<Run>, bool) = (vec![], false);
                for (words, tag) in now.drain(..) {
                    let (lead, trail) = (words.starts_with(char::is_whitespace), words.ends_with(char::is_whitespace));
                    let (w, found) = tidy(&words);
                    slotted |= found;
                    if w.is_empty() { owed |= lead || trail; continue; }
                    let punct = w.starts_with([',', '.', ';', ':', '!', '?', ')', ']']);
                    let open = runs.last().is_some_and(|r: &Run| r.words.ends_with(' ') || r.words.ends_with('(') || r.words.ends_with('['));
                    if let Some(before) = runs.last_mut().filter(|_| (owed || lead) && !punct && !open) { before.words.push(' ') }
                    owed = trail;
                    runs.push(Run { words: w, tag });
                }
                let text: String = runs.iter().map(|r| r.words.as_str()).collect();
                // A line all in quotes is a story, and one left ending mid-phrase by a removed
                // number reads broken: neither is shown.
                let story = text.len() > 1 && text.starts_with(['\'', '"', '‘', '“']) && text.ends_with(['\'', '"', '’', '”']);
                let last = text.trim_end_matches([',', '.', ';', ':', ')', ' ']).rsplit(' ').next().unwrap_or("");
                let dangling = slotted && ["for", "is", "of", "by", "with", "to", "the", "a", "an", "and", "or", "deals", "grant", "grants", "gain", "gains"].contains(&last);
                if !story && !dangling && text.chars().any(char::is_alphanumeric) {
                    all.push(if stats { Line::Stat(text) } else if named { Line::Name(text) } else { Line::Text(runs) });
                }
                named = true;
                slotted = false;
                if tag == "stats" { stats = !closing; }
            }
            (_, "passive" | "active") => name = !closing,
            (_, "flavortext" | "rules") => quiet = !closing,
            (true, _) => { if let Some(i) = open.iter().rposition(|(t, _)| *t == tag) { open.remove(i); } }
            (false, _) => {
                // `<font color='#rrggbb'>` carries its own colour; a plain `<font>` colours nothing.
                let own = if tag == "font" { hex(body) } else { None };
                if tag != "font" || own.is_some() { open.push((tag.clone(), own.unwrap_or_else(|| tag.clone()))); }
            }
        }
    }
    all
}

/// The kinds of damage in words Riot left plain, tagged as in its other texts.
fn damage(mut all: Vec<Line>) -> Vec<Line> {
    for l in &mut all {
        let Line::Text(runs) = l else { continue };
        *runs = runs.drain(..).flat_map(|r| {
            let (low, mut at, mut cut) = (r.words.to_ascii_lowercase(), 0, vec![]);
            while r.tag.is_none() {
                let Some((a, kind)) = ["magic damage", "physical damage", "true damage"].iter().filter_map(|k| low[at..].find(k).map(|i| (at + i, k))).min() else { break };
                if a > at { cut.push(Run { words: r.words[at..a].into(), tag: None }) }
                at = a + kind.len();
                cut.push(Run { words: r.words[a..at].into(), tag: Some(kind.replace(' ', "")) });
            }
            if at < r.words.len() { cut.push(Run { words: r.words[at..].into(), tag: r.tag }) }
            cut
        }).collect();
    }
    all
}

/// The items Riot left without words, in the same tags. World Atlas starts every support,
/// so its card cannot be blank.
fn written(id: i64) -> Option<&'static str> {
    Some(match id {
        3865 => "<mainText><stats><attention>50%</attention> Base Health Regen<br><attention>25%</attention> Base Mana Regen<br><attention>3</attention> Gold Per 10 Seconds</stats><br><br><passive>Shared Riches</passive><br>A charge every 20 seconds. Near an ally, execute minions below <attention>50%</attention> Health: you both get the kill gold.<br><br><passive>Quest</passive><br>Earn <attention>400</attention> gold to become Runic Compass, gaining <active>Warding</active>.</mainText>",
        _ => return None,
    })
}

/// What's known about it, from disk or else Riot's CDN. An ability comes with the others of its champion.
pub fn tell(web: &ureq::Agent, st: &Statics, what: What) -> Vec<(What, Told)> {
    let file = |name: &str, ok: fn(&Value) -> bool| saved(&dir(), &st.version, name).filter(ok).or_else(|| fetch(web, &st.version, name).ok().filter(ok));
    let str = |v: &Value| v.as_str().unwrap_or("").to_string();
    let one = |t: Told| vec![(what, t)];
    match what {
        What::Item(id) => {
            // The words come out of item.json once, on the first hover, and are looked up after that.
            if st.item_words.get().is_none() && let Some(v) = file("item.json", |v| v["data"].is_object()) { st.set_items(&v) }
            let Some(all) = st.item_words.get() else { return vec![] };
            let read = lines(all.get(&id).map_or("", String::as_str));
            let read = if read.is_empty() { written(id).map_or(read, |h| lines(h)) } else { read };
            one(Told { name: st.item(id).into(), icon: Some(st.item_icon(id)), lines: read, ..Told::default() })
        }
        What::Rune(id) => file("runesReforged.json", Value::is_array).map_or(vec![], |v| {
            let find = |key: &str| v.as_array().into_iter().flatten().flat_map(|s| s["slots"].as_array().into_iter().flatten()).flat_map(|s| s["runes"].as_array().into_iter().flatten()).find(|r| r["id"] == id).map(|r| str(&r[key]));
            let long = lines(&find("longDesc").unwrap_or_default());
            // A rune whose long words are all Riot's to fill still has its short ones.
            let read = if long.is_empty() { lines(&find("shortDesc").unwrap_or_default()) } else { long };
            one(Told { name: st.runes.get(&id).map_or(String::new(), |r| r.0.clone()), icon: st.rune_icon(id), lines: read, ..Told::default() })
        }),
        What::Spell(id) => file("summoner.json", Value::is_object).map_or(vec![], |v| {
            let key = id.to_string();
            let s = v["data"].as_object().into_iter().flat_map(|m| m.values()).find(|s| s["key"].as_str() == Some(&key)).cloned().unwrap_or_default();
            one(Told { name: str(&s["name"]), icon: st.spell_icon(id), cooldown: str(&s["cooldownBurn"]), lines: lines(&str(&s["description"])) })
        }),
        What::Ability(champion, _) => {
            let Some(key) = st.champions.get(&champion).and_then(|c| c.1.strip_suffix(".png")) else { return vec![] };
            file(&format!("champion/{key}.json"), Value::is_object).map_or(vec![], |v| {
                let c = &v["data"][key];
                // The tooltip has Riot's colours but its numbers are blanks, so the plain description it is, with the damage coloured here.
                // A cooldown under a second is a recast delay (Teemo's mushroom toss), not the ability's own.
                let cooldown = |a: &Value| a["cooldownBurn"].as_str().filter(|c| c.split('/').next().and_then(|c| c.parse::<f64>().ok()).is_some_and(|n| n >= 1.0)).unwrap_or("").to_string();
                let told = |a: &Value, kind: &str| Told { name: str(&a["name"]), icon: a["image"]["full"].as_str().map(|f| format!("cdn/{}/img/{kind}/{f}", st.version)), cooldown: cooldown(a), lines: damage(lines(a["description"].as_str().unwrap_or(""))) };
                [('P', told(&c["passive"], "passive"))].into_iter().chain("QWER".chars().zip(c["spells"].as_array().into_iter().flatten()).map(|(k, a)| (k, told(a, "spell")))).map(|(k, t)| (What::Ability(champion, k), t)).collect()
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_items_hover_looks_its_words_up() {
        let s = Statics { version: "16.24.1".into(), ..Default::default() };
        s.items.set([(1001, "Boots".to_string())].into()).unwrap();
        s.item_words.set([(1001, "<mainText><stats><attention>25</attention> Move Speed</stats></mainText>".to_string())].into()).unwrap();
        let told = tell(&crate::league::statics::web(), &s, What::Item(1001));
        assert_eq!(told.len(), 1);
        let t = &told[0].1;
        assert_eq!(t.name, "Boots");
        assert!(matches!(&t.lines[..], [Line::Stat(stat)] if stat.as_str() == "25 Move Speed"), "{:?}", t.lines);
        assert!(tell(&crate::league::statics::web(), &s, What::Item(9999))[0].1.lines.is_empty(), "an item without words still gets its card");
    }

    fn say(html: &str) -> Vec<String> {
        lines(html).into_iter().map(|l| match l {
            Line::Stat(t) => format!("+{t}"),
            Line::Name(t) => format!("#{t}"),
            Line::Text(runs) => runs.into_iter().map(|r| r.words).collect(),
        }).collect()
    }

    /// The words of the text lines with the tag on each run, as `words[tag]`.
    fn tagged(html: &str) -> Vec<String> {
        lines(html).into_iter().flat_map(|l| match l {
            Line::Text(runs) => runs.into_iter().map(|r| match r.tag {
                Some(t) => format!("{}[{t}]", r.words.trim()),
                None => r.words.trim().to_string(),
            }).filter(|s| !s.is_empty()).collect(),
            _ => vec![],
        }).collect()
    }

    #[test]
    fn riots_texts_read_without_their_tags() {
        assert_eq!(say("<mainText><stats><attention>105</attention> Ability Power<br><attention>50</attention> Armor</stats><br><br><active>Time Stop</active><br>Enter <keyword>Stasis</keyword> for 2.5 seconds.</mainText>"),
            ["+105 Ability Power", "+50 Armor", "#Time Stop", "Enter Stasis for 2.5 seconds."]);
        assert_eq!(say("<mainText><stats></stats><br><br><active>Consume</active><br>Restores <healing>120 Health</healing>.</mainText>"), ["#Consume", "Restores 120 Health."]);
        assert_eq!(say("While Flash is on cooldown it is <i>Hexflash</i>.<br><br><i>Hexflash</i>: Channel for 2s."), ["While Flash is on cooldown it is Hexflash.", "Hexflash: Channel for 2s."]);
        assert_eq!(say("Deals {{ damage }} more.<br><passive>Sear:</passive> burns &amp; slows"), ["Deals more.", "Sear: burns & slows"]);
        assert_eq!(say("Gain <lol-uikit-tooltipped-keyword key='X'>adaptive</lol-uikit-tooltipped-keyword> force"), ["Gain adaptive force"]);
        assert_eq!(say("Cooldown: 20s<br><br><i>'We called them the Thunderlords.'</i>"), ["Cooldown: 20s"]);
        assert!(say("").is_empty());
        assert_eq!(say("One.<br> Two <b> three</b>"), ["One.", "Two three"], "a line that starts with a space");
    }

    #[test]
    fn the_tags_stay_on_their_words() {
        let html = "<mainText><stats><attention>45</attention> Attack Damage</stats><br><br><passive>Carve</passive><br>Dealing <physicalDamage>physical damage</physicalDamage> reduces the target's <scaleArmor>Armor by 6%</scaleArmor>.</mainText>";
        assert_eq!(say(html), ["+45 Attack Damage", "#Carve", "Dealing physical damage reduces the target's Armor by 6%."]);
        assert_eq!(tagged(html), ["Dealing", "physical damage[physicaldamage]", "reduces the target's", "Armor by 6%[scalearmor]", "."]);
        assert_eq!(tagged("Enter <keyword>Stasis</keyword> for <font color='#48C4B7'>2.5 seconds</font>."),
            ["Enter", "Stasis[keyword]", "for", "2.5 seconds[#48c4b7]", "."]);
    }

    #[test]
    fn numbers_riot_fills_in_are_left_out_but_the_words_stay() {
        // Frozen Mallet: the slow's number is Riot's to fill, and the rules are quiet.
        assert_eq!(say("<mainText><stats><attention>600</attention> Health</stats><br><br><li><passive>Encroaching Frost:</passive> <OnHit>On-Hit</OnHit>, apply a stacking {{ Item_Melee_Ranged_Split }} move speed slow for 1.5 seconds.<br><br><rules>{{ Item_Melee_Ranged_Rules }}</rules><br></mainText>"),
            ["+600 Health", "Encroaching Frost: On-Hit, apply a stacking move speed slow for 1.5 seconds."]);
        // Divine Sunderer: a + left in front of a removed number goes with it.
        assert_eq!(say("<mainText><br><li><passive>Spellblade:</passive> After using an Ability, your next Attack deals <physicalDamage> + {{ Item_Melee_Ranged_Split_B }} target max Health physical damage</physicalDamage> {{ Item_Cooldown }}.</mainText>"),
            ["Spellblade: After using an Ability, your next Attack deals target max Health physical damage."]);
        // A line left ending mid-phrase goes, and the rune's short words take its place (see tell).
        assert!(say("Killing a target heals you for @HealAmount@.").is_empty());
    }

    #[test]
    fn an_item_riot_left_wordless_gets_its_own() {
        let html = written(3865).unwrap();
        assert_eq!(say(html)[..3], ["+50% Base Health Regen", "+25% Base Mana Regen", "+3 Gold Per 10 Seconds"]);
        assert_eq!(lines(html).len(), 7);
        assert!(written(1).is_none());
    }

    #[test]
    fn an_abilitys_damage_is_coloured_by_its_kind() {
        let runs = |html| match damage(lines(html)).remove(0) { Line::Text(r) => r.into_iter().map(|r| (r.words, r.tag.unwrap_or_default())).collect::<Vec<_>>(), l => panic!("{l:?}") };
        let own = |all: &[(&str, &str)]| all.iter().map(|(w, t)| (w.to_string(), t.to_string())).collect::<Vec<_>>();
        assert_eq!(runs("Deals magic damage on the way out and True Damage on the way back."),
            own(&[("Deals ", ""), ("magic damage", "magicdamage"), (" on the way out and ", ""), ("True Damage", "truedamage"), (" on the way back.", "")]));
        assert_eq!(runs("Ça slows, then deals physical damage"), own(&[("Ça slows, then deals ", ""), ("physical damage", "physicaldamage")]));
        assert_eq!(runs("Zed's shadow dashes forward."), own(&[("Zed's shadow dashes forward.", "")]));
        assert_eq!(runs("<magicDamage>20 magic damage</magicDamage>"), own(&[("20 magic damage", "magicdamage")]), "Riot's own colour stays");
    }
}
