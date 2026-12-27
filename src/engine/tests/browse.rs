use super::*;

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
    e.resume();
    assert_eq!(e.lock().view.look, Look::No, "no plan, nothing to show");
    Plan { champion: 266, lane: "top".into(), enemy: 270, foes: vec![268, 270], ..Default::default() }.save(&d);
    e.resume();
    let i = e.lock();
    assert_eq!((i.view.look, i.view.phase, i.view.pick.champion, i.view.position.as_str()), (Look::Game, Phase::Game, 266, "top"));
    assert_eq!((i.chosen_enemy, i.enemies.as_slice(), i.view.build.is_some()), (Some(270), &[270, 268][..], true));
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

#[test]
fn opened_during_a_game_without_a_known_opponent_nobody_is_named() {
    let d = home("resume-unclear");
    save_old(&d, &key(266, "ranked", "top"), "16.24.1", AATROX, 3600);
    let e = with(&d, DEAD, false);
    e.lock().view.phase = Phase::Game;
    Plan { champion: 266, lane: "top".into(), enemy: 0, foes: vec![268, 270], ..Default::default() }.save(&d);
    e.resume();
    let i = e.lock();
    assert_eq!((i.chosen_enemy, i.enemies.as_slice()), (None, &[268, 270][..]));
}
