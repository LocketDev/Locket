use super::*;

/// Between games, with Aatrox top and jungle saved, and a Swiftplay lobby with him in both.
fn swift(home: &std::path::Path, lcu: &Lcu) -> Arc<Engine> {
    for lane in ["top", "jungle"] { save_old(home, &key(266, "ranked", lane), "16.24.1", AATROX, 60) }
    let e = with(home, DEAD, false);
    { let mut i = e.lock(); i.lcu = Some(lcu.clone()); i.flow = "Lobby".into(); i.view.phase = Phase::Idle; i.settings = Settings { runes: true, items: true, spells: true, ..i.settings } }
    e
}
fn swift_lobby(two: &Value) -> Value { json!({"gameConfig": {"queueId": 480, "gameMode": "SWIFTPLAY"}, "localMember": {"playerSlots": two}}) }

#[test]
fn both_swiftplay_champions_are_filled_in_the_lobby_and_your_changes_stay() {
    use crate::lcu::tests::slot;
    let (d, (lcu, c)) = (home("swiftplay"), Client::start(vec![], 3));
    let two = json!([slot(266, "TOP", &[1], (4, 14)), slot(266, "JUNGLE", &[2], (4, 11))]);
    c.lock().unwrap().two = two.clone();
    let e = swift(&d, &lcu);
    e.lobby(&json!({"gameConfig": {"queueId": 420, "gameMode": "CLASSIC"}, "localMember": {"playerSlots": two}}));
    assert!(e.lock().view.look == Look::No && e.lock().view.two.is_empty(), "a ranked lobby has no champions");
    e.lobby(&swift_lobby(&two));
    until("both are filled", || d.join(SLOTS).exists());
    let there = c.lock().unwrap().two.clone();
    let perks = |v: &Value| lcu::ids(&serde_json::from_str::<Value>(v["perks"].as_str().unwrap()).unwrap()["perkIds"]);
    assert_eq!((perks(&there[0]), perks(&there[1])), (AATROX_RUNES.to_vec(), AATROX_RUNES.to_vec()));
    let sets = c.lock().unwrap().sets["itemSets"].as_array().unwrap().iter().map(|s| s["title"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(sets, ["My set", "Hexlite: Champ 266 Top", "Hexlite: Champ 266 Jungle"]);
    until("it says so", || e.lock().view.note == Some((true, "Runes and spells imported".into())));
    let v = e.lock().view.clone();
    assert_eq!((v.look, v.two.len(), v.position.as_str()), (Look::Lobby, 2, "top"));
    // League says what we put there, and then the player changes the jungler's.
    let mut now = there.clone();
    now[1] = slot(266, "JUNGLE", &[5], (4, 11));
    c.lock().unwrap().two = now.clone();
    e.lobby(&swift_lobby(&now));
    e.fill_now(false).unwrap();
    assert_eq!(c.lock().unwrap().two[1], now[1], "the player's own");
    e.show_slot(266, "jungle");
    e.fill_now(false).unwrap();
    assert_eq!((c.lock().unwrap().two[1].clone(), e.lock().view.note.clone()), (now[1].clone(), None));
    e.fill_now(true).unwrap();
    assert_eq!(perks(&c.lock().unwrap().two[1]), AATROX_RUNES, "asked for");
    // Another queue: they're gone from the window.
    e.lobby(&Value::Null);
    assert!(e.lock().view.look == Look::No && e.lock().view.two.is_empty() && !d.join(SLOTS).exists());
}

#[test]
fn a_swiftplay_game_gets_the_plan_for_the_champion_and_lane_dealt() {
    use crate::lcu::tests::slot;
    let (d, (lcu, c)) = (home("dealt"), Client::start(vec![], 3));
    let two = json!([slot(266, "TOP", &[1], (4, 14)), slot(266, "JUNGLE", &[2], (4, 11))]);
    let v: Value = serde_json::from_str(include_str!("../../../tests/drafts.json")).unwrap();
    save_old(&d, "lanes", "16.24.1", &v["lanes"].to_string(), 60);
    c.lock().unwrap().two = two.clone();
    let e = swift(&d, &lcu);
    e.lobby(&swift_lobby(&two));
    until("both are filled", || d.join(SLOTS).exists());
    e.phase(&lcu, "ChampSelect");
    assert!(e.lock().view.phase == Phase::Idle, "there's nothing to pick in it");
    let who = |id: &str, champion: i64, lane: &str| json!({"puuid": id, "championId": champion, "selectedPosition": lane});
    c.lock().unwrap().flow = json!({"gameData": {"teamOne": [who("a", 64, "JUNGLE"), who("b", 122, "TOP"), who("c", ZED, "MIDDLE")], "teamTwo": [who("me", 266, "JUNGLE")]}});
    e.phase(&lcu, "InProgress");
    until("it's known who plays what", || Plan::load(&d).is_some_and(|p| p.enemy > 0));
    let p = Plan::load(&d).unwrap();
    assert_eq!((p.champion, p.lane.as_str(), p.enemy, p.foes.len()), (266, "jungle", 64, 3));
    let note: Value = serde_json::from_str(&std::fs::read_to_string(d.join("playing.json")).unwrap()).unwrap();
    assert_eq!((&note["lane"], &note["enemy"]), (&json!("jungle"), &json!(64)));
    e.phase(&lcu, "EndOfGame");
    assert!(e.lock().slots.is_empty() && e.lock().view.two.is_empty());
}
