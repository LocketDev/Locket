use super::*;

#[test]
fn a_champions_pictures_are_its_own_skin_and_its_builds() {
    let st = Statics { version: "1.1".into(), champions: [(266, ("Aatrox".into(), "Aatrox.png".into()))].into(), ..Default::default() };
    let b = Build { boots: vec![3047], core: vec![3071], ..Default::default() };
    let has = |skin: i64, what: &str| drawn_with(&st, 266, skin, &b).iter().any(|p| p.ends_with(what));
    assert!(has(266_007, "Aatrox_7.jpg") && has(0, "Aatrox_0.jpg") && has(103_005, "Aatrox_0.jpg"), "the skin can still be the last champion's");
    assert!(["champion/Aatrox.png", "item/3047.png", "item/3071.png"].iter().all(|p| has(0, p)));
}

/// Between games, with these champions played today.
fn idle(home: &std::path::Path, url: &str, played: &[(i64, &str)]) -> Arc<Engine> {
    for (n, (c, lane)) in played.iter().enumerate() { pool::add(home, *c, lane, cache::now() - n as u64 * 3600) }
    let e = with(home, url, false);
    e.lock().view.phase = Phase::Idle;
    e
}

fn readied(e: &Arc<Engine>) {
    e.get_ready(Duration::from_millis(10));
    for _ in 0..400 { if e.lock().next_ready.is_some() { return } std::thread::sleep(Duration::from_millis(10)) }
    panic!("still getting ready")
}

#[test]
fn the_players_champions_are_ready_before_the_first_pick() {
    let d = home("ready");
    let (url, count) = fake(|_| (200, "", AATROX.into()));
    save_old(&d, &key(267, "ranked", "mid"), "16.24.1", AATROX, 3600); // Fresh, so left alone.
    save_old(&d, &key(268, "ranked", "adc"), "16.23.1", AATROX, 3600); // From before the patch.
    let (lcu, c) = Client::start(vec![], 3);
    c.lock().unwrap().mastery = json!([{"championId": 269, "championPoints": 1000}]);
    save_old(&d, "lane-269", "16.24.1", "jungle", 60);
    let e = idle(&d, &url, &[(266, "top"), (267, "mid"), (268, "adc")]);
    e.lock().lcu = Some(lcu);
    readied(&e);
    assert_eq!(count.load(SeqCst), 3);
    for (c, lane) in [(266, "top"), (268, "adc"), (269, "jungle")] { assert!(e.saved(c, "ranked", lane).unwrap().fresh, "{c}") }
    // Now everything is there: looking again asks nothing, and the pick shows at once.
    e.lock().next_ready = Some(Instant::now());
    readied(&e);
    assert_eq!(count.load(SeqCst), 3);
    e.lock().view.phase = Phase::Select;
    e.picked(pick(266));
    assert!(e.lock().view.build.is_some());
}

#[test]
fn a_champion_you_add_is_ready_too_and_one_you_take_off_is_not() {
    let d = home("yours");
    let (url, _) = fake(|_| (200, "", AATROX.into()));
    let e = idle(&d, &url, &[(266, "top"), (267, "mid")]);
    cache::save(&d, "pool", "16.24.1", &json!([[266, "top"], [267, "mid"]]).to_string());
    let list = || { let v = e.lock().view.clone(); (v.ready.iter().map(|r| r.0).collect::<Vec<_>>(), v.added) };
    let look = |c: i64, lane: &str, on| { { let mut i = e.lock(); (i.view.pick.champion, i.view.position) = (c, lane.into()) } e.keep(on) };
    look(268, "", true);
    assert_eq!(pool::own(&d), [], "not before its lane is known");
    look(268, "adc", true);
    look(267, "mid", false);
    assert_eq!(list(), (vec![266, 268], 1));
    readied(&e);
    assert!(e.saved(268, "ranked", "adc").is_some() && e.saved(267, "ranked", "mid").is_none());
    assert_eq!(list(), (vec![266, 268], 1), "also after the next look at what you play");
    assert!(e.forget());
    assert_eq!(list(), (vec![266, 267], 0));
}

#[test]
fn getting_ready_stops_for_champ_select_and_for_errors() {
    let six: Vec<_> = (266..272).map(|c| (c, "top")).collect();
    let (url, count) = fake(|_| { std::thread::sleep(Duration::from_millis(150)); (200, "", AATROX.into()) });
    let e = idle(&home("interrupted"), &url, &six);
    e.get_ready(Duration::from_millis(10));
    std::thread::sleep(Duration::from_millis(230));
    e.lock().view.phase = Phase::Select;
    std::thread::sleep(Duration::from_millis(500));
    assert!((1..=2).contains(&count.load(SeqCst)), "{count:?}");
    // OP.GG down: one try and its one retry, then a long rest.
    let (url, count) = fake(|_| (500, "", String::new()));
    let e = idle(&home("resting"), &url, &six);
    readied(&e);
    assert_eq!(count.load(SeqCst), 2);
    assert!(e.lock().next_ready.unwrap() > Instant::now() + Duration::from_secs(1000));
    // Never in a game.
    { let mut i = e.lock(); i.view.phase = Phase::Game; i.next_ready = Some(Instant::now()) }
    e.get_ready(Duration::ZERO);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(count.load(SeqCst), 2);
}

#[test]
fn matchups_are_ready_before_the_first_pick() {
    let d = home("study");
    let log = Arc::new(Mutex::new(vec![]));
    let e = mids(&d, &real(log.clone()));
    e.lock().view.phase = Phase::Idle;
    let pool = [(AHRI, "mid".to_string()), (YASUO, "mid".into())];
    e.study_pool(&pool, "16.24.1", Duration::ZERO, &|| true).unwrap();
    let asked = log.lock().unwrap().clone();
    assert!(asked.len() <= 8 && asked.iter().any(|a| a.starts_with("ahri-")) && asked.iter().any(|a| a.starts_with("yasuo-")), "{asked:?}");
    e.study_pool(&pool, "16.24.1", Duration::ZERO, &|| true).unwrap();
    assert_eq!(log.lock().unwrap().len(), asked.len(), "everything is there");
    cache::save(&d, "pool", "16.24.1", &json!(pool).to_string());
    e.list_ready();
    let ready = e.lock().view.ready.clone();
    let spread = |c| ready.iter().find(|r| r.0 == c).unwrap().2.as_ref().unwrap().spread;
    assert!(spread(AHRI) < 1.7 && spread(YASUO) > 2.2);
    // A game or champ select stops it.
    e.study_pool(&[(GALIO, "mid".into())], "16.24.1", Duration::ZERO, &|| false).unwrap();
    assert_eq!(log.lock().unwrap().len(), asked.len());
}
