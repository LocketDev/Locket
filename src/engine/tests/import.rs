use super::*;

#[test]
fn the_item_set_is_laid_out_like_blitzs() {
    let b = Build { starter: vec![1055, 2003, 2003], boots: vec![3047, 3006], core: vec![6692, 6610, 6333],
        late: [vec![6333, 3053], vec![3053, 6672], vec![]], ..Default::default() };
    let st = Statics::default();
    let _ = st.item_parts.set(HashMap::from([(6692, vec![1037, 1036]), (3047, vec![1001]), (3075, vec![1031, 1029, 1029]), (6610, vec![1042, 1036]), (6333, vec![1043])]));
    let slots = vec![vec![(6692, 1000), (6655, 200), (1036, 100), (3047, 50), (3157, 40)], vec![(6610, 500), (3053, 80)], vec![(6333, 300), (3152, 20)]];
    let s = item_set(&title("Aatrox", "top"), 266, 11, &b, &[3075, 3123], &slots, &st, Some(3869));
    let blocks = s["blocks"].as_array().unwrap();
    assert_eq!(blocks.iter().map(|b| b["type"].as_str().unwrap()).collect::<Vec<_>>(), ["Starting Items", "Core Build Order", "Core Final Build", "Situational items that are also good", "Boots Options"]);
    fn ids(block: &Value) -> Vec<&str> { block["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap()).collect() }
    // Starting items, duplicates folded into a count.
    let counts = |n: usize| blocks[n]["items"].as_array().unwrap().iter().map(|i| (i["id"].as_str().unwrap(), i["count"].as_i64().unwrap())).collect::<Vec<_>>();
    assert_eq!(counts(0), [("1055", 1), ("2003", 2)]);
    // What each of the first three is made of, then the item itself.
    assert_eq!(counts(1), [("1037", 1), ("1036", 1), ("6692", 1), ("1001", 1), ("3047", 1), ("1031", 1), ("1029", 2), ("3075", 1)]);
    // Six at most, with the support quest at index 2.
    assert_eq!(ids(&blocks[2]), ["6692", "3047", "3869", "3075", "6610", "6333"]);
    // What had no place, other choices for each, without main items, their components or boots.
    assert_eq!(ids(&blocks[3]), ["3123", "3053", "6655", "3157", "6672"]);
    assert_eq!(ids(&blocks[4]), ["3047", "3006"]);
    let uid = s["uid"].as_str().unwrap();
    assert_eq!(uid.split('-').map(str::len).collect::<Vec<_>>(), [8, 4, 4, 4, 12]);
    assert_eq!(uid.as_bytes()[14], b'4');
    assert!(uid.chars().all(|c| c.is_ascii_hexdigit() || c == '-'));
    assert_ne!(uid, item_set(&title("Aatrox", "top"), 266, 11, &b, &[], &[], &st, None)["uid"].as_str().unwrap());
    // An empty build produces no blocks, even with a quest.
    assert_eq!(item_set(&title("Aatrox", "top"), 266, 11, &Build::default(), &[], &[], &st, Some(3869))["blocks"], json!([]));
    // The quest goes into the core build block, at index 2.
    assert_eq!(item_set(&title("Leona", "support"), 89, 11, &b, &[], &[], &st, Some(3869))["blocks"][2]["items"][2]["id"], "3869");
}

/// Lissandra mid, 11 seconds from lock-in to loading: before her guide is used there's one situational item, with it there are six.
#[test]
fn the_usual_guide_fills_the_situational_items() {
    let b = Build { boots: vec![3020], core: vec![3118, 4645, 3157], late: [vec![3089, 3157, 4645], vec![3135, 3089, 3157], vec![3135, 4646, 3089]], ..Default::default() };
    let slots = vec![vec![(3118, 4025), (2503, 1349), (6655, 694), (3152, 49)], vec![(4645, 2971), (3157, 1198), (3152, 462), (4005, 345), (4646, 218)], vec![(3157, 1879), (4645, 717), (3089, 483), (4646, 109), (3041, 102)]];
    let more = |slots: &[Vec<(i64, i64)>]| {
        let s = item_set("x", 127, 11, &b, &[], slots, &Statics::default(), None);
        let block = s["blocks"].as_array().unwrap().iter().find(|b| b["type"] == "Situational items that are also good").unwrap().clone();
        block["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(more(&[]), ["4646"]);
    assert_eq!(more(&slots), ["2503", "6655", "3152", "4005", "4646", "3041"]);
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

/// Mel's build from Blitz still in the shop while you play Ekko.
#[test]
fn blitzs_leftover_item_sets_go_and_nobody_elses() {
    let league = home("blitz-left");
    let dir = league.join("Config/Global/Recommended");
    clear_blitz(&league);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, title) in [("!!!blitz-0.json", "Blitz: AP Mel"), ("!!!blitz-1.json", "Blitz: Poke Mel"), ("RIOT_ItemSet_1.json", "Blitz: copied by you"), ("blitz-mine.json", "My set")] {
        std::fs::write(dir.join(file), json!({"title": title}).to_string()).unwrap();
    }
    std::fs::write(dir.join("blitz-broken.json"), "{").unwrap();
    clear_blitz(&league);
    let mut left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    left.sort();
    assert_eq!(left, ["RIOT_ItemSet_1.json", "blitz-broken.json", "blitz-mine.json"]);
}

/// Locked in on Lissandra, with Electrocute and Comet to choose from: League's own menus have both, and nothing of the last champion.
#[test]
fn every_build_of_your_champion_goes_into_league() {
    let (lcu, c) = Client::start(vec![page(1, "Mine", &[7]), page(2, "Locket: Mel Mid", &[8])], 5);
    c.lock().unwrap().sets = json!({"itemSets": [{"title": "My set"}, {"title": "Locket: Mel Mid"}]});
    let (e, _) = lock_in(&home("all-builds"), &lcu);
    let titles = || c.lock().unwrap().sets["itemSets"].as_array().unwrap().iter().map(|s| s["title"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(c.lock().unwrap().names(), ["Mine", TITLE]);
    assert_eq!(titles(), ["My set", TITLE]);
    let p = |key| Page { primary_style: 8200, sub_style: 8100, primary: vec![key, 8226, 8210, 8237], secondary: vec![8139, 8106], shards: vec![5008, 5008, 5001], games: 300, wins: 150 };
    { let mut i = e.lock();
      let mut st = Statics { version: "16.24.1".into(), champions: [(266, ("Champ 266".to_string(), String::new()))].into(), ..Default::default() };
      st.runes = [(8229, ("Arcane Comet".to_string(), String::new(), 0)), (8010, ("Conqueror".to_string(), String::new(), 0))].into();
      i.view.statics = Some(Arc::new(st));
      i.view.advice = Arc::new(Advice { pages: vec![p(8229)], ..Default::default() }); }
    e.import(Import::Items);
    assert_eq!(c.lock().unwrap().names(), ["Mine", TITLE, "Locket: Champ 266 Arcane Comet"]);
    assert_eq!(titles(), ["My set", TITLE], "they buy the same, so one set is enough");
    // Choosing it in Locket: the first page has it now, and the other is there to go back to.
    e.set_page(Some(p(8229)));
    until("they changed places", || {
        let c = c.lock().unwrap();
        let mut now: Vec<_> = c.pages[1..].iter().map(|p| (p["name"].as_str().unwrap(), p["selectedPerkIds"][0].as_i64().unwrap())).collect();
        now.sort();
        now == [("Locket: Champ 266 Conqueror", 8010), (TITLE, 8229)]
    });
}

/// The same matchup as yesterday: everything is saved, so the enemy's pages are known while the first import still runs.
#[test]
fn pages_that_come_during_the_import_go_in_after_it() {
    let (lcu, c) = Client::start(vec![], 5);
    let (e, _) = lock_in(&home("during"), &lcu);
    let p = Page { primary_style: 8200, sub_style: 8100, primary: vec![8229, 8226, 8210, 8237], secondary: vec![8139, 8106], shards: vec![5008, 5008, 5001], games: 300, wins: 150 };
    let st = Statics { version: "16.24.1".into(), champions: [(266, ("Champ 266".to_string(), String::new()))].into(), runes: [(8229, ("Arcane Comet".to_string(), String::new(), 0))].into(), ..Default::default() };
    e.lock().view.statics = Some(Arc::new(st));
    let going_on = c.lock().unwrap(); // League takes its time.
    e.import_later(Import::Auto);
    std::thread::sleep(Duration::from_millis(80));
    e.lock().view.advice = Arc::new(Advice { pages: vec![p], ..Default::default() });
    drop(going_on);
    until("the other page is there too", || c.lock().unwrap().names() == [TITLE, "Locket: Champ 266 Arcane Comet"]);
}

/// Locked in on Aatrox with a fresh saved build, so no OP.GG is needed.
fn lock_in(home: &Home, lcu: &Lcu) -> (Arc<Engine>, View) {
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
    // Choosing a rune page in Locket means it.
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

/// Kayn in the jungle, last played the way whose keystone this is. His guide, which says what his ways are, isn't here yet.
fn kayn(d: &Home, url: &str, lcu: Lcu) -> (Arc<Engine>, &'static str) {
    let e = quick(d, url);
    let st = Statics { version: "16.24.1".into(), champions: [(141, ("Kayn".to_string(), String::new()))].into(), ..Default::default() };
    { let mut i = e.lock(); i.view.statics = Some(Arc::new(st)); i.lcu = Some(lcu); i.settings = Settings { runes: true, items: true, spells: true, popup: false, show: false, ..Settings::default() } }
    let t = styles::KAYN;
    let way = styles::of(141, "jungle", &styles::slots(t), &styles::firsts(t), &counter::buys(t).unwrap(), &counter::pages(t)).into_iter().find(|s| s.page.as_ref().is_some_and(|p| p.primary[0] == 8128)).unwrap();
    styles::choose(d, 141, "jungle", Some(Chosen::Style(way.name.into())));
    (e, way.name)
}
fn kayns_guide(d: &Home) {
    let t = styles::KAYN;
    let guide = Extra { tip: String::new(), buys: counter::buys(t).unwrap(), pages: counter::pages(t), slots: styles::slots(t), firsts: styles::firsts(t) };
    cache::save(d, &guide_key(141, 64, draft::lane("jungle").unwrap()), "16.24.1", &guide.save());
}
fn jungle() -> Pick { Pick { locked: true, position: "jungle".into(), ..pick(141) } }
fn way(e: &Engine) -> Option<&'static str> { e.lock().view.play.style().map(|s| s.name) }

/// League's client answers nothing while you lock in, and only then the guide comes.
#[test]
fn what_you_chose_last_time_still_counts_after_an_import_that_failed() {
    let (d, (lcu, c)) = (home("recall-failed"), Client::start(vec![], 5));
    { let mut c = c.lock().unwrap(); (c.no_runes, c.no_items, c.no_spells) = (true, true, true); }
    save_old(&d, &key(141, "ranked", "jungle"), "16.24.1", AATROX, 60);
    let (e, name) = kayn(&d, DEAD, lcu);
    e.picked(jungle());
    until("nothing went in", || e.lock().view.note.as_ref().is_some_and(|n| n.1.starts_with("Couldn't import")));
    kayns_guide(&d);
    e.advise();
    assert_eq!(way(&e), Some(name));
    { let mut c = c.lock().unwrap(); (c.no_runes, c.no_items, c.no_spells) = (false, false, false); }
    until("its runes are in", || c.lock().unwrap().pages.iter().any(|p| p["current"] == true && p["selectedPerkIds"][0] == 8128));
}

#[test]
fn what_you_chose_last_time_still_counts_after_opgg_was_down() {
    let (d, (lcu, c)) = (home("recall-down"), Client::start(vec![], 5));
    let back = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let up = back.clone();
    let (url, _) = fake(move |_| if up.load(SeqCst) { (200, "", AATROX.into()) } else { (500, "", String::new()) });
    let (e, name) = kayn(&d, &url, lcu);
    e.picked(jungle());
    until("OP.GG is down", || e.lock().view.note.as_ref().is_some_and(|n| !n.0));
    kayns_guide(&d);
    e.advise();
    assert_eq!(way(&e), Some(name));
    back.store(true, SeqCst);
    until("its runes are in", || c.lock().unwrap().pages.iter().any(|p| p["current"] == true && p["selectedPerkIds"][0] == 8128));
}

/// The guide comes while the popular build is still on its way into a slow client.
#[test]
fn what_you_chose_last_time_goes_in_when_it_is_known_during_the_import() {
    let (d, (lcu, c)) = (home("recall-during"), Client::start(vec![], 5));
    save_old(&d, &key(141, "ranked", "jungle"), "16.24.1", AATROX, 60);
    let (e, name) = kayn(&d, DEAD, lcu);
    let slow = c.lock().unwrap();
    e.picked(jungle());
    until("it's going in", || e.importing.try_lock().is_err());
    std::thread::sleep(Duration::from_millis(100));
    kayns_guide(&d);
    e.advise();
    assert_eq!(way(&e), Some(name));
    drop(slow);
    until("its runes are in", || c.lock().unwrap().pages.iter().any(|p| p["current"] == true && p["selectedPerkIds"][0] == 8128));
    assert_eq!(way(&e), Some(name));
}

/// The popular build is in: the runes you have on never change by themselves.
#[test]
fn what_went_in_stays_when_the_guide_comes_later() {
    let (d, (lcu, c)) = (home("recall-in"), Client::start(vec![], 5));
    save_old(&d, &key(141, "ranked", "jungle"), "16.24.1", AATROX, 60);
    let (e, _) = kayn(&d, DEAD, lcu);
    e.picked(jungle());
    until("it's in", || e.lock().view.note.as_ref().is_some_and(|n| n.0));
    kayns_guide(&d);
    e.advise();
    assert_eq!(way(&e), None);
    assert!(c.lock().unwrap().pages.iter().all(|p| p["current"] != true || p["selectedPerkIds"][0] == 8010));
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
fn a_retry_leaves_what_went_in_alone() {
    let (lcu, c) = Client::start(vec![page(1, "Mine", &[7])], 1);
    let (e, v) = lock_in(&home("retry-same"), &lcu);
    assert!(!v.note.unwrap().0);
    until("it is being retried", || e.lock().retrying);
    let log = c.lock().unwrap().log.clone();
    assert_eq!(log.iter().filter(|l| l.starts_with("PUT /lol-item-sets/")).count(), 1, "{log:?}");
    assert_eq!(log.iter().filter(|l| l.starts_with("PATCH ")).count(), 1, "{log:?}");
    std::thread::sleep(RETRY * 3);
    assert_eq!(c.lock().unwrap().log, log, "a retry only asks again for the runes");
    c.lock().unwrap().slots = 2;
    until("the page is there", || c.lock().unwrap().names() == ["Mine", TITLE]);
    until("the retries end", || !e.lock().retrying);
}

#[test]
fn a_retry_for_items_leaves_runes_alone() {
    let (lcu, c) = Client::start(vec![], 3);
    c.lock().unwrap().no_items = true;
    let (e, v) = lock_in(&home("retry-items"), &lcu);
    assert!(!v.note.unwrap().0);
    until("it is being retried", || e.lock().retrying);
    let (pages, puts, log) = { let c = c.lock().unwrap(); (c.log.iter().filter(|l| l.starts_with("POST /lol-perks/") || l.starts_with("PUT /lol-perks/")).count(), c.log.iter().filter(|l| l.starts_with("PUT /lol-item-sets/")).count(), c.log.clone()) };
    assert!(pages >= 1, "{log:?}");
    until("items are tried again", || c.lock().unwrap().log.iter().filter(|l| l.starts_with("PUT /lol-item-sets/")).count() > puts);
    let after = c.lock().unwrap().log.clone();
    assert_eq!(after.iter().filter(|l| l.starts_with("POST /lol-perks/") || l.starts_with("PUT /lol-perks/")).count(), pages, "{after:?}");
    c.lock().unwrap().no_items = false;
    until("the items arrive", || c.lock().unwrap().sets["itemSets"].as_array().unwrap().len() == 2);
    until("the retries end", || !e.lock().retrying);
}

#[test]
fn a_retry_keeps_the_kept_page_and_what_went_in() {
    let (d, (lcu, c)) = (home("retry-kept"), Client::start(vec![page(1, "Mine", &[7])], 3));
    lock_in(&d, &lcu);
    c.lock().unwrap().pages[1]["selectedPerkIds"][1] = json!(9999);
    c.lock().unwrap().no_items = true;
    let (e, v) = lock_in(&d, &lcu);
    let note = v.note.unwrap();
    assert!(!note.0 && note.1.contains(KEPT) && note.1.contains("Couldn't import items"), "{note:?}");
    let puts = || c.lock().unwrap().log.iter().filter(|l| l.starts_with("PUT /lol-item-sets/")).count();
    let before = puts();
    until("items are tried again", || puts() > before);
    let again = e.lock().view.note.clone().unwrap();
    assert!(!again.0 && again.1.contains(KEPT), "a failed retry keeps the page note: {again:?}");
    c.lock().unwrap().no_items = false;
    until("the items arrive", || c.lock().unwrap().sets["itemSets"].as_array().unwrap().len() == 2);
    until("it's said", || e.lock().view.note.as_ref().is_some_and(|n| n.0));
    let note = e.lock().view.note.clone().unwrap();
    assert!(note.1.contains(KEPT), "and so does a successful one: {note:?}");
    until("the retries end", || !e.lock().retrying);
}

#[test]
fn a_retry_that_fails_again_keeps_what_went_in() {
    let (lcu, c) = Client::start(vec![page(1, "Mine", &[7])], 1);
    c.lock().unwrap().no_runes = true;
    let (e, v) = lock_in(&home("retry-note"), &lcu);
    assert!(v.note.as_ref().unwrap().1.starts_with("Items and spells imported"), "{:?}", v.note);
    until("it is being retried", || e.lock().retrying);
    std::thread::sleep(RETRY * 3);
    let note = e.lock().view.note.clone().unwrap();
    assert!(!note.0 && note.1.starts_with("Items and spells imported") && note.1.contains("Couldn't import runes"), "{note:?}");
    c.lock().unwrap().no_runes = false;
    c.lock().unwrap().slots = 2;
    until("the page is there", || c.lock().unwrap().names() == ["Mine", TITLE]);
    until("the retries end", || !e.lock().retrying);
    assert!(e.lock().view.note.as_ref().is_some_and(|n| n.0 && n.1.starts_with("Runes, items and spells imported")), "{:?}", e.lock().view.note);
}

#[test]
fn a_retry_after_a_success_leaves_the_note_alone() {
    let (lcu, _) = Client::start(vec![], 3);
    let (e, v) = lock_in(&home("retry-success"), &lcu);
    assert_eq!(v.note, Some((true, "Runes, items and spells imported".into())));
    e.import(Import::Retry);
    assert_eq!(e.lock().view.note, v.note);
}

#[test]
fn a_retry_with_nothing_left_to_try_clears_the_error() {
    let (lcu, c) = Client::start(vec![], 3);
    let (e, _) = lock_in(&home("retry-handed"), &lcu);
    c.lock().unwrap().no_runes = true;
    // Another rune page is chosen, so the runes do have to be written.
    let p = Page { primary_style: 8100, sub_style: 8200, primary: vec![8112, 8139, 8140, 8106], secondary: vec![8210, 8237], shards: vec![5008, 5008, 5001], games: 300, wins: 150 };
    e.lock().view.choose(Way::Page(p.clone()));
    e.import(Import::Runes);
    let failed = e.lock().view.note.clone().unwrap();
    assert!(!failed.0 && failed.1.starts_with("Couldn't import runes"), "{failed:?}");
    assert_eq!(e.lock().undone.parts.len(), 1);
    // The player picks a page of their own in League before the retry comes, so the runes are no longer ours to write.
    e.lock().view.hand = Some(("My old page".into(), p));
    e.import(Import::Retry);
    assert_eq!(e.lock().view.note, None, "nothing is missing any more");
    assert!(e.lock().undone.parts.is_empty());
}

#[test]
fn a_retry_with_runes_off_clears_the_error() {
    let (lcu, _) = Client::start(vec![], 3);
    let (e, _) = lock_in(&home("retry-off"), &lcu);
    { let mut i = e.lock(); i.view.note = Some((false, "Couldn't import runes: down".into())); i.settings.runes = false; i.undone = Undone { asked: i.asked, parts: vec![("runes", "down".into())], ..Default::default() }; }
    e.import(Import::Retry);
    assert_eq!(e.lock().view.note, None, "nothing is missing any more");
    assert!(e.lock().undone.parts.is_empty());
}

#[test]
fn a_retry_after_two_failures_keeps_their_order() {
    let (lcu, c) = Client::start(vec![], 3);
    { let mut c = c.lock().unwrap(); c.no_items = true; c.no_spells = true; }
    let (e, v) = lock_in(&home("retry-two"), &lcu);
    let note = v.note.unwrap();
    assert!(!note.0 && note.1.starts_with("Runes imported") && note.1.contains("Couldn't import items") && note.1.contains("Couldn't import spells"), "{note:?}");
    c.lock().unwrap().no_items = false;
    until("items are in", || c.lock().unwrap().sets["itemSets"].as_array().unwrap().len() == 2);
    until("the note names what went in", || e.lock().view.note.as_ref().is_some_and(|n| !n.0 && n.1.starts_with("Runes and items imported") && n.1.contains("Couldn't import spells")));
    c.lock().unwrap().no_spells = false;
    until("all of it is in", || e.lock().view.note.as_ref().is_some_and(|n| n.0 && n.1.starts_with("Runes, items and spells imported")));
    until("the retries end", || !e.lock().retrying);
}

#[test]
fn a_spells_only_retry_leaves_runes_and_items_alone() {
    let (lcu, c) = Client::start(vec![], 3);
    c.lock().unwrap().no_spells = true;
    let (e, v) = lock_in(&home("retry-spells"), &lcu);
    assert!(v.note.as_ref().unwrap().1.contains("Couldn't import spells"), "{:?}", v.note);
    until("it is being retried", || e.lock().retrying);
    let (pages, items) = { let c = c.lock().unwrap(); (c.log.iter().filter(|l| l.starts_with("POST /lol-perks/") || l.starts_with("PUT /lol-perks/")).count(), c.log.iter().filter(|l| l.starts_with("PUT /lol-item-sets/")).count()) };
    c.lock().unwrap().no_spells = false;
    until("spells went in", || e.lock().view.note.as_ref().is_some_and(|n| n.0));
    let c = c.lock().unwrap();
    assert_eq!(c.log.iter().filter(|l| l.starts_with("POST /lol-perks/") || l.starts_with("PUT /lol-perks/")).count(), pages);
    assert_eq!(c.log.iter().filter(|l| l.starts_with("PUT /lol-item-sets/")).count(), items);
}

#[test]
fn an_items_retry_leaves_a_pending_rune_edit_alone() {
    let d = home("retry-tuning");
    let e = engine(&d, DEAD);
    { let mut i = e.lock();
      i.view.pick = Pick { locked: true, ..pick(266) };
      i.settings = Settings { runes: true, items: true, spells: false, popup: false, show: false, ..Settings::default() };
      i.tuning = true;
      i.undone = Undone { asked: i.asked, parts: vec![("items", "down".into())], ..Default::default() }; }
    e.import(Import::Retry);
    assert!(e.lock().tuning, "an items-only retry leaves a pending rune edit alone");
    { let mut i = e.lock(); i.tuning = true; i.undone = Undone { asked: i.asked, parts: vec![("runes", "down".into())], ..Default::default() }; }
    e.import(Import::Retry);
    assert!(!e.lock().tuning, "a retry that writes runes settles it");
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
    until("the new champion's page is there", || c.lock().unwrap().names() == ["Mine", "Locket: Champ 267 Top"]);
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
    for (c, lane, t) in [("Ahri", "mid", "Locket: Ahri Mid"), ("Kai'Sa", "adc", "Locket: Kai'Sa Bot"), ("Ashe", "aram", "Locket: Ashe ARAM")] { assert_eq!(title(c, lane), t) }
    assert_eq!((list(&["runes"]), list(&["runes", "items"]), list(&["runes", "items", "spells"])), ("runes".into(), "runes and items".into(), "runes, items and spells".into()));
}

#[test]
fn items_failure_preserves_other_import_state_and_clears_on_recovery() {
    let (lcu, c) = Client::start(vec![], 3);
    c.lock().unwrap().no_runes = true;
    let (e, v) = lock_in(&home("items-keep-runes"), &lcu);
    assert_eq!(v.note, Some((false, "Items and spells imported. Couldn't import runes: League client: Perks service down".into())));
    c.lock().unwrap().no_items = true;
    e.import(Import::Items);
    {
        let i = e.lock();
        let mut parts: Vec<_> = i.undone.parts.iter().map(|p| p.0).collect();
        parts.sort();
        assert_eq!(parts, ["items", "runes"]);
        assert_eq!(i.undone.done, vec!["spells"]);
        assert_eq!(i.view.note.as_ref().unwrap().0, false);
        assert!(i.view.note.as_ref().unwrap().1.starts_with("Spells imported."), "{:?}", i.view.note);
    }
    // Recovering items clears only the items failure and keeps the pending runes failure.
    c.lock().unwrap().no_items = false;
    e.import(Import::Items);
    {
        let i = e.lock();
        assert_eq!(i.undone.parts.iter().map(|p| p.0).collect::<Vec<_>>(), vec!["runes"]);
        assert_eq!(i.undone.done, vec!["items", "spells"]);
        assert_eq!(i.view.note, Some((false, "Items and spells imported. Couldn't import runes: League client: Perks service down".into())));
    }
    // If items were already done and fail alone, the stale items-done label is dropped and cleared once items succeed again.
    c.lock().unwrap().no_runes = false;
    e.import(Import::Auto);
    assert_eq!(e.lock().view.note, Some((true, "Runes and items imported".into())));
    c.lock().unwrap().no_items = true;
    e.import(Import::Items);
    assert_eq!(e.lock().view.note, Some((false, "Runes imported. Couldn't import items: League client: Item sets down".into())));
    c.lock().unwrap().no_items = false;
    e.import(Import::Items);
    assert_eq!(e.lock().view.note, Some((true, "Runes and items imported".into())));
}
