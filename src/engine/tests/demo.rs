use super::*;

#[test]
fn a_made_up_draft_walks_through_every_moment_and_leaves_no_trace() {
    let d = home("demo");
    save_old(&d, &key(266, "ranked", "top"), "16.24.1", AATROX, 3600);
    let e = with(&d, DEAD, true);
    e.lock().demo = true;
    let draft = Draft { lane: "top".into(), pool: vec![266, 267], foes: vec![270, 268, 269, 271, 272], mates: vec![273] };
    for (step, phase, champion, foes, banning) in [(Step::Ban, Phase::Select, 0, 0, true), (Step::Pick, Phase::Select, 0, 0, false), (Step::Enemy, Phase::Select, 0, 0, false), (Step::Locked, Phase::Select, 266, 5, false), (Step::Game, Phase::Game, 266, 5, false), (Step::Aram, Phase::Select, 266, 0, false)] {
        e.play(&draft, step);
        let i = e.lock();
        assert_eq!((i.view.phase, i.view.pick.champion, i.enemies.len(), i.board.banning), (phase, champion, foes, banning), "{step:?}");
    }
    assert!(!d.join("picks.json").exists() && !d.join("playing.json").exists());
}
