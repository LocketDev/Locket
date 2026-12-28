use super::*;

const ACCEPT: &str = "POST /lol-matchmaking/v1/ready-check/accept";

/// In the queue, with a match that League says this about.
fn queued(name: &str, on: bool, answer: &str) -> (Arc<Engine>, Lcu, Arc<Mutex<Client>>) {
    let (lcu, c) = Client::start(vec![], 3);
    c.lock().unwrap().ready = json!({"state": "InProgress", "playerResponse": answer});
    let e = engine(&home(name), DEAD);
    { let mut i = e.lock(); i.lcu = Some(lcu.clone()); i.view.phase = Phase::Idle; i.settings.accept = on }
    (e, lcu, c)
}

fn accepted(c: &Mutex<Client>) -> usize { c.lock().unwrap().log.iter().filter(|l| *l == ACCEPT).count() }
fn later() { std::thread::sleep(Duration::from_millis(400)) }

#[test]
fn a_match_is_accepted_once_and_only_after_a_moment() {
    let (e, lcu, c) = queued("accept-on", true, "None");
    e.phase(&lcu, "ReadyCheck");
    assert_eq!(accepted(&c), 0, "the player has a moment to decline");
    until("accepting", || accepted(&c) == 1);
    // League hung up and came back: the same match is said again.
    e.phase(&lcu, "ReadyCheck");
    later();
    assert_eq!(accepted(&c), 1);
}

#[test]
fn nothing_is_accepted_unless_asked_for_or_once_the_player_answered() {
    assert!(!Settings::default().accept);
    for (n, (on, answer)) in [(false, "None"), (true, "Declined"), (true, "Accepted")].into_iter().enumerate() {
        let (e, lcu, c) = queued(&format!("accept-no-{n}"), on, answer);
        e.phase(&lcu, "ReadyCheck");
        later();
        assert_eq!(accepted(&c), 0, "{on} {answer}");
    }
}

#[test]
fn a_match_that_went_away_or_a_switch_turned_off_stops_it() {
    let (e, lcu, c) = queued("accept-gone", true, "None");
    e.phase(&lcu, "ReadyCheck");
    e.phase(&lcu, "Matchmaking");
    later();
    assert_eq!(accepted(&c), 0);
    e.phase(&lcu, "ReadyCheck");
    e.lock().settings.accept = false;
    later();
    assert_eq!(accepted(&c), 0);
}
