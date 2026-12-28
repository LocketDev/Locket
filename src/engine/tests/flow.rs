use super::*;

#[test]
fn a_settings_file_with_other_marks_keeps_its_choices() {
    let old = r#"{"runes":false,"spells":false,"show":true,"hud":0.9,"rank":"all","theme":"gold","marks":{"loading":false,"fight":true,"skill":false,"item":true,"minions":false,"leads":true}}"#;
    let s = Settings::read(old);
    assert_eq!((s.runes, s.spells, s.hud, s.rank, s.theme), (false, false, 0.9, Rank::All, 2));
    assert_eq!((THEMES[s.theme], Settings::read(r#"{"theme":"navy"}"#).theme), ("navy", 2), "gold is called navy now");
    assert_eq!(s.marks, [false, true, true, false, true, true], "each stays as it was, one it doesn't name starts on, and one that's gone does nothing");
    assert_eq!(Settings::read(""), Settings::default(), "no file at all");
    assert!(!s.accept && Settings::read(r#"{"accept":true}"#).accept, "accepting matches never starts by itself");
}

#[test]
fn settings_are_read_again_only_when_the_file_changed() {
    let (d, loaded) = (home("settings"), Loaded::default());
    let (file, at) = (d.join("settings.json"), SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000));
    let write = |text: &str, at: SystemTime| { std::fs::write(&file, text).unwrap(); std::fs::File::options().write(true).open(&file).unwrap().set_modified(at).unwrap() };
    let runes = || Settings::load_from(&file, &loaded).runes;
    std::fs::create_dir_all(&d).unwrap();
    assert!(runes(), "no file yet");
    write(r#"{"runes":false}"#, at);
    assert!(!runes());
    write(r#"{"runes":true}"#, at);
    assert!(!runes(), "the same time: not read again");
    write(r#"{"runes":true}"#, at + Duration::from_secs(1));
    assert!(runes());
    // Its time can be read and its text can't, as when another program holds it.
    write("", at);
    std::fs::write(&file, [0xFF]).unwrap();
    assert!(runes() && loaded.lock().unwrap().is_none(), "the defaults aren't kept");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn changing_your_skin_shows_it_and_imports_nothing_again() {
    let d = home("skin");
    save_old(&d, &key(266, "ranked", "top"), "16.24.1", AATROX, 3600);
    let e = with(&d, DEAD, false);
    let (lcu, c) = Client::start(vec![], 3);
    c.lock().unwrap().skins = json!({"skins": [{"id": 266_000}, {"id": 266_002, "chromas": [{"id": 266_003}]}]});
    e.lock().lcu = Some(lcu);
    let on = |skin| Pick { locked: true, skin, ..pick(266) };
    e.picked(on(266_000));
    let (asked, build) = { let i = e.lock(); (i.asked, i.view.build.clone().unwrap()) };
    e.picked(on(266_003));
    assert_eq!(e.lock().view.pick.skin, 266_000, "the last one stays until it's known");
    for _ in 0..200 { if e.lock().view.pick.skin == 266_002 { break } std::thread::sleep(Duration::from_millis(10)) }
    e.picked(on(266_003));
    let i = e.lock();
    assert_eq!((i.view.pick.skin, i.asked), (266_002, asked), "a colour has its skin's art, and nothing was asked for");
    assert!(Arc::ptr_eq(&build, i.view.build.as_ref().unwrap()));
    drop(i);
    e.remember();
    assert_eq!(Me::load(&d).skins[&266], 266_002, "and it's there next time");
}

#[test]
fn a_game_is_remembered_with_its_lane_and_decides_the_next_one() {
    let d = home("remember");
    save_old(&d, "lane-266", "16.24.1", "top", 60);
    save_old(&d, &key(266, "ranked", "jungle"), "16.24.1", AATROX, 60);
    let (lcu, _) = Client::start(vec![], 3);
    let e = engine(&d, DEAD);
    e.picked(Pick { position: "jungle".into(), locked: true, ..pick(266) });
    e.phase(&lcu, "InProgress");
    let v = e.lock().view.clone();
    assert_eq!((v.look, v.pick.champion), (Look::Game, 266), "the build stays up for its game");
    assert_eq!(pool::load(&d).iter().map(|p| (p.champion, p.lane.as_str())).collect::<Vec<_>>(), [(266, "jungle")]);
    // Next time no lane is assigned. Most play Aatrox top; this player doesn't.
    let e = engine(&d, DEAD);
    e.picked(Pick { position: String::new(), ..pick(266) });
    assert_eq!(e.lock().view.position, "jungle");
    // ARAM champions aren't chosen, and a dodge isn't a game.
    let e = engine(&d, DEAD);
    e.lock().view.mode = "aram".into();
    e.picked(Pick { locked: true, ..pick(267) });
    e.phase(&lcu, "InProgress");
    let e = engine(&d, DEAD);
    e.picked(Pick { locked: true, ..pick(268) });
    e.phase(&lcu, "Lobby");
    e.phase(&lcu, "InProgress"); // TFT, say.
    assert_eq!(e.lock().view.look, Look::No);
    assert_eq!(pool::load(&d).len(), 1);
}

#[test]
fn the_result_is_kept_with_the_enemy_worked_out_in_champ_select() {
    let d = home("result");
    let (lcu, c) = Client::start(vec![], 3);
    let e = mids(&d, DEAD);
    e.picked(Pick { locked: true, ..at_mid(AHRI) });
    e.drafted(with_others(&[ZED]), Board::default());
    e.phase(&lcu, "InProgress");
    // The tray, a new process, sees the game end.
    c.lock().unwrap().eog = json!({"gameId": 77, "gameMode": "CLASSIC", "localPlayer": {"championId": AHRI, "detectedTeamPosition": ""},
        "teams": [{"isPlayerTeam": true, "isWinningTeam": true, "players": [{"championId": AHRI}]}, {"isPlayerTeam": false, "isWinningTeam": false, "players": [{"championId": ZED}]}]});
    // And has seen the first item during it.
    let mut p: Value = serde_json::from_str(&std::fs::read_to_string(d.join("playing.json")).unwrap()).unwrap();
    p["first"] = json!([3118, 640]);
    std::fs::write(d.join("playing.json"), p.to_string()).unwrap();
    let e = mids(&d, DEAD);
    e.result(&lcu);
    e.result(&lcu);
    let g = history::load(&d);
    assert_eq!(g[0].first, Some((3118, 640)));
    assert_eq!(g.iter().map(|g| (g.champion, g.lane.as_str(), g.enemy, g.won, g.keystone)).collect::<Vec<_>>(), [(AHRI, "mid", ZED, true, 8010)]);
}

#[test]
fn camp_timers_that_are_off_can_be_turned_on() {
    let (lcu, c) = Client::start(vec![], 3);
    c.lock().unwrap().settings = json!({"HUD": {"MinimapEnableAllTimers": false}});
    let e = with(&home("timers"), DEAD, false);
    e.lock().lcu = Some(lcu);
    e.look_at_timers();
    until("they're off", || e.lock().view.timers == Some(Timers::Off));
    e.show_timers();
    until("they're on", || e.lock().view.timers == Some(Timers::On));
    assert_eq!(c.lock().unwrap().settings["HUD"]["MinimapEnableAllTimers"], true);
}
