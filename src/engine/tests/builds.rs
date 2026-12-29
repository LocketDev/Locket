use super::*;

#[test]
fn a_fresh_saved_build_shows_at_once_and_asks_nothing() {
    let d = home("fresh");
    save_old(&d, &key(266, "ranked", "top"), "16.24.1", AATROX, 3600);
    let (url, count) = fake(|_| (200, "", other()));
    let e = engine(&d, &url);
    let t = Instant::now();
    e.picked(pick(266));
    let v = e.lock().view.clone();
    assert!(t.elapsed() < Duration::from_millis(100));
    assert_eq!((v.build.unwrap().core[0], v.loading, v.position.as_str(), v.note), (6692, false, "top", None));
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(count.load(SeqCst), 0);
}

#[test]
fn an_old_build_shows_first_and_is_then_replaced() {
    let d = home("old");
    for (patch, age) in [("16.24.1", 13 * 3600), ("16.23.1", 60)] {
        save_old(&d, &key(266, "ranked", "top"), patch, AATROX, age);
        // Not at once, or a busy PC has the new build before the old one is looked at.
        let (url, _) = fake(|_| { std::thread::sleep(Duration::from_millis(300)); (200, "", other()) });
        let e = engine(&d, &url);
        e.picked(pick(266));
        assert_eq!(e.lock().view.build.as_ref().unwrap().core[0], 6692);
        assert_eq!(settled(&e).build.unwrap().core[0], 3071);
        assert_eq!(engine(&d, DEAD).saved(266, "ranked", "top").unwrap().build.core[0], 3071, "saved for next time");
    }
}

/// OP.GG out of reach, with Aatrox top saved two days ago.
fn down(name: &str) -> Arc<Engine> {
    let d = home(name);
    save_old(&d, &key(266, "ranked", "top"), "16.23.1", AATROX, 50 * 3600);
    save_old(&d, "lane-266", "16.23.1", "top", 50 * 3600);
    quick(&d, DEAD)
}

#[test]
fn with_opgg_down_the_saved_build_stays_and_says_how_old_it_is() {
    let e = down("down");
    e.picked(Pick { position: String::new(), ..pick(266) }); // No lane given: the saved main lane.
    let v = settled(&e);
    assert_eq!((v.build.is_some(), v.position.as_str()), (true, "top"));
    assert_eq!(v.note, Some((false, "Couldn't reach OP.GG. Build saved 2 days ago, patch 16.23".into())));
}

// Apart from the one above, so they run at once: Windows takes 2 s to give up on a closed port.
#[test]
fn with_opgg_down_another_champion_never_gets_a_saved_build() {
    let e = down("down-other");
    e.picked(Pick { position: String::new(), ..pick(266) });
    assert!(e.lock().view.build.is_some());
    e.picked(pick(267));
    assert!(e.lock().view.build.is_none());
    let v = settled(&e);
    assert_eq!((v.build.is_none(), v.note), (true, Some((false, "Couldn't reach OP.GG".into()))));
}

#[test]
fn a_damaged_saved_build_is_fetched_again() {
    let d = home("damaged");
    save_old(&d, &key(266, "ranked", "top"), "16.24.1", &AATROX[..300], 60);
    let (url, count) = fake(|_| (200, "", AATROX.into()));
    let e = engine(&d, &url);
    e.picked(pick(266));
    assert!(settled(&e).build.is_some());
    assert_eq!(count.load(SeqCst), 1);
    assert!(e.saved(266, "ranked", "top").unwrap().fresh);
}

#[test]
fn quick_hovering_asks_for_the_last_champion_only() {
    let (url, count) = fake(|_| (200, "", AATROX.into()));
    let e = engine(&home("hover"), &url);
    for n in 0..20 { e.picked(pick(266 + n % 10)); std::thread::sleep(Duration::from_millis(10)) }
    let v = settled(&e);
    assert_eq!((v.pick.champion, v.build.is_some()), (275, true));
    assert!(count.load(SeqCst) <= 2, "{count:?}");
    assert!(e.saved(275, "ranked", "top").is_some());
}

#[test]
fn only_passing_trouble_is_tried_once_more() {
    let busy = |code, header| move |n| if n == 0 { (code, header, String::new()) } else { (200, "", AATROX.to_string()) };
    // At once: nearly all of the time goes to waiting before the second try.
    std::thread::scope(|s| for (name, code, header, ok, asks) in [("500", 500, "", true, 2), ("429", 429, "", true, 2), ("drop", 0, "", true, 2), ("wait", 429, "retry-after: 60\r\n", false, 1)] {
        s.spawn(move || {
            let (url, count) = fake(busy(code, header));
            let e = engine(&home(name), &url);
            e.picked(pick(266));
            assert_eq!((settled(&e).build.is_some(), count.load(SeqCst)), (ok, asks), "{name}");
        });
    });
    let (url, count) = fake(|_| (200, "", "not a build".into()));
    let e = engine(&home("never"), &url);
    e.picked(pick(266));
    assert_eq!((settled(&e).build.is_some(), count.load(SeqCst)), (false, 1));
}

#[test]
fn a_silent_server_is_given_up_on_and_a_game_stops_everything() {
    let (url, count) = fake(|_| { std::thread::sleep(Duration::from_millis(400)); (500, "", String::new()) });
    let e = quick(&home("slow"), &url);
    let t = Instant::now();
    e.picked(pick(266));
    assert_eq!(settled(&e).note, Some((false, "Couldn't reach OP.GG".into())));
    assert!(t.elapsed() < Duration::from_millis(2500));
    assert_eq!(count.load(SeqCst), 1);
    e.lock().view.phase = Phase::Game;
    e.picked(pick(267));
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!((count.load(SeqCst), e.lock().view.loading), (1, false));
}

/// Locked in on a champion that was never saved, while OP.GG is down for a few seconds more than one request takes.
#[test]
fn a_build_that_didnt_come_is_asked_for_until_its_runes_are_in() {
    let (url, count) = fake(|n| if n < 4 { (500, "", String::new()) } else { (200, "", AATROX.into()) });
    let (lcu, c) = Client::start(vec![], 3);
    let e = with(&home("comes-back"), &url, false);
    { let mut i = e.lock(); i.lcu = Some(lcu); i.settings.runes = true }
    e.picked(Pick { locked: true, ..pick(266) });
    until("it says so", || e.lock().view.note.as_ref().is_some_and(|n| !n.0));
    until("the runes are in", || c.lock().unwrap().names() == [TITLE]);
    until("and it's said", || e.lock().view.note.as_ref().is_some_and(|n| n.0));
    assert_eq!(count.load(SeqCst), 5);
    // Once champ select is over nobody asks any more.
    let (url, count) = fake(|_| (500, "", String::new()));
    let e = with(&home("over"), &url, false);
    e.picked(Pick { locked: true, ..pick(266) });
    settled(&e);
    e.lock().view.phase = Phase::Idle;
    let asked = count.load(SeqCst);
    std::thread::sleep(RETRY * 5);
    assert_eq!(count.load(SeqCst), asked);
}

#[test]
fn a_rank_with_too_few_games_gives_way_to_a_wider_one() {
    let d = home("rank");
    let few = AATROX.replace("32980,16124", "41,24");
    let url = serve(move |_, body| (200, "", json!({"result": {"content": [{"text": if body.contains("silver") { few.clone() } else { AATROX.into() }}]}}).to_string()));
    let e = engine(&d, &url);
    { let mut i = e.lock(); i.settings.rank = Rank::Mine; i.tier = Some("silver") }
    e.picked(pick(266));
    let b = settled(&e).build.unwrap();
    assert_eq!((b.rank.as_str(), b.rune_games), ("Emerald+, not enough Silver games", 32980));
    assert_eq!(e.saved(266, "ranked", "top").unwrap().build, *b, "the same from disk");
    // Unranked players get everyone's games.
    e.lock().tier = None;
    assert_eq!((e.tier("ranked"), e.tier("aram")), ("all", TIER));
}

/// The first days of a patch, or a champion hardly anyone plays there.
#[test]
fn emerald_with_too_few_games_gives_way_to_all_ranks() {
    let few = AATROX.replace("32980,16124", "41,24");
    let opgg = |all: u16| {
        let few = few.clone();
        serve(move |_, body| {
            let thin = !body.contains(r#""tier": "all""#);
            (if thin { 200 } else { all }, "", json!({"result": {"content": [{"text": if thin { few.clone() } else { AATROX.into() }}]}}).to_string())
        })
    };
    let e = engine(&home("thin"), &opgg(200));
    e.picked(pick(266));
    let b = settled(&e).build.unwrap();
    assert_eq!((b.rank.as_str(), b.rune_games), ("All ranks, not enough Emerald+ games", 32980));
    let s = e.saved(266, "ranked", "top").unwrap();
    assert!(s.build == *b && s.fresh, "the same from disk");
    // The wider group doesn't come: few games are better than none, and it's asked for again next time.
    let e = engine(&home("thin-down"), &opgg(500));
    e.picked(pick(266));
    let v = settled(&e);
    assert_eq!((v.build.unwrap().rune_games, v.note), (41, None));
    assert!(!e.saved(266, "ranked", "top").unwrap().fresh);
    // ARAM has no ranks to widen.
    let e = with(&home("thin-aram"), &opgg(200), false);
    e.lock().view.mode = "aram".into();
    e.picked(pick(266));
    assert_eq!(settled(&e).build.unwrap().rune_games, 41);
}

#[test]
fn a_saved_build_with_a_shard_for_a_rune_is_asked_for_again() {
    let d = home("shard");
    save_old(&d, &key(266, "ranked", "top"), "16.24.1", &AATROX.replace("8010,9111,", "8010,5008,"), 60);
    let (url, _) = fake(|_| (200, "", AATROX.into()));
    let e = engine(&d, &url);
    e.picked(pick(266));
    assert_eq!(settled(&e).build.unwrap().primary, [8010, 9111, 9105, 8299]);
}

/// Patch day: a download in `newer_statics` holds `loading`, and a pick must not wait for it.
#[test]
fn a_pick_never_waits_for_a_patch_download() {
    let (url, _) = fake(|_| (200, "", AATROX.into()));
    let e = engine(&home("patch-wait"), &url);
    let me = e.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let download = std::thread::spawn(move || {
        let _held = me.loading.lock().unwrap_or_else(|p| p.into_inner());
        tx.send(()).unwrap();
        // Held until the build is there, as a download is held until its files are saved.
        for _ in 0..1000 { if me.lock().view.build.is_some() { return } std::thread::sleep(Duration::from_millis(10)) }
        panic!("the build never came while the download held loading")
    });
    rx.recv().unwrap();
    e.picked(pick(266));
    download.join().unwrap();
    assert_eq!(e.lock().view.build.as_ref().unwrap().core[0], 6692);
}

/// With nothing loaded yet, those who wait for the first load share it, and its failure too, for 2 s.
#[test]
fn a_first_load_and_its_failure_are_shared() {
    let e = with(&home("first-load"), DEAD, false);
    e.lock().view.statics = None;
    // The first load, held open as a slow download holds it.
    let held = e.loading.lock().unwrap_or_else(|p| p.into_inner());
    let waiters: Vec<_> = (0..2).map(|_| { let e = e.clone(); std::thread::spawn(move || e.statics()) }).collect();
    std::thread::sleep(Duration::from_millis(100));
    let s = Arc::new(Statics { version: "16.24.1".into(), ..Default::default() });
    e.lock().view.statics = Some(s.clone());
    drop(held);
    for w in waiters { assert!(Arc::ptr_eq(&w.join().unwrap().unwrap(), &s), "one load is shared") }
    // One failure is answered to everyone who asks within 2 s, instead of each trying again.
    e.lock().view.statics = None;
    *e.loading.lock().unwrap_or_else(|p| p.into_inner()) = Some((Instant::now(), "Couldn't download game data".into()));
    let waiters: Vec<_> = (0..2).map(|_| { let e = e.clone(); std::thread::spawn(move || e.statics()) }).collect();
    for w in waiters { assert_eq!(w.join().unwrap().err().as_deref(), Some("Couldn't download game data")) }
}

/// Asks OP.GG and Riot for real: `cargo test live -- --ignored --nocapture`
#[test]
#[ignore = "uses the network"]
fn live_builds_are_importable() {
    let e = Engine::start(Settings { runes: false, items: false, spells: false, popup: false, show: false, ..Settings::default() }, false, |_| {});
    let st = e.statics().unwrap();
    st.load_items(e.web());
    for (id, mode, lane) in [(266, "ranked", "top"), (145, "ranked", ""), (20, "ranked", "jungle"), (22, "aram", ""), (555, "ranked", "support")] {
        let (lane, b) = e.refresh(id, mode, lane, &|| true).unwrap();
        let p = perks(&b, &st);
        println!("{} {mode} {lane}: {p:?} {:?} core {:?} late {:?} {}", st.champion(id), b.spells, b.core, b.late, b.max_order());
        assert_eq!(p.len(), 9);
        assert!(p[..6].iter().all(|r| st.runes.contains_key(r)));
        assert!(b.core.iter().chain(&b.starter).chain(&b.boots).all(|&i| st.item(i) != "Item"));
    }
    // Both sides of a matchup count the same games, and each counts its own wins.
    let until = || Instant::now() + Duration::from_secs(5);
    let lanes = Lanes::read(&e.opgg.lanes(until()).unwrap(), |n| st.champion_id(n)).unwrap();
    assert!(lanes.0.len() > 160 && lanes.win_rate(103, 1).is_some(), "{}", lanes.0.len());
    let row = |me, them, id| *e.opgg.guide(me, them, "mid", until()).unwrap().0.counters.iter().find(|c| c.0 == id).unwrap();
    let (ahri, zed) = (row("Ahri", "Zed", 238), row("Zed", "Ahri", 103));
    println!("Ahri into Zed: {ahri:?}, Zed into Ahri: {zed:?}");
    assert!((ahri.1 - zed.1).abs() <= ahri.1 / 50 && (ahri.2 + zed.2 - ahri.1).abs() <= ahri.1 / 50);
    let path = st.item_icon(1055);
    let icon = statics::icon(e.web(), &path).unwrap();
    assert!(icon.starts_with(b"\x89PNG"));
    // Riot says how large an icon is without sending it, which is how the changed ones are found after a patch.
    let other = |path: &str, size| statics::is_other(e.web(), path, size);
    assert_eq!((other(&path, icon.len() as u64), other(&path, 1), other(&st.item_icon(1), 1)), (Ok(false), Ok(true), Ok(true)));
}
