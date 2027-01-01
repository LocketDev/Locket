//! How long each part takes, for whoever works on Locket: one line of OpenTelemetry's JSON (OTLP) after another in the file that
//! `LOCKET_OTEL_FILE` names. Without it a span is one look at an atomic and nothing is kept. Nothing here uses the network.
//! A span holds only numbers and words from this code, never text from a run, so no name, id or password can get into one.

use serde_json::{Value, json};
use std::cell::RefCell;
use std::marker::PhantomData;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// 0 isn't known yet, 1 is off, 2 is on.
static STATE: AtomicU8 = AtomicU8::new(0);
static FILE: OnceLock<Option<PathBuf>> = OnceLock::new();
static MODE: OnceLock<&'static str> = OnceLock::new();
static DONE: Mutex<Vec<Record>> = Mutex::new(Vec::new());

thread_local! { /** The spans that are open on this thread, as (trace, span). */ static OPEN: RefCell<Vec<(u128, u64)>> = const { RefCell::new(Vec::new()) }; }

/// What a span can say. There's no way in for a `String`: see above.
#[derive(Clone, Copy)]
pub enum Attr { Word(&'static str), Number(i64), Flag(bool) }
impl From<&'static str> for Attr { fn from(v: &'static str) -> Attr { Attr::Word(v) } }
impl From<i64> for Attr { fn from(v: i64) -> Attr { Attr::Number(v) } }
impl From<usize> for Attr { fn from(v: usize) -> Attr { Attr::Number(v as i64) } }
impl From<bool> for Attr { fn from(v: bool) -> Attr { Attr::Flag(v) } }

struct Record { trace: u128, id: u64, parent: Option<u64>, name: &'static str, began: u64, took: Duration, attrs: Vec<(&'static str, Attr)>, failed: Option<&'static str> }

/// Runs until it's dropped, and belongs to the thread it began on.
#[must_use = "it ends where it's dropped: give it a name"]
pub struct Span(Option<(Record, Instant)>, PhantomData<*const ()>);

fn on() -> bool { match STATE.load(Relaxed) { 1 => false, 2 => true, _ => look() } }

#[cold]
fn look() -> bool {
    FILE.get_or_init(|| {
        let file = std::env::var_os("LOCKET_OTEL_FILE").filter(|f| !f.is_empty()).map(PathBuf::from);
        STATE.store(if file.is_some() { 2 } else { 1 }, Relaxed);
        // Written beside the work and never by it. Often, as a test ends Locket without a word.
        if file.is_some() { std::thread::spawn(|| loop { std::thread::sleep(Duration::from_millis(250)); flush() }); }
        file
    }).is_some()
}

/// Which of Locket's two processes this is.
pub fn mode(name: &'static str) { let _ = MODE.set(name); }

/// Begin one, inside whichever is open on this thread. The part before the dot is the component.
#[inline]
pub fn span(name: &'static str) -> Span { if on() { begin(name) } else { Span(None, PhantomData) } }

fn begin(name: &'static str) -> Span {
    let id = new_id();
    let (trace, parent) = OPEN.with_borrow_mut(|o| {
        let last = o.last().copied();
        let trace = last.map_or_else(|| (new_id() as u128) << 64 | new_id() as u128, |l| l.0);
        o.push((trace, id));
        (trace, last.map(|l| l.1))
    });
    let began = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    Span(Some((Record { trace, id, parent, name, began, took: Duration::ZERO, attrs: vec![], failed: None }, Instant::now())), PhantomData)
}

impl Span {
    /// Whether anybody is measuring, for what takes work to say.
    pub fn on(&self) -> bool { self.0.is_some() }
    pub fn set(&mut self, key: &'static str, v: impl Into<Attr>) { if let Some((r, _)) = &mut self.0 { r.attrs.push((key, v.into())) } }
    /// It didn't work, and why in our own words: what League or OP.GG answered can have a name in it.
    pub fn fail(&mut self, why: &'static str) { if let Some((r, _)) = &mut self.0 { r.failed = Some(why) } }
}

impl Drop for Span {
    fn drop(&mut self) {
        let Some((mut r, at)) = self.0.take() else { return };
        r.took = at.elapsed();
        OPEN.with_borrow_mut(|o| o.retain(|o| o.1 != r.id));
        DONE.lock().unwrap_or_else(|p| p.into_inner()).push(r);
    }
}

/// Write down what's done. Also called as a process ends, for its last moments.
pub fn flush() {
    use std::io::Write;
    if !on() { return }
    let Some(Some(file)) = FILE.get() else { return };
    let done = std::mem::take(&mut *DONE.lock().unwrap_or_else(|p| p.into_inner()));
    if done.is_empty() { return }
    // One write a line, so two processes never mix theirs.
    if let Ok(mut f) = std::fs::File::options().create(true).append(true).open(file) { let _ = f.write_all(format!("{}\n", encode(MODE.get().unwrap_or(&"other"), &done)).as_bytes()); }
}

fn encode(mode: &'static str, done: &[Record]) -> Value {
    let attr = |k: &str, v: Attr| json!({"key": k, "value": match v { Attr::Word(w) => json!({"stringValue": w}), Attr::Number(n) => json!({"intValue": n.to_string()}), Attr::Flag(b) => json!({"boolValue": b}) }});
    let spans: Vec<Value> = done.iter().map(|r| {
        let mut s = json!({"traceId": format!("{:032x}", r.trace), "spanId": format!("{:016x}", r.id), "name": r.name, "kind": 1,
            "startTimeUnixNano": r.began.to_string(), "endTimeUnixNano": (r.began + r.took.as_nanos() as u64).to_string(),
            "attributes": r.attrs.iter().map(|(k, v)| attr(k, *v)).collect::<Vec<_>>()});
        if let Some(p) = r.parent { s["parentSpanId"] = format!("{p:016x}").into() }
        if let Some(why) = r.failed { s["status"] = json!({"code": 2, "message": why}) }
        s
    }).collect();
    json!({"resourceSpans": [{
        "resource": {"attributes": [attr("service.name", "locket".into()), attr("service.version", env!("CARGO_PKG_VERSION").into()), attr("process.pid", (std::process::id() as i64).into()), attr("locket.mode", mode.into())]},
        "scopeSpans": [{"scope": {"name": "locket"}, "spans": spans}],
    }]})
}

/// Another one each time, also in the next process. Never 0, which OpenTelemetry takes for none.
fn new_id() -> u64 {
    static N: AtomicU64 = AtomicU64::new(0);
    static FROM: OnceLock<u64> = OnceLock::new();
    let from = FROM.get_or_init(|| SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64) ^ (std::process::id() as u64).rotate_left(40));
    let mut x = from.wrapping_add(N.fetch_add(1, Relaxed).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    x = (x ^ x >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ x >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    (x ^ x >> 31).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_keeps_nothing_and_on_keeps_who_was_inside_whom() {
        // Nobody sets the variable for the tests.
        { let mut s = span("engine.nothing"); s.set("n", 1i64); s.fail("no"); assert!(s.0.is_none()) }
        assert!(OPEN.with_borrow(Vec::is_empty) && DONE.lock().unwrap().is_empty());
        {
            let mut a = begin("engine.import");
            a.set("locked", true);
            let mut b = begin("lcu.send");
            b.set("http.route", "/lol-perks/v1/pages");
            b.fail("no answer");
        }
        let next = begin("engine.advise");
        drop(next);
        let done = std::mem::take(&mut *DONE.lock().unwrap());
        let v = encode("window", &done);
        let [b, a, next] = v["resourceSpans"][0]["scopeSpans"][0]["spans"].as_array().unwrap().as_slice() else { panic!("{v}") };
        assert_eq!((&b["name"], &a["name"]), (&json!("lcu.send"), &json!("engine.import")));
        assert!(b["parentSpanId"] == a["spanId"] && b["traceId"] == a["traceId"] && a["parentSpanId"].is_null());
        assert!(next["parentSpanId"].is_null() && next["traceId"] != a["traceId"]);
        assert_eq!((a["traceId"].as_str().unwrap().len(), a["spanId"].as_str().unwrap().len()), (32, 16));
        assert_eq!((&b["status"], &a["status"]), (&json!({"code": 2, "message": "no answer"}), &Value::Null));
        assert_eq!(a["attributes"], json!([{"key": "locked", "value": {"boolValue": true}}]));
        let ns = |v: &Value, k: &str| v[k].as_str().unwrap().parse::<u64>().unwrap();
        assert!(ns(a, "endTimeUnixNano") >= ns(a, "startTimeUnixNano"));
        assert_eq!(v["resourceSpans"][0]["resource"]["attributes"][3]["value"]["stringValue"], "window");
    }
}
