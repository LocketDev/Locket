//! What an item, rune, spell or ability does, in Riot's own words, for the card that shows on hover.

use super::statics::{Statics, fetch, saved, dir};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum What { Item(i64), Rune(i64), Spell(i64), /** A champion's `P`, `Q`, `W`, `E` or `R`. */ Ability(i64, char) }

#[derive(Clone, Debug, PartialEq)]
pub enum Line { /** `100 Ability Power` */ Stat(String), /** The name of an item's effect. */ Name(String), Text(String) }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told { pub name: String, pub icon: Option<String>, /** `9/8/7/6/5`, in seconds. */ pub cooldown: String, pub lines: Vec<Line> }

/// Riot's text without its tags, a line at a time.
pub fn lines(html: &str) -> Vec<Line> {
    let (mut all, mut now) = (vec![], String::new());
    // A line that's only the name of an effect heads the text under it.
    let (mut stats, mut name, mut quiet, mut named) = (false, false, false, true);
    let html = format!("{html}<br>");
    let mut rest = html.as_str();
    while !rest.is_empty() {
        let (words, tag, after) = match rest.split_once('<') { Some((w, r)) => { let (t, a) = r.split_once('>').unwrap_or((r, "")); (w, t, a) } None => (rest, "br", "") };
        rest = after;
        if !quiet { now += words; named &= name || words.trim().is_empty() }
        let tag = tag.split([' ', '/']).find(|t| !t.is_empty()).map(|t| (tag.starts_with('/'), t.to_lowercase())).unwrap_or_default();
        match (tag.0, tag.1.as_str()) {
            (_, "br" | "li" | "stats" | "maintext") => {
                let text = now.replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").split_whitespace().collect::<Vec<_>>().join(" ");
                // Numbers Riot fills in by itself are left as `{{ this }}` or `@this@`. A line all in quotes is a story.
                let story = text.len() > 1 && text.starts_with(['\'', '"', '‘', '“']) && text.ends_with(['\'', '"', '’', '”']);
                if !story && text.chars().any(char::is_alphanumeric) && !text.contains("{{") && !text.contains('@') { all.push(if stats { Line::Stat(text) } else if named { Line::Name(text) } else { Line::Text(text) }) }
                (now, named) = (String::new(), true);
                if tag.1 == "stats" { stats = !tag.0 }
            }
            (end, "passive" | "active") => name = !end,
            (end, "flavortext" | "rules") => quiet = !end,
            _ => {}
        }
    }
    all
}

/// What's known about it, from disk or else Riot's CDN. An ability comes with the others of its champion.
pub fn tell(web: &ureq::Agent, st: &Statics, what: What) -> Vec<(What, Told)> {
    let file = |name: &str, ok: fn(&Value) -> bool| saved(&dir(), &st.version, name).filter(ok).or_else(|| fetch(web, &st.version, name).ok());
    let str = |v: &Value| v.as_str().unwrap_or("").to_string();
    let one = |t: Told| vec![(what, t)];
    match what {
        // Files saved before the texts were kept have to be fetched once more.
        What::Item(id) => file("item.json", |v| v["data"].as_object().is_some_and(|m| m.values().any(|i| i["description"].is_string()))).map_or(vec![], |v| {
            one(Told { name: st.item(id).into(), icon: Some(st.item_icon(id)), lines: lines(v["data"][id.to_string()]["description"].as_str().unwrap_or("")), ..Told::default() })
        }),
        What::Rune(id) => file("runesReforged.json", Value::is_array).map_or(vec![], |v| {
            let find = |key: &str| v.as_array().into_iter().flatten().flat_map(|s| s["slots"].as_array().into_iter().flatten()).flat_map(|s| s["runes"].as_array().into_iter().flatten()).find(|r| r["id"] == id).map(|r| str(&r[key]));
            one(Told { name: st.runes.get(&id).map_or(String::new(), |r| r.0.clone()), icon: st.rune_icon(id), lines: lines(&find("longDesc").unwrap_or_default()), ..Told::default() })
        }),
        What::Spell(id) => file("summoner.json", Value::is_object).map_or(vec![], |v| {
            let s = v["data"].as_object().into_iter().flat_map(|m| m.values()).find(|s| s["key"].as_str() == Some(&id.to_string())).cloned().unwrap_or_default();
            one(Told { name: str(&s["name"]), icon: st.spell_icon(id), cooldown: str(&s["cooldownBurn"]), lines: lines(&str(&s["description"])) })
        }),
        What::Ability(champion, _) => {
            let Some(key) = st.champions.get(&champion).and_then(|c| c.1.strip_suffix(".png")) else { return vec![] };
            file(&format!("champion/{key}.json"), Value::is_object).map_or(vec![], |v| {
                let c = &v["data"][key];
                let told = |a: &Value, kind: &str| Told { name: str(&a["name"]), icon: a["image"]["full"].as_str().map(|f| format!("cdn/{}/img/{kind}/{f}", st.version)), cooldown: a["cooldownBurn"].as_str().filter(|c| *c != "0").unwrap_or("").into(), lines: lines(a["description"].as_str().unwrap_or("")) };
                [('P', told(&c["passive"], "passive"))].into_iter().chain("QWER".chars().zip(c["spells"].as_array().into_iter().flatten()).map(|(k, a)| (k, told(a, "spell")))).map(|(k, t)| (What::Ability(champion, k), t)).collect()
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(html: &str) -> Vec<String> { lines(html).into_iter().map(|l| match l { Line::Stat(t) => format!("+{t}"), Line::Name(t) => format!("#{t}"), Line::Text(t) => t }).collect() }

    #[test]
    fn riots_texts_read_without_their_tags() {
        assert_eq!(say("<mainText><stats><attention>105</attention> Ability Power<br><attention>50</attention> Armor</stats><br><br><active>Time Stop</active><br>Enter <keyword>Stasis</keyword> for 2.5 seconds.</mainText>"),
            ["+105 Ability Power", "+50 Armor", "#Time Stop", "Enter Stasis for 2.5 seconds."]);
        assert_eq!(say("<mainText><stats></stats><br><br><active>Consume</active><br>Restores <healing>120 Health</healing>.</mainText>"), ["#Consume", "Restores 120 Health."]);
        assert_eq!(say("While Flash is on cooldown it is <i>Hexflash</i>.<br><br><i>Hexflash</i>: Channel for 2s."), ["While Flash is on cooldown it is Hexflash.", "Hexflash: Channel for 2s."]);
        assert_eq!(say("Deals {{ damage }} more.<br><passive>Sear:</passive> burns &amp; slows"), ["Sear: burns & slows"]);
        assert_eq!(say("Gain <lol-uikit-tooltipped-keyword key='X'>adaptive</lol-uikit-tooltipped-keyword> force"), ["Gain adaptive force"]);
        assert_eq!(say("Cooldown: 20s<br><br><i>'We called them the Thunderlords.'</i>"), ["Cooldown: 20s"]);
        assert!(say("").is_empty());
    }
}
