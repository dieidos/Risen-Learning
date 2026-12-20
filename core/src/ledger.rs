//! The ledger of passages: what the probes keep, on the developer's machine.
//!
//! A *passage* is one call of a probed function (an Idea). It keeps the fingerprint of what went in, the fingerprint of
//! what came out, their shapes, and how the call ended. Never a value, never a name: an Idea is known here by an opaque
//! token, taken from its key under the repository's salt.
//!
//! A passage is not an act of the engine and seals nothing: it stays with the developer.
//!
//! The language's runtime owns what only it can know: which passage is the caller of the one that starts (its own
//! stack of calls, per thread or per task). It hands that over as `parent`.
//!
//! A probed function may make a *sign* from the inside: it asks to be run again. It never runs itself again: the
//! outside does, with the same input, and that second passage says which one it runs again (`again`). In it, the
//! function finds what its first passage returned. This is the wrapping of the first prototypes (`mean(goal)` then,
//! `use_idea(goal)` now, whose `goal` receives a `result` handle), kept here as two facts on a passage: `signalled`, and `again`.

use std::collections::{BTreeMap, BTreeSet};

use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;

use crate::code::{Code, Source};
use crate::fingerprint::{fingerprint, Salt};
use crate::tree::{shape, Refused, Tree};

/// How a passage ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Entered, not left yet.
    Pending,
    /// The function returned.
    Done,
    /// The function raised; what it raised is kept as the output, then raised again as it was.
    Failed,
    /// The call was abandoned before it ended (a cancelled task).
    Cancelled,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Pending => "pending",
            State::Done => "done",
            State::Failed => "failed",
            State::Cancelled => "cancelled",
        }
    }

    pub fn from_name(name: &str) -> Option<State> {
        Some(match name {
            "done" => State::Done,
            "failed" => State::Failed,
            "cancelled" => State::Cancelled,
            _ => return None,
        })
    }
}

/// Where a passage happened: all of it declared by the caller, none of it attested here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Context {
    /// Who triggered it, as a code (never a name).
    pub who: Option<String>,
    /// What triggered it: a `developer`, an `agent` or a `user` of the application. Declared, not attested.
    pub by: Option<String>,
    /// The trial it belongs to (a test, a run).
    pub trial: Option<String>,
    /// The revision of the code.
    pub revision: Option<String>,
    /// The change under review (a merge request).
    pub change: Option<String>,
    /// The passage that was running when this one started: its caller among the probes.
    pub parent: Option<u64>,
    /// The passage this one runs again, from the outside, after its sign.
    pub again: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    /// Its number in the ledger, from 1, in the order of entry.
    pub id: u64,
    /// The Idea's opaque token.
    pub idea: String,
    /// Its rank among the passages of that Idea, from 1.
    pub rank: u64,
    pub input: String,
    pub input_shape: String,
    /// The fingerprint of each argument, when the input is a sequence: what the thread follows.
    pub args: Vec<String>,
    pub output: Option<String>,
    pub output_shape: Option<String>,
    pub state: State,
    /// The function made the sign from the inside: it asked to be run again.
    pub signalled: bool,
    /// The functions without a probe this passage reached, while it was the innermost probe running (their tokens).
    pub reached: BTreeSet<String>,
    /// The calls observed under it, caller → callee, as tokens: what it calls, down to the end. The
    /// caller of the first level is this passage's own Idea. Each edge was run, not deduced.
    pub edges: BTreeSet<(String, String)>,
    /// The real call stack above it when it started, as tokens: its caller first, up to the entry of the program
    ///. Empty when the language could not read it (« non relevé »).
    pub upstream: Vec<String>,
    /// What the call left to say (`MARKS`), each about a token: a hand raised from the inside (and, in,
    /// an effect or a request to run it).
    pub marks: BTreeSet<(&'static str, String)>,
    pub context: Context,
}

/// What a passage can be marked with, which a Choice of the same nature then asks about: the raised hand of
/// `use_choice("…")`, and 's marks.
pub const MARKS: [&str; 1] = ["raised_hand"];

/// The passages of one run, in the order they were entered.
pub struct Ledger {
    salt: Salt,
    passages: Vec<Passage>,
    ranks: BTreeMap<String, u64>,
    /// What the code says of itself, when its index was read.
    code: Code,
}

impl Ledger {
    pub fn new(salt: Salt) -> Ledger {
        Ledger { salt, passages: Vec::new(), ranks: BTreeMap::new(), code: Code::default() }
    }

    /// A ledger written by `to_json`, read back: the trials of the last run, which `risen-learning map anticipate`
    /// compares without running anything. The salt must be the one it was written under.
    pub fn from_json(salt: Salt, text: &str) -> Result<Ledger, Refused> {
        let rows: Vec<Value> = serde_json::from_str(text).map_err(|_| Refused::ContextMalformed)?;
        let mut ledger = Ledger::new(salt);
        for (i, row) in rows.iter().enumerate() {
            let passage = Passage::from_value(row).ok_or(Refused::ContextMalformed)?;
            if passage.id != i as u64 + 1 {
                return Err(Refused::ContextMalformed);
            }
            let rank = ledger.ranks.entry(passage.idea.clone()).or_insert(0);
            *rank = (*rank).max(passage.rank);
            // where the Idea lies in the code, kept with its passages, a token
            if let Some(place) = row.get("place").and_then(Value::as_str) {
                ledger.code.place(passage.idea.clone(), place.to_owned());
            }
            ledger.passages.push(passage);
        }
        Ok(ledger)
    }

    /// The opaque token of an Idea, from its key (whatever names the probed function in its language). The key itself
    /// is not kept.
    pub fn idea(&self, key: &str) -> String {
        let mut mac = Hmac::<Sha256>::new_from_slice(self.salt.bytes()).expect("HMAC takes a key of any length");
        mac.update(b"rl-idea-v1\0");
        mac.update(key.as_bytes());
        mac.finalize().into_bytes()[..8].iter().map(|b| format!("{b:02x}")).collect()
    }

    /// A call starts: the passage is pending. Returns its id.
    pub fn enter(&mut self, key: &str, input: &Tree, context: Context) -> Result<u64, Refused> {
        for named in [context.parent, context.again].into_iter().flatten() {
            if named == 0 || named > self.passages.len() as u64 {
                return Err(Refused::PassageUnknown);
            }
        }
        let idea = self.idea(key);
        if let Some(first) = context.again {
            let first = &self.passages[first as usize - 1];
            // only what made the sign and has ended is run again, by the same Idea, and once
            if first.idea != idea || !first.signalled || first.state == State::Pending {
                return Err(Refused::PassageState);
            }
            if self.passages.iter().any(|p| p.context.again == context.again) {
                return Err(Refused::PassageState);
            }
        }
        let rank = self.ranks.entry(idea.clone()).or_insert(0);
        *rank += 1;
        let id = self.passages.len() as u64 + 1;
        self.passages.push(Passage {
            id,
            idea,
            rank: *rank,
            input: fingerprint(&self.salt, input),
            input_shape: shape(input),
            args: match input {
                Tree::List(items) => items.iter().map(|item| fingerprint(&self.salt, item)).collect(),
                _ => Vec::new(),
            },
            output: None,
            output_shape: None,
            state: State::Pending,
            signalled: false,
            reached: BTreeSet::new(),
            edges: BTreeSet::new(),
            upstream: Vec::new(),
            marks: BTreeSet::new(),
            context,
        });
        Ok(id)
    }

    /// A call ends. `output` is what it returned, or what it raised; none for a cancelled call.
    pub fn leave(&mut self, id: u64, state: State, output: Option<&Tree>) -> Result<(), Refused> {
        if state == State::Pending {
            return Err(Refused::PassageState);
        }
        let salt = self.salt.clone();
        let passage = id.checked_sub(1).and_then(|i| self.passages.get_mut(i as usize)).ok_or(Refused::PassageUnknown)?;
        if passage.state != State::Pending {
            return Err(Refused::PassageState); // a passage ends once
        }
        passage.state = state;
        passage.output = output.map(|t| fingerprint(&salt, t));
        passage.output_shape = output.map(shape);
        Ok(())
    }

    /// A function without a probe ran while this passage was the innermost probe running. `key` names it in its
    /// language (kept as a token, never in clear). A passage that has ended reaches nothing more.
    pub fn observe(&mut self, id: u64, key: &str) -> Result<(), Refused> {
        let token = self.idea(key);
        let passage = id.checked_sub(1).and_then(|i| self.passages.get_mut(i as usize)).ok_or(Refused::PassageUnknown)?;
        if passage.state != State::Pending {
            return Err(Refused::PassageState);
        }
        passage.reached.insert(token);
        Ok(())
    }

    /// A call was observed under this passage, while it was the innermost probe running: `caller` called `callee`,
    /// each named in its language (kept as tokens). No `caller` means the probed function itself. The callee is also
    /// reached. A passage that has ended observes nothing more.
    pub fn observe_call(&mut self, id: u64, caller: Option<&str>, callee: &str) -> Result<(), Refused> {
        let callee = self.idea(callee);
        let caller = caller.map(|key| self.idea(key));
        let passage = id.checked_sub(1).and_then(|i| self.passages.get_mut(i as usize)).ok_or(Refused::PassageUnknown)?;
        if passage.state != State::Pending {
            return Err(Refused::PassageState);
        }
        let caller = caller.unwrap_or_else(|| passage.idea.clone());
        if caller != callee {
            passage.edges.insert((caller, callee.clone()));
        }
        passage.reached.insert(callee);
        Ok(())
    }

    /// The real call stack above a passage that has just started: `keys` name its callers in their language, the
    /// nearest first, up to the entry of the program. Read once: a second reading is refused.
    pub fn climb(&mut self, id: u64, keys: &[String]) -> Result<(), Refused> {
        let tokens: Vec<String> = keys.iter().map(|key| self.idea(key)).collect();
        let passage = id.checked_sub(1).and_then(|i| self.passages.get_mut(i as usize)).ok_or(Refused::PassageUnknown)?;
        if passage.state != State::Pending || !passage.upstream.is_empty() {
            return Err(Refused::PassageState);
        }
        passage.upstream = tokens;
        Ok(())
    }

    /// Marks a passage still running (`MARKS`) with what `key` names, kept as a token. Anything else is refused.
    pub fn mark(&mut self, id: u64, mark: &str, key: &str) -> Result<(), Refused> {
        let mark = MARKS.into_iter().find(|m| *m == mark).ok_or(Refused::ContextMalformed)?;
        let token = self.idea(key);
        let passage = id.checked_sub(1).and_then(|i| self.passages.get_mut(i as usize)).ok_or(Refused::PassageUnknown)?;
        if passage.state != State::Pending {
            return Err(Refused::PassageState);
        }
        passage.marks.insert((mark, token));
        Ok(())
    }

    /// The point of the Choice a mark opens: what the door is read at, and the precedent it finds there.
    pub fn mark_point(&self, key: &str, about: &str) -> String {
        crate::map::point(&self.salt, &[self.idea(key), self.idea(about)])
    }

    /// The points of the raised hands a Map knows: where their precedents are read, and read again after 30 seconds.
    pub fn hand_points(&self, known: &crate::map::Facts) -> Vec<String> {
        let hands = known.marks.iter().filter(|(mark, _, _)| mark == "raised_hand");
        hands.map(|(_, idea, about)| crate::map::point(&self.salt, &[idea.clone(), about.clone()])).collect()
    }

    /// The function makes the sign, from the inside of a passage that is still running. A passage that is itself a
    /// second run cannot ask for a third: the sign is refused.
    pub fn signal(&mut self, id: u64) -> Result<(), Refused> {
        let passage = id.checked_sub(1).and_then(|i| self.passages.get_mut(i as usize)).ok_or(Refused::PassageUnknown)?;
        if passage.state != State::Pending || passage.context.again.is_some() {
            return Err(Refused::PassageState);
        }
        passage.signalled = true;
        Ok(())
    }

    pub fn passages(&self) -> &[Passage] {
        &self.passages
    }

    /// Where the function of an Idea lies in the code: `place` is its key there, as `read_code` knows it.
    pub fn place(&mut self, key: &str, place: &str) {
        let (idea, place) = (self.idea(key), self.idea(place));
        self.code.place(idea, place);
    }

    /// Names a door from the code (`.risen-learning/doors`): the function `key`, as `read_code` knows it, is an Idea
    /// at its own place, read without running anything. Returns whether the code read knows it.
    pub fn door(&mut self, key: &str) -> bool {
        let idea = self.idea(key);
        let known = self.code.knows(&idea);
        self.code.door(idea);
        known
    }

    /// Reads the index of a repository: see `code.rs`. Returns each function's token and key, for this screen.
    pub fn read_code(&mut self, index: &[u8], source: &Source) -> Result<BTreeMap<String, String>, Refused> {
        let mut code = std::mem::take(&mut self.code);
        let read = code.read(index, source, |key| self.idea(key));
        self.code = code;
        read
    }

    /// The facts of this run (see `map.rs`).
    pub fn facts(&self, revision: Option<&str>) -> crate::map::Facts {
        self.facts_of(revision, &crate::map::Selection::all())
    }

    /// The committed Map's next facts: the known ones, with what was renamed under its new name, joined with this run's.
    /// Refused (`BYPASS_NOT_SAVED`) while the run shows a bypassed check: a bypass never enters the Map;
    /// the code is fixed, then saved. The Map it writes holds no bypass, a Map committed before included.
    pub fn committed(&self, known: &crate::map::Facts, revision: Option<&str>) -> Result<crate::map::Facts, Refused> {
        let salt = self.idea(crate::map::SALT_MARK);
        if known.salt_mark.as_ref().is_some_and(|kept| *kept != salt) {
            return Err(Refused::SaltMalformed);
        }
        let facts = self.facts(revision);
        let renames = crate::code::renames(known, &facts, &self.code);
        let known = known.renamed(&renames);
        if !crate::map::bypasses_against(&self.passages, &known.modules).is_empty() {
            return Err(Refused::BypassNotSaved);
        }
        let mut next = known.merged(&facts);
        next.bypasses.clear();
        next.salt_mark = Some(salt);
        Ok(next)
    }

    /// The token of a caller's code, as the Map keeps it.
    pub fn who(&self, code: &str) -> String {
        crate::map::who_token(&self.salt, code)
    }

    /// The point of a « first caller » Choice: this caller running this Idea. What a held function (`use_choice(fn)`)
    /// reads at the door: the same point as the Choice the Map opens, so its decision on the Wall is the one that opens the hold.
    pub fn caller_point(&self, key: &str, who: &str) -> String {
        crate::map::point(&self.salt, &[self.idea(key), self.who(who)])
    }

    /// The Choices this run opens against the committed Map.
    pub fn choices(&self, known: &crate::map::Facts, revision: Option<&str>) -> Vec<crate::map::Choice> {
        self.choices_of(known, revision, &crate::map::Selection::all())
    }

    /// The facts of some trials of this run only: nothing is written.
    pub fn facts_of(&self, revision: Option<&str>, selection: &crate::map::Selection) -> crate::map::Facts {
        self.facts_among(&selection.select(&self.passages).0, revision)
    }

    fn facts_among(&self, passages: &[Passage], revision: Option<&str>) -> crate::map::Facts {
        let mut facts = crate::map::Facts::of(&self.salt, passages, revision);
        // a probed function seen from above or below, by its place in the code, is its Idea: one node, not two
        let idea_at: BTreeMap<&String, &String> = self.code.places().iter().map(|(i, p)| (p, i)).collect();
        if !idea_at.is_empty() && !facts.graph.is_empty() {
            let named = |t: &String| idea_at.get(t).map_or_else(|| t.clone(), |i| (*i).clone());
            let mut graph = BTreeMap::new();
            for ((a, b), n) in std::mem::take(&mut facts.graph) {
                let (a, b) = (named(&a), named(&b));
                if a != b {
                    *graph.entry((a, b)).or_insert(0) += n;
                }
            }
            facts.graph = graph;
        }
        facts.code = self.code.facts(passages);
        facts
    }

    /// The Choices some trials of this run open against the committed Map; their threads keep the run's numbers.
    pub fn choices_of(
        &self,
        known: &crate::map::Facts,
        revision: Option<&str>,
        selection: &crate::map::Selection,
    ) -> Vec<crate::map::Choice> {
        let (kept, back) = selection.select(&self.passages);
        let current = self.facts_among(&kept, revision);
        // a renamed Idea opens one Choice, and keeps its history: nothing it did before is new under its new name
        let renames = crate::code::renames(known, &current, &self.code);
        let mut out = crate::map::choices(&self.salt, &kept, &current, &known.renamed(&renames));
        for (old, new) in renames {
            let thread = kept.iter().filter(|p| p.idea == new).map(|p| p.id).collect();
            out.push(crate::map::Choice::open(&self.salt, &kept, known, "renamed", vec![old, new], thread));
        }
        crate::map::sort(&mut out);
        for c in &mut out {
            c.thread = c.thread.iter().map(|id| back[*id as usize - 1]).collect();
        }
        out
    }

    /// The thread of a passage, by the fingerprints alone.
    pub fn thread(&self, id: u64) -> Result<Value, Refused> {
        crate::map::thread(&self.passages, id)
    }

    /// The ledger as JSON: one object per passage, in the order of entry. Absent facts are left out.
    pub fn to_json(&self) -> String {
        // a passage carries its Idea's place in the code, so the Map read back keeps it
        let places = self.code.places();
        Value::Array(
            self.passages
                .iter()
                .map(|p| {
                    let mut v = p.to_value();
                    if let (Some(place), Some(o)) = (places.get(&p.idea), v.as_object_mut()) {
                        o.insert("place".to_owned(), Value::String(place.clone()));
                    }
                    v
                })
                .collect(),
        )
        .to_string()
    }
}

impl Passage {
    fn from_value(v: &Value) -> Option<Passage> {
        let text = |key: &str| v.get(key).and_then(Value::as_str).map(str::to_owned);
        let number = |key: &str| v.get(key).and_then(Value::as_u64);
        let said: serde_json::Map<String, Value> = ["who", "by", "trial", "revision", "change", "parent", "again"]
            .into_iter()
            .filter_map(|key| v.get(key).filter(|x| !x.is_null()).map(|x| (key.to_owned(), x.clone())))
            .collect();
        #[allow(unused_mut)]
        let mut context = Context::from_json(&Value::Object(said).to_string()).ok()?;
        let mut marks = BTreeSet::new();
        for pair in v.get("marks").and_then(Value::as_array).into_iter().flatten() {
            let mark = MARKS.into_iter().find(|m| Some(*m) == pair.get(0).and_then(Value::as_str))?;
            marks.insert((mark, pair.get(1)?.as_str()?.to_owned()));
        }
        Some(Passage {
            id: number("id")?,
            idea: text("idea")?,
            rank: number("rank")?,
            input: text("input")?,
            input_shape: text("input_shape")?,
            args: v.get("args")?.as_array()?.iter().map(|a| a.as_str().map(str::to_owned)).collect::<Option<_>>()?,
            output: text("output"),
            output_shape: text("output_shape"),
            state: State::from_name(v.get("state")?.as_str()?)?,
            signalled: v.get("signalled").and_then(Value::as_bool).unwrap_or(false),
            reached: v.get("reached").and_then(Value::as_array).into_iter().flatten()
                .map(|r| r.as_str().map(str::to_owned)).collect::<Option<_>>()?,
            edges: v.get("edges").and_then(Value::as_array).into_iter().flatten()
                .map(|e| Some((e.get(0)?.as_str()?.to_owned(), e.get(1)?.as_str()?.to_owned()))).collect::<Option<_>>()?,
            upstream: v.get("upstream").and_then(Value::as_array).into_iter().flatten()
                .map(|r| r.as_str().map(str::to_owned)).collect::<Option<_>>()?,
            marks,
            context,
        })
    }

    fn to_value(&self) -> Value {
        let mut v = json!({
            "id": self.id, "idea": self.idea, "rank": self.rank,
            "input": self.input, "input_shape": self.input_shape, "args": self.args, "state": self.state.name(),
        });
        let mut put = |key: &str, value: Option<Value>| {
            if let Some(value) = value {
                v[key] = value;
            }
        };
        put("output", self.output.clone().map(Value::from));
        put("output_shape", self.output_shape.clone().map(Value::from));
        put("who", self.context.who.clone().map(Value::from));
        put("by", self.context.by.clone().map(Value::from));
        put("trial", self.context.trial.clone().map(Value::from));
        put("revision", self.context.revision.clone().map(Value::from));
        put("change", self.context.change.clone().map(Value::from));
        put("parent", self.context.parent.map(Value::from));
        put("again", self.context.again.map(Value::from));
        put("marks", (!self.marks.is_empty()).then(|| json!(self.marks)));
        put("signalled", self.signalled.then_some(Value::from(true)));
        put("reached", (!self.reached.is_empty()).then(|| Value::from(self.reached.iter().cloned().collect::<Vec<_>>())));
        put("edges", (!self.edges.is_empty()).then(|| json!(self.edges)));
        put("upstream", (!self.upstream.is_empty()).then(|| json!(self.upstream)));
        v
    }
}

impl Context {
    /// A context from JSON text: an object with any of `who`, `trial`, `revision`, `change` (text), `by` (`developer`,
    /// `agent` or `user`), `parent` and `again` (passage ids). Anything else is refused.
    pub fn from_json(text: &str) -> Result<Context, Refused> {
        let value: Value = serde_json::from_str(text).map_err(|_| Refused::ContextMalformed)?;
        let object = value.as_object().ok_or(Refused::ContextMalformed)?;
        let mut context = Context::default();
        for (key, value) in object {
            let text = || value.as_str().map(str::to_owned).ok_or(Refused::ContextMalformed);
            match key.as_str() {
                "who" => context.who = Some(text()?),
                "by" => match text()?.as_str() {
                    known @ ("developer" | "agent" | "user") => context.by = Some(known.to_owned()),
                    _ => return Err(Refused::ContextMalformed),
                },
                "trial" => context.trial = Some(text()?),
                "revision" => context.revision = Some(text()?),
                "change" => context.change = Some(text()?),
                "parent" => context.parent = Some(value.as_u64().ok_or(Refused::ContextMalformed)?),
                "again" => context.again = Some(value.as_u64().ok_or(Refused::ContextMalformed)?),
                _ => return Err(Refused::ContextMalformed),
            }
        }
        Ok(context)
    }
}
