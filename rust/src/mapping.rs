//! `use_map`: the Map of the code, its replay and its « what if » (to 174, 176, 179).
//!
//! ```no_run
//! let map = risen_learning::use_map();
//! println!("{map}");                                  // the modules, their flows, the Choices that wait
//! println!("{}", map.simulate());                     // duplicate, contradiction, silo; then what is new
//! println!("{}", map.anticipate(&[], &["export"]));   // the Map without the trials export ran in: nothing is written
//! let code = map.simulate().code();                  // 0, 1, 2 or 3
//! drop(map);                                          // the run is kept here: `process::exit` skips `Drop`
//! std::process::exit(code);
//! ```
//!
//! `use_map()` opens the run's Board at the root of the git repository, wherever the program starts, where
//! `.risen-learning/` lives; the team is the folder's name, and the trial is the run: the run is kept
//! when the Map is dropped. A `Board` in use (`board.run(|| …)`) is used instead; its readings, the second level, are
//! its own (`map_at`, `map_around`, `thread_of`, `choices_of_change`).
//!
//! **The door**: with a sign-in kept on this machine (`risen-learning login`, feature
//! `secure-store`), `use_map()` opens its Board at the team's door, the one that sign-in reaches; with none, without a
//! door, as before. The door is asked only when the run needs it (a raised hand's precedent, a held function's caller),
//! never a sign-in; without a network, a raised hand is Silence and a held function stays held.
//!
//! **The replay's code**: 0, everything holds; 1, a rule is broken (a duplicate, a contradiction), which
//! the agent corrects alone; 2, a Choice waits for a person; 3, the code could not be read, so nothing is said
//!. What was not checked (no trial) closes nothing, and a silo not proven is « to look at », never
//! « useless ».
//!
//! **The engine proves the silos**: `simulation.prove(&client)`
//! presents the Map's call graph to the engine in one held request, on the developer's own space, and nothing of it
//! stays there. Every node is a number drawn for that request alone (never a token, a name, a path or a value); an edge
//! is a pair of them, walked by a run or deduced from the index. For each function the Map says never reached, the
//! engine answers one word: `sure`, nothing of the graph reaches it, the silo is proven and the agent takes it out
//! alone; `to_see`, only deduced calls reach it, it stays to look at; `raised_hand`, a walked call reaches it, it is not
//! a silo and the Map's word is wrong. A silo the engine did not answer for stays to look at.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;

use risen_learning_core::map::{Facts, Selection};

use crate::ideas::{board_in_use, ignore_local, nature_says, open_for_the_run, same_board, set_run_trial, Board, Choice, Session, TeamMap};

thread_local! {
    /// The Board `use_map()` opened on this thread, for the rest of the run.
    static OPENED: std::cell::RefCell<Option<Session>> = const { std::cell::RefCell::new(None) };
}

/// The crate this program is, by its executable's name (`my-shop`, `my_shop-0a1b2c3d4e5f6a7b` for a test): the functions
/// `use_map()` observes around the probes, as Python observes the repository's.
fn own_crate() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let stem = exe.file_stem()?.to_string_lossy().into_owned();
    let stem = match stem.rsplit_once('-') {
        Some((name, hash)) if hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()) => name.to_owned(),
        _ => stem,
    };
    Some(stem.replace('-', "_"))
}

type KeptDoor = std::sync::Arc<dyn Fn(&serde_json::Value) -> Result<serde_json::Value, String> + Send + Sync>;

/// The door of `use_map`'s Board: the kept sign-in's, or none. Looked for on this machine alone; the
/// Client is made at the first request, so a run that asks nothing of the door sends nothing.
fn kept_door() -> Option<KeptDoor> {
    let endpoint = crate::door(None).ok()?;
    if !crate::sign_in_here(&endpoint) {
        return None;
    }
    // the Client of the kept sign-in, made at the door's first request and kept for the Map's life:
    // `Some(None)`, tried and nothing — never tried again at each point
    let kept: std::sync::Mutex<Option<Option<crate::Client>>> = std::sync::Mutex::new(None);
    // no answer: not tried again at each point either, only once 30 seconds have passed
    let failed: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    Some(std::sync::Arc::new(move |req: &serde_json::Value| {
        let mut kept = kept.lock().unwrap_or_else(|p| p.into_inner());
        let mut failed = failed.lock().unwrap_or_else(|p| p.into_inner());
        if failed.is_some_and(|at| at.elapsed() >= std::time::Duration::from_secs(30)) {
            (*kept, *failed) = (None, None);
        }
        let client = kept.get_or_insert_with(|| {
            crate::Client::kept(None).unwrap_or_else(|_| {
                *failed = Some(std::time::Instant::now());
                None
            })
        });
        if failed.is_some() {
            return Err("TRANSPORT: the sign-in kept on this machine could not be used: the service did not answer".to_owned());
        }
        let Some(made) = client.as_ref() else {
            return Err("NO_KEPT_SIGN_IN: no sign-in kept on this machine: risen-learning login".to_owned());
        };
        let out = made.request(req.clone(), None).map_err(|e| e.to_string());
        if !made.signed_in() {
            *client = None; // a logout, said by the renewal: not tried again for the Map's life
        }
        out
    }))
}

/// The three rules, in the order the replay says them.
pub const THREE: [&str; 3] = ["duplicate", "contradiction", "silo"];
/// The rules' findings of the last simulation, kept on this machine: ids and tokens, never a name.
pub const FINDINGS: &str = "findings.json";

fn git_root() -> PathBuf {
    let top = risen_learning_core::programs::git(&["rev-parse", "--show-toplevel"], std::path::Path::new("."));
    let top = top.map(|o| String::from_utf8_lossy(&o).trim().to_owned());
    top.filter(|t| !t.is_empty()).map_or_else(|| PathBuf::from("."), PathBuf::from)
}

/// The Map. The Board in use, else one opened at the git root for the rest of this thread's run.
///
/// # Panics
/// When the repository's `.risen-learning/` cannot be read or written: the salt, a committed Map touched by hand.
pub fn use_map() -> Map {
    use_map_at(git_root(), kept_door)
}

/// `use_map()`, at this root, with this door (the suites stand in for the kept sign-in's: never the real secure store).
fn use_map_at(root: PathBuf, kept_door: impl FnOnce() -> Option<KeptDoor>) -> Map {
    if let Some(board) = board_in_use() {
        // the run `use_map()` opened keeps itself at every Map dropped, not only at the first
        let opened = OPENED.with(|o| o.borrow().as_ref().is_some_and(|b| same_board(b, &board)));
        return Map { board, opened };
    }
    let team = root.canonicalize().ok().and_then(|r| r.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_else(|| "team".to_owned());
    let board = Board::open(&team, &root, None, None, None).unwrap_or_else(|e| panic!("use_map: {e}"));
    let board = match kept_door() {
        Some(door) => board.door(move |req| door(req)), // the kept sign-in's door
        None => board,
    };
    let board = match own_crate() {
        Some(name) => board.observing(&[name.as_str()]), // as `Board::observing`
        None => board,
    };
    OPENED.with(|o| *o.borrow_mut() = Some((*board).clone()));
    let trial = std::env::args().next().map(PathBuf::from).and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()));
    let trial = trial.unwrap_or_else(|| "run".to_owned());
    set_run_trial(&board, &trial); // each call from the outside is a trial of its own
    open_for_the_run(&board, &trial); // the trial follows the run
    Map { board, opened: true }
}

/// The Map of the run: drawn again each time it is read, from the passages so far.
pub struct Map {
    board: Board,
    opened: bool,
}

impl Map {
    fn drawn(&self) -> TeamMap {
        self.board.draw()
    }

    /// The Map in Dieidos lines, judged by the Language.
    pub fn lines(&self) -> String {
        self.drawn().lines
    }

    /// What the Map knows, as JSON: fingerprints and tokens, never a value or a name.
    pub fn facts(&self) -> String {
        self.drawn().facts
    }

    /// The Map replayed against the committed one: the three rules, then what is new; its `code()`.
    pub fn simulate(&self) -> Simulation {
        Simulation::replayed(&self.board, &self.drawn())
    }

    /// The Map of some trials only: trial labels, or probed functions' names standing for the trials they ran in, as
    /// `map.anticipate(without=export)` in Python. Would it give the same without this piece? Nothing is written, and nothing is taken out of the code.
    ///
    /// # Panics
    /// With neither `only` nor `without`.
    pub fn anticipate(&self, only: &[&str], without: &[&str]) -> TeamMap {
        assert!(!(only.is_empty() && without.is_empty()), "anticipate: only or without");
        let (said, which) = if only.is_empty() { (without, "without") } else { (only, "only") };
        anticipate_on(&self.board, only, without, &format!("Anticipated before an agent acts, {which} {} (nothing is written)", said.join(", ")))
    }
}

/// The Map of some trials of a Board only, under this title; nothing is written.
pub(crate) fn anticipate_on(board: &Board, only: &[&str], without: &[&str], title: &str) -> TeamMap {
    let passages = board.passages();
    // a trial's label, else a probed function, by its key or its short name, standing for the trials it ran in — the
    // same in the three languages; a label no trial carries selects nothing
    let own = |labels: &[&str]| -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for label in labels {
            if passages.iter().any(|p| p.context.trial.as_deref() == Some(*label)) {
                out.insert((*label).to_owned());
                continue;
            }
            let token = board.idea(label);
            let mut ran: Vec<_> = passages.iter().filter(|p| p.idea == token).collect();
            if ran.is_empty() {
                ran = passages.iter().filter(|p| board.name(&p.idea) == *label).collect();
            }
            if ran.is_empty() {
                out.insert((*label).to_owned());
            }
            out.extend(ran.iter().filter_map(|p| p.context.trial.clone()));
        }
        out
    };
    let selection = Selection { with: (!only.is_empty()).then(|| own(only)), without: own(without) };
    let drawn = board.map_of(&selection);
    let facts = Facts::from_json(&drawn.facts).expect("the Map's own facts");
    let mut map = board.said(&facts, drawn.choices, None, Some(title));
    // with a sign-in kept here, the trials it keeps presented to the engine; the Map redrawn stays here
    let every: Vec<String> = passages.iter().filter_map(|p| p.context.trial.clone()).collect();
    let kept: BTreeSet<String> = every.into_iter()
        .filter(|t| selection.with.as_ref().is_none_or(|w| w.contains(t)) && !selection.without.contains(t)).collect();
    map.engine_said(&anticipated(board, &kept, process_engine()));
    map
}

impl fmt::Display for Map {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.drawn())
    }
}

impl Drop for Map {
    /// The Map `use_map` opened keeps its run, for `risen-learning map anticipate`.
    fn drop(&mut self) {
        if self.opened {
            let _ = self.board.keep_run();
        }
    }
}

/// What the replay finds: the three rules (`duplicate`, `contradiction`, `silo`), then what is new (`new`).
pub struct Simulation {
    pub duplicate: Vec<Choice>,
    pub contradiction: Vec<Choice>,
    pub silo: Vec<Choice>,
    pub new: Vec<Choice>,
    /// What of the code could not be read, when the Map expects it.
    pub unread: Vec<String>,
    /// Trials ran under the probes: without, two results compared and a changed one are not checked.
    pub trials: bool,
    /// A silo is what no door reaches: without a door, nothing was checked.
    doors: bool,
    /// What the agent corrected since the last simulation, in plain words.
    pub corrected: Vec<String>,
    accepted: Vec<String>,
    /// Silos the engine proved: nothing of the graph reaches them.
    pub proven: Vec<Choice>,
    /// Silos a walked call reaches: the Map's « never reached » was wrong.
    pub not_silo: Vec<Choice>,
    /// Why no proof was asked, when none was.
    pub proof: Option<String>,
    team: String,
    places: Vec<(String, String)>,
    facts: String,
    /// The proof asked by hand (`prove`): only then may it change the code.
    asked: bool,
    /// What the engine said of the trials, in the names known here.
    engine_said: Vec<String>,
}

impl Simulation {
    /// The Map of a Board replayed, with what the engine of the sign-in kept on this machine said of it.
    pub(crate) fn replayed(board: &Board, drawn: &TeamMap) -> Simulation {
        let mut simulation = Simulation::of(board, drawn);
        engine_reads(&mut simulation, board, process_engine());
        simulation
    }

    fn of(board: &Board, drawn: &TeamMap) -> Simulation {
        let of = |word: &str| drawn.choices.iter().filter(|c| c.replay.as_deref() == Some(word)).cloned().collect::<Vec<_>>();
        let places = drawn.choices.iter().filter_map(|c| {
            let first = c.subject.first()?;
            Some((first.clone(), board.code_key(first)?))
        }).collect();
        let trials = Facts::from_json(&drawn.facts).is_ok_and(|f| !f.ideas.is_empty());
        let (duplicate, contradiction, silo) = (of("duplicate"), of("contradiction"), of("silo"));
        let unread = board.code_unread();
        let found: Vec<&Choice> = duplicate.iter().chain(&contradiction).chain(&silo).collect();
        let mut accepted = Vec::new();
        let corrected = if unread.is_empty() { corrected(board, &found, trials, &mut accepted) } else { Vec::new() };
        Simulation {
            duplicate,
            contradiction,
            silo,
            new: drawn.choices.iter().filter(|c| c.replay.is_none()).cloned().collect(),
            unread,
            trials,
            doors: Facts::from_json(&drawn.facts).is_ok_and(|f| f.code.is_some_and(|c| !c.doors.is_empty())),
            corrected,
            accepted,
            proven: Vec::new(),
            not_silo: Vec::new(),
            proof: None,
            team: board.team().to_owned(),
            places,
            facts: drawn.facts.clone(),
            asked: false,
            engine_said: Vec::new(),
        }
    }

    /// The silos presented to the engine (`prove_silos`): each proven, still to look at, or not a silo.
    ///
    /// # Errors
    /// `NOT_HELD` off the developer's own space; `OUT_REFUSED` for an answer to another request; the door's own.
    pub fn prove(&mut self, client: &crate::Client) -> Result<&mut Self, crate::Error> {
        let silos: Vec<Silo> = self.silo.iter().map(|c| (c.id.clone(), c.nature.clone(), c.subject.first().cloned().unwrap_or_default())).collect();
        let found = prove_silos(client.context_id(), |req| client.request(req, None), &self.facts, &silos)?;
        self.proved(found);
        self.asked = true;
        Ok(self)
    }

    fn proved(&mut self, found: Proof) {
        let silo = std::mem::take(&mut self.silo);
        for c in silo {
            if found.proven.contains(&c.id) {
                self.proven.push(c);
            } else if found.not_silo.contains(&c.id) {
                self.not_silo.push(c);
            } else {
                self.silo.push(c);
            }
        }
        self.proof = found.unasked;
    }

    /// 0, everything holds; 1, a rule is broken, the agent corrects it alone; 2, a Choice waits for a person; 3, the
    /// code could not be read, so nothing is said. A silo not proven closes nothing.
    pub fn code(&self) -> i32 {
        if !self.unread.is_empty() {
            3
        } else if !self.duplicate.is_empty() || !self.contradiction.is_empty() || (!self.proven.is_empty() && self.asked) {
            // a proven silo, the agent takes it out alone (160) — when the proof was asked by hand: the engine asked on
            // its own never changes what the code means, and never fails a green run
            1
        } else if !self.new.is_empty() {
            2
        } else {
            0
        }
    }

    /// The replay, line by line: each rule, then what is new, each finding with where it lies.
    pub fn lines(&self) -> Vec<String> {
        let said = |c: &Choice| {
            let at = c.subject.first().and_then(|t| self.places.iter().find(|(k, _)| k == t)).map(|(_, key)| format!("\n        at {key}"));
            format!("    - {c}{}", at.unwrap_or_default())
        };
        let mut out = Vec::new();
        if !self.unread.is_empty() {
            out.push(format!("  Not replayed: the code of {} was not read; index it, then replay.", self.unread.join(", ")));
        }
        for (word, found) in THREE.iter().zip([&self.duplicate, &self.contradiction, &self.silo]) {
            if *word == "silo" && !self.proven.is_empty() {
                out.push(format!("  silo: {} proven by the engine, to take out", self.proven.len()));
                out.extend(self.proven.iter().map(said));
            }
            if *word == "silo" && !self.not_silo.is_empty() {
                out.push(format!("  not a silo: {}, a walked call reaches it (the Map said never reached)", self.not_silo.len()));
                out.extend(self.not_silo.iter().map(said));
            }
            if *word == "silo" && found.is_empty() && !(self.proven.is_empty() && self.not_silo.is_empty()) {
                continue;
            }
            out.push(if !found.is_empty() && *word == "silo" {
                let why = self.proof.as_ref().map(|p| format!(" ({p})")).unwrap_or_default();
                format!("  silo: {} to look at, not proven: nothing is taken out{why}", found.len())
            } else if !found.is_empty() {
                format!("  {word}: {}, to correct", found.len())
            } else if *word != "silo" && !self.trials {
                format!("  {word}: not checked. It takes trials run under the probes; the code alone does not say it.")
            } else if *word == "silo" && !self.doors {
                // without a door, nothing was checked: never « none »
                "  silo: not checked. It takes a door, named in .risen-learning/doors or accepted with map --accept.".to_string()
            } else {
                format!("  {word}: none{}", if self.trials { "" } else { ", in what the code says of itself" })
            });
            out.extend(found.iter().map(said));
        }
        if !self.accepted.is_empty() {
            out.push(format!("  Accepted in the Map: {}", self.accepted.len()));
            out.extend(self.accepted.iter().map(|said| format!("    - {said}")));
        }
        if !self.corrected.is_empty() {
            out.push(format!("  Corrected since the last simulation: {}", self.corrected.len()));
            out.extend(self.corrected.iter().map(|said| format!("    - {said}")));
        }
        out.extend(self.engine_said.iter().cloned()); // the engine (271): to look at, never a rule
        out.push(if self.new.is_empty() { "  Nothing new to decide.".to_owned() } else { format!("  New, to decide: {}", self.new.len()) });
        out.extend(self.new.iter().map(said));
        out
    }
}

/// What the agent corrected since the last simulation: a finding of the rules then, gone now. A
/// duplicate or a contradiction is said gone only when trials ran (without them, it was not checked, and stays kept).
/// The findings are kept in `.risen-learning/findings.json`, on this machine: ids, natures and tokens, never a name.
fn corrected(board: &Board, found: &[&Choice], trials: bool, accepted: &mut Vec<String>) -> Vec<String> {
    crate::ideas::alone(board.dir(), || correct(board, found, trials, accepted))
}

fn correct(board: &Board, found: &[&Choice], trials: bool, accepted: &mut Vec<String>) -> Vec<String> {
    let dir = board.dir();
    let path = dir.join(FINDINGS);
    let before: Vec<serde_json::Value> =
        crate::ideas::read_file(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let now: BTreeSet<&str> = found.iter().map(|c| c.id.as_str()).collect();
    // an Idea taken out of the code, or not run this time, has no name here
    let named = |token: &str| {
        let name = board.name(token);
        if name == token { "an Idea no longer run".to_owned() } else { name }
    };
    let (mut gone, mut kept) = (Vec::new(), Vec::new());
    for f in before {
        if f["id"].as_str().is_some_and(|id| now.contains(id)) {
            continue;
        }
        if f["replay"].as_str() != Some("silo") && !trials {
            kept.push(f); // not checked this time
            continue;
        }
        let subject: Vec<String> = f["subject"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(str::to_owned)).collect();
        let nature = f["nature"].as_str().unwrap_or("");
        let needs = match nature { "bypassed_door" => 3, "duplicate" | "first_flow" | "first_caller" => 2, _ => 1 };
        let target = if f["accepted"] == true { &mut *accepted } else { &mut gone };
        target.push(if subject.len() >= needs { nature_says(nature, &subject, None, 0, &named) } else { nature.to_owned() });
    }
    if dir.is_dir() && ignore_local(dir).is_ok() {
        kept.extend(found.iter().map(|c| serde_json::json!({"id": c.id, "nature": c.nature, "replay": c.replay, "subject": c.subject})));
        let _ = crate::ideas::put(&path, serde_json::to_string_pretty(&kept).unwrap_or_default() + "\n");
    }
    gone
}

impl fmt::Display for Simulation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Simulation of {}: what changed since the committed Map\n{}", self.team, self.lines().join("\n"))
    }
}

// ------------------------------------------------------------------------------------- the engine proves the silos

/// The engine's bounds on one graph (`graph.rs`, `personal_graph.py`;), and its verdicts per request.
pub use risen_learning_core::presentation::{NODES, EDGES, VERDICTS};
use risen_learning_core::presentation::{self, Games};

/// A silo as it is presented: its Choice's id, its nature, and the token of the function it heads.
pub type Silo = (String, String, String);

/// What the engine said of the silos, by their Choices' ids.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Proof {
    pub proven: Vec<String>,
    pub to_look_at: Vec<String>,
    pub not_silo: Vec<String>,
    /// Why nothing was presented, when nothing was.
    pub unasked: Option<String>,
}

/// Prepare at most one graph request. The numbering stays here.
pub fn silo_requests(facts: &str, unreached: &[String]) -> Result<Vec<(serde_json::Value, Vec<String>)>, crate::Error> {
    presentation::silo_requests(facts, unreached).map_err(|code| crate::err(code, "could not prepare the graph"))
}

/// The silos the Map says never reached, presented to the engine, on the developer's own space, by
/// `request` (a door's). A silo of another nature (a pruning), or one the engine gave no word for, stays to look at:
/// nothing is taken out without a proof.
///
/// # Errors
/// `NOT_HELD` off the developer's own space; `OUT_REFUSED` for an answer to another request; `request`'s own.
pub fn prove_silos(
    context: Option<&str>,
    mut request: impl FnMut(serde_json::Value) -> Result<serde_json::Value, crate::Error>,
    facts: &str,
    silos: &[Silo],
) -> Result<Proof, crate::Error> {
    let mut out = Proof { to_look_at: silos.iter().map(|s| s.0.clone()).collect(), ..Proof::default() };
    let head: BTreeMap<&String, &String> =
        silos.iter().filter(|(_, nature, token)| nature == "never_reached" && !token.is_empty()).map(|(id, _, token)| (token, id)).collect();
    if head.is_empty() {
        return Ok(out);
    }
    if context != Some("personal") {
        return Err(crate::err("NOT_HELD", "a call graph is presented by its own developer, on their own space"));
    }
    let tokens: Vec<String> = head.keys().map(|t| (*t).clone()).collect();
    let prepared = silo_requests(facts, &tokens)?.pop();
    let (req, order) = prepared.unwrap_or_default();
    let got = if req.is_null() { serde_json::Value::Null } else { request(req.clone())? };
    let pairs: Vec<_> = head.into_iter().map(|(token,id)| (token.clone(),id.clone())).collect();
    let mut reply = presentation::graph_reply(&req, &order, &got, &pairs, out.to_look_at)
        .ok_or_else(|| crate::err("OUT_REFUSED", "the engine's answer is not the one asked for"))?;
    out.proven = serde_json::from_value(reply["proven"].take()).unwrap_or_default();
    out.not_silo = serde_json::from_value(reply["not_silo"].take()).unwrap_or_default();
    out.to_look_at = serde_json::from_value(reply["to_look_at"].take()).unwrap_or_default();
    out.unasked = reply["unasked"].as_str().map(str::to_owned);
    Ok(out)
}

// ----------------------------------------------------------- the engine, asked on its own (;)

/// A request to the engine, on the developer's own space: the kept sign-in's Client, or a suite's stand-in.
pub(crate) type Engine = std::sync::Arc<dyn Fn(serde_json::Value) -> Result<serde_json::Value, String> + Send + Sync>;

/// How long a simulation or an anticipation waits for the engine, everything included (the sign-in found, the graph,
/// the games), in milliseconds: past it, the local Map is what is said, as without a network.
pub(crate) static ENGINE_WAIT_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(8000);
/// The kept sign-in's engine, looked for once per process: `None` not yet, `Some(None)` none.
static ENGINE: std::sync::Mutex<Option<Option<Engine>>> = std::sync::Mutex::new(None);

/// The engine of the sign-in kept on this machine, or none: read here alone, never a sign-in asked. Its Client is made
/// at the first request, once for the process; a logout is not tried again.
fn process_engine() -> Option<Engine> {
    let endpoint = crate::door(None).ok()?;
    if !crate::sign_in_here(&endpoint) {
        return None;
    }
    let mut engine = ENGINE.lock().unwrap_or_else(|p| p.into_inner());
    engine
        .get_or_insert_with(|| {
            let kept: std::sync::Mutex<Option<Option<crate::Client>>> = std::sync::Mutex::new(None);
            Some(std::sync::Arc::new(move |req: serde_json::Value| {
                crate::within_due(std::time::Duration::MAX).map_err(|_| String::new())?; // past the wait: nothing
                let mut kept = kept.lock().unwrap_or_else(|p| p.into_inner());
                let client = kept.get_or_insert_with(|| crate::Client::kept(None).ok().flatten());
                let made = client.as_ref().ok_or_else(String::new)?;
                let out = made.request(req, None).map_err(|_| String::new());
                if !made.signed_in() {
                    *client = None; // a logout: not tried again
                }
                out
            }) as Engine)
        })
        .clone()
}

fn trial_games(board: &Board, labels: Option<&BTreeSet<String>>) -> (Option<Games>, Option<String>) {
    if board.unknown_verdicts(labels) {
        return (None, Some("Trial verdicts unknown. Run the tests again before asking for advice.".to_owned()));
    }
    let passages = board.passages();
    let mut verdicts = BTreeMap::new();
    let rows: Vec<_> = passages.iter().filter_map(|p| {
        let t = p.context.trial.as_ref().filter(|t| labels.is_none_or(|l| l.contains(*t)))?;
        verdicts.entry(t.clone()).or_insert_with(|| board.won(t, &passages));
        Some((t.clone(), p.idea.clone(), p.output_shape.clone().unwrap_or_default()))
    }).collect();
    presentation::trial_games(&rows, &verdicts)
}

fn games_said(board: &Board, got: &serde_json::Value, games: &Games) -> Vec<String> {
    let names: Vec<_> = games.by_number.iter().map(|t| board.name(t)).collect();
    let data = serde_json::json!([got, games.by_ref, names, games.request]);
    presentation::reply("game", &data.to_string())
        .and_then(|result| serde_json::from_str(&result).ok())
        .unwrap_or_default()
}

/// What came back from the engine in time.
enum Answer {
    Graph(Proof),
    Game(serde_json::Value),
}

/// `work` in a thread of its own, its answers waited for `ENGINE_WAIT_MS` in all; whatever it fails on is kept there:
/// its text is never said.
fn within(work: impl FnOnce(&std::sync::mpsc::Sender<Answer>) + Send + 'static) -> Vec<Answer> {
    let (tx, rx) = std::sync::mpsc::channel();
    let wait = std::time::Duration::from_millis(ENGINE_WAIT_MS.load(std::sync::atomic::Ordering::Relaxed));
    let until = std::time::Instant::now() + wait;
    std::thread::spawn(move || {
        crate::DUE.with(|due| due.set(Some(until))); // one deadline, read by every request of the work
        work(&tx)
    });
    let mut out = Vec::new();
    while let Some(left) = until.checked_duration_since(std::time::Instant::now()) {
        match rx.recv_timeout(left) {
            Ok(a) => out.push(a),
            Err(_) => break, // the wait is over, or nothing more will come
        }
    }
    out
}

/// with a sign-in kept on this machine, the silos presented to the engine (`graph`) and the trials as
/// games (`game`), at most one request of each, within `ENGINE_WAIT_MS`. Without one, nothing is asked; an engine that
/// does not answer in time, or refuses, is Silence: the local Map is what is said.
fn engine_reads(simulation: &mut Simulation, board: &Board, engine: Option<Engine>) {
    let Some(engine) = engine else { return };
    if !simulation.unread.is_empty() {
        return;
    }
    let (games, why) = trial_games(board, None);
    simulation.engine_said.extend(why.map(|w| format!("  {w}")));
    let silos: Vec<Silo> = simulation.silo.iter().filter(|c| c.nature == "never_reached" && !c.subject.is_empty())
        .map(|c| (c.id.clone(), c.nature.clone(), c.subject[0].clone())).collect();
    let facts = simulation.facts.clone();
    let request = games.as_ref().map(|g| g.request.clone());
    let answers = within(move |tx| {
        let on_time = || crate::within_due(std::time::Duration::MAX).is_ok();
        if !silos.is_empty() && on_time() {
            let asked = |req| engine(req).map_err(|_| crate::err("ENGINE", ""));
            if let Ok(proof) = prove_silos(Some("personal"), asked, &facts, &silos) {
                let _ = tx.send(Answer::Graph(proof));
            }
        }
        // a slow graph: past the wait, no game request starts, even after Silence was said
        if let Some(Ok(got)) = request.filter(|_| on_time()).map(|r| engine(r)) {
            let _ = tx.send(Answer::Game(got));
        }
    });
    for answer in answers {
        match answer {
            Answer::Graph(proof) => simulation.proved(proof),
            Answer::Game(got) => {
                if let Some(g) = &games {
                    simulation.engine_said.extend(games_said(board, &got, g));
                }
            }
        }
    }
}

/// `map.anticipate(…)`: the trials it keeps presented to the engine as games, within `ENGINE_WAIT_MS`, with a sign-in kept
/// on this machine. The Map redrawn never leaves.
fn anticipated(board: &Board, kept: &BTreeSet<String>, engine: Option<Engine>) -> Vec<String> {
    let Some(engine) = engine else { return Vec::new() };
    let (games, why) = trial_games(board, Some(kept));
    let mut out: Vec<String> = why.map(|w| format!("  {w}")).into_iter().collect();
    let Some(games) = games else { return out };
    let request = games.request.clone();
    for answer in within(move |tx| {
        if crate::within_due(std::time::Duration::MAX).is_err() {
            return;
        }
        if let Ok(got) = engine(request) {
            let _ = tx.send(Answer::Game(got));
        }
    }) {
        if let Answer::Game(got) = answer {
            out.extend(games_said(board, &got, &games));
        }
    }
    out
}

#[cfg(test)]
mod kept_door {
    //!: with a sign-in kept on this machine, `use_map` opens its Board at that door; the
    //! door is asked only when the run needs it, never a sign-in; with none kept, no door, as before. Each run is a
    //! thread of its own (the run `use_map()` opens is the thread's), in a folder of its own.
    use std::sync::{Arc, Mutex};

    use serde_json::{json, Value};

    use super::{use_map_at, KeptDoor};
    use crate::{use_choice, use_idea, ChoiceRefused};

    fn refund(amount: i64) -> Result<i64, ChoiceRefused> {
        if amount > 400 {
            use_choice("refund above the limit: who approves?")?;
        }
        Ok(amount)
    }

    fn run(root: &std::path::Path, door: Option<KeptDoor>, amount: i64) -> Result<i64, ChoiceRefused> {
        let root = root.to_path_buf();
        std::thread::spawn(move || {
            let _map = use_map_at(root, move || door);
            use_idea(refund).impact(amount)
        })
        .join()
        .unwrap()
    }

    #[test]
    fn use_map_opens_at_the_kept_sign_in_s_door() {
        let dir = std::env::temp_dir().join(format!("rl-kept-door-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let asked: Arc<Mutex<Vec<Value>>> = Arc::default();
        let seen = asked.clone();
        let no: KeptDoor = Arc::new(move |req: &Value| {
            seen.lock().unwrap().push(req.clone());
            Ok(json!({"ideas": {"6": {"open": false}}})) // the door says « no » at every point
        });

        assert_eq!(run(&dir, Some(no.clone()), 10), Ok(10));
        assert!(asked.lock().unwrap().is_empty(), "nothing asked of the door: nothing sent");
        assert_eq!(run(&dir, Some(no.clone()), 480), Ok(480), "no precedent known yet: the hand is raised, the code goes on");
        assert!(asked.lock().unwrap().is_empty());
        assert!(run(&dir, Some(no), 480).is_err(), "its point is in the outbox now: read at the kept sign-in's door, a « no »");
        let reads = asked.lock().unwrap().clone();
        assert_eq!(reads.len(), 1, "{reads:?}");
        assert_eq!(reads[0]["type"], "read");
        assert_eq!(reads[0].as_object().unwrap().keys().collect::<Vec<_>>(), ["point", "type"]);

        let gone: KeptDoor = Arc::new(|_: &Value| Err("NO_KEPT_SIGN_IN".to_owned()));
        assert_eq!(run(&dir, Some(gone), 480), Ok(480), "kept, then refused or gone: Silence, never a sign-in");
        assert_eq!(run(&dir, None, 480), Ok(480), "no sign-in kept: no door, as before");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod engine_asked {
    //! the trials as games, presented to the engine by `simulate` and
    //! `anticipate()` when a sign-in is kept here. The engine is a stand-in that checks each game request as the door
    //! does (`personal_game.checked`); never the network, never the real secure store.
    use std::collections::BTreeSet;
    use std::sync::{Arc, Mutex};

    use serde_json::{json, Value};

    use super::{anticipated, engine_reads, trial_games, within, Engine, Simulation, ENGINE_WAIT_MS};
    use crate::ideas::Board;
    use crate::use_idea;

    fn double(n: u32) -> u32 {
        n * 2
    }

    fn board(name: &str, trials: usize, broken: Option<usize>) -> Board {
        let dir = std::env::temp_dir().join(format!("rl-engine-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let board = Board::open("shop-team", &dir, None, None, None).unwrap();
        board.run(|| {
            for n in 0..trials {
                let label = format!("trial {n}");
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    board.trial(&label, || {
                        for _ in 0..3 {
                            let _: u32 = use_idea(double).impact(n as u32);
                        }
                        assert!(broken != Some(n), "broken");
                    })
                }));
            }
        });
        board
    }

    /// The door's game lane: each request on its closed list; the engine's analogue (a kept game) and one proposal.
    fn engine(asked: &Arc<Mutex<Vec<Value>>>, wait: u64, refuse: bool) -> Engine {
        let asked = asked.clone();
        Arc::new(move |req: Value| {
            std::thread::sleep(std::time::Duration::from_millis(wait));
            if refuse {
                return Err("SECRET-TEXT of the engine's refusal".to_owned());
            }
            let keys: BTreeSet<&str> = req.as_object().unwrap().keys().map(String::as_str).collect();
            assert_eq!(keys, BTreeSet::from(["context", "games", "moves", "present", "type"]));
            let (moves, games) = (req["moves"].as_u64().unwrap(), req["games"].as_array().unwrap());
            assert!((1..=256).contains(&moves) && (1..=32).contains(&games.len()));
            let refs: Vec<&str> = games.iter().map(|g| g["ref"].as_str().unwrap()).collect();
            assert!(refs.contains(&req["present"].as_str().unwrap()) && refs.iter().collect::<BTreeSet<_>>().len() == refs.len());
            for s in games.iter().flat_map(|g| g["steps"].as_array().unwrap()) {
                assert_eq!(s.as_object().unwrap().keys().map(String::as_str).collect::<BTreeSet<_>>(), BTreeSet::from(["moves", "shape", "won"]));
                assert!(s["moves"].as_array().unwrap().iter().all(|m| m.as_u64().unwrap() < moves));
                assert!(s["shape"].as_array().unwrap().len() == 10 && s["won"].is_boolean());
            }
            asked.lock().unwrap().push(req.clone());
            let other = refs.iter().find(|r| **r != req["present"].as_str().unwrap()).copied().unwrap_or(refs[0]);
            let trial = games.iter().find(|g| g["ref"] == other).unwrap();
            let win = trial["steps"].as_array().unwrap().iter().skip(2).position(|s| s["won"] == true);
            let mut answer = json!({"word":"analogue","game":other,"at":2,"won":win.is_some()});
            if let Some(i) = win { answer["in"] = json!(i + 1); }
            Ok(json!({"anticipation": answer,
                      "simulation": {"episodes": 1, "lesson": 1, "proposals": [{"moves": [0], "seen": false, "won": false}]}}))
        })
    }

    fn simulated(board: &Board, engine: Option<Engine>) -> Simulation {
        let mut simulation = Simulation::of(board, &board.draw());
        engine_reads(&mut simulation, board, engine);
        simulation
    }

    #[test]
    fn the_trials_go_as_games_and_the_code_does_not_move() {
        let board = board("games", 3, Some(1));
        let asked = Arc::default();
        let simulation = simulated(&board, Some(engine(&asked, 0, false)));
        let said = simulation.lines().join("\n");
        let asked = asked.lock().unwrap();
        assert_eq!(asked.len(), 1, "one game request");
        let games = asked[0]["games"].as_array().unwrap();
        assert_eq!(games.len(), 3);
        let mut last: Vec<bool> = games.iter().map(|g| g["steps"].as_array().unwrap().last().unwrap()["won"].as_bool().unwrap()).collect();
        last.sort_unstable();
        assert_eq!(last, [false, true, true], "B1: the broken trial is lost, on its last step");
        assert!(said.contains("The last trial looks like") && said.contains("The engine proposes 1 trial(s)") && said.contains("plays none"), "{said}");
        assert!(!asked[0].to_string().contains("trial") && !asked[0].to_string().contains("double"), "only numbers cross");
        assert_eq!(simulation.code(), simulated(&board, None).code(), "G4: the engine asked on its own never changes the code");
    }

    #[test]
    fn refs_and_order_drawn_anew() {
        let board = board("drawn", 3, Some(1));
        let refs = |g: &Value| g["games"].as_array().unwrap().iter().map(|x| x["ref"].as_str().unwrap().to_owned()).collect::<BTreeSet<_>>();
        let (a, _) = trial_games(&board, None);
        let (b, _) = trial_games(&board, None);
        assert!(refs(&a.unwrap().request).is_disjoint(&refs(&b.unwrap().request)), "B1: refs drawn anew");
        let orders: BTreeSet<Vec<bool>> = (0..12).map(|_| {
            let (g, _) = trial_games(&board, None);
            g.unwrap().request["games"].as_array().unwrap().iter()
                .map(|x| x["steps"].as_array().unwrap().last().unwrap()["won"].as_bool().unwrap()).collect()
        }).collect();
        assert!(orders.len() > 1, "B1: the games' order is drawn");
    }

    #[test]
    fn beyond_the_bounds_nothing_is_sent_and_it_is_said() {
        let board = board("bounds", 33, None);
        let asked = Arc::default();
        let said = simulated(&board, Some(engine(&asked, 0, false))).lines().join("\n");
        assert!(asked.lock().unwrap().is_empty(), "B3: nothing sent");
        assert!(said.contains("The engine was not asked: 33 trials, ") && said.contains("at most 32 trials and 256 steps"), "{said}");
    }

    #[test]
    fn silence_within_the_wait_and_a_refusal_never_said() {
        let board = board("silence", 2, None);
        let refused = simulated(&board, Some(engine(&Arc::default(), 0, true))).lines().join("\n");
        assert!(!refused.contains("SECRET-TEXT") && !refused.contains("the engine"), "G2: Silence");
        ENGINE_WAIT_MS.store(200, std::sync::atomic::Ordering::Relaxed);
        let start = std::time::Instant::now();
        let late = simulated(&board, Some(engine(&Arc::default(), 3000, false)));
        ENGINE_WAIT_MS.store(8000, std::sync::atomic::Ordering::Relaxed);
        assert!(start.elapsed() < std::time::Duration::from_secs(2), "G2: never past the wait");
        assert!(!late.lines().join("\n").contains("the engine"));
    }

    #[test]
    fn past_the_wait_no_request_starts() {
        // the work goes on in its thread after Silence; a request past the deadline never starts there
        let started = Arc::new(Mutex::new(Vec::<&str>::new()));
        let seen = started.clone();
        ENGINE_WAIT_MS.store(200, std::sync::atomic::Ordering::Relaxed);
        let answers = within(move |_| {
            std::thread::sleep(std::time::Duration::from_millis(600)); // a slow graph
            if crate::within_due(std::time::Duration::MAX).is_ok() {
                seen.lock().unwrap().push("game");
            }
        });
        ENGINE_WAIT_MS.store(8000, std::sync::atomic::Ordering::Relaxed);
        std::thread::sleep(std::time::Duration::from_millis(1000));
        assert!(answers.is_empty() && started.lock().unwrap().is_empty(), "no game request past the wait");
        // and on the wire: past the deadline, neither the door nor a renewal is reached
        crate::DUE.with(|due| due.set(Some(std::time::Instant::now())));
        let door = crate::Client::new(None, Some("https://door.test")).post(json!({})).unwrap_err();
        let tokens = crate::oauth::Tokens { access: String::new(), refresh: Some("rt".into()), client_id: "c".into(),
            token_endpoint: "https://door.test/token".into(), resource: None };
        let renewal = crate::oauth::renewed(&tokens).unwrap_err();
        crate::DUE.with(|due| due.set(None));
        assert!(door.message.contains("past the engine's wait") && renewal.message.contains("past the engine's wait"));
        assert_eq!(crate::within_due(std::time::Duration::from_secs(5)).unwrap(), std::time::Duration::from_secs(5), "unset: nothing changes");
    }

    #[test]
    fn the_verdicts_kept_here_are_a_rank_and_a_bit() {
        let board = board("verdicts", 3, Some(1));
        board.keep_run().unwrap();
        let text = std::fs::read_to_string(board.dir().join("verdicts.json")).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), json!([[1, true], [2, false], [3, true]]), "B2");
        assert!(!text.contains("trial") && !text.contains("broken"));
        assert!(std::fs::read_to_string(board.dir().join(".gitignore")).unwrap().contains("verdicts.json"));
    }

    #[test]
    fn anticipate_asks_the_engine_of_the_trials_it_keeps() {
        let board = board("anticipate", 3, None);
        let asked = Arc::default();
        let kept: BTreeSet<String> = ["trial 0", "trial 2"].map(str::to_owned).into();
        let said = anticipated(&board, &kept, Some(engine(&asked, 0, false)));
        let asked = asked.lock().unwrap();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0]["games"].as_array().unwrap().len(), 2, "C: the trials it keeps, and those alone");
        assert!(said.iter().any(|l| l.contains("The last trial looks like")));
    }
}
