//! `use_idea`: a probe on a function. The function works exactly as before; each call leaves a passage.
//!
//! ```
//! use risen_learning::ideas::{use_idea, Session};
//! use risen_learning::probe::Salt;
//!
//! fn total(lines: Vec<(u32, f64)>) -> f64 {
//!     lines.iter().map(|(q, p)| f64::from(*q) * p).sum()
//! }
//!
//! let total = use_idea(total); // nothing to name: the Idea is the function itself
//! let session = Session::new(Salt::from_hex("000102030405060708090a0b0c0d0e0f").unwrap());
//! let sum = session.run(|| session.trial("two lines", || total.impact(vec![(3, 1.5), (1, 4.0)])));
//! assert_eq!(sum, 8.5);
//! assert_eq!(session.passages().len(), 1); // fingerprints and shapes, never a value
//! ```
//!
//! A passage keeps the fingerprint of what went in and of what came out, their shapes, how the call ended, and which
//! passage called it. It stays on this machine and seals nothing (see `core/src/ledger.rs`). Outside a session a
//! probed function is the plain function.
//!
//! A function of several arguments takes them as a tuple: `use_idea(|(order, rate)| …)`.
//!
//! [`Session`] is the local half of what the team's `Board` will be: builds it alone, without the door.
//!
//! The wrapper keeps the shape of the first prototypes (`use_idea(goal)` gives `impact`, and the goal holds a `result`
//! handle): the function is [`Idea::goal`]; the wrapped call, the one call, is [`Idea::impact`]; the handle is
//! [`result`], called from inside the function; the Idea's last passage is [`Idea::result`]; the prototypes' provider
//! is the [`Session`]. Nothing is named: there is no key to give. A function that returns a `Result` is probed the
//! same way: an `Err` is a failed passage, kept by the kind of its error.
//!
//! **The sign and the second run.** Inside a probed function, [`result`] is the handle the prototypes passed as the
//! last argument. In the first run it makes the sign (« run me again ») and gives `None`. The function never runs
//! itself again: the outside does, with the same input, and in that second run [`result`] gives what the first run
//! returned. The caller receives the first run's return. A function that never calls [`result`] runs once.
//!
//! ```
//! use std::cell::RefCell;
//! use risen_learning::ideas::{result, use_idea, Session};
//! use risen_learning::probe::Salt;
//!
//! let seen = RefCell::new(Vec::new());
//! let goal = use_idea(|(value, added): (i64, i64)| {
//!     let addition = result::<i64>(); // nothing in the first run; the first return in the second
//!     seen.borrow_mut().push(addition == Some(added));
//!     value * 2
//! });
//! let session = Session::new(Salt::from_hex("000102030405060708090a0b0c0d0e0f").unwrap());
//! assert_eq!(session.run(|| session.trial("the sign", || goal.impact((5, 10)))), 10);
//! assert_eq!(*seen.borrow(), [false, true]);
//! ```
//!
//! The handle is not an argument: the function keeps its own signature. The second run is made only inside a trial:
//! run twice, a function has its effects twice. Outside a trial the sign is kept on the passage, and nothing runs
//! again. Rust asks the input and the return to be `Clone`: the outside needs them again for the second run. Unlike
//! the two other languages, the last call's arguments are not kept: here they belong to the caller.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use risen_learning_core::map::{Facts, Selection};
use risen_learning_core::{Context, Ledger, Passage, Salt, State, Tree};

use crate::probe::Probed;

struct Inner {
    ledger: Mutex<Ledger>,
    who: Option<String>,
    revision: Option<String>,
    change: Option<String>,
    /// Idea or caller token → its key or code: in memory only, for this screen.
    names: Mutex<BTreeMap<String, String>>,
    /// What a mark is about, token → words: in memory only too.
    words: Mutex<BTreeMap<String, String>>,
    /// Each trial's verdict, by its label: won when it ended without an error.
    verdicts: Mutex<BTreeMap<String, bool>>,
    /// The trials of a run read back whose verdict is not known: never counted as won.
    unknown: Mutex<std::collections::BTreeSet<String>>,
    board: Option<BoardState>,
}

/// What makes a session a team's Board: where its committed Map is kept.
struct BoardState {
    team: String,
    dir: PathBuf,
    salt: String,
    known: Mutex<Option<String>>,
    /// The crates whose functions are observed around the probes (`Board::observing`).
    crates: Mutex<Vec<String>>,
    /// the trial of the run `use_map` opened, and each passage's own trial under it.
    run_trial: Mutex<Option<String>>,
    outside_of: Mutex<BTreeMap<u64, String>>,
    /// The calls around the probes were observed during this Board's runs.
    observed: std::sync::atomic::AtomicBool,
    /// `Board::door` (the second level): the team's door, read for a held call and for the raised hands' precedents.
    door: Mutex<Option<Door>>,
    /// What a person decided, read at the door, in memory only.
    approvals: crate::approvals::Approvals,
    /// Where the code is, and what its index says once read.
    roots: Mutex<Vec<PathBuf>>,
    code: Mutex<Option<crate::code::Read>>,
    /// What triggers the calls, when it is not the developer: an agent, or the application's end user.
    triggered: Mutex<Behind>,
}

#[derive(Clone, Default)]
enum Behind {
    #[default]
    Developer,
    Agent,
    User(EndUser),
}

/// Reads the code of the application's end user, at each call; none when nobody is behind it.
type EndUser = Arc<dyn Fn() -> Option<String> + Send + Sync>;

/// The team's door: from a request (`{"type": "read", "point": …}`) to its answer, or why it did not answer.
pub type Door = Arc<dyn Fn(&serde_json::Value) -> Result<serde_json::Value, String> + Send + Sync>;

/// A probed function that did not run: held until a person lets its caller in (`use_choice(idea)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held(pub String);

impl fmt::Display for Held {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Held {}

/// Where the probes write: one ledger of passages, on this machine. Cloning a session shares its ledger, so a thread
/// may be handed one and `run` inside it.
#[derive(Clone)]
pub struct Session(Arc<Inner>);

/// One run of a probed function: what [`result`] needs to know from the inside.
struct Run {
    passage: u64,
    key: String,
    second: bool,
    signalled: Cell<bool>,
    first_return: Option<Box<dyn Any>>,
}

#[derive(Clone)]
struct Frame {
    session: Session,
    parent: Option<u64>,
    trial: Option<String>,
    run: Option<Rc<Run>>,
}

thread_local! {
    static FRAME: RefCell<Option<Frame>> = const { RefCell::new(None) };
}

/// Runs `body` with `frame` as this thread's frame, and puts the former one back, even if `body` panics.
fn with_frame<T>(frame: Frame, body: impl FnOnce() -> T) -> T {
    struct Restore(Option<Frame>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let former = self.0.take();
            FRAME.with(|f| *f.borrow_mut() = former);
        }
    }
    let _restore = Restore(FRAME.with(|f| f.borrow_mut().replace(frame)));
    body()
}

impl Session {
    /// A function without a probe ran while this passage was the innermost probe running.
    fn observe(&self, passage: u64, key: &str) {
        let mut ledger = self.ledger();
        let token = ledger.idea(key);
        self.0.names.lock().unwrap_or_else(|p| p.into_inner()).entry(token).or_insert_with(|| key.to_owned());
        let _ = ledger.observe(passage, key); // a passage already ended reaches nothing more
    }

    /// the functions of the code above a passage that starts, the nearest first.
    fn climb(&self, passage: u64, keys: &[String]) {
        let mut ledger = self.ledger();
        for key in keys {
            let token = ledger.idea(key);
            self.0.names.lock().unwrap_or_else(|p| p.into_inner()).entry(token).or_insert_with(|| key.clone());
        }
        let _ = ledger.climb(passage, keys); // once, while the passage is pending
    }

    /// `salt` is the repository's salt.
    pub fn new(salt: Salt) -> Session {
        Session::with(salt, None, None, None)
    }

    /// The same, saying who runs this (a code, never a name) and which code is under trial.
    pub fn with(salt: Salt, who: Option<&str>, revision: Option<&str>, change: Option<&str>) -> Session {
        Session::built(salt, who, revision, change, None)
    }

    fn built(salt: Salt, who: Option<&str>, revision: Option<&str>, change: Option<&str>, board: Option<BoardState>) -> Session {
        let own = |s: Option<&str>| s.map(str::to_owned);
        let ledger = Ledger::new(salt);
        let names = who.map(|w| (ledger.who(w), w.to_owned())).into_iter().collect();
        Session(Arc::new(Inner {
            ledger: Mutex::new(ledger),
            who: own(who),
            revision: own(revision),
            change: own(change),
            names: Mutex::new(names),
            words: Mutex::default(),
            verdicts: Mutex::default(),
            unknown: Mutex::default(),
            board,
        }))
    }

    /// Who triggers a call now, and of which kind: the code given once, or the end user read at this call.
    fn caller(&self) -> (Option<String>, Option<String>) {
        let triggered = self.0.board.as_ref().map(|b| b.triggered.lock().unwrap_or_else(|p| p.into_inner()).clone());
        let (who, by) = match triggered.unwrap_or_default() {
            Behind::Developer => (self.0.who.clone(), "developer"),
            Behind::Agent => (self.0.who.clone(), "agent"),
            Behind::User(read) => (read(), "user"),
        };
        let by = who.as_ref().map(|_| by.to_owned());
        (who, by)
    }

    /// The short name of an Idea or caller seen in this session, for this screen only; its token otherwise.
    pub fn name(&self, token: &str) -> String {
        if let Some(words) = self.0.words.lock().unwrap_or_else(|p| p.into_inner()).get(token) {
            return words.clone();
        }
        let seen = self.0.names.lock().unwrap_or_else(|p| p.into_inner()).get(token).cloned();
        let written = || {
            let read = self.0.board.as_ref()?.code.lock().unwrap_or_else(|p| p.into_inner());
            read.as_ref()?.names.get(token).cloned()
        };
        // probed in this process, not run this time: its token is found from its key, here only
        let probed = || PROBED.lock().unwrap_or_else(|p| p.into_inner()).iter().find(|k| self.idea(k) == token).cloned();
        match seen.or_else(written).or_else(probed).as_deref() {
            Some(key) => {
                let path = key.split('@').next().unwrap_or(key);
                if let Some((_, name)) = path.rsplit_once(':').filter(|_| !path.contains("::")) {
                    return name.rsplit('.').next().unwrap_or(name).to_owned(); // `file.py:Class.method`
                }
                let mut segments: Vec<&str> = path.split("::").collect();
                while segments.len() > 1 && segments.last().is_some_and(|s| s.starts_with('{')) {
                    segments.pop(); // a closure reads as the function it is written in
                }
                segments.last().copied().unwrap_or(path).to_owned()
            }
            None => token.to_owned(),
        }
    }

    /// Run `body` inside this session, on this thread: the probes it reaches write here.
    pub fn run<T>(&self, body: impl FnOnce() -> T) -> T {
        with_frame(Frame { session: self.clone(), parent: None, trial: None, run: None }, body)
    }

    /// The passages made by `body` belong to this trial (a test, a run).
    pub fn trial<T>(&self, label: &str, body: impl FnOnce() -> T) -> T {
        let former = FRAME.with(|f| f.borrow().clone());
        let (parent, run) = former.map_or((None, None), |f| (f.parent, f.run));
        let trial = Some(label.to_owned());
        // won when it ends without an error: a panic (a failed test) loses it
        struct Ended<'a>(&'a Session, &'a str);
        impl Drop for Ended<'_> {
            fn drop(&mut self) {
                let won = !std::thread::panicking();
                let mut verdicts = self.0 .0.verdicts.lock().unwrap_or_else(|p| p.into_inner());
                let was = verdicts.get(self.1).copied().unwrap_or(true);
                verdicts.insert(self.1.to_owned(), was && won);
            }
        }
        let _ended = Ended(self, label);
        with_frame(Frame { session: self.clone(), parent, trial, run }, body)
    }

    /// Whether this trial was won: its verdict when a `trial` said one, else whether its calls from the outside each
    /// ended without an error (`use_map`).
    pub(crate) fn won(&self, label: &str, passages: &[Passage]) -> bool {
        if let Some(said) = self.0.verdicts.lock().unwrap_or_else(|p| p.into_inner()).get(label) {
            return *said;
        }
        let own: Vec<&Passage> = passages.iter().filter(|p| p.context.trial.as_deref() == Some(label)).collect();
        let ids: std::collections::BTreeSet<u64> = own.iter().map(|p| p.id).collect();
        !own.is_empty()
            && own.iter().all(|p| p.context.parent.is_some_and(|q| ids.contains(&q)) || p.state == risen_learning_core::State::Done)
    }

    /// Whether the verdict of one of these trials was not kept with the run read back.
    pub(crate) fn unknown_verdicts(&self, among: Option<&std::collections::BTreeSet<String>>) -> bool {
        let unknown = self.0.unknown.lock().unwrap_or_else(|p| p.into_inner());
        unknown.iter().any(|t| among.is_none_or(|kept| kept.contains(t)))
    }

    /// What a token stands for, on this screen only.
    fn say(&self, about: &str, words: &str) {
        let token = self.idea(about);
        self.0.words.lock().unwrap_or_else(|p| p.into_inner()).insert(token, words.to_owned());
    }

    pub(crate) fn mark(&self, passage: u64, mark: &str, about: &str, words: &str) {
        self.say(about, words);
        let _ = self.ledger().mark(passage, mark, about);
    }

    /// The point of the Choice a mark opens.
    pub(crate) fn mark_point(&self, key: &str, about: &str) -> String {
        self.ledger().mark_point(key, about)
    }

    /// What a person decided at a raised hand's point: `Some(true)` a yes, `Some(false)` a no, `None` Silence. Read at
    /// the team's door the first time a hand is raised in this Board, again after 30 seconds; none
    /// without a door.
    pub(crate) fn precedent(&self, point: &str) -> Option<bool> {
        let state = self.0.board.as_ref()?;
        let door = state.door.lock().unwrap_or_else(|p| p.into_inner()).clone()?;
        state.approvals.hand(&door, point, || {
            let known = state.known.lock().unwrap_or_else(|p| p.into_inner()).clone();
            let known = known.as_deref().map(Facts::from_json).and_then(Result::ok).unwrap_or_default();
            let mut points: std::collections::BTreeSet<String> = self.ledger().hand_points(&known).into_iter().collect();
            let posted = local(&state.dir.join("outbox.json"));
            // an outbox touched by hand: its points are not read, and nothing is refused
            let posted: Vec<serde_json::Value> = posted.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            points.extend(posted.iter().filter(|c| c["choice"]["nature"] == "raised_hand").filter_map(|c| c["choice"]["point"].as_str().map(str::to_owned)));
            points
        })
    }


    /// The opaque token of an Idea, from its key.
    pub fn idea(&self, key: &str) -> String {
        self.ledger().idea(key)
    }

    /// What the probes kept, in the order the calls started.
    pub fn passages(&self) -> Vec<Passage> {
        self.ledger().passages().to_vec()
    }

    /// The same, as JSON: what the other languages give.
    pub fn passages_json(&self) -> String {
        self.ledger().to_json()
    }

    fn ledger(&self) -> std::sync::MutexGuard<'_, Ledger> {
        self.0.ledger.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// The handle of the prototypes, from inside a probed function.
///
/// In the first run: makes the sign (« run me again ») and returns `None`. In the second run: returns what the first
/// run returned, if `R` is its type. Outside a probed call in a session: `None`, and nothing happens.
pub fn result<R: Clone + 'static>() -> Option<R> {
    FRAME.with(|f| {
        let frame = f.borrow();
        let frame = frame.as_ref()?;
        let run = frame.run.as_ref()?;
        if run.second {
            return run.first_return.as_ref()?.downcast_ref::<R>().cloned();
        }
        if !run.signalled.get() {
            run.signalled.set(true);
            let _ = frame.session.ledger().signal(run.passage);
        }
        None
    })
}

/// A probed function. `.impact(input)` is the function's call; `.goal` the function itself; `.key` what names it here:
/// the function's path, and for a closure also where it is written (every closure of one function has the same path).
pub struct Idea<F> {
    pub goal: F,
    pub key: String,
    last: Mutex<Option<Session>>,
    last_passage: AtomicU64,
    held: bool,
}

/// The keys of every function a probe was put on in this process: so that a screen names an Idea the run did not reach
/// (an access check gone round, say) by its name, not by its token. In memory only, never written.
static PROBED: Mutex<std::collections::BTreeSet<String>> = Mutex::new(std::collections::BTreeSet::new());

/// Put a probe on a function. Give the function, nothing else: no name, no verb, no key.
///
/// A named function is known by its path. A closure is known by its path and by where it is written: move it, and it
/// is another Idea. To keep an Idea when the code around it moves, give it a named function.
#[track_caller]
pub fn use_idea<F>(goal: F) -> Idea<F> {
    let path = std::any::type_name::<F>();
    let key = if path.contains("{{closure}}") {
        let at = std::panic::Location::caller();
        format!("{path}@{}:{}:{}", at.file().replace('\\', "/"), at.line(), at.column())
    } else {
        path.to_owned()
    };
    PROBED.lock().unwrap_or_else(|p| p.into_inner()).insert(key.clone());
    Idea { goal, key, last: Mutex::new(None), last_passage: AtomicU64::new(0), held: false }
}

impl<F> Idea<F> {
    /// The call, the one: the goal runs as it would, its passage is kept, and what it returns comes back. A panic is
    /// kept as a failed passage, then goes on; so is an `Err`, which comes back as it was.
    ///
    /// # Panics
    /// A held function (`use_choice(idea)`) that the team has not let this caller in: the function does not run, and
    /// the panic says why (`held: …`), as `Held` would. The door is read at the first held call of the Board.
    pub fn impact<A: Probed + Clone, R: Probed + Clone + 'static>(&self, input: A) -> R
    where
        F: Fn(A) -> R,
    {
        self.probed(input).unwrap_or_else(|held| panic!("{held}"))
    }

    /// The last passage of this Idea: what the probe kept of its last run. None before any call in a session.
    pub fn result(&self) -> Option<Passage> {
        let session = self.last.lock().unwrap_or_else(|p| p.into_inner()).clone()?;
        let id = self.last_passage.load(Ordering::SeqCst);
        session.passages().into_iter().find(|p| p.id == id)
    }

    /// Held (`use_choice(idea)`): a call from the outside runs only for a caller the team has let in.
    pub fn held(&self) -> bool {
        self.held
    }

    pub(crate) fn holding(mut self) -> Self {
        self.held = true;
        self
    }

    fn probed<A: Probed + Clone, R: Probed + Clone + 'static>(&self, input: A) -> Result<R, Held>
    where
        F: Fn(A) -> R,
    {
        let ended = |r: &R| (if r.failed() { State::Failed } else { State::Done }, r.tree());
        let Some(frame) = FRAME.with(|f| f.borrow().clone()) else {
            if self.held {
                return Err(Held(format!("held: {} does not run: no Map is open (use_map())", short(&self.key))));
            }
            return Ok((self.goal)(input));
        };
        let tree = input.tree();
        // a held function, called from the outside, runs only for a caller the team has let in
        if self.held && frame.parent.is_none() {
            if let Some(reason) = admission(&frame.session, &self.key) {
                let context = context_of(&frame, None);
                let mut ledger = frame.session.ledger();
                let token = ledger.idea(&self.key);
                frame.session.0.names.lock().unwrap_or_else(|p| p.into_inner()).entry(token).or_insert_with(|| self.key.clone());
                let passage = ledger.enter(&self.key, &tree, context).expect("a call from the outside has no caller");
                let _ = ledger.leave(passage, State::Cancelled, None); // the « first caller » Choice opens from it
                drop(ledger);
                let who = for_whom(frame.session.caller().0.as_deref());
                return Err(Held(format!("held: {} does not run{who}: {reason}", frame.session.name(&frame.session.idea(&self.key)))));
            }
        }
        let (output, first) = self.once(&frame, &tree, None, input.clone(), &ended, None);
        if first.signalled.get() && frame.trial.is_some() && !output.failed() {
            // the outside runs the goal again; inside, `result()` now gives the first return
            let _ = self.once(&frame, &tree, Some(first.passage), input, &ended, Some(Box::new(output.clone())));
        }
        Ok(output)
    }

    /// One run of the goal: its passage ends as the goal ends.
    fn once<A, O>(
        &self,
        frame: &Frame,
        tree: &Tree,
        again: Option<u64>,
        input: A,
        ended: &impl Fn(&O) -> (State, Tree),
        first_return: Option<Box<dyn Any>>,
    ) -> (O, Rc<Run>)
    where
        F: Fn(A) -> O,
    {
        let context = context_of(frame, again);
        let trial = context.trial.clone();
        let passage = {
            let mut ledger = frame.session.ledger();
            let token = ledger.idea(&self.key);
            frame.session.0.names.lock().unwrap_or_else(|p| p.into_inner()).entry(token).or_insert_with(|| self.key.clone());
            ledger.enter(&self.key, tree, context).expect("the caller is a passage of this ledger")
        };
        remember_outside(&frame.session, passage, trial.as_deref());
        *self.last.lock().unwrap_or_else(|p| p.into_inner()) = Some(frame.session.clone());
        self.last_passage.store(passage, Ordering::SeqCst);
        let run = Rc::new(Run { passage, key: self.key.clone(), second: again.is_some(), signalled: Cell::new(false), first_return });
        let inner = Frame { parent: Some(passage), run: Some(run.clone()), ..frame.clone() };
        observer::climb(&frame.session, passage);
        let observing = observer::enter(&frame.session, passage, &self.key);
        let outcome = catch_unwind(AssertUnwindSafe(|| with_frame(inner, || (self.goal)(input))));
        if observing {
            observer::leave();
        }
        match outcome {
            Ok(output) => {
                let (state, tree) = ended(&output);
                let _ = frame.session.ledger().leave(passage, state, Some(&tree));
                (output, run)
            }
            Err(panic) => {
                let _ = frame.session.ledger().leave(passage, State::Failed, Some(&Tree::Opaque("panic".to_owned())));
                resume_unwind(panic)
            }
        }
    }
}

/// under the run `use_map` opened, each call from the outside is a trial of its own,
/// `<run> <n>`, and what it calls belongs to it; any other trial is kept as it is.
fn outside_trial(frame: &Frame, again: Option<u64>) -> Option<String> {
    let trial = frame.trial.clone()?;
    let Some(state) = frame.session.0.board.as_ref() else { return Some(trial) };
    if state.run_trial.lock().unwrap_or_else(|p| p.into_inner()).as_deref() != Some(trial.as_str()) {
        return Some(trial);
    }
    let known = state.outside_of.lock().unwrap_or_else(|p| p.into_inner());
    match frame.parent.or(again) {
        Some(from) => Some(known.get(&from).cloned().unwrap_or(trial)),
        None => Some(format!("{trial} {}", known.values().collect::<std::collections::BTreeSet<_>>().len() + 1)),
    }
}

/// The trial a passage was given under the run `use_map()` opened, kept for what it calls.
fn remember_outside(session: &Session, passage: u64, trial: Option<&str>) {
    let (Some(state), Some(trial)) = (session.0.board.as_ref(), trial) else { return };
    if state.run_trial.lock().unwrap_or_else(|p| p.into_inner()).as_deref().is_some_and(|run| run != trial) {
        state.outside_of.lock().unwrap_or_else(|p| p.into_inner()).insert(passage, trial.to_owned());
    }
}

///: `use_map` names the trial of the run it opened.
pub(crate) fn set_run_trial(board: &Board, trial: &str) {
    if let Some(state) = (board.0).0.board.as_ref() {
        *state.run_trial.lock().unwrap_or_else(|p| p.into_inner()) = Some(trial.to_owned());
    }
}

fn context_of(frame: &Frame, again: Option<u64>) -> Context {
    let (who, by) = frame.session.caller();
    Context {
        who,
        by,
        trial: outside_trial(frame, again),
        revision: frame.session.0.revision.clone(),
        change: frame.session.0.change.clone(),
        parent: frame.parent,
        again,
    }
}


/// The short name of a key, before any session knows it.
fn short(key: &str) -> &str {
    key.split('@').next().unwrap_or(key).rsplit("::").next().unwrap_or(key)
}

/// What a held call's message says of its caller: nothing when there is none.
fn for_whom(who: Option<&str>) -> String {
    who.map(|who| format!(" for {who}")).unwrap_or_default()
}

/// Why a held call cannot be let in at all: no team's Board, or no approval service. Held by default.
fn closed(session: &Session) -> Option<String> {
    let Some(state) = session.0.board.as_ref() else {
        return Some("no team's Board to let its caller in".to_owned());
    };
    let door = state.door.lock().unwrap_or_else(|p| p.into_inner()).is_some();
    (!door).then(|| "no approval service (door)".to_owned())
}

/// None when a held call from the outside may run; why it is held otherwise. The door answers
/// `{"ideas": {"6": {"open": true}}, …}`; the call runs only when every Idea returned is open, and anything else holds
/// it: no Board, no door, no Idea, a closed one, an error, no `who`. A yes is read again after 30 seconds.
fn admission(session: &Session, key: &str) -> Option<String> {
    if let Some(reason) = closed(session) {
        return Some(reason);
    }
    let Some(who) = session.caller().0 else {
        return Some("no caller (who) to read the door for".to_owned());
    };
    reading(session, || session.ledger().caller_point(key, &who))
}

/// None when the team's door says every Idea of a point is open, or when there is no door; the reason otherwise.
fn reading(session: &Session, point: impl FnOnce() -> String) -> Option<String> {
    let state = session.0.board.as_ref()?;
    let door = state.door.lock().unwrap_or_else(|p| p.into_inner()).clone()?;
    state.approvals.reason(&door, &point())
}

/// An entry of an earlier outbox, made again from the fields expected alone, its words in the plain form:
///  never a word an outbox written with names held, nor any field added by hand. `None` when a field is missing or
/// of another form: that entry is not kept (rule 7).
fn plain_entry(entry: &serde_json::Value) -> Option<serde_json::Value> {
    let c = entry.get("choice")?.as_object()?;
    let hex = |v: Option<&serde_json::Value>, n: usize| {
        v.and_then(serde_json::Value::as_str).filter(|t| t.len() == n && t.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).map(str::to_owned)
    };
    let (id, point) = (hex(c.get("id"), 32)?, hex(c.get("point"), 16)?);
    let nature = c.get("nature")?.as_str().filter(|n| matches!(*n, "raised_hand" | "first_caller"))?;
    let trial = c.get("trial")?.as_u64()?;
    let end = match c.get("trial_end") {
        None => false,
        Some(serde_json::Value::Bool(true)) => true,
        Some(_) => return None,
    };
    let mut choice = serde_json::json!({"id": id, "nature": nature, "point": point, "trial": trial});
    if end {
        choice["trial_end"] = serde_json::Value::Bool(true);
    }
    Some(serde_json::json!({"content": format!("{} (point {point})", plain_words(nature)), "choice": choice}))
}

/// A Choice's words without any name: what leaves by default.
fn plain_words(nature: &str) -> &'static str {
    match nature {
        "first_flow" => "first flow between two Ideas of the code",
        "bypassed_door" => "a door of the code gone round",
        "first_caller" => "a first caller of an Idea of the code",
        "changed_trial" => "a trial that now gives something else",
        "duplicate" => "two Ideas of the code that give the same results",
        "renamed" => "an Idea of the code that seems to have changed its name",
        "never_reached" => "a function no entry and no trial reaches",
        "door_named" => "a function named a door since the committed Map",
        "door_gone" => "a door of the committed Map no longer on it",
        "pruning" => "trials that give the same without some of the code",
        "raised_hand" => "an Idea of the code that raised its hand: it does not go on alone",
        _ => "one Idea run twice for one result",
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The Board, the Map, the Choices. A `Board` is a `Session` that knows the team's committed Map, kept in the
// repository under `.risen-learning/` (`salt`, `map.json`, `map.aimer`: commit them with the code). In nobody
// decides yet: « new » means « new since the committed Map », never « validated ». Names appear on this
// screen only, from memory: the files hold tokens and fingerprints, never a name or a value. The door and the outbox
// are.

/// Something the Map sees since the committed one. With a `replay` (`duplicate`, `contradiction`, `silo`), it is a
/// finding of the replay, which the agent corrects alone; without, it is new, for a person to decide in
/// the AI tool. Read it, never decide it here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    pub nature: String,
    pub point: String,
    pub subject: Vec<String>,
    pub thread: Vec<u64>,
    pub trial: Option<String>,
    pub since: Option<String>,
    pub replay: Option<String>,
    says: String,
}

impl fmt::Display for Choice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.says)
    }
}

/// The Map of a Board at one moment: its Dieidos lines (judged by the Language), its facts, and what it sees since the
/// committed Map (`choices`: the findings of the three rules, then what is new).
pub struct TeamMap {
    /// The facts, as the JSON a Map is committed in.
    pub facts: String,
    pub lines: String,
    pub choices: Vec<Choice>,
    /// Down to each function: the names of those nothing reaches.
    pub unreached: Vec<String>,
    says: String,
    /// Where the Map itself ends in `says`: after it, what the engine said, then what is new.
    end: usize,
    /// Where the lines of what is new begin in `says`: what the engine said goes before them.
    tail: usize,
}

impl TeamMap {
    /// What comes after the Map itself: what the engine said, then what is new.
    pub(crate) fn after(&self) -> &str {
        &self.says[self.end..]
    }

    /// What the engine said, put before what is new.
    pub(crate) fn engine_said(&mut self, lines: &[String]) {
        if !lines.is_empty() {
            let said: String = lines.iter().map(|l| format!("{l}\n")).collect();
            self.says.insert_str(self.tail, &said);
            self.tail += said.len();
        }
    }
}

impl fmt::Display for TeamMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.says)
    }
}

/// Where a result comes from, by the fingerprints alone: the passages whose outputs went into it.
pub struct Thread {
    /// `{id, idea, rank, from: [ … ]}`.
    pub tree: serde_json::Value,
    says: String,
}

impl fmt::Display for Thread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.says)
    }
}

/// The team's Board, the second level: a session that knows the team's committed Map, who calls, and the team's door.
/// `use_map()` opens one at the root of the repository when none is in use.
pub struct Board(Session);

impl std::ops::Deref for Board {
    type Target = Session;
    fn deref(&self) -> &Session {
        &self.0
    }
}

/// A salt comes with a clone: read as untrusted, at most this many bytes (it is 65). Owner-only (0600) on Unix; on
/// Windows the folder's rights apply.
const SALT_BYTES: u64 = 1024;
/// What to do about a `map.aimer` behind `map.json`, the same words in the three languages.
pub(crate) const STALE: &str = "map.aimer does not match map.json: one changed without the other, after a merge or an edit. Review map.json, then run `risen-learning map --save`";
/// What to do about a saved Map that lost `map.json` or its salt, the same words in the three languages.
pub(crate) const LOST: &str = "missing from the saved Map. Restore from git, from the same commit as the other files. To start a new Map instead, first move the whole .risen-learning folder out of the project: it is your backup";
/// What to do about a Map another agent saved since this one was read, a save in progress, a salt of another Map: the
/// same words in the three languages.
pub(crate) const MOVED: &str = "map.json or salt changed since this Map was opened: another agent or a merge wrote it, so nothing was saved. Run your tests again, then save again";
pub(crate) const BUSY: &str = "another save is in progress. Try again in a moment";
const NO_LOCK: &str = "Warning: this disk does not support file locks. Save the Map from one program at a time.";
pub(crate) const FOREIGN: &str = "salt is not the one map.json was saved with. Restore salt, map.json and map.aimer from git, from the same commit";

/// A Map was saved here when a `map.*` file is there, whatever its version or a merge tool named it: its salt and
/// `map.json` are then expected, or going on would write a smaller Map over it, or draw another salt. `map.aimer` alone
/// is written again from `map.json`.
pub(crate) fn check_complete(dir: &Path) -> std::io::Result<()> {
    let saved = || std::fs::read_dir(dir).is_ok_and(|all| all.flatten().any(|f| f.file_name().to_string_lossy().starts_with("map.")));
    let lost = || -> Vec<&str> {
        let gone: Vec<&str> = ["salt", "map.json"].into_iter().filter(|name| !dir.join(name).exists()).collect();
        if gone.is_empty() || saved() { gone } else { Vec::new() }
    };
    let mut gone = lost();
    if !gone.is_empty() && dir.join("save.lock").exists() {
        gone = alone(dir, lost); // looked at again, with no save replacing them
    }
    let lost = gone;
    if lost.is_empty() {
        return Ok(());
    }
    let name = if lost.contains(&"salt") { "SALT_MALFORMED" } else { "MAP_MALFORMED" };
    Err(std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{} {LOST}: {name}", lost.join(" and "))))
}

/// The Map says which salt it was saved with, since 0.1.2: under another one, nothing of it would match.
pub(crate) fn check_salt(ledger: &Ledger, known: Option<&str>) -> std::io::Result<()> {
    match known.and_then(|k| serde_json::from_str::<serde_json::Value>(k).ok()).as_ref().and_then(|k| k["salt_mark"].as_str()) {
        Some(kept) if kept != ledger.idea(risen_learning_core::map::SALT_MARK) => Err(invalid(format!("{FOREIGN}: SALT_MALFORMED"))),
        _ => Ok(()),
    }
}

pub(crate) fn invalid(said: String) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, said)
}

/// The committed `map.json` as a Board opens it, and why its `map.aimer` is refused, if it is. The two files change one
/// after the other: when they do not match, or there is none, they are read again once the save in progress is over.
fn saved_map(dir: &Path) -> std::io::Result<(Option<String>, Option<String>)> {
    let (path, lines, busy) = (dir.join("map.json"), dir.join("map.aimer"), dir.join("save.lock"));
    let both = || -> std::io::Result<(Option<String>, Option<String>)> {
        let Some(known) = present(read_file(&path))? else { return Ok((None, None)) };
        let Some(lines) = present(crate::held_lanes::patiently(|| std::fs::read(&lines)))? else { return Ok((Some(known), None)) };
        let facts = Facts::from_json(&known).map_err(|r| invalid(r.name().to_owned()))?;
        Ok((Some(known), risen_learning_core::map_file_refusal(&facts, &lines)))
    };
    let seen = both()?;
    if (seen.0.is_some() && seen.1.as_deref() != Some("MAP_LINES_EDITED")) || !busy.exists() {
        return Ok(seen);
    }
    match risen_learning_core::lock::take(&busy, std::time::Duration::from_secs(5)) {
        Ok(None) => Err(invalid(format!("{BUSY}: ACTS_MOVED"))),
        Ok(Some(_held)) => both(),
        Err(_) => Ok(seen), // a folder that cannot be written: no save is in progress
    }
}

/// Writes `map.json` and `map.aimer`, if the salt is still `salt` and `map.json` still `known` (None: still absent) or
/// already `facts`; otherwise another save or a merge came first, and nothing is written.
pub(crate) fn write_map(dir: &Path, salt: &str, known: Option<&str>, facts: &str, lines: &[u8]) -> std::io::Result<()> {
    let path = dir.join("map.json");
    let same = |text: &str| text.replace("\r\n", "\n"); // a Map git gives back may carry other line ends
    // the system releases it with the process
    let Some(lock) = risen_learning_core::lock::take(&dir.join("save.lock"), std::time::Duration::from_secs(5))? else {
        return Err(invalid(format!("{BUSY}: ACTS_MOVED")));
    };
    if !lock.held() {
        eprintln!("{NO_LOCK}");
    }
    let there = if path.exists() { Some(same(&read_file(&path)?)) } else { None };
    let kept = read_file(dir.join("salt")).unwrap_or_default();
    if (there != known.map(same) && there != Some(same(facts))) || kept.trim() != salt {
        return Err(invalid(format!("{MOVED}: ACTS_MOVED")));
    }
    put(&path, facts.as_bytes())?;
    put(&dir.join("map.aimer"), lines)
}

fn present<T>(read: std::io::Result<T>) -> std::io::Result<Option<T>> {
    match read {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        other => other.map(Some),
    }
}

thread_local! {
    static MINE: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

/// The local files are read and written again one agent at a time, under the lock of a save; a second call in the same
/// thread goes through. They are never worth stopping a run: without the lock after the wait, it goes on.
pub(crate) fn alone<T>(dir: &Path, write: impl FnOnce() -> T) -> T {
    with_lock(dir, |_| write())
}

fn with_lock<T>(dir: &Path, write: impl FnOnce(Option<bool>) -> T) -> T {
    struct Mine;
    impl Drop for Mine {
        fn drop(&mut self) {
            MINE.with_borrow_mut(|all| all.pop());
        }
    }
    let held = MINE.with_borrow(|all| all.iter().any(|d| d == dir));
    // an error: no folder yet, or one that cannot be written
    let _lock = if held { None } else { risen_learning_core::lock::take(&dir.join("save.lock"), std::time::Duration::from_secs(5)).ok().flatten() };
    MINE.with_borrow_mut(|all| all.push(dir.to_owned()));
    let _mine = Mine;
    write(if held { Some(true) } else { _lock.as_ref().map(|lock| lock.held()) })
}

/// A file of the folder as text, or `None` without one, or when it cannot be read. Windows can show a file absent while
/// it is replaced: looked for again with no agent writing.
pub(crate) fn local(file: &Path) -> Option<String> {
    let dir = file.parent()?;
    match read_file(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && dir.join("save.lock").exists() => alone(dir, || read_file(file).ok()),
        other => other.ok(),
    }
}

/// A file of the folder, waited for while another agent replaces it.
pub(crate) fn read_file(file: impl AsRef<Path>) -> std::io::Result<String> {
    crate::held_lanes::patiently(|| std::fs::read_to_string(&file))
}

/// Writes a file of the folder whole or not at all: an agent reading it meanwhile never meets half of it.
pub(crate) fn put(file: &Path, data: impl AsRef<[u8]>) -> std::io::Result<()> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let whole = PathBuf::from(format!("{}.{}-{n}.tmp", file.display(), std::process::id()));
    let written = std::fs::write(&whole, data).and_then(|()| crate::held_lanes::replace_file(&whole, file));
    if written.is_err() {
        let _ = std::fs::remove_file(&whole);
    }
    written
}

/// The Map's salt, read from the repository at `root`, or made once and written there.
pub(crate) fn salt_of(root: &Path) -> std::io::Result<String> {
    let dir = root.join(".risen-learning");
    let salt_path = dir.join("salt");
    let link = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink());
    let outside = match (salt_path.canonicalize(), root.canonicalize()) {
        (Ok(salt), Ok(root)) => !salt.starts_with(root),
        _ => false,
    };
    if link(&dir) || link(&salt_path) || outside {
        let said = format!("{}: a link, refused (the salt is read and written in the repository only)", salt_path.display());
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, said));
    }
    check_complete(&dir)?;
    if salt_path.exists() {
        let Some(data) = crate::code::read_bounded(&salt_path, SALT_BYTES) else {
            let said = format!("{}: not a file of at most {SALT_BYTES} bytes, refused", salt_path.display());
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, said));
        };
        Ok(String::from_utf8_lossy(&data).trim().to_owned())
    } else {
        use ring::rand::SecureRandom;
        let mut bytes = [0u8; 32];
        ring::rand::SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| std::io::Error::other("no randomness for the salt"))?;
        let salt: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        std::fs::create_dir_all(&dir)?;
        let mut file = std::fs::OpenOptions::new();
        file.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut file, 0o600);
        std::io::Write::write_all(&mut file.open(&salt_path)?, format!("{salt}\n").as_bytes())?;
        Ok(salt)
    }
}

impl Board {
    /// The Board of `team`, for the repository at `root`: its salt is read from `.risen-learning/salt`, or made once
    /// and written there; its committed Map is read from `.risen-learning/map.json` when there is one.
    pub fn open(
        team: &str,
        root: impl AsRef<Path>,
        who: Option<&str>,
        revision: Option<&str>,
        change: Option<&str>,
    ) -> std::io::Result<Board> {
        Self::opened(team, root.as_ref(), (who, revision, change), false)
    }

    /// The Board `risen-learning map --save` opens: a `map.aimer` that does not match `map.json` does not stop it, since
    /// it writes it again. Every other refusal stands.
    pub(crate) fn open_to_save(team: &str, root: &Path) -> std::io::Result<Board> {
        Self::opened(team, root, (None, None, None), true)
    }

    fn opened(team: &str, root: &Path, (who, revision, change): (Option<&str>, Option<&str>, Option<&str>), writes_again: bool) -> std::io::Result<Board> {
        let dir = root.join(".risen-learning");
        let salt_read = salt_of(root)?;
        let salt = Salt::from_hex(&salt_read).map_err(|r| std::io::Error::new(std::io::ErrorKind::InvalidData, r.name()))?;
        let (known, refused) = saved_map(&dir)?;
        // the committed Map's lines are what its facts say, and every one is Dieidos; a line touched by hand is
        // refused by its name (FILE_REFUSED, the Language's refusal, or MAP_LINES_EDITED)
        check_salt(&Ledger::new(salt.clone()), known.as_deref())?;
        if let Some(name) = refused {
            if name == "MAP_LINES_EDITED" && !writes_again {
                return Err(invalid(format!("{}: {STALE}: {name}", dir.join("map.aimer").display())));
            }
            if name != "MAP_LINES_EDITED" {
                return Err(invalid(name));
            }
        }
        let state = BoardState {
            roots: Mutex::new(vec![root.to_path_buf()]),
            code: Mutex::new(None),
            triggered: Mutex::default(),
            team: team.to_owned(),
            dir,
            salt: salt_read,
            known: Mutex::new(known),
            crates: Mutex::new(Vec::new()),
            run_trial: Mutex::new(None),
            outside_of: Mutex::new(BTreeMap::new()),
            observed: std::sync::atomic::AtomicBool::new(false),
            door: Mutex::new(None),
            approvals: Default::default(),
        };
        Ok(Board(Session::built(salt, who, revision, change, Some(state))))
    }

    fn state(&self) -> &BoardState {
        self.0 .0.board.as_ref().expect("a Board has its state")
    }

    /// The repositories the Map covers, each with its own `index.scip`: by default, the Board's own.
    pub fn covering(self, roots: &[&Path]) -> Board {
        *self.state().roots.lock().unwrap_or_else(|p| p.into_inner()) = roots.iter().map(|r| r.to_path_buf()).collect();
        self
    }

    /// The calls are triggered by an agent, for this Board's `who`. Declared, not attested.
    pub fn by_an_agent(self) -> Board {
        *self.state().triggered.lock().unwrap_or_else(|p| p.into_inner()) = Behind::Agent;
        self
    }

    /// The calls are triggered by the application's end user, whose code is read at each call.
    pub fn by_users(self, read: impl Fn() -> Option<String> + Send + Sync + 'static) -> Board {
        *self.state().triggered.lock().unwrap_or_else(|p| p.into_inner()) = Behind::User(Arc::new(read));
        self
    }

    /// What this run shows that the committed Map does not know: the findings of the three rules, then what is new.
    /// `use_choice(())` reads the new ones; `use_map().simulate()` all of them.
    pub fn found(&self) -> Vec<Choice> {
        choices_of(&self.0, &Selection::all())
    }

    /// The trials an Idea ran in, in this session: to select them with `map_of`.
    pub fn trials_of<F>(&self, idea: &Idea<F>) -> std::collections::BTreeSet<String> {
        let token = self.0.idea(&idea.key);
        self.0.passages().into_iter().filter(|p| p.idea == token).filter_map(|p| p.context.trial).collect()
    }

    /// Observe, around the probes, the functions of these crates (by crate name, as in paths: `my_shop`). Works only in
    /// a build instrumented for coverage, with the feature `observe` (see `observe.rs`); elsewhere nothing is observed,
    /// and the Map says so.
    pub fn observing(self, crates: &[&str]) -> Board {
        *self.state().crates.lock().unwrap_or_else(|p| p.into_inner()) = crates.iter().map(|c| (*c).to_owned()).collect();
        self
    }

    /// The team's door, from a request (`{"type": "read", "point": …}`) to its answer. Read for a held function
    /// (`use_choice(idea)`) at the point of the Idea and this Board's `who` — held by default: no `who`, no answer, an
    /// Idea not open; a held call leaves a cancelled passage, which opens its « first caller » Choice — and for what
    /// a person decided at the raised hands this Board knows. A yes is read again at the door after 30
    /// seconds; a door that does not answer then holds the call.
    pub fn door(self, door: impl Fn(&serde_json::Value) -> Result<serde_json::Value, String> + Send + Sync + 'static) -> Board {
        *self.state().door.lock().unwrap_or_else(|p| p.into_inner()) = Some(Arc::new(door));
        self
    }

    /// The open Choices as the plugin posts them: `{content, choice: {id, nature, point, trial, trial_end?}}`. A trial's
    /// rank is the UTC millisecond its first Choice leaves, kept in `.risen-learning/trials.json`, always greater than
    /// the ranks before it; the last Choice of a trial says `trial_end`. No label, and no name unless `names`.
    pub fn outbox(&self, names: bool) -> Vec<serde_json::Value> {
        self.outbox_and_ranks(names).0
    }

    fn outbox_and_ranks(&self, names: bool) -> (Vec<serde_json::Value>, BTreeMap<String, i64>) {
        let path = self.state().dir.join("trials.json");
        let mut ranks: BTreeMap<String, i64> =
            local(&path).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        // the findings of the rules are the agent's: the plugin never sees them
        let choices: Vec<Choice> = self.found().into_iter().filter(|c| c.replay.is_none()).collect();
        let label = |c: &Choice| c.trial.clone().unwrap_or_default();
        for c in &choices {
            if !ranks.contains_key(&label(c)) {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
                let rank = ranks.values().map(|r| r + 1).fold(now, i64::max);
                ranks.insert(label(c), rank);
            }
        }
        let out = choices
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let mut choice = serde_json::json!({"id": c.id, "nature": c.nature, "point": c.point, "trial": ranks[&label(c)]});
                if choices[i + 1..].iter().all(|d| label(d) != label(c)) {
                    choice["trial_end"] = serde_json::Value::Bool(true);
                }
                let content = if names { c.to_string() } else { format!("{} (point {})", plain_words(&c.nature), c.point) };
                serde_json::json!({"content": content, "choice": choice})
            })
            .collect();
        (out, ranks)
    }

    /// Writes the open Choices, ready for the plugin, to `.risen-learning/outbox.json`, and keeps the trials' ranks.
    pub fn save_outbox(&self, names: bool) -> std::io::Result<PathBuf> {
        alone(&self.state().dir, || self.write_outbox(names))
    }

    fn write_outbox(&self, names: bool) -> std::io::Result<PathBuf> {
        let (out, ranks) = self.outbox_and_ranks(names);
        let dir = &self.state().dir;
        std::fs::create_dir_all(dir)?;
        ignore_local(dir)?; // the outbox and the trials' labels stay on this machine
        let pretty = |v: serde_json::Value| serde_json::to_string_pretty(&v).expect("plain JSON") + "\n";
        put(&dir.join("trials.json"), pretty(serde_json::json!(ranks)))?;
        let path = dir.join("outbox.json");
        let kept = self.hands_kept(&path, &out);
        put(&path, pretty(serde_json::Value::Array(out.into_iter().chain(kept).collect())))?;
        Ok(path)
    }

    /// The Choices an earlier run put in the outbox that only a person settles, in the AI tool: a raised hand, a new
    /// caller. `map --save` settles neither. They stay until a person did: a raised hand once its
    /// precedent is read AND the committed Map holds it, which reads it from then on (after a yes, a run that
    /// does not raise it again must not make the next « no » Silence); a new caller once the door lets it in.
    /// An outbox touched by hand is written anew.
    fn hands_kept(&self, path: &std::path::Path, out: &[serde_json::Value]) -> Vec<serde_json::Value> {
        let Some(before) = local(path).and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(&t).ok()) else {
            return Vec::new();
        };
        let state = self.state();
        let (decided, let_in) = (state.approvals.decided(), state.approvals.let_in());
        let known = state.known.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let known = known.as_deref().map(Facts::from_json).and_then(Result::ok).unwrap_or_default();
        let committed: std::collections::BTreeSet<String> = self.ledger().hand_points(&known).into_iter().collect();
        let ids: std::collections::BTreeSet<&str> = out.iter().filter_map(|e| e["choice"]["id"].as_str()).collect();
        let settled = |nature: &str, point: &str| match nature {
            "raised_hand" => decided.contains(point) && committed.contains(point),
            _ => let_in.contains(point),
        };
        before
            .iter()
            .filter_map(plain_entry)
            .filter(|e| {
                let (nature, point) = (e["choice"]["nature"].as_str().unwrap_or(""), e["choice"]["point"].as_str().unwrap_or(""));
                !e["choice"]["id"].as_str().is_some_and(|i| ids.contains(i)) && !settled(nature, point)
            })
            .collect()
    }

    /// The calls around the probes were observed during this Board's runs.
    pub fn observed(&self) -> bool {
        self.state().observed.load(Ordering::SeqCst)
    }

    /// The open Choices this change opened.
    pub fn choices_of_change(&self, change: &str) -> Vec<Choice> {
        let passages = self.0.passages();
        self.found()
            .into_iter()
            .filter(|c| c.thread.iter().any(|i| passages[*i as usize - 1].context.change.as_deref() == Some(change)))
            .collect()
    }

    /// The Map as `use_map()` reads it: lines, facts and Choices.
    pub fn draw(&self) -> TeamMap {
        self.map_of(&Selection::all())
    }

    /// The Map of some trials only: `Selection { with, without }` by trial labels; nothing is written.
    pub fn map_of(&self, selection: &Selection) -> TeamMap {
        read_code(&self.0);
        let facts = self.0.ledger().facts_of(self.0 .0.revision.as_deref(), selection);
        self.said(&facts, choices_of(&self.0, selection), None, None)
    }

    /// Of the Map, what touches one Idea: its flows, its module, its Choices.
    pub fn map_around<F>(&self, idea: &Idea<F>) -> TeamMap {
        read_code(&self.0);
        let token = self.0.idea(&idea.key);
        let mut facts = self.0.ledger().facts(self.0 .0.revision.as_deref());
        facts.flows.retain(|(a, b), _| *a == token || *b == token);
        let near: Vec<String> = facts.flows.keys().flat_map(|(a, b)| [a.clone(), b.clone()]).collect();
        facts.ideas.retain(|i, _| *i == token || near.contains(i));
        facts.modules.retain(|_, door| *door == token);
        if let Some(code) = &mut facts.code {
            code.unreached.clear();
            code.deduced.retain(|(a, b)| *a == token || *b == token);
        }
        let choices = self.found().into_iter().filter(|c| c.subject.contains(&token)).collect();
        self.said(&facts, choices, None, None)
    }

    /// The Map as it was committed at a revision: git gives the file, nothing runs.
    pub fn map_at(&self, revision: &str) -> std::io::Result<TeamMap> {
        if revision.starts_with('-') {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, format!("no Map committed at {revision}")));
        }
        read_code(&self.0); // for the names of what is still in the code
        let dir = &self.state().dir;
        let Some(read) = risen_learning_core::programs::git(&["show", "--end-of-options", &format!("{revision}:./map.json")], dir) else {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, format!("no Map committed at {revision}")));
        };
        let facts = Facts::from_json(&String::from_utf8_lossy(&read))
            .map_err(|r| std::io::Error::new(std::io::ErrorKind::InvalidData, r.name()))?;
        Ok(self.said(&facts, Vec::new(), Some(revision), None))
    }

    pub(crate) fn said(&self, facts: &Facts, choices: Vec<Choice>, at: Option<&str>, title: Option<&str>) -> TeamMap {
        let lines = risen_learning_core::judged_lines(facts).expect("the Map's lines are never refused");
        let name = |t: &str| self.0.name(t);
        let mut ideas: Vec<String> = facts.ideas.iter().map(|(t, n)| format!("{} ({n})", name(t))).collect();
        ideas.sort();
        let flows: Vec<String> = facts.flows.keys().map(|(a, b)| format!("{} → {}", name(a), name(b))).collect();
        let head = || format!("Map of {}{}", self.state().team, at.map_or(String::new(), |r| format!(", as committed at {r}")));
        let mut says = vec![
            title.map_or_else(head, str::to_owned),
            format!("  Ideas (passages): {}", if ideas.is_empty() { "none".to_owned() } else { ideas.join(", ") }),
            format!("  Flows: {}", if flows.is_empty() { "none".to_owned() } else { flows.join("; ") }),
        ];
        let mut modules: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (function, door) in &facts.modules {
            modules.entry(name(door)).or_default().push(name(function));
        }
        if !modules.is_empty() {
            let said: Vec<String> = modules
                .into_iter()
                .map(|(door, mut fs)| {
                    fs.sort();
                    format!("{door} ⊃ {}", fs.join(", "))
                })
                .collect();
            says.push(format!("  Modules: {}", said.join("; ")));
        }
        let code = facts.code.clone().unwrap_or_default();
        if !code.doors.is_empty() {
            let mut doors: Vec<String> = code.doors.iter().map(|t| name(t)).collect();
            doors.sort();
            says.push(format!("  Doors, from the code: {}", doors.join(", ")));
            let mut drawn: BTreeMap<String, std::collections::BTreeSet<String>> = BTreeMap::new();
            for (function, door) in &code.modules {
                drawn.entry(name(door)).or_default().insert(name(function));
            }
            if !drawn.is_empty() {
                let said: Vec<String> = drawn
                    .into_iter()
                    .map(|(door, fs)| format!("{door} ⊃ {}", fs.into_iter().collect::<Vec<_>>().join(", ")))
                    .collect();
                says.push(format!("  Modules, from the code: {}", said.join("; ")));
            }
        }
        let deduced: Vec<String> = code
            .deduced
            .iter()
            .filter(|flow| !facts.flows.contains_key(*flow))
            .map(|(a, b)| format!("{} → {}", name(a), name(b)))
            .collect();
        if !deduced.is_empty() {
            says.push(format!("  Flows the code leads to, not observed: {}", deduced.join("; ")));
        }
        let mut unreached: Vec<String> = code.unreached.iter().map(|t| name(t)).collect();
        unreached.sort();
        if at.is_some() {
            let tail = says.join("\n").len();
            return TeamMap { facts: facts.to_json(), lines, choices, unreached, says: says.join("\n"), end: tail, tail };
        }
        if let Some(read) = self.state().code.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
            says.extend(read.unread.iter().map(|why| format!("  Code of {why}.")));
            if !read.unknown_doors.is_empty() {
                says.push(format!("  Doors the code does not know: {}", read.unknown_doors.join(", ")));
            }
        }
        if !self.state().observed.load(Ordering::SeqCst) && !facts.ideas.is_empty() {
            says.push(
                "  Calls around the probes: not observed here (feature `observe` and RUSTFLAGS=\"-C instrument-coverage\", \
                 and `Board::observing`)."
                    .to_owned(),
            );
        }
        let committed = self.state().known.lock().unwrap_or_else(|p| p.into_inner()).is_some();
        let new: Vec<&Choice> = choices.iter().filter(|c| c.replay.is_none()).collect();
        let tail = says.iter().map(|l| l.len() + 1).sum();
        says.push(if new.is_empty() && !self.code_unread().is_empty() {
            // never « nothing new » on a code that was not read
            "  Nothing can be said new: the code was not read (above). Index it again, then read the Map.".to_owned()
        } else if new.is_empty() && !committed {
            "  No Map committed yet: `risen-learning map --save`, then commit it, so that only what comes next is new.".to_owned()
        } else if new.is_empty() && !choices.is_empty() {
            "  Nothing new to decide.".to_owned()
        } else if new.is_empty() {
            "  Nothing new since the committed Map.".to_owned()
        } else {
            format!("  New, to decide: {}", new.len())
        });
        says.extend(new.iter().map(|c| format!("    - {c}")));
        TeamMap { facts: facts.to_json(), lines, choices, unreached, says: says.join("\n"), end: tail, tail }
    }

    /// What of the code could not be read, when the Map expects it (doors named, or a committed Map that read code):
    /// then nothing can be said new. Empty when all was read, or when no code is expected.
    pub fn code_unread(&self) -> Vec<String> {
        read_code(&self.0);
        let state = self.state();
        let known = state.known.lock().unwrap_or_else(|p| p.into_inner()).as_deref().is_some_and(|k| k.contains("\"code\""));
        if !(known || state.dir.join("doors").exists()) {
            return Vec::new();
        }
        state.code.lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|read| read.unread.clone()).unwrap_or_default()
    }

    /// The thread of an Idea's last result, by the fingerprints alone; none before any call in this session.
    pub fn thread_of<F>(&self, idea: &Idea<F>) -> Option<Thread> {
        let last = idea.result()?;
        let tree = self.0.ledger().thread(last.id).ok()?;
        fn say(node: &serde_json::Value, name: &dyn Fn(&str) -> String) -> String {
            let here = format!("{}#{}", name(node["idea"].as_str().unwrap_or("")), node["rank"]);
            let froms: Vec<String> = node["from"].as_array().into_iter().flatten().map(|n| say(n, name)).collect();
            if froms.is_empty() {
                return here;
            }
            let inner: Vec<String> = froms.into_iter().map(|f| if f.contains(" <- ") { format!("({f})") } else { f }).collect();
            format!("{here} <- {}", inner.join(" + "))
        }
        let says = say(&tree, &|t| self.0.name(t));
        Some(Thread { tree, says })
    }

    /// The ledger of this run, kept on this machine for `risen-learning map anticipate`: fingerprints and
    /// shapes, trial labels and the codes given as `who`; never a value. Ignored by git, never committed. The Choices it
    /// opened go to `.risen-learning/outbox.json` at the same time, without a name, for the AI tool to read.
    pub fn keep_run(&self) -> std::io::Result<Option<PathBuf>> {
        let dir = &self.state().dir;
        if !dir.is_dir() || self.0.passages().is_empty() {
            return Ok(None);
        }
        with_lock(dir, |lock| self.keep_locked(lock))
    }

    fn keep_locked(&self, lock: Option<bool>) -> std::io::Result<Option<PathBuf>> {
        match lock {
            None => {
                eprintln!("Last run not kept: lock unavailable.");
                return Ok(None);
            }
            Some(false) => eprintln!("{NO_LOCK}"),
            Some(true) => {}
        }
        self.write_run(self.dir()).map(Some)
    }

    fn write_run(&self, dir: &Path) -> std::io::Result<PathBuf> {
        ignore_local(dir)?;
        let path = dir.join(LAST_RUN);
        put(&dir.join("verdicts.json"), "null\n")?;
        put(&path, self.0.passages_json())?;
        // each trial's verdict by its rank in the run, and nothing else: no label, no message, no duration; replaced at
        // each run
        let passages = self.0.passages();
        let mut order: Vec<String> = Vec::new();
        for t in passages.iter().filter_map(|p| p.context.trial.clone()) {
            if !order.contains(&t) {
                order.push(t);
            }
        }
        let ranks: Vec<(usize, bool)> = order.iter().enumerate().map(|(n, t)| (n + 1, self.0.won(t, &passages))).collect();
        put(&dir.join("verdicts.json"), serde_json::to_string(&ranks).unwrap_or_default() + "\n")?;
        self.save_outbox(false)?; // the Choices this run opened, ready for the plugin: never a name
        Ok(path)
    }

    /// The last run, read back under one lock: whether there is one. A missing verdict never counts as success.
    pub(crate) fn read_run(&self) -> std::io::Result<bool> {
        with_lock(self.dir(), |lock| self.read_run_locked(lock.ok_or_else(|| invalid(format!("{BUSY}: ACTS_MOVED")))?))
    }

    fn read_run_locked(&self, safe: bool) -> std::io::Result<bool> {
        let dir = self.dir();
        let raw = local(&dir.join("verdicts.json"));
        let malformed = || invalid("CONTEXT_MALFORMED".to_owned());
        if raw.as_deref().is_some_and(|r| r.trim() == "null") {
            return Err(malformed());
        }
        let Some(run) = local(&dir.join(LAST_RUN)) else { return Ok(false) };
        let salt = Salt::from_hex(&self.state().salt).map_err(|_| malformed())?;
        *self.0.ledger() = Ledger::from_json(salt, &run).map_err(|r| invalid(r.name().to_owned()))?;
        let mut order: Vec<String> = Vec::new();
        for t in self.0.passages().iter().filter_map(|p| p.context.trial.clone()) {
            if !order.contains(&t) {
                order.push(t);
            }
        }
        let ranks: Vec<(usize, bool)> = raw.and_then(|r| serde_json::from_str(&r).ok()).unwrap_or_default();
        let whole = safe && ranks.len() == order.len() && ranks.iter().enumerate().all(|(n, (rank, _))| *rank == n + 1);
        if whole {
            *self.0 .0.verdicts.lock().unwrap_or_else(|p| p.into_inner()) = order.into_iter().zip(ranks.into_iter().map(|(_, won)| won)).collect();
        } else {
            *self.0 .0.unknown.lock().unwrap_or_else(|p| p.into_inner()) = order.into_iter().collect();
        }
        Ok(true)
    }

    /// How many functions the code holds, once its index is read.
    pub(crate) fn functions(&self) -> usize {
        read_code(&self.0);
        self.state().code.lock().unwrap_or_else(|p| p.into_inner()).as_ref().map_or(0, |read| read.names.len())
    }

    /// What of the code could not be read, and the doors it does not know.
    pub(crate) fn not_known(&self) -> (Vec<String>, Vec<String>) {
        let read = self.state().code.lock().unwrap_or_else(|p| p.into_inner());
        read.as_ref().map(|read| (read.unread.clone(), read.unknown_doors.clone())).unwrap_or_default()
    }

    /// Where an Idea or a function lies in the code, when its index was read.
    pub(crate) fn code_key(&self, token: &str) -> Option<String> {
        self.state().code.lock().unwrap_or_else(|p| p.into_inner()).as_ref()?.names.get(token).cloned()
    }

    pub(crate) fn team(&self) -> &str {
        &self.state().team
    }

    /// The repository's `.risen-learning/` folder.
    pub(crate) fn dir(&self) -> &std::path::Path {
        &self.state().dir
    }

    /// The short name of a token on this screen, its token otherwise.
    pub(crate) fn name(&self, token: &str) -> String {
        self.0.name(token)
    }

    /// What is seen now becomes known: writes the committed Map's two files (`risen-learning map --save`, the one way,
    ///). Commit them with the code.
    pub fn save_map(&self) -> std::io::Result<PathBuf> {
        let state = self.state();
        let history = state.dir.join("findings.json");
        // Query before locking known. Never acknowledge a finding on a refused save.
        let findings = if history.is_file() && !history.is_symlink() { self.found() } else { Vec::new() };
        read_code(&self.0);
        let mut known = state.known.lock().unwrap_or_else(|p| p.into_inner());
        let before = known
            .as_deref()
            .map(Facts::from_json)
            .transpose()
            .map_err(|r| std::io::Error::new(std::io::ErrorKind::InvalidData, r.name()))?
            .unwrap_or_default();
        let facts = self
            .0
            .ledger()
            .committed(&before, self.0 .0.revision.as_deref())
            .map_err(|r| std::io::Error::new(std::io::ErrorKind::InvalidData, r.name()))?;
        let lines = risen_learning_core::map_file(&facts)
            .map_err(|r| std::io::Error::new(std::io::ErrorKind::InvalidData, r.name()))?;
        let facts = facts.to_json();
        ignore_local(&state.dir)?;
        write_map(&state.dir, &state.salt, known.as_deref(), &facts, lines.as_ref())?;
        *known = Some(facts);
        if !findings.is_empty() {
            alone(&state.dir, || if let Some(mut rows) = read_file(&history).ok().and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(&t).ok()) {
                for row in &mut rows {
                    if findings.iter().any(|c| c.replay.is_some() && row["id"].as_str() == Some(c.id.as_str())) {
                        row["accepted"] = serde_json::Value::Bool(true);
                    }
                }
                if let Ok(bytes) = serde_json::to_vec_pretty(&rows) {
                    let _ = put(history.as_ref(), bytes);
                }
            });
        }
        Ok(state.dir.clone())
    }
}

/// The repositories' indexes, once for a Board; then where each Idea seen here lies in the code: a Rust path names both.
fn read_code(session: &Session) {
    let Some(state) = session.0.board.as_ref() else { return };
    let mut read = state.code.lock().unwrap_or_else(|p| p.into_inner());
    let mut ledger = session.ledger();
    if read.is_none() {
        let roots = state.roots.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let mut code = crate::code::read(&mut ledger, &roots);
        code.unknown_doors = crate::code::doors(&mut ledger, &state.dir);
        *read = Some(code);
    }
    for key in session.0.names.lock().unwrap_or_else(|p| p.into_inner()).values() {
        ledger.place(key, key);
    }
}

fn choices_of(session: &Session, selection: &Selection) -> Vec<Choice> {
    let Some(state) = session.0.board.as_ref() else { return Vec::new() };
    read_code(session);
    let known = state.known.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let committed = known.is_some();
    let known = known.as_deref().map(Facts::from_json).and_then(Result::ok).unwrap_or_default();
    let raw = session.ledger().choices_of(&known, session.0.revision.as_deref(), selection);
    let name = |t: &str| session.name(t);
    raw.into_iter()
        .map(|c| {
            let says = nature_says(c.nature, &c.subject, c.trial.as_deref(), c.thread.len(), &name);
            let since = c.since.or_else(|| committed.then(|| "the committed Map".to_owned()));
            let replay = risen_learning_core::map::replay_of(c.nature).map(str::to_owned);
            let fresh = if replay.is_none() { "new" } else { "seen" };
            let when = since.as_ref().map_or(format!("{fresh}: no Map committed yet"), |s| format!("{fresh} since {s}"));
            Choice {
                id: c.id,
                nature: c.nature.to_owned(),
                point: c.point,
                subject: c.subject,
                thread: c.thread,
                trial: c.trial,
                since,
                replay,
                says: format!("{says} ({when})"),
            }
        })
        .collect()
}

/// A Choice in plain words, its names from `name` (this screen only; names are never written).
pub(crate) fn nature_says(nature: &str, subject: &[String], trial: Option<&str>, thread_len: usize, name: &dyn Fn(&str) -> String) -> String {
    match nature {
        "first_flow" => format!("new call: {} → {}", name(&subject[0]), name(&subject[1])),
        "first_caller" => format!("new caller: {} runs {}", name(&subject[1]), name(&subject[0])),
        "changed_trial" => match trial {
            Some(trial) => format!("changed result: {} now returns something else, in « {trial} »", name(&subject[0])),
            None => format!("changed result: {} now returns something else", name(&subject[0])),
        },
        "duplicate" => {
            let mut two = [name(&subject[0]), name(&subject[1])];
            two.sort();
            format!("duplicate: {} and {} give the same results", two[0], two[1])
        }
        "bypassed_door" => format!(
            "bypassed check: {} reaches {} without passing through {}",
            name(&subject[0]),
            name(&subject[1]),
            name(&subject[2])
        ),
        // an Idea that left the code has no name here any more: names are never written
        "renamed" => format!("renamed: an Idea of the committed Map seems to be {} now", name(&subject[1])),
        "never_reached" => format!("never reached: no entry and no trial reaches {}", name(&subject[0])),
        "door_named" => format!("door named: {} is a door since the committed Map, so what it reaches is its own module now", name(&subject[0])),
        "door_gone" => format!("door gone: {} was a door of the committed Map and is no longer one", name(&subject[0])),
        "raised_hand" => format!("raised hand: {}: {}", name(&subject[0]), name(&subject[1])),
        "pruning" => {
            let mut without: Vec<String> = subject.iter().map(|t| name(t)).collect();
            without.sort();
            let calls = thread_len;
            format!("pruning: without {}, trials give the same (compared on {calls} calls from the outside)", without.join(", "))
        }
        _ => format!("repeated work: {} runs twice on one input for one result", name(&subject[0])),
    }
}

/// The ledger of the last run, kept on this machine for `risen-learning map anticipate`: never committed.
pub const LAST_RUN: &str = "last-run.json";

/// What stays on this machine, never committed: the last run, the outbox, the trials' labels and ranks.
const LOCAL_ONLY: [&str; 7] = [LAST_RUN, "outbox.json", "trials.json", "findings.json", "verdicts.json", "save.lock", "*.tmp"];

/// `.risen-learning/.gitignore` names what stays on this machine; a line missing from an existing one is added.
pub(crate) fn ignore_local(dir: &std::path::Path) -> std::io::Result<()> {
    let ignore = dir.join(".gitignore");
    let missing = || {
        let kept: Vec<String> = local(&ignore).unwrap_or_default().lines().filter(|l| !l.is_empty()).map(str::to_owned).collect();
        let more: Vec<String> = LOCAL_ONLY.iter().filter(|n| !kept.iter().any(|l| l == *n)).map(|n| (*n).to_owned()).collect();
        (kept, more)
    };
    if missing().1.is_empty() {
        return Ok(());
    }
    alone(dir, || match missing() {
        (_, more) if more.is_empty() => Ok(()),
        (kept, more) => put(&ignore, kept.iter().chain(&more).map(|l| format!("{l}\n")).collect::<String>()),
    })
}

/// The Board in use on this thread, if any.
/// whether two Boards are the same one (the run `use_map()` opened, read again).
pub(crate) fn same_board(a: &Session, b: &Board) -> bool {
    Arc::ptr_eq(&a.0, &(b.0).0)
}

pub(crate) fn board_in_use() -> Option<Board> {
    FRAME.with(|f| f.borrow().as_ref().filter(|frame| frame.session.0.board.is_some()).map(|frame| Board(frame.session.clone())))
}

/// `use_map()` with no Board in use: the Board it opened becomes this thread's, for the rest of the run, in this trial.
pub(crate) fn open_for_the_run(board: &Board, trial: &str) {
    let frame = Frame { session: board.0.clone(), parent: None, trial: Some(trial.to_owned()), run: None };
    FRAME.with(|f| *f.borrow_mut() = Some(frame));
}

/// The new Choices of the Board in use: what waits for a person, without the findings of the rules.
pub(crate) fn waiting() -> Vec<Choice> {
    let Some(frame) = FRAME.with(|f| f.borrow().clone()) else { return Vec::new() };
    choices_of(&frame.session, &Selection::all()).into_iter().filter(|c| c.replay.is_none()).collect()
}

/// The raised hand, from inside a probed function: `Err` when a person already said no.
pub(crate) fn raise_hand(words: &str) -> Result<(), crate::choice::ChoiceRefused> {
    let Some((session, run)) = FRAME.with(|f| f.borrow().as_ref().and_then(|f| Some((f.session.clone(), f.run.clone()?)))) else {
        return Ok(()); // outside a probed call there is no passage to raise a hand from
    };
    if run.second {
        return Ok(()); // the first run raised it already
    }
    let about = format!("{}:{words}", crate::choice::RAISED_HAND);
    let point = session.mark_point(&run.key, &about);
    match session.precedent(&point) {
        Some(true) => Ok(()), // a person said yes to this very hand: the agent goes on alone
        Some(false) => {
            let name = session.name(&session.idea(&run.key));
            Err(crate::choice::ChoiceRefused {
                message: format!("refused: a person said no to {name} going on here ({words}); read the Choice at point {point} in the AI tool"),
                source: point,
            })
        }
        None => {
            session.mark(run.passage, crate::choice::RAISED_HAND, &about, words);
            Ok(())
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The observer: at every probe's entry and exit the process's counters are read, and what ran in between is the
// innermost probe's (see `observe.rs`). Only for a Board that names the crates to observe.

mod observer {
    use std::cell::RefCell;
    use std::sync::atomic::Ordering;
    use std::sync::Mutex;

    use super::Session;
    use crate::observe::Reader;

    static READER: Mutex<Option<Reader>> = Mutex::new(None);

    struct Open {
        session: Session,
        passage: u64,
        goal: String,
        crates: Vec<String>,
    }

    thread_local! {
        static STACK: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) };
    }

    /// The same path written by the two: an Idea's key, a demangled function.
    fn plain(key: &str) -> String {
        key.split('@').next().unwrap_or(key).replace("{{closure}}", "{closure}")
    }

    /// What ran since the last read is the innermost open probe's.
    fn boundary() {
        let ran = READER.lock().unwrap_or_else(|p| p.into_inner()).get_or_insert_with(Reader::default).ran();
        let Some(ran) = ran else { return };
        STACK.with(|s| {
            let stack = s.borrow();
            let Some(top) = stack.last() else { return };
            if let Some(state) = top.session.0.board.as_ref() {
                state.observed.store(true, Ordering::SeqCst);
            }
            for key in ran {
                let crate_name = key.split("::").next().unwrap_or("");
                // the probe's own body: the function and the closures written in it (Python's `<genexpr>`, skipped
                // the same way); a named function written inside it stays a function of its own
                let own = key.strip_prefix(top.goal.as_str())
                    .is_some_and(|rest| rest.split("::").skip(1).all(|segment| segment == "{closure}"));
                if !own && top.crates.iter().any(|c| c == crate_name) {
                    top.session.observe(top.passage, &key);
                }
            }
        });
    }

    /// A probe starts: what ran before is its caller's. False when this session observes nothing.
    pub(super) fn enter(session: &Session, passage: u64, key: &str) -> bool {
        let Some(state) = session.0.board.as_ref() else { return false };
        let crates = state.crates.lock().unwrap_or_else(|p| p.into_inner()).clone();
        if crates.is_empty() {
            return false;
        }
        boundary();
        STACK.with(|s| s.borrow_mut().push(Open { session: session.clone(), passage, goal: plain(key), crates }));
        true
    }

    /// How far the stack above a probe is read (the Python observer's `CLIMB`).
    #[cfg(debug_assertions)]
    const CLIMB: usize = 256;

    /// under — the real call stack above a probe that starts: the functions of the observed
    /// crates, the nearest first, up to the entry. Only in a debug build (the tests): a release build carries no
    /// symbols to read, and the Map says the upstream was not read.
    #[cfg(debug_assertions)]
    pub(super) fn climb(session: &Session, passage: u64) {
        let Some(state) = session.0.board.as_ref() else { return };
        let crates = state.crates.lock().unwrap_or_else(|p| p.into_inner()).clone();
        if crates.is_empty() {
            return;
        }
        let trace = std::backtrace::Backtrace::force_capture().to_string();
        let mut keys: Vec<String> = Vec::new();
        for line in trace.lines() {
            // `  12: my_shop::handler` — a frame's symbol; `at …` lines follow it
            let Some((n, symbol)) = line.trim_start().split_once(": ") else { continue };
            if n.parse::<usize>().is_err() {
                continue;
            }
            let symbol = symbol.trim();
            // the hash a symbol may carry (`::h0123456789abcdef`) is not the function's
            let symbol = match symbol.rsplit_once("::h") {
                Some((s, h)) if h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()) => s,
                _ => symbol,
            };
            let key = plain(symbol);
            let crate_name = key.split("::").next().unwrap_or("");
            if !crates.iter().any(|c| c == crate_name) || key.contains("{closure}") {
                continue;
            }
            if keys.last() != Some(&key) {
                keys.push(key);
            }
            if keys.len() >= CLIMB {
                break;
            }
        }
        // the probed function's own frame, when the closure that runs it is named after it, is not its caller
        if !keys.is_empty() {
            session.climb(passage, &keys);
        }
    }

    #[cfg(not(debug_assertions))]
    pub(super) fn climb(_session: &Session, _passage: u64) {}

    /// The probe ends: what ran since its last read is its own.
    pub(super) fn leave() {
        boundary();
        STACK.with(|s| s.borrow_mut().pop());
    }
}


#[cfg(test)]
mod run_pair_tests {
    use super::*;
    use std::fs;

    #[test]
    fn run_pair_resists_a_busy_writer_and_an_interruption() {
        let root = std::env::temp_dir().join(format!("run-pair-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let b = Board::open("pair", &root, None, None, None).unwrap();
        b.run(|| b.trial("one", || { crate::use_idea(|n: u32| n + 1).impact(3); }));
        let last = b.dir().join(LAST_RUN);
        let verdicts = b.dir().join("verdicts.json");
        assert!(b.keep_locked(None).unwrap().is_none());
        assert_eq!(b.keep_locked(Some(false)).unwrap(), Some(last.clone()));
        let first = fs::read(&last).unwrap();
        fs::rename(&last, b.dir().join("previous")).unwrap();
        fs::create_dir(&last).unwrap();
        assert!(b.keep_run().is_err());
        assert_eq!(fs::read_to_string(&verdicts).unwrap().trim(), "null");
        fs::rename(&last, b.dir().join("interrupted")).unwrap();
        b.keep_run().unwrap();
        // Resolving a call site can fill in its place after the first outbox was drawn.
        let mut restored: serde_json::Value = serde_json::from_slice(&fs::read(last).unwrap()).unwrap();
        let initial: serde_json::Value = serde_json::from_slice(&first).unwrap();
        if initial[0].get("place").is_none() {
            if let Some(place) = restored[0].as_object_mut().unwrap().remove("place") {
                assert_eq!(place, initial[0]["idea"]);
            }
        }
        assert_eq!(restored, initial);
        assert_eq!(fs::read_to_string(verdicts).unwrap().trim(), "[[1,true]]");
    }
}
