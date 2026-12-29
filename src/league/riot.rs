//! Riot's own small icons that Data Dragon doesn't have: ranks, mastery, lanes, stats and monsters, and Locket's logo. They come inside the exe.

macro_rules! icons { ($($name:literal)*) => { &[$(($name, include_bytes!(concat!("../../assets/riot/", $name, ".png")))),*] } }

const ICONS: &[(&str, &[u8])] = icons!(
    "lane-top" "lane-mid" "lane-jungle" "lane-adc" "lane-support"
    "rank-unranked" "rank-iron" "rank-bronze" "rank-silver" "rank-gold" "rank-platinum" "rank-emerald" "rank-diamond" "rank-master" "rank-grandmaster" "rank-challenger"
    "stat-power" "stat-attack" "stat-pen" "stat-magicpen" "stat-resist" "stat-armour" "stat-speed" "stat-crit" "stat-critdamage" "stat-health" "stat-regen"
    "stat-mana" "stat-manaregen" "stat-haste" "stat-move" "stat-steal" "stat-omnivamp" "stat-heal" "stat-tenacity" "stat-gold"
    "mastery-5" "mastery-6" "mastery-7" "mastery-8" "mastery-9" "mastery-10"
    "camp-dragon" "camp-baron" "camp-grubs" "camp-herald" "camp-elder" "inhib-us" "inhib-them" "cannon" "coin"
);

/// The picture for a name such as `rank-gold`.
pub fn icon(name: &str) -> Option<&'static [u8]> {
    if name == "logo" { return Some(include_bytes!("../../assets/logo/64.png")) }
    ICONS.iter().find(|i| i.0 == name).map(|i| i.1)
}

/// The icon of a stat as Riot's texts name it: `Ability Power`, `Armor`.
pub fn stat(name: &str) -> Option<&'static str> {
    Some(match name {
        "Ability Power" => "stat-power", "Attack Damage" => "stat-attack", "Armor Penetration" | "Lethality" => "stat-pen", "Magic Penetration" => "stat-magicpen",
        "Magic Resist" => "stat-resist", "Armor" => "stat-armour", "Attack Speed" => "stat-speed", "Critical Strike Chance" => "stat-crit", "Critical Strike Damage" => "stat-critdamage",
        "Health" => "stat-health", "Base Health Regen" => "stat-regen", "Gold Per 10 Seconds" => "stat-gold", "Mana" => "stat-mana", "Base Mana Regen" => "stat-manaregen",
        "Ability Haste" | "Ultimate Ability Haste" => "stat-haste", "Move Speed" | "Movement Speed" => "stat-move", "Life Steal" => "stat-steal", "Omnivamp" => "stat-omnivamp",
        "Heal and Shield Power" => "stat-heal", "Tenacity" => "stat-tenacity", _ => return None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_stat_that_has_an_icon_has_its_picture() {
        for s in ["Ability Power", "Lethality", "Armor", "Ultimate Ability Haste", "Tenacity", "Heal and Shield Power", "Gold Per 10 Seconds"] { assert!(super::icon(super::stat(s).unwrap()).unwrap().starts_with(b"\x89PNG"), "{s}") }
        assert_eq!(super::stat("Gold per 10"), None);
    }
}
