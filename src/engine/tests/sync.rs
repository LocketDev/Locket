use super::*;

const COMET: [i64; 9] = [8229, 8226, 8210, 8237, 8139, 8106, 5008, 5008, 5001];
const SPARE: &str = "Locket: Champ 266 Arcane Comet";

fn comet() -> Page { Page { games: 300, wins: 150, ..styles::own_page(8200, 8100, &COMET).unwrap() } }

/// Locked in on Aatrox top, with Conqueror as the usual build and Comet beside it, both in League next to a page of the player's own.
fn locked(name: &str) -> (Arc<Engine>, Lcu, Arc<Mutex<Client>>, Home) {
    let d = home(name);
    let (lcu, c) = Client::start(vec![json!({"id": 1, "name": "Mine", "primaryStyleId": 8000, "subStyleId": 8400, "selectedPerkIds": [8005, 9111, 9105, 8299, 8453, 8473, 5008, 5008, 5001]})], 6);
    let e = again(&d, &lcu);
    (e, lcu, c, d)
}

/// The same champion in another game, by a Locket that was just started.
fn again(d: &Home, lcu: &Lcu) -> Arc<Engine> {
    save_old(d, &key(266, "ranked", "top"), "16.24.1", AATROX, 60);
    // Without looking into matchups, so that the pages below stay.
    let e = with(d, DEAD, false);
    { let mut i = e.lock();
      i.lcu = Some(lcu.clone());
      i.settings = Settings { runes: true, items: true, spells: false, popup: false, show: false, ..Settings::default() };
      let mut st = Statics { version: "16.24.1".into(), champions: [(266, ("Champ 266".to_string(), String::new()))].into(), ..Default::default() };
      st.runes = [(8229, ("Arcane Comet".to_string(), String::new(), 0)), (8010, ("Conqueror".to_string(), String::new(), 0))].into();
      i.view.statics = Some(Arc::new(st)); }
    e.picked(Pick { locked: true, ..pick(266) });
    until("the import is over", || e.lock().view.note.is_some());
    { let mut i = e.lock(); i.view.advice = Arc::new(Advice { pages: vec![comet()], ..Default::default() }); }
    e.import(Import::Items);
    e
}

fn change(c: &Mutex<Client>, name: &str, f: impl FnOnce(&mut Value)) { f(c.lock().unwrap().pages.iter_mut().find(|p| p["name"] == name).unwrap()) }
fn select(c: &Mutex<Client>, name: &str) { for p in &mut c.lock().unwrap().pages { p["current"] = json!(p["name"] == name) } }
fn names(c: &Mutex<Client>) -> Vec<String> { c.lock().unwrap().names().iter().map(|n| n.to_string()).collect() }
fn keystone(e: &Engine) -> i64 { e.lock().view.shown().unwrap().primary[0] }
fn on(c: &Mutex<Client>) -> String { c.lock().unwrap().pages.iter().find(|p| p["current"] == true).unwrap()["name"].as_str().unwrap().into() }

#[test]
fn another_build_selected_in_league_is_the_one_locket_shows_and_remembers() {
    let (e, _, c, d) = locked("sync-select");
    assert_eq!((names(&c), on(&c)), (vec!["Mine".into(), TITLE.into(), SPARE.into()], TITLE.into()));
    c.lock().unwrap().log.clear();
    e.follow(false);
    assert!(e.lock().league.pages.len() == 2 && c.lock().unwrap().log.is_empty(), "what Locket did itself is nothing new");
    select(&c, SPARE);
    e.follow(false);
    assert_eq!((keystone(&e), styles::chosen(&d, 266, "top")), (8229, Some(Chosen::Page(8229, 8100))));
    std::thread::sleep(RETRY);
    e.import(Import::Items);
    e.import(Import::Auto);
    assert_eq!((names(&c), on(&c)), (vec!["Mine".into(), TITLE.into(), SPARE.into()], SPARE.into()), "every page stays where it was");
    // And back.
    select(&c, TITLE);
    e.follow(false);
    assert_eq!((keystone(&e), styles::chosen(&d, 266, "top")), (8010, None));
}

#[test]
fn runes_changed_in_league_are_your_own_build_from_then_on() {
    let (e, lcu, c, d) = locked("sync-edit");
    change(&c, TITLE, |p| p["selectedPerkIds"][1] = json!(9101));
    e.follow(false);
    { let v = e.lock().view.clone(); assert!(v.play.mine() && v.shown().unwrap().primary == [8010, 9101, 9105, 8299]); }
    until("the usual build has a page again", || names(&c) == ["Mine", TITLE, SPARE, "Locket: Champ 266 Conqueror"]);
    assert_eq!(on(&c), TITLE);
    // Next game, with everything of ours gone in between.
    c.lock().unwrap().pages.truncate(1);
    let e = again(&d, &lcu);
    assert!(e.lock().view.play.mine());
    assert_eq!((on(&c), c.lock().unwrap().pages.iter().find(|p| p["name"] == TITLE).unwrap()["selectedPerkIds"][1].clone()), (TITLE.into(), json!(9101)));
    // The usual one again, from Locket: theirs stays beside it.
    e.set_page(None);
    until("they changed places", || names(&c).contains(&"Locket: Champ 266 Yours".into()) && on(&c) == TITLE);
    let v = e.lock().view.clone();
    assert_eq!((v.shown().unwrap().primary[0], v.play.mine(), v.play.own().is_some()), (8010, false, true));
}

#[test]
fn a_name_given_in_league_is_the_builds_name() {
    let (e, lcu, c, d) = locked("sync-name");
    change(&c, SPARE, |p| p["name"] = json!("Locket: Zed killer"));
    e.follow(false);
    assert_eq!(styles::own(&d, 266, "top").unwrap().name, "Zed killer");
    // Once it has a name, runes changed on another build leave it alone.
    change(&c, TITLE, |p| p["selectedPerkIds"][1] = json!(9101));
    e.follow(false);
    assert_eq!(styles::own(&d, 266, "top").unwrap().page.primary[0], 8229);
    assert_eq!(e.lock().view.shown().unwrap().primary[1], 9101, "but the window shows what's really on");
    // Without our mark it's the player's page: it's selected, and never written or doubled.
    change(&c, "Locket: Zed killer", |p| p["name"] = json!("My Zed"));
    e.follow(false);
    select(&c, "My Zed");
    e.follow(false);
    assert_eq!((styles::own(&d, 266, "top").unwrap().name.as_str(), styles::chosen(&d, 266, "top")), ("My Zed", Some(Chosen::Yours)));
    std::thread::sleep(RETRY * 2); // That game's last import is over.
    select(&c, "Mine");
    c.lock().unwrap().pages.retain(|p| !p["name"].as_str().unwrap().starts_with("Locket"));
    let e = again(&d, &lcu);
    assert_eq!((on(&c), e.lock().view.play.mine()), ("My Zed".into(), true));
    assert!(names(&c).iter().filter(|n| n.contains("Zed")).count() == 1);
}

#[test]
fn a_page_deleted_in_league_is_deleted() {
    let (e, lcu, c, d) = locked("sync-delete");
    change(&c, TITLE, |p| p["selectedPerkIds"][1] = json!(9101));
    e.follow(false);
    until("the usual build has a page again", || names(&c).len() == 4 && e.lock().league.pages.len() == 3);
    c.lock().unwrap().pages.retain(|p| p["name"] != TITLE && p["name"] != SPARE);
    select(&c, "Locket: Champ 266 Conqueror");
    e.follow(false);
    assert_eq!((styles::own(&d, 266, "top"), styles::chosen(&d, 266, "top"), e.lock().view.play.mine()), (None, None, false));
    std::thread::sleep(RETRY);
    e.import(Import::Items);
    assert_eq!(names(&c), ["Mine", "Locket: Champ 266 Conqueror"], "not put back while you're still choosing");
    again(&d, &lcu);
    assert_eq!(names(&c).iter().filter(|n| *n == SPARE).count(), 1, "the next game has the usual ones again");
}

#[test]
fn your_own_page_selected_in_league_stays_and_shows_what_it_is() {
    let (e, _, c, d) = locked("sync-hand");
    let core = e.lock().view.shown().unwrap().core;
    select(&c, "Mine");
    e.follow(false);
    { let v = e.lock().view.clone(); assert_eq!((v.hand.as_ref().unwrap().0.as_str(), v.shown().unwrap().primary[0], v.shown().unwrap().core), ("Mine", 8005, core)); }
    e.import(Import::Auto);
    e.import(Import::Items);
    assert_eq!((on(&c), names(&c).len(), styles::chosen(&d, 266, "top"), styles::own(&d, 266, "top")), ("Mine".into(), 3, None, None));
    e.import_again();
    until("ours is on again when you ask", || on(&c) == TITLE);
    assert!(e.lock().view.hand.is_none());
    // An answer without any page isn't somebody deleting them all.
    change(&c, TITLE, |p| p["selectedPerkIds"][1] = json!(9101));
    e.follow(false);
    std::thread::sleep(RETRY);
    let all = std::mem::take(&mut c.lock().unwrap().pages);
    e.follow(false);
    c.lock().unwrap().pages = all;
    assert!(styles::own(&d, 266, "top").is_some());
}

#[test]
fn a_build_made_here_goes_into_league_when_you_pause_and_the_next_game_has_it() {
    let (e, lcu, c, d) = locked("own-made");
    let own = |f: &dyn Fn(&mut Own)| { let v = e.lock().view.clone(); let mut o = v.play.own().cloned().or_else(|| v.copy()).unwrap(); f(&mut o); e.change_own(o) };
    own(&|_| {});
    own(&|o| o.page.primary[1] = 9101);
    assert_eq!((styles::own(&d, 266, "top").unwrap().page.primary[1], styles::chosen(&d, 266, "top")), (9101, Some(Chosen::Yours)), "kept at once");
    // League still has it as it was, which is nobody's change.
    e.follow(false);
    { let v = e.lock().view.clone(); assert!(v.hand.is_none() && v.shown().unwrap().primary[1] == 9101); }
    let perks = |name: &str| c.lock().unwrap().pages.iter().find(|p| p["name"] == name).map(|p| p["selectedPerkIds"][1].as_i64().unwrap());
    until("it's in League, beside the build it was made from", || perks(TITLE) == Some(9101) && names(&c).contains(&"Locket: Champ 266 Conqueror".into()));
    own(&|o| o.name = "Zed killer".into());
    until("its page has the name", || perks("Locket: Zed killer") == Some(9101) && names(&c).len() == 4);
    until("and is on", || on(&c) == "Locket: Zed killer");
    c.lock().unwrap().pages.truncate(1);
    let e = again(&d, &lcu);
    let v = e.lock().view.clone();
    assert_eq!((v.play.own().unwrap().name.as_str(), v.play.mine(), on(&c).as_str()), ("Zed killer", true, "Locket: Zed killer"));
}

#[test]
fn a_build_deleted_here_leaves_league_too_and_a_page_of_the_players_never_does() {
    let (e, _, c, d) = locked("own-drop");
    let mut o = e.lock().view.copy().unwrap();
    (o.page.primary[1], o.name) = (9101, "Zed killer".into());
    e.change_own(o.clone());
    until("it's on", || on(&c) == "Locket: Zed killer");
    // A change that hasn't gone in yet goes with it.
    e.change_own(Own { name: "Other".into(), ..o.clone() });
    e.drop_own();
    until("the usual one is on", || names(&c) == ["Mine", SPARE, TITLE] || names(&c) == ["Mine", TITLE, SPARE]);
    std::thread::sleep(RETRY);
    assert_eq!((on(&c), names(&c).len(), styles::own(&d, 266, "top"), styles::chosen(&d, 266, "top")), (TITLE.into(), 3, None, None));
    // While another one is on, that one stays.
    e.change_own(o);
    until("made again", || on(&c) == "Locket: Zed killer");
    e.set_page(Some(comet()));
    until("Comet is on", || keystone(&e) == 8229 && on(&c) == TITLE);
    until("yours is beside it", || names(&c).contains(&"Locket: Zed killer".into()));
    e.drop_own();
    until("only yours goes", || !names(&c).contains(&"Locket: Zed killer".into()));
    assert_eq!((keystone(&e), styles::chosen(&d, 266, "top"), names(&c)[0].as_str()), (8229, Some(Chosen::Page(8229, 8100)), "Mine"));
}
