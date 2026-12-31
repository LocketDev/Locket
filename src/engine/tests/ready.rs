use super::*;

#[test]
fn a_champions_pictures_are_its_own_skin_and_its_builds() {
    let st = Statics { version: "1.1".into(), champions: [(266, ("Aatrox".into(), "Aatrox.png".into()))].into(), ..Default::default() };
    let b = Build { boots: vec![3047], core: vec![3071], ..Default::default() };
    let has = |skin: i64, what: &str| drawn_with(&st, 266, skin, &b).iter().any(|p| p.ends_with(what));
    assert!(has(266_007, "Aatrox_7.jpg") && has(0, "Aatrox_0.jpg") && has(103_005, "Aatrox_0.jpg"), "the skin can still be the last champion's");
    assert!(["champion/Aatrox.png", "item/3047.png", "item/3071.png"].iter().all(|p| has(0, p)));
}

#[test]
fn whom_you_may_meet_is_known_before_their_lane_is_on_screen() {
    let e = mids(&home("may-meet"), &real(Arc::new(Mutex::new(vec![]))));
    let locked = |champion| Pick { locked: true, ..at_mid(champion) };
    e.picked(at_mid(AHRI));
    let all = e.may_meet();
    assert!(all.len() == 8 && !all.contains(&AHRI), "the lane's commonest: {all:?}");
    // One in another lane: he can still turn out to be yours.
    e.drafted(vec![64], Board::default());
    assert_eq!((e.may_meet()[0], e.may_meet().len()), (64, 9));
    // Theirs is fetched first, and one that's there is passed over.
    let art = |c: i64| format!("cdn/img/champion/centered/{c}_0.jpg");
    { let mut i = e.lock(); let mut st = Statics::default(); st.champions = [64, all[0]].map(|c| (c, (String::new(), format!("{c}.png")))).into(); i.view.statics = Some(Arc::new(st)) }
    assert_eq!((e.next_foe(|_| true), e.next_foe(|p| *p != art(64)), e.next_foe(|_| false)), (Some(art(64)), Some(art(all[0])), None));
    e.picked(locked(AHRI));
    assert_eq!(e.may_meet(), all,"locked in first, and still nobody in your lane");
    e.drafted(vec![64, SYNDRA], Board::default());
    until("he's in your lane", || e.versus().is_some());
    assert!(e.may_meet().is_empty(), "the window gets his");
    e.lock().view.phase = Phase::Game;
    assert!(e.may_meet().is_empty());
}

#[test]
fn everyones_art_comes_in_the_order_you_meet_them() {
    let e = mids(&home("everyone"), &real(Arc::new(Mutex::new(vec![]))));
    let all = e.by_meeting(&[(AHRI, "mid".into())], vec![SYNDRA, AHRI, 99_999]);
    let mids = e.common(AHRI, "mid", usize::MAX);
    assert_eq!(all[..mids.len()], mids);
    assert_eq!(all.iter().filter(|c| **c == SYNDRA).count(), 1);
    assert!(all.ends_with(&[AHRI, 99_999]), "and nobody is left out: {all:?}");
}

/// Our site with today's file and nothing else, counting how often that's asked for.
fn site(lines: Vec<String>) -> (String, Arc<AtomicUsize>) {
    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    (serve(move |what, _| if what.ends_with("/v1/all") { seen.fetch_add(1, SeqCst); (200, "etag: \"a\"\r\n", ahead::tests::file(&lines)) } else { (503, "", String::new()) }), count)
}
fn at_site(e: Arc<Engine>, url: &str) -> Arc<Engine> { let Ok(mut e) = Arc::try_unwrap(e) else { panic!("in use") }; e.opgg.shared = url.into(); Arc::new(e) }
/// Aatrox's build for these, whom they meet, and where they're played.
fn day() -> Vec<String> {
    let mut lanes = crate::draft::Lanes::default();
    for c in [266, 238, 103] { lanes.0.entry(c).or_default()[1] = (9000, 4500) }
    vec![ahead::tests::build(&key(266, "ranked", "mid"), AATROX), "vs-266-mid\t[[238,1000,600],[103,900,400]]".into(), "vs-238-mid\t[[266,1000,400]]".into(), format!("lanes\t{}", lanes.save())]
}

#[test]
fn a_champion_never_picked_before_is_there_at_once_with_opgg_down() {
    let d = home("everything");
    let (url, count) = site(day());
    let e = at_site(against(&d, DEAD), &url);
    e.lock().view.phase = Phase::Idle;
    e.get_everything();
    e.get_everything();
    assert_eq!(count.load(SeqCst), 1, "today's is there");
    // Into a draft: the build and how the lane goes are there before anybody could have answered.
    e.lock().view.phase = Phase::Select;
    e.picked(mid());
    { let i = e.lock(); assert!(i.view.build.as_ref().is_some_and(|b| b.core == [6692, 6610, 6333]) && !i.view.loading, "nothing to ask for") }
    e.drafted(with_others(&[238]), Board::default());
    let v = e.versus().expect("Zed is known");
    assert_eq!((v.enemy, v.matchup.as_ref().map(|m| m.games)), (238, Some(1000)));
    // It's as good as asked for just now, so nothing is said about its age.
    assert!(settled(&e).note.is_none());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn it_comes_during_the_first_draft_too() {
    let d = home("everything-late");
    let (url, _) = site(day());
    let (down, asked) = fake(|_| (503, "", String::new()));
    let e = at_site(against(&d, &down), &url);
    e.picked(Pick { locked: true, ..mid() });
    until("OP.GG is down and nothing is saved", || { let i = e.lock(); i.view.build.is_none() && i.view.note.is_some() });
    e.get_everything();
    until("the build is there", || { let i = e.lock(); i.view.build.is_some() && !i.view.loading && i.view.note.is_none() });
    // And OP.GG isn't asked for it any more.
    settled(&e);
    let builds = asked.load(SeqCst);
    std::thread::sleep(RETRY * 5);
    assert!(e.lock().view.build.is_some() && asked.load(SeqCst) <= builds + 1, "{builds}, then {}", asked.load(SeqCst));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn yesterdays_file_is_shown_and_asked_about_again() {
    let d = home("everything-old");
    ahead::tests::save(&d, 13 * 3600, "16.24.1", &[(&key(266, "ranked", "top"), AATROX), ("vs-266-top", "[[238,1000,600]]")]);
    let (url, count) = fake(|_| (200, "", other()));
    let e = with(&d, &url, false);
    e.picked(pick(266));
    { let i = e.lock(); assert!(i.view.build.as_ref().is_some_and(|b| b.core[0] == 6692) && i.view.loading, "there at once, and looked at again") }
    assert_eq!(settled(&e).build.unwrap().core[0], 3071);
    assert_eq!(count.load(SeqCst), 1);
    // From then on what OP.GG said since goes first.
    assert_eq!(e.saved(266, "ranked", "top").unwrap().build.core[0], 3071);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_file_is_left_alone_during_a_game_and_when_our_site_has_none() {
    let d = home("everything-not");
    let (url, count) = site(vec![]); // Half made: nothing to keep.
    let e = at_site(against(&d, DEAD), &url);
    e.lock().view.phase = Phase::Game;
    e.get_everything();
    assert_eq!(count.load(SeqCst), 0);
    e.lock().view.phase = Phase::Idle;
    e.get_everything();
    e.get_everything();
    assert_eq!((count.load(SeqCst), ahead::have(&d).is_none()), (1, true), "and not asked for again at once");
    // Without our cache there's nobody to ask.
    let none = against(&d, DEAD);
    none.get_everything();
    assert!(none.everything.lock().unwrap().is_none());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn todays_file_leaves_nothing_to_ask_about_your_champions_builds() {
    let d = home("everything-pool");
    let (url, count) = fake(|_| (200, "", AATROX.into()));
    ahead::tests::save(&d, 23 * 3600, "16.24.1", &[(&key(266, "ranked", "top"), AATROX), (&key(267, "ranked", "mid"), AATROX)]);
    let e = idle(&d, &url, &[(266, "top"), (267, "mid"), (268, "adc")]);
    readied(&e);
    assert_eq!(count.load(SeqCst), 1, "only the one that isn't in it");
    let _ = std::fs::remove_dir_all(d);
}

/// Between games, with these champions played today.
fn idle(home: &std::path::Path, url: &str, played: &[(i64, &str)]) -> Arc<Engine> {
    for (n, (c, lane)) in played.iter().enumerate() { pool::add(home, *c, lane, cache::now() - n as u64 * 3600) }
    // These fake champions are mainly played where the test takes them.
    let mut lanes = crate::draft::Lanes::default();
    for &(c, lane) in played { if let Some(l) = crate::draft::lane(lane) { lanes.0.entry(c).or_default()[l] = (1000, 500) } }
    if !lanes.0.is_empty() { save_old(home, "lanes", "16.24.1", &lanes.save(), 60); }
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

/// Your last game was a custom one before Locket stopped counting them: the lane list decides, not that pick.
#[test]
fn lanes_are_asked_for_before_your_champions_are_lined_up() {
    let d = home("lanes-first");
    pool::add(&d, 266, "adc", cache::now());
    let asked = Arc::new(Mutex::new(vec![]));
    let see = asked.clone();
    let url = serve(move |_, body| {
        let lanes = body.contains("lane_meta");
        see.lock().unwrap().push(lanes);
        let text = if lanes {
            // Champ 266 is a mid laner, not bot.
            "class L: data\nclass Data: positions\nclass Positions: top,mid,jungle,adc,support\nclass Top: champion,play,win\n\nL(Data(Positions([],[Top(\"Champ 266\",9000,4500)],[],[Top(\"Champ 266\",10,5)],[])))".to_string()
        } else { AATROX.to_string() };
        (200, "", json!({"result": {"content": [{"text": text}]}}).to_string())
    });
    let e = with(&d, &url, true);
    e.lock().view.phase = Phase::Idle;
    readied(&e);
    assert_eq!(asked.lock().unwrap().first(), Some(&true), "the lane list is asked for first");
    let pool: Vec<(i64, String)> = serde_json::from_str(&cache::load(&d, "pool").unwrap().text).unwrap();
    assert_eq!(pool, [(266, "mid".to_string())]);
    assert!(e.saved(266, "ranked", "mid").is_some());
}

/// Locket starts with Windows and League right after it: the client answers, but doesn't know who you are yet.
#[test]
fn a_client_that_is_still_starting_is_waited_for() {
    let (url, _) = fake(|_| (200, "", AATROX.into()));
    let (lcu, c) = Client::start(vec![], 3);
    let e = idle(&home("starting"), &url, &[]);
    e.lock().lcu = Some(lcu);
    e.get_ready(Duration::from_millis(100));
    std::thread::sleep(Duration::from_millis(250));
    c.lock().unwrap().mastery = json!([{"championId": 269, "championPoints": 9000}]);
    until("your champion is there", || e.lock().view.ready.iter().any(|r| r.0 == 269));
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

/// Locket is new, or was closed for a week: what was played meanwhile is on the first screen all the same.
#[test]
fn your_last_games_are_there_from_the_first_day() {
    let d = home("last-games");
    let (url, _) = fake(|_| (200, "", AATROX.into()));
    let game = |id: i64, c: i64, won: bool| json!({"gameId": id, "gameCreation": (cache::now() - id as u64 * 7200) * 1000, "gameDuration": 1800, "gameMode": "CLASSIC", "queueId": 420, "participants": [{"championId": c, "teamId": 100, "stats": {"win": won}}]});
    let (lcu, c) = Client::start(vec![], 3);
    { let mut c = c.lock().unwrap();
      c.games = json!({"games": {"games": [game(1, AHRI, true), game(2, AHRI, false), game(3, AHRI, true)]}});
      c.whole = json!({"participants": [{"championId": AHRI, "teamId": 100}, {"championId": ZED, "teamId": 200}], "participantIdentities": [{"player": {"gameName": "Someone"}}]});
      c.mastery = json!([{"championId": 17, "championPoints": 900}]); }
    // Two tries in the Practice Tool, from when those still counted.
    let e = idle(&d, &url, &[(17, "top"), (17, "mid")]);
    e.lock().lcu = Some(lcu);
    readied(&e);
    let v = e.lock().view.clone();
    assert_eq!((v.recent.len(), v.recent[0].id, v.recent[0].enemy, v.recent[0].lane.as_str()), (3, 1, ZED, "mid"));
    assert_eq!((v.ready[0].0, v.you.records[&AHRI]), (AHRI, Record { wins: 2, losses: 1 }));
    assert_eq!(v.ready.iter().filter(|r| r.0 == 17).count(), 1);
    assert!(!std::fs::read_to_string(d.join("history.json")).unwrap().contains("Someone"));
    assert!(e.forget());
    e.lock().next_ready = Some(Instant::now());
    readied(&e);
    assert!(e.lock().view.recent.is_empty(), "deleted games don't come back");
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
