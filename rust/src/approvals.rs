//! What a person decided, as the team's door says it: whether a held call may run, and what was answered to a raised
//! hand.
//!
//! Read at the door, kept in this process's memory alone, never on the disk:
//! - a yes serves `HOLDS` at most, counted from the question to the door: no call prolongs it, no option changes it, and the
//!   computer's sleep does not hide it (two clocks, the first one past ends it). Then it is read again; a door that does
//!   not answer holds the call, the earlier yes never serves in its place;
//! - a no, an absence and an error are never kept for a held call: the next one reads the door again;
//! - a yes is the point's (the function's and its caller's), this Board's and the signed-in person's: a `logout` or
//!   another person's sign-in ends it. The function's code cannot change while a compiled program runs;
//! - one reading at a time for a point: the calls that wait share its answer.
//!
//! A call already started is not stopped.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::ThreadId;
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

use crate::ideas::Door;

/// How long a yes serves without being read again. A constant: no variable, no option.
const HOLDS: Duration = Duration::from_secs(30);

const NO_ANSWER: &str = "the approval service did not answer";

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|p| p.into_inner())
}

#[cfg(not(test))]
mod now {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{Instant, SystemTime};

    /// Moves at each `logout` and at each sign-in of another person: no yes read before serves after.
    static SIGNED: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn signed() -> u64 {
        SIGNED.load(Ordering::SeqCst)
    }
    pub(crate) fn person_changed() {
        SIGNED.fetch_add(1, Ordering::SeqCst);
    }
    pub(crate) fn clocks() -> (Instant, SystemTime) {
        (Instant::now(), SystemTime::now())
    }
}

/// The suites move the two clocks, each on its own thread: they run side by side.
#[cfg(test)]
pub(crate) mod now {
    use std::cell::Cell;
    use std::time::{Duration, Instant, SystemTime};

    thread_local! {
        static SIGNED: Cell<u64> = const { Cell::new(0) };
        static STEADY: Cell<u64> = const { Cell::new(0) };
        static WALL: Cell<i64> = const { Cell::new(0) };
        static START: (Instant, SystemTime) = (Instant::now(), SystemTime::now());
    }

    pub(crate) fn signed() -> u64 {
        SIGNED.get()
    }
    pub(crate) fn person_changed() {
        SIGNED.set(SIGNED.get() + 1);
    }
    pub(crate) fn pass(steady_ms: u64, wall_ms: i64) {
        STEADY.set(STEADY.get() + steady_ms);
        WALL.set(WALL.get() + wall_ms);
    }
    pub(crate) fn clocks() -> (Instant, SystemTime) {
        let (steady, wall) = START.with(|s| *s);
        let moved = Duration::from_millis(WALL.get().unsigned_abs());
        (steady + Duration::from_millis(STEADY.get()), if WALL.get() < 0 { wall - moved } else { wall + moved })
    }
}

pub(crate) use now::person_changed;

/// A renewal may have found another person's sign-in on this machine.
pub(crate) fn renewed_for(before: &str, after: &str) {
    if crate::post::claims(before)["sub"] != crate::post::claims(after)["sub"] {
        person_changed();
    }
}

#[derive(Clone, Copy)]
struct When {
    steady: Instant,
    wall: SystemTime,
    signed: u64,
}

impl When {
    fn now(signed: u64) -> When {
        let (steady, wall) = now::clocks();
        When { steady, wall, signed }
    }

    fn fresh(&self) -> bool {
        let (steady, wall) = now::clocks();
        self.signed == now::signed()
            && steady.checked_duration_since(self.steady).is_some_and(|d| d < HOLDS)
            && wall.duration_since(self.wall).is_ok_and(|d| d < HOLDS) // an error: the clock went back
    }
}

/// One reading under way: the thread that makes it, and what it said once done (`Some(None)`: let in).
struct Reading {
    by: ThreadId,
    said: Mutex<Option<Option<String>>>,
    done: Condvar,
}

#[derive(Default)]
struct Held {
    yes: HashMap<String, When>,
    asking: HashMap<String, Arc<Reading>>,
}

#[derive(Default)]
struct Hands {
    /// point → true for a yes, false for a no.
    said: HashMap<String, bool>,
    at: Option<When>,
    by: Option<ThreadId>,
}

/// The answers of one Board's door.
#[derive(Default)]
pub(crate) struct Approvals {
    held: Mutex<Held>,
    hands: Mutex<Hands>,
    /// One reading of the raised hands at a time.
    gate: Mutex<()>,
}

/// Ends a reading whatever the door did, a panic included: the calls that wait are then held.
struct Ends<'a> {
    of: &'a Approvals,
    point: &'a str,
    reading: Arc<Reading>,
    said: Option<String>,
}

impl Drop for Ends<'_> {
    fn drop(&mut self) {
        lock(&self.of.held).asking.remove(self.point);
        *lock(&self.reading.said) = Some(self.said.take());
        self.reading.done.notify_all();
    }
}

/// The reader of the raised hands leaves, whatever the door did.
struct Leaves<'a>(&'a Approvals);

impl Drop for Leaves<'_> {
    fn drop(&mut self) {
        lock(&self.0.hands).by = None;
    }
}

/// The answer's Ideas, each open or not; none when nobody decided, or when the answer has another form.
/// A refusal or an error in the place of the answer is no answer: its name, when it has one.
fn ideas_of(answer: &Value) -> Result<Vec<(&str, Option<bool>)>, Option<&str>> {
    if answer.get("refused").is_some() || answer.get("error").is_some() {
        return Err(answer.get("refused").and_then(Value::as_str).and_then(name_of));
    }
    let ideas = answer.get("ideas").and_then(Value::as_object);
    Ok(ideas.into_iter().flatten().map(|(idea, said)| (idea.as_str(), said.get("open").and_then(Value::as_bool))).collect())
}

/// A refusal's name (`CODE: its text`), never its text.
fn name_of(why: &str) -> Option<&str> {
    let name = why.split(':').next().unwrap_or_default();
    let written = |b: u8| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_';
    ((2..=41).contains(&name.len()) && name.as_bytes()[0].is_ascii_uppercase() && name.bytes().all(written)).then_some(name)
}

fn asks(point: &str) -> Value {
    serde_json::json!({"type": "read", "point": point})
}

impl Approvals {
    /// None when every Idea of the point is open now; why the call is held otherwise (closed by default).
    pub(crate) fn reason(&self, door: &Door, point: &str) -> Option<String> {
        let me = std::thread::current().id();
        let reading = {
            let mut held = lock(&self.held);
            if held.yes.get(point).is_some_and(When::fresh) {
                return None;
            }
            held.yes.remove(point);
            match held.asking.get(point).cloned() {
                // the door itself called the held function
                Some(under_way) if under_way.by == me => return Some("the approval service is being asked".to_owned()),
                Some(under_way) => {
                    drop(held);
                    let said = lock(&under_way.said);
                    let said = under_way.done.wait_while(said, |s| s.is_none()).unwrap_or_else(|p| p.into_inner());
                    return said.clone().unwrap_or_else(|| Some(NO_ANSWER.to_owned()));
                }
                None => {
                    let reading = Arc::new(Reading { by: me, said: Mutex::new(None), done: Condvar::new() });
                    held.asking.insert(point.to_owned(), reading.clone());
                    reading
                }
            }
        };
        // the door runs without the lock: it may itself call the Board
        let mut ends = Ends { of: self, point, reading, said: Some(NO_ANSWER.to_owned()) };
        ends.said = self.read(door, point);
        ends.said.clone()
    }

    fn read(&self, door: &Door, point: &str) -> Option<String> {
        let signed = now::signed();
        let at = When::now(signed);
        let silent = |name: Option<&str>| Some(name.map_or(NO_ANSWER.to_owned(), |name| format!("{NO_ANSWER} ({name})")));
        let answer = match door(&asks(point)) {
            Ok(answer) => answer,
            Err(why) => return silent(name_of(&why)),
        };
        let ideas = match ideas_of(&answer) {
            Ok(ideas) => ideas,
            Err(name) => return silent(name),
        };
        if ideas.is_empty() {
            return Some("nobody has let this caller in yet".to_owned());
        }
        let mut closed: Vec<&str> = ideas.iter().filter(|(_, open)| *open != Some(true)).map(|(idea, _)| *idea).collect();
        closed.sort_unstable();
        if !closed.is_empty() {
            return Some(format!("not open under Idea {}", closed.join(", ")));
        }
        if signed != now::signed() {
            return Some("the sign-in changed while the approval service was read".to_owned());
        }
        lock(&self.held).yes.insert(point.to_owned(), at);
        None
    }

    /// The points where the door's last answer was a yes.
    pub(crate) fn let_in(&self) -> BTreeSet<String> {
        lock(&self.held).yes.keys().cloned().collect()
    }

    /// What a person decided at a raised hand's point, every known point read again past `HOLDS`: `Some(true)` a yes,
    /// `Some(false)` a no. Anything else is Silence, and refuses nothing. A door that does not answer: a yes becomes
    /// Silence, a no stays until it answers.
    pub(crate) fn hand(&self, door: &Door, point: &str, points: impl FnOnce() -> BTreeSet<String>) -> Option<bool> {
        let me = std::thread::current().id();
        if lock(&self.hands).by == Some(me) {
            return lock(&self.hands).said.get(point).copied(); // the door itself raised a hand
        }
        let _one = lock(&self.gate);
        if !lock(&self.hands).at.as_ref().is_some_and(When::fresh) {
            let at = When::now(now::signed());
            let mut said = {
                let mut hands = lock(&self.hands);
                hands.by = Some(me);
                hands.at = None;
                hands.said.retain(|_, yes| !*yes); // an earlier yes does not serve while the door is read
                hands.said.clone()
            };
            let _leaves = Leaves(self);
            for point in points() {
                let Ok(answer) = door(&asks(&point)) else { continue };
                let Ok(ideas) = ideas_of(&answer) else { continue };
                let open: Vec<Option<bool>> = ideas.into_iter().map(|(_, open)| open).collect();
                said.remove(&point);
                if open.contains(&Some(false)) {
                    said.insert(point, false);
                } else if !open.is_empty() && open.iter().all(|o| *o == Some(true)) {
                    said.insert(point, true);
                }
            }
            let mut hands = lock(&self.hands);
            hands.said = said;
            hands.at = Some(at);
        }
        lock(&self.hands).said.get(point).copied()
    }

    /// The raised hands' points where a yes or a no was read.
    pub(crate) fn decided(&self) -> BTreeSet<String> {
        lock(&self.hands).said.keys().cloned().collect()
    }
}

#[cfg(test)]
#[path = "approvals_tests.rs"]
mod tests;
