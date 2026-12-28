use super::*;

/// Champ select in League, where Ahri is shown and it's this turn.
fn select(phase: &str, turn: &str) -> Value {
    json!({"localPlayerCellId": 0, "timer": {"phase": phase}, "myTeam": [{"cellId": 0, "championId": 0, "championPickIntent": AHRI, "assignedPosition": "middle"}, {"cellId": 1, "championPickIntent": YASUO}], "theirTeam": [],
        "actions": [[{"id": 7, "actorCellId": 0, "type": "ban", "completed": false, "isInProgress": turn == "ban", "championId": 0, "pickTurn": 2}], [{"id": 9, "actorCellId": 0, "type": "pick", "completed": false, "isInProgress": turn == "pick", "championId": 0}]]})
}

fn drafting(name: &str, s: Value) -> (Arc<Engine>, Arc<Mutex<Client>>) {
    let (lcu, c) = Client::start(vec![], 3);
    c.lock().unwrap().session = s.clone();
    let e = engine(&home(name), DEAD);
    e.lock().lcu = Some(lcu);
    e.session(&s);
    (e, c)
}

fn over(e: &Engine) -> Option<Sent> { until("an answer", || e.lock().view.sent.is_none_or(|s| s.no)); e.lock().view.sent }
fn sent(c: &Mutex<Client>) -> Vec<String> { c.lock().unwrap().log.iter().filter(|l| l.contains("/actions/")).cloned().collect() }

#[test]
fn each_press_does_its_own_thing_in_league_and_no_other() {
    for (n, (phase, turn, act, id, completed)) in [("PLANNING", "", Act::Declare, 9, false), ("BAN_PICK", "ban", Act::Ban, 7, true), ("BAN_PICK", "pick", Act::Lock, 9, true)].into_iter().enumerate() {
        let (e, c) = drafting(&format!("act-{n}"), select(phase, turn));
        e.act(act, ZED, None);
        assert_eq!(over(&e), None, "{act:?}");
        assert_eq!(sent(&c), [format!("PATCH /lol-champ-select/v1/session/actions/{id}")]);
        let entry = c.lock().unwrap().session["actions"][(id == 9) as usize][0].clone();
        assert_eq!((entry["championId"].as_i64(), entry["completed"].as_bool(), entry["id"].as_i64()), (Some(ZED), Some(completed), Some(id)));
        assert!(act != Act::Ban || entry["pickTurn"] == 2, "the rest of it goes back as it came");
        // The other two are nothing League asks for now.
        for other in [Act::Declare, Act::Ban, Act::Lock] { if other != act { c.lock().unwrap().session = select(phase, turn); e.act(other, ZED, None); assert_eq!(over(&e), None); } }
        assert_eq!(sent(&c).len(), 1);
    }
}

#[test]
fn what_happened_since_you_looked_stops_it() {
    let now = |change: &dyn Fn(&mut Value), act, champion, knew, name: &str| {
        let (e, c) = drafting(name, select("BAN_PICK", if act == Act::Ban { "ban" } else { "pick" }));
        change(&mut c.lock().unwrap().session);
        e.act(act, champion, knew);
        (over(&e), sent(&c).len(), e.lock().board.clone())
    };
    let banned = |s: &mut Value| s["bans"] = json!({"myTeamBans": [ZED], "theirTeamBans": []});
    let (no, asked, b) = now(&banned, Act::Ban, ZED, None, "act-banned");
    assert!((no, asked) == (None, 0) && b.banned == [ZED], "a teammate banned them a moment ago, and the screen knows");
    assert_eq!(now(&banned, Act::Lock, ZED, None, "act-gone").1, 0);
    let wants = |s: &mut Value| s["myTeam"][1]["championPickIntent"] = json!(ZED);
    assert_eq!(now(&wants, Act::Ban, ZED, None, "act-wants").1, 0);
    assert_eq!(now(&wants, Act::Ban, ZED, Some(Snag::Wanted), "act-refused").1, 0, "League wouldn't let you anyway");
    assert_eq!((now(&wants, Act::Lock, ZED, None, "act-new").1, now(&wants, Act::Lock, ZED, Some(Snag::Wanted), "act-knew").1), (0, 1), "only once you've seen it");
    assert_eq!((now(&|_| {}, Act::Ban, AHRI, None, "act-own").1, now(&|_| {}, Act::Ban, AHRI, Some(Snag::Yours), "act-own2").1), (0, 1), "whom you showed yourself");
    let over_ = |s: &mut Value| s["timer"]["phase"] = json!("FINALIZATION");
    assert_eq!(now(&over_, Act::Lock, ZED, None, "act-late").1, 0, "the time ran out");
}

#[test]
fn a_champion_you_dont_own_is_never_sent_and_one_you_just_bought_is() {
    let (e, c) = drafting("act-owned", select("BAN_PICK", "pick"));
    e.lock().pickable = Some(vec![AHRI]);
    e.act(Act::Lock, ZED, None);
    assert_eq!((over(&e), sent(&c).len()), (None, 0));
    c.lock().unwrap().pickable = json!([AHRI, ZED]);
    e.session(&select("BAN_PICK", ""));
    e.session(&select("BAN_PICK", "pick"));
    until("the shop", || e.lock().pickable.as_ref().is_some_and(|p| p.len() == 2));
    e.act(Act::Lock, ZED, None);
    assert_eq!((over(&e), sent(&c).len()), (None, 1));
}

#[test]
fn a_refusal_is_said_until_the_turn_is_over_and_doesnt_stop_another_try() {
    let (e, c) = drafting("act-no", select("BAN_PICK", "ban"));
    c.lock().unwrap().refuses = true;
    e.act(Act::Ban, ZED, None);
    assert_eq!(over(&e), Some(Sent { act: Act::Ban, champion: ZED, no: true }));
    c.lock().unwrap().refuses = false;
    e.act(Act::Ban, SYNDRA, None);
    assert_eq!(over(&e), None);
    c.lock().unwrap().refuses = true;
    e.lock().view.sent = Some(Sent { act: Act::Ban, champion: ZED, no: true });
    e.session(&select("BAN_PICK", "pick"));
    assert_eq!(e.lock().view.sent, None);
    // League closed in between, and champ select being over.
    e.lock().lcu = None;
    e.act(Act::Lock, ZED, None);
    assert!(over(&e).is_some_and(|s| s.no));
    (e.lock().view.phase, e.lock().view.sent) = (Phase::Idle, None);
    e.act(Act::Lock, ZED, None);
    assert_eq!(e.lock().view.sent, None);
}
