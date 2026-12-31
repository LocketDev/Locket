//! Every ranked build and win-rate table in one file from our own site, so a champion you never picked has them at once, also
//! on a bad line or with OP.GG down. `api/all.mjs` makes it once a day and says what's in it: about 110 KB to download.
//! `cache.rs` looks here for what isn't saved, or was saved before this was made. Only ever read by line, never kept in memory.

use crate::cache;
use crate::draft::Lanes;
use crate::matchup;
use crate::opgg::Build;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FILE: &str = "ahead.txt";
/// Fewer lines than this is a broken file, not a quiet patch: there are over 500.
const LEAST: usize = if cfg!(test) { 2 } else { 200 };
/// How long our site may take to answer, and to send all of it: as for pictures, a slow line gets the time to finish.
const ANSWER: Duration = Duration::from_secs(12);
const WHOLE: Duration = Duration::from_secs(45);

/// Where everything is in the file: a key's line, from its text to its end.
struct Index { stamp: (SystemTime, u64), at: u64, patch: String, tag: String, places: HashMap<String, (u64, usize)> }

/// One answer in it, which nothing has been read of yet.
pub struct Found { file: PathBuf, key: String, place: (u64, usize), pub at: u64, pub patch: String, /** The file's own, for whoever keeps a parse of it. */ pub stamp: (SystemTime, u64) }

/// The file on disk, as this module writes it: `<unix time> <patch> <tag>`, then the lines as they came.
fn index(home: &Path) -> Option<Arc<Index>> {
    static READ: LazyLock<Mutex<HashMap<PathBuf, Arc<Index>>>> = LazyLock::new(Default::default);
    let file = home.join(FILE);
    let m = std::fs::metadata(&file).ok()?;
    let stamp = (m.modified().ok()?, m.len());
    if let Some(i) = READ.lock().unwrap_or_else(|p| p.into_inner()).get(home).filter(|i| i.stamp == stamp) { return Some(i.clone()) }
    let text = std::fs::read_to_string(&file).ok()?;
    let (head, _) = text.split_once('\n')?;
    let mut head = head.split(' ');
    let (at, patch, tag) = (head.next()?.parse().ok()?, head.next()?.to_string(), head.next().unwrap_or("").to_string());
    let (mut places, mut from) = (HashMap::new(), 0);
    for line in text.split_inclusive('\n') {
        if let Some((key, rest)) = line.split_once('\t') { places.insert(key.to_string(), ((from + key.len() + 1) as u64, rest.trim_end_matches('\n').len())); }
        from += line.len();
    }
    let i = Arc::new(Index { stamp, at, patch, tag, places });
    READ.lock().unwrap_or_else(|p| p.into_inner()).insert(home.into(), i.clone());
    Some(i)
}

/// What the file has under this key.
pub fn find(home: &Path, key: &str) -> Option<Found> {
    let i = index(home)?;
    Some(Found { place: *i.places.get(key)?, file: home.join(FILE), key: key.into(), at: i.at, patch: i.patch.clone(), stamp: i.stamp })
}

impl Found {
    /// Whether it was made after this file was written.
    pub fn after(&self, saved: SystemTime) -> bool { UNIX_EPOCH + Duration::from_secs(self.at) > saved }

    /// The text, as it would have been saved by itself.
    pub fn text(&self) -> Option<String> {
        let mut f = std::fs::File::open(&self.file).ok()?;
        // Another process can have put tomorrow's in its place: then these places are wrong, and it's looked up anew next time.
        let m = f.metadata().ok()?;
        if (m.modified().ok()?, m.len()) != self.stamp { return None }
        let mut line = vec![0; self.place.1];
        f.seek(SeekFrom::Start(self.place.0)).ok()?;
        f.read_exact(&mut line).ok()?;
        if self.key.starts_with("ranked-") { serde_json::from_slice(&line).ok() } else { String::from_utf8(line).ok() }
    }
}

/// How old it is and which patch it's of.
pub fn have(home: &Path) -> Option<(u64, String)> { index(home).map(|i| (cache::now().saturating_sub(i.at), i.patch.clone())) }

/// The lines worth keeping, or nothing when it isn't what `api/all.mjs` makes, or not all of it.
fn sound(text: &str) -> Option<(&str, Vec<&str>)> {
    let mut lines = text.lines();
    let mut head = lines.next()?.split(' ');
    let (Some("1"), Some(_), Some(patch)) = (head.next(), head.next(), head.next()) else { return None };
    let mut lines: Vec<&str> = lines.collect();
    let count: usize = lines.pop()?.strip_prefix("end ")?.parse().ok()?;
    if count != lines.len() || !patch.starts_with(|c: char| c.is_ascii_digit()) { return None }
    // Only what it's for, so that nothing else saved here can be replaced by it.
    lines.retain(|l| l.split_once('\t').is_some_and(|(key, text)| match key {
        "lanes" => Lanes::load(text).is_some(),
        k if k.starts_with("ranked-") => serde_json::from_str::<String>(text).ok().and_then(|t| Build::read(&t)).is_some_and(|b| b.sound()),
        k if k.starts_with("vs-") => matchup::load_counters(text).is_some_and(|c| !c.is_empty()),
        _ => false,
    }));
    (lines.len() >= LEAST).then_some((patch, lines))
}

/// Gets today's file from our cache at `site`: whether there is a new one now, or an error when the line or our site is down.
pub fn renew(agent: &ureq::Agent, site: &str, home: &Path) -> Result<bool, ()> {
    let had = index(home);
    let mut ask = agent.get(format!("{site}/v1/all")).config().http_status_as_error(false).timeout_connect(Some(ANSWER)).timeout_recv_response(Some(ANSWER)).timeout_global(Some(WHOLE)).build();
    if let Some(tag) = had.as_ref().map(|i| &i.tag).filter(|t| !t.is_empty()) { ask = ask.header("if-none-match", format!("\"{tag}\"")) }
    let mut r = ask.call().map_err(|_| ())?;
    if r.status() != 200 { return if r.status().as_u16() >= 500 { Err(()) } else { Ok(false) } }
    let of = |name: &str| r.headers().get(name).and_then(|h| h.to_str().ok()).unwrap_or("").to_string();
    // By this PC's own clock, which may be wrong: everything else saved here goes by that too.
    let (age, tag): (u64, _) = (of("x-locket-age").parse().unwrap_or(0), of("etag"));
    let tag: String = tag.trim_start_matches("W/").chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let text = r.body_mut().with_config().limit(4 << 20).read_to_string().map_err(|_| ())?;
    let Some((patch, lines)) = sound(&text) else { return Ok(false) };
    cache::write(&home.join(FILE), format!("{} {patch} {tag}\n{}\n", cache::now().saturating_sub(age), lines.join("\n"))).map(|()| true).map_err(|_| ())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::cache::tests::home;
    use crate::opgg::tests::AATROX;

    /// A day's file: these lines, made `age` seconds ago.
    pub fn save(home: &Path, age: u64, patch: &str, lines: &[(&str, &str)]) {
        let lines: Vec<String> = lines.iter().map(|(k, t)| format!("{k}\t{}", if k.starts_with("ranked-") { serde_json::json!(t).to_string() } else { t.to_string() })).collect();
        cache::write(&home.join(FILE), format!("{} {patch} abc\n{}\n", cache::now() - age, lines.join("\n"))).unwrap();
    }
    pub fn file(lines: &[String]) -> String { format!("1 5 16.24.1\n{}\nend {}\n", lines.join("\n"), lines.len()) }
    pub fn build(key: &str, text: &str) -> String { format!("{key}\t{}", serde_json::json!(text)) }

    #[test]
    fn only_whole_files_with_what_belongs_there_are_kept() {
        let lines = [build("ranked-266-top-emerald_plus", AATROX), "vs-266-top\t[[122,10,5]]".into(), "lanes\t[[266,[[1,1],[0,0],[0,0],[0,0],[0,0]]]]".into()];
        assert_eq!(sound(&file(&lines)).map(|(p, l)| (p, l.len())), Some(("16.24.1", 3)));
        // Bad lines go, and so does anything that's the player's own.
        let more = [&lines[..], &["pool\t[[1,\"top\"]]".into(), "guide-1-top-2\t{}".into(), "vs-1-top\t[]".into(), "vs-2-top\tjunk".into(), build("ranked-1-top-emerald_plus", "junk"), build("ranked-2-top-emerald_plus", &AATROX.replace("8010,9111", "8010,8010")), "lanes\t[]".into()]].concat();
        assert_eq!(sound(&file(&more)).unwrap().1, lines.iter().map(String::as_str).collect::<Vec<_>>());
        let whole = file(&lines);
        for cut in [0, 1, 20, whole.len() / 2, whole.len() - 3] { assert!(sound(&whole[..cut]).is_none(), "cut at {cut}") }
        for bad in ["", "<html>login</html>", &whole.replace("1 5 ", "2 5 "), &whole.replace("end 3", "end 4"), &file(&lines[..1])] { assert!(sound(bad).is_none(), "{bad:.40}") }
    }

    #[test]
    fn a_real_file_is_read_whole() {
        // Four champions as `node api/all.mjs` wrote them.
        let real = include_str!("../../tests/opgg/all.txt");
        let (patch, lines) = sound(real).unwrap();
        assert_eq!((patch, lines.len()), ("16.24.1", 13), "every line is one the app can use");
        let d = home("ahead-real");
        cache::write(&d.join(FILE), format!("5 {patch} \n{}\n", lines.join("\n"))).unwrap();
        for (c, lane) in [(266, "top"), (266, "jungle"), (145, "adc"), (20, "jungle"), (62, "top"), (62, "jungle")] {
            let b = Build::read(&find(&d, &format!("ranked-{c}-{lane}-emerald_plus")).unwrap().text().unwrap()).unwrap();
            assert!(b.sound() && b.rune_games > 0 && b.position == lane, "{c} {lane}: {b:?}");
            assert!(matchup::load_counters(&find(&d, &format!("vs-{c}-{lane}")).unwrap().text().unwrap()).unwrap().len() > 20);
        }
        let lanes = Lanes::load(&find(&d, "lanes").unwrap().text().unwrap()).unwrap();
        assert!(lanes.0.len() > 150 && lanes.0[&266][0].0 > lanes.0[&266][2].0, "Aatrox is mostly played top");
        assert!(find(&d, "vs-1-top").is_none() && find(&d, "").is_none());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_file_replaced_meanwhile_is_not_read_by_the_old_places() {
        let d = home("ahead-replaced");
        save(&d, 60, "16.24.1", &[("vs-1-top", "[[1,1,1]]"), ("vs-2-top", "[[2,2,2]]")]);
        let old = find(&d, "vs-2-top").unwrap();
        assert_eq!(old.text().as_deref(), Some("[[2,2,2]]"));
        save(&d, 0, "16.24.1", &[("vs-1-top", "[[1,1,1],[5,5,5]]"), ("vs-2-top", "[[3,3,3]]")]);
        assert_eq!((old.text(), find(&d, "vs-2-top").unwrap().text().as_deref()), (None, Some("[[3,3,3]]")));
        std::fs::remove_file(d.join(FILE)).unwrap();
        assert!(find(&d, "vs-2-top").is_none() && have(&d).is_none());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn it_comes_down_once_and_a_bad_answer_leaves_yesterdays() {
        use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
        let d = home("ahead-renew");
        let lines = ["vs-266-top\t[[122,10,5]]".to_string(), "vs-122-top\t[[266,10,5]]".into()];
        // One that says what was asked, headers and all.
        let (seen, l) = (Arc::new(Mutex::new(vec![])), std::net::TcpListener::bind("127.0.0.1:0").unwrap());
        let (log, url, count) = (seen.clone(), format!("http://{}", l.local_addr().unwrap()), AtomicUsize::new(0));
        std::thread::spawn(move || for s in l.incoming() {
            use std::io::{BufRead, Write};
            let mut s = s.unwrap();
            let head: Vec<String> = std::io::BufReader::new(&s).lines().map_while(|l| l.ok().filter(|l| !l.is_empty())).collect();
            log.lock().unwrap().push(head.join("\n").to_lowercase());
            let (code, header, body) = match count.fetch_add(1, SeqCst) {
                0 => (200, "ETag: W/\"a1\"\r\nx-locket-age: 7200\r\n", file(&lines)),
                1 => (304, "", String::new()),
                2 => (200, "ETag: \"a2\"\r\n", "<html>".into()),
                3 => (404, "", String::new()),
                4 => (500, "", String::new()),
                _ => (200, "ETag: \"a3\"\r\nx-locket-age: 60\r\n", file(&lines).replace("16.24.1", "16.25.1")),
            };
            write!(s, "HTTP/1.1 {code} X\r\n{header}connection: close\r\ncontent-length: {}\r\n\r\n{body}", body.len()).unwrap();
        });
        let agent = crate::statics::web();
        let renew = || renew(&agent, &url, &d);
        assert_eq!(renew(), Ok(true));
        let (age, patch) = have(&d).unwrap();
        assert!((7200..7210).contains(&age) && patch == "16.24.1", "{age} {patch}");
        assert_eq!([renew(), renew(), renew(), renew()], [Ok(false), Ok(false), Ok(false), Err(())]);
        assert_eq!(have(&d).unwrap().1, "16.24.1");
        assert_eq!((renew(), have(&d).unwrap().1), (Ok(true), "16.25.1".to_string()));
        let seen = seen.lock().unwrap();
        assert!(seen[0].starts_with("get /v1/all ") && seen[0].contains("accept-encoding: gzip"), "{seen:?}");
        assert!(!seen[0].contains("if-none-match") && seen[1].contains("if-none-match: \"a1\"") && seen[5].contains("if-none-match: \"a1\""), "{seen:?}");
        assert!(super::renew(&agent, "http://127.0.0.1:1", &d).is_err());
        let _ = std::fs::remove_dir_all(d);
    }
}
