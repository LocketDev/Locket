use super::*;

#[test]
fn both_teams_stand_from_top_to_support() {
    const LEE: i64 = 64;
    let d = home("seats");
    let e = mids(&d, &real(Arc::new(Mutex::new(vec![]))));
    e.picked(at_mid(AHRI));
    e.drafted(vec![YASUO, LEE], Board { allies: vec![412, 266], wanted: vec![254], spots: vec![(412, 4), (254, 2), (266, 0)], ..Default::default() });
    let a = settled(&e).advice;
    assert_eq!((&a.mates[..], a.beside, &a.sure[..]), (&[266, 254, 412][..], [266, 254, 0, 0, 412], &[412, 266][..]), "you're between the jungler and the bot laner, who hasn't shown anything");
    assert_eq!(a.enemies, [LEE, YASUO], "Yasuo picked first and plays mid");
    e.set_enemy(LEE);
    assert_eq!(advice(&e).enemies, [YASUO, LEE], "the one you press is in your lane");
}

#[test]
fn a_matchup_opgg_was_too_slow_for_is_asked_for_once_more() {
    // Once the retry works, one more guide request follows: the laner's table, for the whole role's odds.
    for (fails, found, asks) in [(1, true, 3), (9, false, 2)] {
        let (good, _) = opponents();
        let asked = Arc::new(AtomicUsize::new(0));
        let (web, n) = (statics::web(), asked.clone());
        let url = serve(move |_, body| {
            if body.contains("matchup_guide") && n.fetch_add(1, SeqCst) < fails { return (500, "", String::new()) }
            (200, "", web.post(&good).send(body).unwrap().body_mut().read_to_string().unwrap())
        });
        let e = against(&home(&format!("again-{fails}")), &url);
        e.picked(mid());
        e.drafted(with_others(&[238]), Board::default());
        std::thread::sleep(Duration::from_millis(2500));
        settled(&e);
        assert_eq!((e.versus().is_some_and(|v| v.tip.is_some()), asked.load(SeqCst)), (found, asks), "{fails}");
    }
}

#[test]
fn a_new_pick_never_waits_for_a_slow_matchup() {
    let (good, _) = opponents();
    let web = statics::web();
    let url = crate::lcu::tests::serve_all(move |_, body| {
        if body.contains("matchup_guide") { std::thread::sleep(Duration::from_millis(900)) }
        (200, "", web.post(&good).send(body).unwrap().body_mut().read_to_string().unwrap())
    });
    let e = against(&home("beside"), &url);
    e.picked(mid());
    e.drafted(with_others(&[238]), Board::default());
    until("the matchup is asked for", || e.lock().studying && e.lock().lanes.as_ref().is_some_and(|l| l.1));
    std::thread::sleep(Duration::from_millis(100));
    let from = Instant::now();
    e.picked(Pick { champion: 103, ..mid() });
    until("the build is there", || { let i = e.lock(); i.view.build.is_some() && i.view.pick.champion == 103 });
    assert!(from.elapsed() < Duration::from_millis(600), "{:?}", from.elapsed());
    assert!(e.versus().is_none_or(|v| v.tip.is_none()));
    settled(&e);
    assert_eq!(e.versus().and_then(|v| v.tip.clone()).as_deref(), Some("Save your dash"), "and then its own matchup");
}

#[test]
fn the_lane_opponent_is_found_after_the_build_and_remembered() {
    let d = home("versus");
    let (url, log) = opponents();
    let e = against(&d, &url);
    e.picked(mid());
    e.drafted(with_others(&[238]), Board::default());
    settled(&e);
    let v = e.versus().unwrap();
    assert_eq!(*log.lock().unwrap(), ["build", "lanes", "guide", "guide"], "the pick's own guide, then the laner's table for the whole role's odds");
    assert_eq!((v.enemy, v.tip.as_deref()), (238, Some("Save your dash")));
    assert_eq!(v.matchup, Some(Matchup { games: 1000, wins: 600, verdict: Some(matchup::Verdict::Good) }));
    // The next game needs no internet for any of it.
    let e = against(&d, DEAD);
    e.picked(mid());
    e.drafted(with_others(&[238]), Board::default());
    assert_eq!(e.versus(), Some(v));
}

/// The whole role ranked once the laner locks: the pick's own guide first, then exactly one more
/// request (the laner's table), and a champion that is not the player's shows with its matchup.
#[test]
fn the_whole_role_is_ranked_once_the_laner_locks() {
    const LEE: i64 = 64;
    const DARIUS: i64 = 122;
    let d = home("odds");
    // Ahri, Yasuo, Zed, Syndra and Galio mid; Lee Sin jungle, Darius top.
    let mut lanes = Lanes::default();
    for (c, l, g, w) in [(AHRI, 1, 6000, 3000), (YASUO, 1, 5000, 2600), (ZED, 1, 5500, 2600), (SYNDRA, 1, 3000, 1500), (GALIO, 1, 2500, 1300), (LEE, 2, 9000, 4500), (DARIUS, 0, 9000, 4500)] {
        lanes.0.entry(c).or_default()[l] = (g, w);
    }
    save_old(&d, "lanes", "16.24.1", &lanes.save(), 60);
    for c in [AHRI, YASUO] { save_old(&d, &key(c, "ranked", "mid"), "16.24.1", AATROX, 60) }
    let log = Arc::new(Mutex::new(vec![]));
    let seen = log.clone();
    let url = serve(move |_, body| {
        let v: Value = serde_json::from_str(body).unwrap_or_default();
        let a = &v["params"]["arguments"];
        let name = |k: &str| a[k].as_str().unwrap_or("").to_lowercase();
        let text = if v["params"]["name"] == "lol_get_lane_matchup_guide" {
            let pair = format!("{}-{}", name("my_champion"), name("opponent_champion"));
            seen.lock().unwrap().push(pair.clone());
            let counters = match pair.as_str() {
                "ahri-zed" => json!([{"champion_id": ZED, "play": 2000, "win": 1100}, {"champion_id": SYNDRA, "play": 1500, "win": 800}]),
                "zed-ahri" => json!([{"champion_id": AHRI, "play": 2000, "win": 900}, {"champion_id": YASUO, "play": 1800, "win": 900}, {"champion_id": SYNDRA, "play": 2000, "win": 1200}, {"champion_id": GALIO, "play": 2000, "win": 800}]),
                _ => json!([]),
            };
            json!({"data": {"counters": counters}}).to_string()
        } else { AATROX.into() };
        (200, "", json!({"result": {"content": [{"text": text}]}}).to_string())
    });
    let e = engine(&d, &url);
    let st = Statics { version: "16.24.1".into(), champions: [(AHRI, "Ahri"), (YASUO, "Yasuo"), (ZED, "Zed"), (SYNDRA, "Syndra"), (GALIO, "Galio"), (LEE, "Lee Sin"), (DARIUS, "Darius")].map(|(c, n)| (c, (n.to_string(), String::new()))).into(), ..Default::default() };
    { let mut i = e.lock(); i.view.statics = Some(Arc::new(st)); i.pool = vec![(AHRI, "mid".into()), (YASUO, "mid".into())] }
    e.picked(at_mid(AHRI));
    e.drafted(vec![], Board::default());
    settled(&e);
    assert!(log.lock().unwrap().is_empty(), "nothing asked before anyone locks: {:?}", log.lock().unwrap());
    // The laner locks: the pick's own guide first, then one more request, the laner's table.
    e.drafted(vec![ZED, LEE, DARIUS], Board { taken: vec![ZED, LEE, DARIUS], ..Default::default() });
    settled(&e);
    assert_eq!(*log.lock().unwrap(), ["ahri-zed", "zed-ahri"]);
    let a = advice(&e);
    assert!(a.odds.windows(2).all(|w| w[0].chance >= w[1].chance), "best first: {:?}", a.odds);
    let syndra = a.odds.iter().find(|o| o.champion == SYNDRA).expect("a champion that is not the player's");
    assert!(syndra.matchup.is_some(), "with its matchup into the laner: {syndra:?}");
    assert!(a.odds.iter().any(|o| o.champion == AHRI), "the player's own included");
    assert_eq!(a.choices.iter().find(|c| c.0.champion == YASUO).unwrap().0.matchup.map(|m| (m.games, m.wins)), Some((1800, 900)), "nothing is saved for Yasuo, but Zed's table has him");
    // A second pass asks nothing.
    e.face(true);
    settled(&e);
    assert_eq!(log.lock().unwrap().len(), 2);
    // Going through champions that aren't yours, each has its number before its own guide is there.
    e.picked(at_mid(GALIO));
    assert_eq!(advice(&e).versus.as_ref().and_then(|v| v.matchup).map(|m| (m.games, m.wins)), Some((2000, 1200)));
    settled(&e);
    assert_eq!(advice(&e).versus.as_ref().and_then(|v| v.matchup).map(|m| (m.games, m.wins)), Some((2000, 1200)), "its own guide has nobody in it");
}

#[test]
fn saying_who_you_face_wins_until_they_swap_away() {
    let (url, _) = opponents();
    let e = against(&home("chosen"), &url);
    e.picked(mid());
    e.drafted(with_others(&[238, 103]), Board::default());
    settled(&e);
    e.set_enemy(103);
    settled(&e);
    let v = e.versus().unwrap();
    // 50 games are shown but never judged.
    assert_eq!((v.enemy, v.tip.clone(), v.matchup.unwrap().verdict), (103, None, None));
    e.drafted(with_others(&[238]), Board::default());
    settled(&e);
    assert_eq!(e.versus().unwrap().enemy, 238);
}

/// Yasuo and Sylas both play mid, and elsewhere.
#[test]
fn a_guess_shows_the_chances_and_changes_nothing_in_the_build() {
    const SYLAS: i64 = 517;
    let d = home("unclear");
    let log = Arc::new(Mutex::new(vec![]));
    let e = mids(&d, &real(log.clone()));
    let st = e.lock().view.statics.clone().unwrap();
    for (me, them) in [(AHRI, SYNDRA), (AHRI, YASUO), (AHRI, GALIO), (YASUO, AHRI)] { e.ask_guide(&st, me, them, 1, Instant::now() + Duration::from_secs(5)).unwrap() }
    e.picked(Pick { locked: true, ..at_mid(AHRI) });
    e.drafted(vec![], Board::default());
    let before = settled(&e);
    assert!(before.advice.chances.is_empty() && before.advice.choices.iter().any(|c| c.0.blind.is_some()));
    e.drafted(vec![YASUO, SYLAS], Board::default());
    let v = settled(&e);
    let a = &v.advice;
    assert!(a.versus.is_none() && a.good.is_empty() && a.late.is_none(), "{:?}", a.chances);
    assert!(!a.pages.is_empty() && a.pages == before.advice.pages, "the usual pages to choose from, not those into a guess");
    assert_eq!(v.shown(), before.shown(), "the build is still the one for anyone");
    assert_eq!(a.chances.iter().map(|c| c.0).collect::<std::collections::HashSet<_>>(), [YASUO, SYLAS].into());
    assert!(a.chances[0].1 >= a.chances[1].1 && a.chances.iter().map(|c| c.1).sum::<f64>() < 1.0 && a.chances[0].1 < 0.8);
    assert!(!a.choices.is_empty() && a.choices.iter().all(|c| c.0.matchup.is_none()), "no verdict into someone who may not be there");
    assert_eq!(plan_of(&v).enemy, 0);
    // Pressing one settles it, and the items for them follow.
    e.set_enemy(YASUO);
    let a = advice(&e);
    assert_eq!((a.versus.as_ref().unwrap().enemy, a.chances.len()), (YASUO, 0));
    assert!(!a.pages.is_empty());
    // They only hovered: back to nobody.
    e.drafted(vec![], Board::default());
    let a = advice(&e);
    assert!(a.versus.is_none() && a.chances.is_empty() && a.pages == before.advice.pages);
}

/// Zed locks in while Locket is still putting together what it knew without him.
#[test]
fn what_was_known_before_the_enemy_never_replaces_what_is_known_after() {
    let e = mids(&home("overtaken"), &real(Arc::new(Mutex::new(vec![]))));
    e.picked(Pick { locked: true, ..at_mid(AHRI) });
    e.drafted(with_others(&[ZED]), Board::default());
    assert_eq!(advice(&e).versus.as_ref().map(|v| v.enemy), Some(ZED), "clearly the one in your lane");
    for n in 0..60 {
        e.drafted(vec![], Board::default());
        let slow: Vec<_> = (0..4).map(|_| { let e = e.clone(); std::thread::spawn(move || for _ in 0..3 { e.advise() }) }).collect();
        std::thread::sleep(Duration::from_micros(n * 150));
        e.drafted(with_others(&[ZED]), Board::default());
        for s in slow { s.join().unwrap() }
        assert_eq!(advice(&e).versus.as_ref().map(|v| v.enemy), Some(ZED), "{n}");
    }
}

/// A first pick with a champion never played here: no enemy has shown when the game is about to start.
#[test]
fn locked_in_before_any_enemy_there_are_still_other_pages() {
    let log = Arc::new(Mutex::new(vec![]));
    let e = mids(&home("blind"), &real(log.clone()));
    e.picked(at_mid(AHRI));
    e.drafted(vec![], Board::default());
    assert!(settled(&e).advice.pages.is_empty(), "nothing is asked before you lock in");
    e.picked(Pick { locked: true, ..at_mid(AHRI) });
    e.face(true);
    let v = settled(&e);
    assert!(v.advice.versus.is_none() && !v.alt_pages().is_empty() && !v.slots().is_empty(), "{:?}", log.lock().unwrap());
    let asked = log.lock().unwrap().len();
    e.face(true);
    settled(&e);
    assert_eq!(log.lock().unwrap().len(), asked, "once is enough");
}

#[test]
fn no_matchup_means_no_fuss() {
    // OP.GG down: the build's note is all there is, and it doesn't keep asking.
    let (url, count) = fake(|_| (500, "", String::new()));
    let d = home("quiet");
    save_old(&d, &key(266, "ranked", "mid"), "16.24.1", AATROX, 60);
    let e = against(&d, &url);
    e.picked(mid());
    e.drafted(vec![238], Board::default());
    let v = settled(&e);
    assert_eq!((v.build.is_some(), v.note, e.versus()), (true, None, None));
    assert_eq!(count.load(SeqCst), 1);
    // ARAM has no lanes.
    e.lock().view.mode = "aram".into();
    e.drafted(vec![238, 103], Board::default());
    settled(&e);
    assert_eq!(count.load(SeqCst), 1);
}

#[test]
fn a_whole_draft_from_bans_to_items_for_this_enemy() {
    let d = home("draft");
    let log = Arc::new(Mutex::new(vec![]));
    let e = mids(&d, &real(log.clone()));
    let st = e.lock().view.statics.clone().unwrap();
    let until = || Instant::now() + Duration::from_secs(5);
    for (me, them) in [(AHRI, SYNDRA), (AHRI, YASUO), (AHRI, GALIO), (YASUO, AHRI)] { e.ask_guide(&st, me, them, 1, until()).unwrap() }
    for id in 1..4 { history::add(&d, history::Game { id, at: 1, champion: AHRI, lane: "mid".into(), enemy: ZED, won: id == 1, ..Default::default() }); }
    // Banning, nothing hovered: what beat this player comes first, with why.
    e.picked(at_mid(0));
    e.drafted(vec![], Board { banning: true, ..Default::default() });
    let a = advice(&e);
    assert_eq!(a.bans[0], Ban { champion: ZED, why: picks::Why::BeatYou { lost: 2, games: 3 } });
    assert!(a.banning && a.bans.len() > 1);
    // Ahri is the safe early pick; Yasuo is better picked late. Aatrox is a top laner.
    assert_eq!(a.choices.iter().map(|c| c.0.champion).collect::<Vec<_>>(), [AHRI, YASUO]);
    e.picked(at_mid(YASUO));
    assert_eq!(advice(&e).late, Some(AHRI));
    // Zed shows up: verdicts instead of guesses, and nothing left to say about picking late.
    e.drafted(with_others(&[ZED]), Board { taken: vec![ZED], ..Default::default() });
    let a = advice(&e);
    assert!(a.late.is_none() && a.bans.is_empty() && a.choices.iter().all(|c| c.0.blind.is_none()));
    assert_eq!(a.choices.iter().find(|c| c.0.champion == AHRI).unwrap().1, Record { wins: 1, losses: 2 });
    // Ahri it is. Zhonya's is bought more into Zed than into the other three. So are Steelcaps, but this build has them.
    e.picked(Pick { locked: true, ..at_mid(AHRI) });
    let a = advice(&e);
    assert_eq!(a.good.iter().map(|g| (g.item, g.reason)).collect::<Vec<_>>(), [(3157, Some(counter::Reason::Armour))]);
    assert!(a.compared && a.pages.len() >= 2 && a.pages[0].primary[0] == 8112);
    assert_eq!((a.team.physical, a.record), (3, Record { wins: 1, losses: 2 }));
    assert!(a.versus.as_ref().unwrap().tip.as_ref().unwrap().contains("Charm"));
    cache::save(&d, "pool", "16.24.1", &json!([(AHRI, "mid")]).to_string());
    e.know(|m| m.name = "Me".into());
    e.list_ready();
    assert!(!e.lock().view.recent.is_empty());
    let you = e.lock().view.you.clone();
    assert_eq!((you.form.len(), you.hard.len(), you.me.name.as_str()), (3, 0, "Me"));
    // Nobody has beaten you twice yet: the usual hard ones stand in, beside your games.
    let kept = std::fs::read_to_string(d.join("history.json")).unwrap();
    std::fs::write(d.join("history.json"), kept.replacen("\"won\":false", "\"won\":true", 1)).unwrap();
    e.list_ready();
    { let i = e.lock(); assert!(i.view.recent.len() == 3 && i.view.you.beats.is_empty() && !i.view.you.hard.is_empty()) }
    assert!(e.forget());
    assert!(e.lock().view.recent.is_empty() && e.lock().view.you.records.is_empty() && e.lock().view.you.me == Me::default(), "gone from the first screen too");
    assert!(!d.join(me::FILE).exists());
    assert_eq!(e.lock().view.you.hard.first().map(|h| h.1 > 0), Some(true), "without games, whom your champion does badly against");
    assert_eq!(advice(&e).record, Record::default());
    // The next game against Zed asks for nothing. The laner's table is saved too, so the whole role's odds need none.
    save_old(&d, &counters_key(ZED, 1), "16.24.1", &matchup::save_counters(&[(AHRI, 2_000, 900), (YASUO, 2_000, 1_000)]), 60);
    let asked = log.lock().unwrap().len();
    let e = mids(&d, &real(log.clone()));
    e.picked(at_mid(AHRI));
    e.drafted(with_others(&[ZED]), Board::default());
    assert_eq!(advice(&e).good.len(), 1);
    assert_eq!(log.lock().unwrap().len(), asked);
}

#[test]
fn banned_taken_and_locked_away_champions_leave_the_list() {
    let e = mids(&home("gone"), DEAD);
    e.picked(at_mid(0));
    let list = |e: &Engine| advice(e).choices.iter().map(|c| c.0.champion).collect::<Vec<_>>();
    assert_eq!(list(&e), [YASUO, AHRI], "nothing known: the player's own order");
    e.drafted(vec![], Board { banned: vec![YASUO], ..Default::default() });
    assert_eq!(list(&e), [AHRI]);
    e.lock().pickable = Some(vec![YASUO]);
    e.drafted(vec![], Board::default());
    assert_eq!(list(&e), [YASUO]);
}

#[test]
fn saved_advice_is_read_again_when_its_files_change() {
    let d = home("advice-cache");
    let lane = draft::lane("mid").unwrap();
    let e = mids(&d, DEAD);
    cache::save(&d, &counters_key(AHRI, lane), "16.24.1", &matchup::save_counters(&[(ZED, 1000, 600)]));
    let guide = |tip: &str| Extra { tip: tip.into(), buys: vec![], pages: vec![], slots: vec![], firsts: vec![] }.save();
    cache::save(&d, &guide_key(AHRI, ZED, lane), "16.24.1", &guide("First"));
    history::add(&d, history::Game { id: 1, at: 1, champion: AHRI, lane: "mid".into(), enemy: ZED, won: true, ..Default::default() });
    let at = |p: &std::path::Path, t: SystemTime| std::fs::File::options().write(true).open(p).unwrap().set_modified(t).unwrap();
    let (counters, guides, history_file) = (d.join("builds").join(format!("{}.txt", counters_key(AHRI, lane))), d.join("builds").join(format!("{}.txt", guide_key(AHRI, ZED, lane))), d.join("history.json"));
    let t = SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000);
    for p in [&counters, &guides, &history_file] { at(p, t); }
    { let mut i = e.lock(); i.chosen_enemy = Some(ZED); i.enemies = vec![ZED]; i.view.position = "mid".into(); i.view.pick = at_mid(AHRI); }
    e.face(false);
    let shown = |e: &Engine| { let a = advice(e); (a.versus.as_ref().and_then(|v| v.tip.clone()), a.versus.as_ref().and_then(|v| v.matchup).map(|m| (m.games, m.wins)), a.record) };
    assert_eq!(shown(&e), (Some("First".into()), Some((1000, 600)), Record { wins: 1, losses: 0 }));
    // Changed text with the same modification time and size: not read again. History grew, so its size changed and it is read.
    cache::save(&d, &counters_key(AHRI, lane), "16.24.1", &matchup::save_counters(&[(ZED, 2000, 900)]));
    cache::save(&d, &guide_key(AHRI, ZED, lane), "16.24.1", &guide("Later"));
    history::add(&d, history::Game { id: 2, at: 2, champion: AHRI, lane: "mid".into(), enemy: ZED, won: true, ..Default::default() });
    for p in [&counters, &guides, &history_file] { at(p, t); }
    e.face(false);
    assert_eq!(shown(&e), (Some("First".into()), Some((1000, 600)), Record { wins: 2, losses: 0 }));
    // A newer modification time: each is read again on the next advice.
    for p in [&counters, &guides, &history_file] { at(p, t + Duration::from_secs(1)); }
    e.face(false);
    assert_eq!(shown(&e), (Some("Later".into()), Some((2000, 900)), Record { wins: 2, losses: 0 }));
    // Deleted, then made unreadable, then readable again: the answer follows the disk and failures aren't kept.
    std::fs::remove_file(&counters).unwrap();
    e.face(false);
    assert_eq!(shown(&e), (Some("Later".into()), None, Record { wins: 2, losses: 0 }));
    std::fs::create_dir(&counters).unwrap();
    e.face(false);
    assert_eq!(shown(&e), (Some("Later".into()), None, Record { wins: 2, losses: 0 }));
    std::fs::remove_dir(&counters).unwrap();
    cache::save(&d, &counters_key(AHRI, lane), "16.24.1", &matchup::save_counters(&[(ZED, 3000, 1800)]));
    e.face(false);
    assert_eq!(shown(&e), (Some("Later".into()), Some((3000, 1800)), Record { wins: 2, losses: 0 }));
    std::fs::remove_file(&guides).unwrap();
    e.face(false);
    assert_eq!(shown(&e), (None, Some((3000, 1800)), Record { wins: 2, losses: 0 }));
    cache::save(&d, &guide_key(AHRI, ZED, lane), "16.24.1", &guide("Third"));
    e.face(false);
    assert_eq!(shown(&e), (Some("Third".into()), Some((3000, 1800)), Record { wins: 2, losses: 0 }));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn saved_answer_freshness_is_kept_until_the_file_changes() {
    let d = home("advice-meta");
    let e = mids(&d, DEAD);
    let key = counters_key(AHRI, 1);
    cache::save(&d, &key, "16.24.1", &matchup::save_counters(&[(ZED, 1000, 600)]));
    let path = d.join("builds").join(format!("{key}.txt"));
    let at = |t: SystemTime| std::fs::File::options().write(true).open(&path).unwrap().set_modified(t).unwrap();
    let t = SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000);
    at(t);
    assert!(e.fresh(&key, Some("16.24.1")));
    assert!(!e.fresh(&key, Some("16.24.2")));
    // Same time and size: not read again.
    cache::save(&d, &key, "16.24.2", &matchup::save_counters(&[(ZED, 1000, 600)]));
    at(t);
    assert!(e.fresh(&key, Some("16.24.1")));
    at(t + Duration::from_secs(1));
    assert!(e.fresh(&key, Some("16.24.2")), "a newer file is read again");
    std::fs::remove_file(&path).unwrap();
    assert!(!e.fresh(&key, Some("16.24.2")), "a missing file is not kept");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_stale_lane_list_is_read_again_only_when_its_file_changes() {
    let d = home("lanes-cache");
    let e = mids(&d, DEAD);
    let path = d.join("builds").join("lanes.txt");
    let at = |t: SystemTime| std::fs::File::options().write(true).open(&path).unwrap().set_modified(t).unwrap();
    let body = std::fs::read_to_string(&path).unwrap().split_once('\n').unwrap().1.to_string();
    let t = SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000);
    save_old(&d, "lanes", "16.24.1", &body, 2 * 24 * 3600);
    at(t);
    let first = e.known_lanes().unwrap();
    assert!(!first.1, "two days old is stale");
    let games = first.0.0[&AHRI][1].0;
    // Changed text with the same time and size: the parsed list is kept.
    let changed = body.replacen("232093", "132093", 1);
    assert_ne!(changed, body);
    save_old(&d, "lanes", "16.24.1", &changed, 2 * 24 * 3600);
    at(t);
    assert_eq!(e.known_lanes().unwrap().0.0[&AHRI][1].0, games);
    at(t + Duration::from_secs(1));
    assert_eq!(e.known_lanes().unwrap().0.0[&AHRI][1].0, 132093, "a newer file is read again");
    std::fs::remove_file(&path).unwrap();
    assert!(e.known_lanes().is_none(), "a missing file is not kept");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_style_brings_its_runes_and_items_and_is_there_again_next_game() {
    const KAYN: i64 = 141;
    let d = home("style");
    let (g, t) = (crate::matchup::Guide::read(styles::KAYN).unwrap(), styles::KAYN);
    let extra = Extra { tip: g.tip, buys: counter::buys(t).unwrap(), pages: counter::pages(t), slots: styles::slots(t), firsts: styles::firsts(t) };
    cache::save(&d, &guide_key(KAYN, 64, draft::lane("jungle").unwrap()), "16.24.1", &extra.save());
    let game = || { let e = engine(&d, DEAD); { let mut i = e.lock();
        (i.view.phase, i.view.mode, i.view.position) = (Phase::Select, "ranked".into(), "jungle".into());
        i.view.pick = Pick { champion: KAYN, position: "jungle".into(), ..Default::default() };
        i.view.build = Some(Arc::new(Build { primary: vec![8128], core: vec![6699, 3071, 6333], spells: vec![4, 11], ..Default::default() })) }
        e };
    let e = game();
    e.advise();
    let v = e.lock().view.clone();
    assert_eq!((v.advice.styles.len(), v.play.usual(), v.shown().unwrap().core), (2, true, vec![6699, 3071, 6333]), "popular until you choose");
    e.set_style(Some(v.advice.styles[1].clone()));
    let e = game();
    e.advise();
    let b = e.lock().view.shown().unwrap();
    assert_eq!((b.primary[0], b.core, b.boots, b.spells), (8010, vec![6692, 3071, 6333], vec![3047], vec![4, 11]));
    e.set_style(None);
    e.advise();
    assert!(e.lock().view.play.usual(), "back to popular, and it stays that way");
}

/// Real numbers for Katarina into Ahri: ability power with Electrocute, attack speed with Conqueror.
#[test]
fn another_rune_page_brings_the_items_that_go_with_it() {
    let d = home("runes-items");
    let page = |key, sub, games| Page { sub_style: sub, primary: vec![key, 9111, 9104, 8014], games, wins: games / 2, ..Default::default() };
    let pages = vec![page(8112, 8000, 1673), page(8010, 8100, 420)];
    let slots = vec![vec![(3100, 4549), (6672, 1401), (3146, 970)], vec![(4645, 4208), (3153, 645), (3302, 589)], vec![(3157, 1645), (3089, 1028), (3302, 448), (6333, 325)]];
    let buys = [(3020, 4720), (3008, 523)].map(|(item, games)| counter::Buy { item, games, share: 0.5 }).to_vec();
    cache::save(&d, &guide_key(KATARINA, AHRI, draft::lane("mid").unwrap()), "16.24.1", &Extra { tip: String::new(), buys, pages: pages.clone(), slots, firsts: vec![] }.save());
    let game = || { let e = mids(&d, DEAD); { let mut i = e.lock();
        (i.view.phase, i.view.mode, i.view.position, i.chosen_enemy, i.enemies) = (Phase::Select, "ranked".into(), "mid".into(), Some(AHRI), vec![AHRI]);
        i.versus = Some(Arc::new(Versus { enemy: AHRI, matchup: None, tip: None }));
        i.view.pick = Pick { champion: KATARINA, ..at_mid(KATARINA) };
        i.view.build = Some(Arc::new(Build { primary: vec![8112], core: vec![3100, 4645, 3157], boots: vec![3020], ..Default::default() })) }
        e.advise();
        e };
    let e = game();
    let v = e.lock().view.clone();
    assert_eq!((v.shown().unwrap().core, v.signs(&[None, Some(pages[0].clone())]), v.signs(&[None, Some(pages[1].clone())])), (vec![3100, 4645, 3157], None, Some(vec![3100, 6672])));
    assert_eq!(v.slots()[1].iter().map(|x| x.0).collect::<Vec<_>>(), [4645], "the other build's items can't take its place");
    // Her builds have names, and what's offered beside each step belongs to the one chosen.
    let on_hit = v.advice.styles[1].clone();
    let v = View { play: Play::Usual(Way::Style(on_hit), None), build: Some(Arc::new(Build { starter: vec![1056, 2003], ..v.build.as_deref().unwrap().clone() })), ..v };
    assert_eq!((v.play.style().unwrap().name, v.shown().unwrap().starter[0]), ("On-hit", 1055), "Doran's Blade with Conqueror");
    assert_eq!(v.slots()[1].iter().map(|x| x.0).collect::<Vec<_>>(), [3153, 3302]);
    e.set_item(4645, 3089);
    e.set_page(Some(pages[1].clone()));
    let b = e.lock().view.shown().unwrap();
    assert_eq!((b.primary[0], &b.core[..2], b.boots[0]), (8010, &[6672, 3153][..], 3008), "and nothing left of what was swapped before");
    assert_eq!(game().lock().view.shown().unwrap().core, b.core, "there again next game");
    e.set_page(None);
    assert_eq!(e.lock().view.shown().unwrap().core, [3100, 4645, 3157]);
}

/// Real numbers for Mel's Arcane Comet (OP.GG, patch 16.24): 39% into Talon, 49% into Zed.
#[test]
fn the_usual_runes_say_how_often_they_win_into_the_enemy_you_look_at() {
    const MEL: i64 = 800;
    const TALON: i64 = 91;
    let d = home("usual-won");
    let page = |key, sub, games, wins| Page { sub_style: sub, primary: vec![key, 8226, 8210, 8237], games, wins, ..Default::default() };
    let save = |enemy, pages| cache::save(&d, &guide_key(MEL, enemy, draft::lane("mid").unwrap()), "16.24.1", &Extra { tip: String::new(), buys: vec![], pages, slots: vec![], firsts: vec![] }.save());
    save(TALON, vec![page(8229, 8000, 61, 24)]);
    save(ZED, vec![page(8229, 8000, 321, 156)]);
    save(AHRI, vec![page(8369, 8200, 300, 150)]);
    let e = mids(&d, DEAD);
    let won = |enemy: Option<i64>| {
        { let mut i = e.lock();
            (i.view.look, i.view.mode, i.view.position, i.chosen_enemy, i.enemies) = (Look::Browse, "ranked".into(), "mid".into(), enemy, enemy.into_iter().collect());
            i.versus = enemy.map(|enemy| Arc::new(Versus { enemy, matchup: None, tip: None }));
            i.view.pick = at_mid(MEL);
            i.view.build = Some(Arc::new(Build { primary: vec![8229, 8226, 8210, 8237], sub_style: 8000, rune_games: 72533, rune_wins: 35686, ..Default::default() })) }
        e.advise();
        let v = e.lock().view.clone();
        v.usual_won()
    };
    assert_eq!([won(Some(TALON)), won(Some(ZED))], [Some((61, 24)), Some((321, 156))]);
    assert_eq!(won(None), Some((72533, 35686)), "by itself, into everyone");
    assert_eq!(won(Some(AHRI)), Some((0, 0)), "too few play them into her");
    assert_eq!(won(Some(KATARINA)), None, "not there yet: no number that isn't about her");
}

#[test]
fn autofilled_support_gets_picks_and_bans_and_what_every_support_buys() {
    let e = mids(&home("autofill"), DEAD);
    let support = |champion| Pick { position: "support".into(), ..pick(champion) };
    e.lock().played = HashMap::from([(99, 40)]);
    e.picked(support(0));
    e.drafted(vec![], Board { banning: true, ..Default::default() });
    let a = advice(&e);
    assert!(a.filled && a.choices.len() == 5 && !a.bans.is_empty(), "{:?}", a.bans);
    assert!(a.bans.iter().all(|b| matches!(b.why, picks::Why::Strong { .. })), "there's nothing of your own to go by");
    assert!(a.bans.iter().all(|b| a.choices.iter().all(|c| c.0.champion != b.champion)), "nobody is offered and banned at once");
    assert!(a.choices.iter().all(|c| ![AHRI, YASUO].contains(&c.0.champion)), "your mids aren't supports");
    // World Atlas is in no list, and every support has it.
    let v = View { pick: support(266), position: "support".into(), build: Some(Arc::new(Build { starter: vec![2003], ..Default::default() })), ..e.lock().view.clone() };
    assert_eq!((v.shown().unwrap().starter, v.quest().is_some()), (vec![counter::ATLAS, 2003], true));
    let v = View { position: "mid".into(), ..v };
    assert_eq!((v.shown().unwrap().starter, v.quest()), (vec![2003], None));
}

#[test]
fn autofill_picks_come_with_their_numbers_and_builds_and_each_is_asked_for_once() {
    const TWO: [i64; 2] = [SYNDRA, GALIO];
    let (url, count) = fake(|n| (200, "", if n % 2 == 0 { json!({"data": {"counters": [{"champion_id": ZED, "play": 1000, "win": 510}]}}).to_string() } else { AATROX.into() }));
    let e = mids(&home("autofill-study"), &url);
    // Yours are for top, and these two are the mids you've played before.
    { let mut i = e.lock(); i.pool = vec![(266, "top".into())]; i.pickable = Some(TWO.to_vec()); i.played = TWO.map(|c| (c, 20)).into() }
    e.picked(at_mid(0));
    e.drafted(vec![], Board::default());
    until("both have a build", || e.lock().view.advice.builds.len() == 2);
    let a = advice(&e);
    assert!(a.filled && TWO.iter().all(|c| a.tables.contains_key(c)));
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(count.load(SeqCst), 4);
}

#[test]
fn in_a_bot_lane_the_partner_is_known_and_goes_into_the_plan() {
    const JINX: i64 = 222;
    const CAITLYN: i64 = 51;
    const LEONA: i64 = 89;
    let d = home("partner");
    let e = mids(&d, DEAD);
    save_old(&d, &key(JINX, "ranked", "adc"), "16.24.1", AATROX, 60);
    e.picked(Pick { position: "adc".into(), ..pick(JINX) });
    e.drafted(with_others(&[LEONA]), Board::default());
    let a = advice(&e);
    assert_eq!((a.versus.as_ref().map(|v| v.enemy), a.partner), (None, Some(LEONA)), "the support shows first");
    e.drafted(with_others(&[LEONA, CAITLYN]), Board::default());
    let v = settled(&e);
    assert_eq!((v.advice.versus.as_ref().map(|v| v.enemy), v.advice.partner), (Some(CAITLYN), Some(LEONA)));
    let p = plan_of(&v);
    assert_eq!((p.enemy, p.partner), (CAITLYN, LEONA));
}

#[test]
fn the_aram_bench_is_compared_and_a_swap_has_its_build_ready() {
    let d = home("bench");
    let aram = |won: &str| AATROX.replace("class Data: ", "class Summary: average_stats\nclass AverageStats: play,win_rate\nclass Data: summary,").replace("Data(CoreItems", &format!("Data(Summary(AverageStats(66384,{won})),CoreItems"));
    let (url, asked) = fake(move |n| (200, "", aram(["0.48", "0.53", "0.51"][n.min(2)])));
    let e = engine(&d, &url);
    e.lock().view.mode = "aram".into();
    let me = Pick { champion: 266, locked: true, ..Default::default() };
    e.picked(me.clone());
    settled(&e);
    assert!(e.lock().view.advice.bench.is_empty(), "nothing to swap with");
    e.drafted(vec![], Board { bench: vec![267, 268], ..Default::default() });
    for _ in 0..400 { if e.lock().view.advice.bench.len() == 3 { break } std::thread::sleep(Duration::from_millis(10)) }
    assert_eq!(e.lock().view.advice.bench, [(267, 66384, 0.53), (268, 66384, 0.51), (266, 66384, 0.48)]);
    settled(&e);
    let before = asked.load(SeqCst);
    assert_eq!(before, 3, "each champion once");
    e.picked(Pick { champion: 267, ..me });
    assert!(e.lock().view.build.is_some(), "shown without asking");
    settled(&e);
    assert_eq!(asked.load(SeqCst), before);
    let _ = std::fs::remove_dir_all(d);
}
