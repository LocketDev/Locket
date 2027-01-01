use super::*;

#[test]
fn a_player_searched_with_league_closed_is_looked_up_elsewhere() {
    let d = home("away-page");
    let (o, asked) = crate::away::tests::opgg("EUW", "");
    let e = with(&d, &o.url, false);
    e.lookup_player("Shadowstep#EUW");
    until("their page", || e.lock().view.profile.is_some());
    let v = e.lock().view.clone();
    let p = v.profile.unwrap();
    assert_eq!((p.name.as_str(), p.plays[0].games, p.last_games.len(), p.lane.as_str(), &p.habits), ("Shadowstep#EUW", 63, 2, "mid", &crate::advice::habits::Habits::Closed));
    assert_eq!((v.asked, v.profile_loading), (Some(("Shadowstep#EUW".into(), "EUW")), false));
    e.lookup_away("Shadowstep#EUW", Some("KR"));
    until("nobody there", || e.lock().view.profile_miss.is_some());
    let v = e.lock().view.clone();
    assert_eq!((v.profile_miss.as_deref(), v.profile.is_none()), (Some("No player Shadowstep#EUW on KR"), true));
    e.close_profile();
    assert_eq!(e.lock().view.asked, None, "nothing of it is kept");
    assert_eq!(*asked.lock().unwrap(), ["EUW", "KR"]);
}

#[test]
fn opening_league_completes_the_page() {
    let d = home("away-opened");
    let (o, _) = crate::away::tests::opgg("EUW", "");
    let e = with(&d, &o.url, false);
    e.lookup_player("Shadowstep#EUW");
    until("their page", || e.lock().view.profile.is_some());
    // Not signed in at first: it knows nobody.
    let tries = Arc::new(AtomicUsize::new(0));
    let lcu = Lcu::test(crate::lcu::tests::serve_all(move |what, _| match what {
        w if w.contains("alias/lookup") => if tries.fetch_add(1, SeqCst) < 2 { (404, "", "{}".into()) } else { (200, "", json!({"puuid": "z"}).to_string()) },
        w if w.contains("summoners-by-puuid-cached") => (200, "", json!({"gameName": "Shadowstep", "tagLine": "EUW", "summonerLevel": 187}).to_string()),
        _ => (200, "", "{}".into()),
    }));
    e.lock().lcu = Some(lcu.clone());
    e.complete_profile(&lcu);
    until("the client's own page", || e.lock().view.profile.as_ref().is_some_and(|p| p.level == 187 && p.habits == crate::advice::habits::Habits::Few));
    assert_eq!(e.lock().view.asked, None);
}

#[test]
fn an_answer_to_a_closed_search_brings_no_page_back() {
    let d = home("closed-search");
    let e = with(&d, DEAD, false);
    e.lock().lcu = Some(Lcu::test(crate::lcu::tests::serve_all(|_, _| (404, "", "{}".into()))));
    e.lookup_player("Shadowstep#EUW");
    until("nobody", || e.lock().view.profile_miss.is_some());
    let page = e.lock().page;
    e.close_profile();
    // What a search still on its way says when it's closed just before.
    e.nobody("Shadowstep#EUW", page);
    e.turn_to("z", 0, "", false, Some(page));
    let v = e.lock().view.clone();
    assert!(v.profile.is_none() && !v.profile_loading && v.profile_miss.is_none());
}

#[test]
fn a_champion_can_be_looked_up_between_games_and_nothing_is_imported() {
    let d = home("browse");
    save_old(&d, &key(266, "ranked", "top"), "16.24.1", AATROX, 3600);
    let e = with(&d, DEAD, false);
    e.lock().view.phase = Phase::NoClient; // Not even League is needed.
    e.browse(266, "top", 0);
    let v = e.lock().view.clone();
    assert_eq!((v.look, v.pick.champion, v.pick.locked, v.build.unwrap().core[0], v.note), (Look::Browse, 266, false, 6692, None));
    // Champ select starts: what was looked up is gone, and leaving it does nothing to the draft.
    e.lock().view.phase = Phase::Select;
    e.leave();
    assert_eq!(e.lock().view.pick.champion, 266, "a running draft stays");
    e.lock().view.phase = Phase::Idle;
    e.leave();
    let v = e.lock().view.clone();
    assert!(v.look == Look::No && v.pick.champion == 0 && v.build.is_none() && v.statics.is_some());
}

#[test]
fn opened_during_a_game_it_shows_that_games_plan() {
    let d = home("resume");
    save_old(&d, &key(266, "ranked", "top"), "16.24.1", AATROX, 3600);
    let e = with(&d, DEAD, false);
    e.lock().view.phase = Phase::Game;
    e.resume(true);
    assert_eq!(e.lock().view.look, Look::No, "no plan, nothing to show");
    Plan { champion: 266, lane: "top".into(), enemy: 270, foes: vec![268, 270], ..Default::default() }.save(&d);
    e.resume(false);
    assert_eq!(e.lock().view.look, Look::No, "League doesn't say that it's this game");
    e.resume(true);
    let i = e.lock();
    assert_eq!((i.view.look, i.view.phase, i.view.pick.champion, i.view.position.as_str()), (Look::Game, Phase::Game, 266, "top"));
    assert_eq!((i.chosen_enemy, i.enemies.as_slice(), i.view.build.is_some()), (Some(270), &[270, 268][..], true));
}

#[test]
fn in_a_game_only_what_is_missing_is_asked_for() {
    let d = home("quiet");
    let (url, asked) = fake(|_| (200, "", AATROX.into()));
    save_old(&d, &key(266, "ranked", "top"), "16.23.1", AATROX, 48 * 3600);
    Plan { champion: 266, lane: "top".into(), ..Default::default() }.save(&d);
    let e = with(&d, &url, false);
    let old = |e: &Engine| !e.fresh(&key(266, "ranked", "top"), Some("16.24.1"));
    assert!(old(&e) && e.lanes_due(Some(&(Default::default(), false))));
    e.lock().view.phase = Phase::Game;
    assert!(!old(&e) && !e.lanes_due(Some(&(Default::default(), false))) && e.lanes_due(None));
    e.check_patch();
    assert!(e.lock().next_check.is_none(), "no new patch is looked for");
    e.resume(true);
    let v = settled(&e);
    assert!(v.build.is_some() && v.note.is_some_and(|n| n.1.starts_with("Build saved 2 days ago")), "it says how old it is");
    assert_eq!(asked.load(SeqCst), 0);
    // Nothing saved for this one: that's worth asking.
    Plan { champion: 267, lane: "top".into(), ..Default::default() }.save(&d);
    e.resume(true);
    assert!(settled(&e).build.is_some() && asked.load(SeqCst) > 0);
}

#[test]
fn a_champion_is_looked_up_by_itself_unless_an_enemy_is_named() {
    let d = home("alone");
    let (url, log) = opponents();
    let e = against(&d, &url);
    e.lock().view.phase = Phase::Idle;
    e.browse(266, "mid", 0);
    let v = settled(&e);
    assert_eq!(*log.lock().unwrap(), ["build", "lanes", "guide"], "whom it beats comes along");
    assert!(v.advice.versus.is_none() && v.advice.enemies.is_empty() && v.advice.tables.contains_key(&266) && v.build.is_some());
    e.browse(266, "mid", 238);
    let v = settled(&e);
    assert_eq!((v.advice.versus.as_ref().map(|v| v.enemy), v.advice.enemies.first()), (Some(238), Some(&238)));
    // And back to the champion, from what's saved.
    let asked = log.lock().unwrap().len();
    e.browse(266, "mid", 0);
    assert!(settled(&e).advice.versus.is_none() && log.lock().unwrap().len() == asked);
    assert!(e.cached() > 0);
    e.leave();
    assert_eq!(e.cached(), 0, "leaving the look-up drops what it parsed");
}

#[test]
fn looking_someone_up_leaves_the_draft_as_it_is() {
    let d = home("book");
    let (url, _) = opponents();
    let e = against(&d, &url);
    e.picked(mid());
    e.drafted(with_others(&[238]), Board::default());
    settled(&e);
    let about = |v: &View| (v.phase, v.look, v.pick.champion, v.position.clone(), v.advice.enemies.clone());
    let before = about(&e.lock().view);
    let b = e.book(|_| {});
    let foes = e.lock().view.advice.enemies.clone();
    b.look_up(&e, 103, "mid", 238, foes);
    let v = settled(&b);
    assert_eq!((v.phase, v.look, v.pick.champion, v.advice.versus.as_ref().map(|v| v.enemy)), (Phase::Idle, Look::Browse, 103, Some(238)));
    assert_eq!({ let mut all = v.advice.enemies.clone(); all.sort(); all }, [64, 122, 238], "the ones who are really there");
    assert!(v.build.is_some() && v.note.is_none());
    // Somebody not in this draft, by themselves; then back to the first as it was, with the other enemy it was seen against.
    b.look_up(&e, 266, "mid", 0, vec![]);
    assert!(settled(&b).advice.enemies.is_empty());
    b.reopen(v, 122);
    let v = settled(&b);
    assert_eq!((v.pick.champion, v.position.as_str(), v.advice.versus.as_ref().map(|v| v.enemy)), (103, "mid", Some(122)));
    settled(&e);
    assert_eq!(about(&e.lock().view), before);
    // In ARAM it's that build, and nobody to face.
    e.lock().view.mode = "aram".into();
    b.look_up(&e, 103, "", 0, vec![]);
    let v = settled(&b);
    assert!(v.mode == "aram" && v.build.is_some() && v.advice.versus.is_none() && v.advice.enemies.is_empty());
}

/// A champion looked up with the build you made on, left for another screen and gone back to.
#[test]
fn a_build_deleted_on_another_screen_is_not_on_any_more_when_you_go_back() {
    let d = home("own-gone");
    let e = mids(&d, DEAD);
    { let mut i = e.lock();
        (i.view.look, i.view.mode, i.view.position) = (Look::Browse, "ranked".into(), "mid".into());
        i.view.pick = at_mid(KATARINA);
        i.view.build = Some(Arc::new(Build { primary: vec![8112], core: vec![3100, 4645, 3157], ..Default::default() })); }
    let page = styles::own_page(8200, 8100, &[8229, 8226, 8210, 8237, 8139, 8106, 5008, 5008, 5001]).unwrap();
    e.change_own(Own { name: "Poke".into(), page, style: None });
    e.set_item(4645, 3089);
    let left = e.lock().view.clone();
    assert!(left.play.mine() && left.shown().unwrap().primary[0] == 8229);
    e.drop_own();
    e.reopen(left.clone(), 0);
    e.advise();
    let v = e.lock().view.clone();
    let b = v.shown().unwrap();
    assert_eq!((v.play, b.primary[0], b.core), (Play::default(), 8112, vec![3100, 4645, 3157]), "the usual one is, with its own items");
    // In the game you do play it, whatever became of it since.
    e.reopen(View { look: Look::Game, ..left }, 0);
    e.advise();
    let v = e.lock().view.clone();
    assert_eq!((v.play.mine(), v.shown().unwrap().primary[0]), (true, 8229));
}

#[test]
fn opened_during_a_game_without_a_known_opponent_nobody_is_named() {
    let d = home("resume-unclear");
    save_old(&d, &key(266, "ranked", "top"), "16.24.1", AATROX, 3600);
    let e = with(&d, DEAD, false);
    e.lock().view.phase = Phase::Game;
    Plan { champion: 266, lane: "top".into(), enemy: 0, foes: vec![268, 270], ..Default::default() }.save(&d);
    e.resume(true);
    let i = e.lock();
    assert_eq!((i.chosen_enemy, i.enemies.as_slice()), (None, &[268, 270][..]));
}

/// A running game on this PC, with you on Aatrox in it.
fn game(mode: &str, foes: &[(&str, &str)]) -> live::Client {
    let player = |name: String, champion: &str, team: &str, lane: &str| json!({"riotId": name, "rawChampionName": format!("game_character_displayname_{champion}"), "team": team, "position": lane, "items": []});
    let all: Vec<Value> = [player("me".into(), "Aatrox", "ORDER", "NONE")].into_iter().chain(foes.iter().enumerate().map(|(n, f)| player(format!("bot {n}"), f.0, "CHAOS", f.1))).collect();
    let text = json!({"activePlayer": {"riotId": "me", "level": 1}, "allPlayers": all, "gameData": {"gameTime": 20.0, "gameMode": mode, "mapNumber": 11}}).to_string();
    live::Client::at(serve(move |_, _| (200, "", text.clone())))
}

/// With Riot's own names for them, which is what the running game goes by.
fn named(e: &Engine) {
    let champions = [(266, "Aatrox"), (238, "Zed"), (103, "Ahri"), (80, "Pantheon")].map(|(c, n)| (c, (n.to_string(), format!("{n}.png")))).into();
    e.lock().view.statics = Some(Arc::new(Statics { version: "16.24.1".into(), champions, ..Default::default() }));
}

#[test]
fn an_enemy_champ_select_never_showed_is_there_once_the_game_is() {
    let d = home("custom");
    let (url, _) = opponents();
    let mut e = against(&d, &url);
    Arc::get_mut(&mut e).unwrap().game = game("PRACTICETOOL", &[("Pantheon", "MIDDLE")]);
    named(&e);
    let (lcu, _) = Client::start(vec![], 3);
    e.picked(Pick { locked: true, position: "adc".into(), ..pick(266) });
    settled(&e);
    e.phase(&lcu, "InProgress");
    let plan = || Plan::load(&d).unwrap();
    until("the marks know", || plan().enemy == 80);
    let v = e.lock().view.clone();
    assert_eq!((v.look, v.position.as_str(), v.advice.versus.as_ref().map(|v| v.enemy), v.advice.enemies.as_slice()), (Look::Game, "adc", Some(80), &[80][..]), "one bot is your opponent wherever it went");
    assert!(!plan().skills.is_empty() && plan().foes == [80]);
    let note = || -> Value { serde_json::from_str(&std::fs::read_to_string(d.join("playing.json")).unwrap_or_default()).unwrap_or(Value::Null) };
    until("the note knows", || note()["enemy"] == 80);
    assert_eq!((&note()["enemy"], &note()["lane"]), (&json!(80), &json!("adc")));
}

#[test]
fn opened_after_champ_select_it_finds_out_what_you_play() {
    let d = home("late");
    let (url, _) = opponents();
    let (lcu, c) = Client::start(vec![], 3);
    let mut e = against(&d, &url);
    Arc::get_mut(&mut e).unwrap().game = game("CLASSIC", &[("Zed", "MIDDLE"), ("Ahri", "TOP")]);
    named(&e);
    { let mut i = e.lock(); (i.view.phase, i.lcu) = (Phase::Idle, Some(lcu.clone())) }
    // Left from the game before.
    Plan { champion: 103, lane: "top".into(), ..Default::default() }.save(&d);
    c.lock().unwrap().flow = json!({"gameData": {"queue": {"gameMode": "CLASSIC"}, "teamOne": [{"puuid": "me", "championId": 266, "selectedPosition": "MIDDLE"}], "teamTwo": []}});
    e.phase(&lcu, "InProgress");
    until("its plan is there", || Plan::load(&d).is_some_and(|p| p.champion == 266));
    let (v, p) = (e.lock().view.clone(), Plan::load(&d).unwrap());
    assert_eq!((v.look, v.pick.champion, v.position.as_str(), v.build.is_some()), (Look::Game, 266, "mid", true));
    assert_eq!((p.lane.as_str(), p.enemy, p.skills.is_empty()), ("mid", 238, false));
    // TFT is a game too, and nothing to do with that plan.
    let e = with(&d, DEAD, false);
    { let mut i = e.lock(); (i.view.phase, i.lcu) = (Phase::Idle, Some(lcu.clone())) }
    c.lock().unwrap().flow = json!({"gameData": {"queue": {"gameMode": "TFT"}}});
    e.phase(&lcu, "InProgress");
    assert_eq!({ let i = e.lock(); (i.view.look, i.meeting) }, (Look::No, false));
}

#[test]
fn a_client_that_closes_or_starts_again_during_a_game_changes_nothing() {
    static THERE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    let d = home("restart");
    save_old(&d, &key(266, "ranked", "top"), "16.24.1", AATROX, 60);
    let (lcu, _) = Client::start(vec![], 3);
    let mut e = with(&d, DEAD, false);
    Arc::get_mut(&mut e).unwrap().there = || THERE.load(SeqCst);
    e.picked(Pick { locked: true, ..pick(266) });
    e.phase(&lcu, "InProgress");
    let now = || { let i = e.lock(); (i.view.phase, i.view.look, i.view.pick.champion) };
    let on = (Phase::Game, Look::Game, 266);
    e.lock().lcu = None;
    e.without_client();
    assert_eq!(now(), on, "closed");
    e.lock().lcu = Some(lcu.clone());
    e.phase(&lcu, "None");
    assert_eq!(now(), on, "open again, and it hasn't found the game yet");
    e.phase(&lcu, "InProgress");
    assert_eq!(now(), on);
    e.phase(&lcu, "None");
    THERE.store(false, SeqCst);
    until("the game's window closed", || now() == (Phase::Idle, Look::No, 0));
    // Locket itself started again, with the client closed.
    { let mut i = e.lock(); (i.view.phase, i.lcu) = (Phase::NoClient, None) }
    e.without_client();
    assert_eq!(now().0, Phase::NoClient, "no game");
    THERE.store(true, SeqCst);
    e.without_client();
    assert_eq!(now(), on);
    THERE.store(false, SeqCst);
    e.without_client();
    assert_eq!(now(), (Phase::NoClient, Look::No, 0), "over");
}
