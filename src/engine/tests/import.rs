use super::*;

#[test]
fn item_set_is_one_row_without_starters_and_with_alternatives() {
    let b = Build { starter: vec![1055, 2003, 2003], boots: vec![3047, 3006], core: vec![6692, 6610, 6333],
        late: [vec![6333, 3053], vec![3053, 6672], vec![]], ..Default::default() };
    let st = Statics::default();
    let _ = st.item_parts.set(HashMap::from([(6692, vec![1036])]));
    let slots = vec![vec![(6692, 1000), (6655, 200), (1036, 100), (3047, 50), (3157, 40)], vec![(6610, 500), (3053, 80)], vec![(6333, 300), (3152, 20)]];
    let s = item_set(&title("Aatrox", "top"), 266, 11, &b, &[3075, 3123], &slots, &st, None);
    let blocks = s["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), 1);
    let items: Vec<&str> = blocks[0]["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap()).collect();
    assert_eq!(items, ["6692", "3047", "3075", "6610", "6333", "3053", "3123", "3006", "6655", "3157", "6672"]);
    let uid = s["uid"].as_str().unwrap();
    assert_eq!(uid.split('-').map(str::len).collect::<Vec<_>>(), [8, 4, 4, 4, 12]);
    assert_eq!(uid.as_bytes()[14], b'4');
    assert!(uid.chars().all(|c| c.is_ascii_hexdigit() || c == '-'));
    assert_ne!(uid, item_set(&title("Aatrox", "top"), 266, 11, &b, &[], &[], &st, None)["uid"].as_str().unwrap());
    assert_eq!(item_set(&title("Aatrox", "top"), 266, 11, &Build::default(), &[], &[], &st, Some(3869))["blocks"], json!([]));
    assert_eq!(item_set(&title("Leona", "support"), 89, 11, &b, &[], &[], &st, Some(3869))["blocks"][0]["items"][2]["id"], "3869");
}

#[test]
fn another_rune_page_is_imported_at_once_and_only_the_page() {
    let (lcu, c) = Client::start(vec![page(1, "Mine", &[7])], 3);
    let (e, _) = lock_in(&home("page"), &lcu);
    c.lock().unwrap().spells = json!("their own");
    let p = Page { primary_style: 8100, sub_style: 8200, primary: vec![8112, 8139, 8140, 8106], secondary: vec![8210, 8237], shards: vec![5008, 5008, 5001], games: 300, wins: 150 };
    e.set_page(Some(p));
    // The new page is there a moment before the old one goes.
    until("only the new page is there", || { let c = c.lock().unwrap(); c.names().len() == 2 && c.pages.last().unwrap()["selectedPerkIds"][0] == 8112 });
    let c = c.lock().unwrap();
    assert_eq!(c.pages.last().unwrap()["selectedPerkIds"][0], 8112);
    assert_eq!((c.names(), &c.spells), (vec!["Mine", TITLE], &json!("their own")));
}

/// Locked in on Aatrox with a fresh saved build, so no OP.GG is needed.
fn lock_in(home: &std::path::Path, lcu: &Lcu) -> (Arc<Engine>, View) {
    save_old(home, &key(266, "ranked", "top"), "16.24.1", AATROX, 60);
    let e = engine(home, DEAD);
    { let mut i = e.lock(); i.lcu = Some(lcu.clone()); i.settings = Settings { runes: true, items: true, spells: true, popup: false, show: false, ..Settings::default() } }
    e.picked(Pick { locked: true, ..pick(266) });
    until("the import is over", || e.lock().view.note.is_some());
    let v = e.lock().view.clone();
    (e, v)
}

#[test]
fn a_rune_page_the_player_changed_is_kept_until_they_ask() {
    let (d, (lcu, c)) = (home("edited"), Client::start(vec![page(1, "Mine", &[7])], 3));
    assert_eq!(lock_in(&d, &lcu).1.note, Some((true, "Runes, items and spells imported".into())));
    c.lock().unwrap().pages[1]["selectedPerkIds"][1] = json!(9999);
    // The same champion in the next game, in a new process.
    let (e, v) = lock_in(&d, &lcu);
    assert_eq!(v.note, Some((true, "Items and spells imported. Kept your changes to the rune page".into())));
    assert_eq!(c.lock().unwrap().pages[1]["selectedPerkIds"][1], 9999);
    // Choosing a rune page in hexlite means it.
    e.import(Import::Runes);
    assert_eq!(c.lock().unwrap().pages.last().unwrap()["selectedPerkIds"], json!(AATROX_RUNES));
    assert_eq!(c.lock().unwrap().names(), ["Mine", TITLE]);
}

#[test]
fn runes_asked_for_again_go_in_even_when_the_first_try_fails() {
    let (d, (lcu, c)) = (home("again"), Client::start(vec![], 3));
    lock_in(&d, &lcu);
    c.lock().unwrap().pages[0]["selectedPerkIds"][1] = json!(9999);
    let (e, v) = lock_in(&d, &lcu);
    assert!(v.note.unwrap().1.contains(KEPT));
    c.lock().unwrap().no_runes = true;
    e.import_again();
    until("the failure is said", || e.lock().view.note.as_ref().is_some_and(|n| !n.0));
    std::thread::sleep(RETRY * 2); // Failed again by itself, and still not forgotten.
    c.lock().unwrap().no_runes = false;
    until("the page is back", || c.lock().unwrap().pages.last().unwrap()["selectedPerkIds"] == json!(AATROX_RUNES));
    until("and it's said", || e.lock().view.note.as_ref().is_some_and(|n| n.0));
    // From here on their changes count again.
    c.lock().unwrap().pages.last_mut().unwrap()["selectedPerkIds"][1] = json!(9999);
    e.import(Import::Auto);
    assert!(e.lock().view.note.as_ref().unwrap().1.contains(KEPT));
}

#[test]
fn items_that_failed_are_not_forgotten_when_only_runes_go_in() {
    let (lcu, c) = Client::start(vec![], 3);
    c.lock().unwrap().no_items = true;
    let (e, v) = lock_in(&home("items-later"), &lcu);
    assert_eq!(v.note, Some((false, "Runes and spells imported. Couldn't import items: League client: Item sets down".into())));
    e.import(Import::Runes);
    assert_eq!(e.lock().view.note, Some((false, "Runes imported. Couldn't import items: League client: Item sets down".into())));
    c.lock().unwrap().no_items = false;
    until("the items arrive", || c.lock().unwrap().sets["itemSets"].as_array().unwrap().len() == 2);
    until("and it's said", || e.lock().view.note.as_ref().is_some_and(|n| n.0));
}

#[test]
fn when_runes_fail_the_note_says_what_did_work() {
    let (lcu, c) = Client::start(vec![], 3);
    c.lock().unwrap().no_runes = true;
    let (_, v) = lock_in(&home("half"), &lcu);
    assert_eq!(v.note, Some((false, "Items and spells imported. Couldn't import runes: League client: Perks service down".into())));
    assert_eq!(c.lock().unwrap().sets["itemSets"].as_array().unwrap().len(), 2);
}

#[test]
fn runes_arrive_by_themselves_once_there_is_room() {
    let (lcu, c) = Client::start(vec![page(1, "Mine", &[7])], 1);
    let (e, v) = lock_in(&home("retry"), &lcu);
    assert!(!v.note.unwrap().0);
    std::thread::sleep(Duration::from_millis(250));
    assert_eq!(c.lock().unwrap().names(), ["Mine"]);
    c.lock().unwrap().slots = 2; // The player made room.
    until("the page is there", || c.lock().unwrap().names() == ["Mine", TITLE]);
    until("the retries end", || !e.lock().retrying);
    assert!(e.lock().view.note.as_ref().unwrap().0);
}

#[test]
fn a_swap_while_an_import_is_retried_gets_its_runes_too() {
    let (d, (lcu, c)) = (home("retry-swap"), Client::start(vec![page(1, "Mine", &[7])], 1));
    save_old(&d, &key(267, "ranked", "top"), "16.24.1", AATROX, 60);
    let (e, v) = lock_in(&d, &lcu);
    assert!(!v.note.unwrap().0);
    until("it is being retried", || e.lock().retrying);
    e.picked(Pick { locked: true, ..pick(267) });
    until("the new champion has no room either", || e.lock().view.note.as_ref().is_some_and(|n| !n.0));
    std::thread::sleep(RETRY * 3);
    c.lock().unwrap().slots = 2;
    until("the new champion's page is there", || c.lock().unwrap().names() == ["Mine", "Hexlite: Champ 267 Top"]);
}

#[test]
fn a_background_refresh_leaves_spells_the_player_picked_alone() {
    let (lcu, c) = Client::start(vec![], 3);
    let (e, _) = lock_in(&home("spells"), &lcu);
    assert_eq!(c.lock().unwrap().spells, json!({"spell1Id": 14, "spell2Id": 4}));
    c.lock().unwrap().spells = json!("their own");
    e.import(Import::Auto);
    assert_eq!(c.lock().unwrap().spells, "their own");
    // Another lane needs other spells.
    e.lock().view.position = "jungle".into();
    e.import(Import::Auto);
    assert_ne!(c.lock().unwrap().spells, "their own");
}

#[test]
fn names_and_messages_read_like_english() {
    for (c, lane, t) in [("Ahri", "mid", "Hexlite: Ahri Mid"), ("Kai'Sa", "adc", "Hexlite: Kai'Sa Bot"), ("Ashe", "aram", "Hexlite: Ashe ARAM")] { assert_eq!(title(c, lane), t) }
    assert_eq!((list(&["runes"]), list(&["runes", "items"]), list(&["runes", "items", "spells"])), ("runes".into(), "runes and items".into(), "runes, items and spells".into()));
}
