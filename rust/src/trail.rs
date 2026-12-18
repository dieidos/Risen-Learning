//! The data scientists' door (decided on): a trail, four gestures with two
//! parameters each, and four parameters to come in — twelve in all. A trail carries neither a Verb nor an Idea nor a colour: only
//! outcomes, and the engine's words on them.
//!
//! On the wire a trail's requests carry the four gestures themselves (`write`, `read`, `deliberate`, `decide`), the parameter going
//! with them (`decide` with `receipt` or `erratum`), the
//! trail named by `trail`. The lanes with a Verb keep their own names.
//!
//! A school is a trail whose first writing is a [`School`], in the same parameters:
//! `write_school` opens it, `write_day` teaches it, `deliberate_moments` asks its advice, `decide_moment` its choice. Its block is kept
//! beside the trail's file, encrypted like it, and goes with every gesture on it.

use serde_json::{json, Value};

use crate::traces::Traces;
use crate::{err, normalise_because, Client, Error};

/// The schema and columns of a trail's table, as `traces-codes/1` names the Traces'.
pub const TABLE_SCHEMA: &str = "trail-table/1";
pub const TABLE_COLUMNS: [&str; 4] = ["rank", "outcome", "confidence", "rectifies"];

/// A trail's words (it derefs to them: `r["codes"]`), and its acts as a table read on this machine from the held file
/// (a personal trail), by the shared core: `records`, `columns_of`, `to_csv`, as the Traces.
#[derive(Debug, Clone, PartialEq)]
pub struct TrailReading {
    pub words: Value,
    pub table: Option<Traces>,
}

impl std::ops::Deref for TrailReading {
    type Target = Value;
    fn deref(&self) -> &Value {
        &self.words
    }
}

impl TrailReading {
    fn held(&self) -> Result<&Traces, Error> {
        self.table.as_ref().ok_or_else(|| err("NOT_HELD", "only a personal trail is held here; its table is read on this machine"))
    }
    pub fn records(&self) -> Result<Vec<serde_json::Map<String, Value>>, Error> {
        Ok(self.held()?.records())
    }
    pub fn columns_of(&self) -> Result<serde_json::Map<String, Value>, Error> {
        Ok(self.held()?.columns_of())
    }
    pub fn to_csv(&self) -> Result<String, Error> {
        Ok(self.held()?.to_csv())
    }
}

/// The twelve parameters, by gesture (the grid decided on). A school's [`Trail::decide_moment`] is its own.
pub const PARAMETERS: [(&str, &[&str]); 5] = [
    ("write", &["outcome", "confidence"]),
    ("read", &["hypothesis", "omissions"]),
    ("deliberate", &["acts", "fingerprint"]),
    ("decide", &["receipt", "erratum"]),
    ("administration", &["token", "session", "trail", "endpoint"]),
];

fn outcome(value: i8) -> Result<i8, Error> {
    if (-1..=1).contains(&value) {
        Ok(value)
    } else {
        Err(err("INVALID_REQUEST", format!("an outcome is -1, 0 or 1, not {value}")))
    }
}

/// The Security's bounds on a school (and its review): checked here first, so the refusal is named.
/// Advice: 1 920 moments, the minute's rate, the door's and the engine's one limit.
pub const SCHOOL_MAX_ADVICE: usize = 1920;
pub const SCHOOL_MAX_DAY: usize = 600;
pub const SCHOOL_MAX_TRAITS: usize = 64;
/// The Actions a school may declare, numbered as the Language lowers them: the twelve Actions.
pub const SCHOOL_ACTIONS: usize = 12;

/// A school's declaration, its first writing ([`Trail::write_school`]): the axes its traits are read on, its Actions
/// (numbered 1 to 12, ascending, each once), its seats (1 by default); `shared_reward` when the seats share one reward;
/// `advise_everywhere` when it advises a moment it does not know (else it is silent there).
#[derive(Debug, Clone, PartialEq)]
pub struct School {
    pub axes: Vec<String>,
    pub actions: Vec<usize>,
    pub seats: usize,
    pub shared_reward: bool,
    pub advise_everywhere: bool,
}

impl Default for School {
    fn default() -> Self {
        School { axes: Vec::new(), actions: Vec::new(), seats: 1, shared_reward: false, advise_everywhere: false }
    }
}

/// One lived moment of a day: a seat, its traits (in [-1, 1]), the Action taken, the Actions allowed (numbered 1 to
/// 12, among the declared ones), its reward, and where it came from (`origin`), or `decided`: the move the school
/// decided ([`Trail::decide_moment`]), played and come back; it has no origin of its own.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Moment {
    pub seat: usize,
    pub traits: Vec<f32>,
    pub action: usize,
    pub allowed: Vec<usize>,
    pub reward: f32,
    pub origin: String,
    /// the traits the moment is observed towards (a step's end state), when they are
    /// not the next moment's; `None`: the next moment's. A seat's last moment of a day has none.
    pub towards: Option<Vec<f32>>,
    pub decided: bool,
}

/// A moment to advise ([`Trail::deliberate_moments`]) or to decide ([`Trail::decide_moment`]); with `decide_moment`,
/// `lived` carries the moments lived since the last call, and `governed` is a game master's trail's alone.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ask {
    pub seat: usize,
    pub traits: Vec<f32>,
    pub allowed: Vec<usize>,
    pub lived: Vec<Moment>,
    pub governed: bool,
}

/// On the wire, the origin of the move the school decided, played and come back, and the mark of the moment it is
/// asked to decide; never written by hand.
const ORIGIN_DECIDED: &str = "⟂decided";

/// On the wire, the mark of a moment the school answers as it governs (a declared game master's trail only).
const ORIGIN_GOVERNED: &str = "⟂governed";

/// A school's advice on a list of moments: one case per moment, `Some(action)` (numbered 1 to 12) or `None` (« silence »).
/// `audit_failed` says a silence is a failure, not « I do not know »; `deadline` that it was not given in time.
#[derive(Debug, Clone, PartialEq)]
pub struct Advice {
    pub advice: Vec<Option<usize>>,
    pub audit_failed: bool,
    pub deadline: bool,
}

fn wrong(what: &str, sense: &str) -> Error {
    err("INVALID_REQUEST", format!("{what}: {sense}"))
}

/// A lived moment on the wire: `[seat, traits, action, allowed, reward, origin]`, and its `towards` seventh if it has one.
fn lived(m: &Moment, i: usize) -> Result<Value, Error> {
    if m.origin.starts_with('⟂') || !m.origin.is_empty() == m.decided {
        return Err(wrong(&format!("moment {i}"), "an origin (a text), or decided: true for the move the school decided, not both"));
    }
    let origin = if m.decided { ORIGIN_DECIDED } else { m.origin.as_str() };
    let mut v = json!([m.seat, traits(&m.traits)?, action(m.action)?, gestures(&m.allowed)?, m.reward, origin]);
    if let (Some(to), Some(list)) = (&m.towards, v.as_array_mut()) {
        list.push(json!(traits(to)?));
    }
    Ok(v)
}

/// A day on the wire, with `room` for the moment asked after it.
fn day(moments: &[Moment], room: usize) -> Result<Vec<Value>, Error> {
    if moments.len() + room > SCHOOL_MAX_DAY {
        return Err(wrong("a day", &format!("at most {SCHOOL_MAX_DAY} moments, not {}", moments.len() + room)));
    }
    moments.iter().enumerate().map(|(i, m)| lived(m, i)).collect()
}

fn traits(t: &[f32]) -> Result<Vec<f32>, Error> {
    if t.is_empty() || t.len() > SCHOOL_MAX_TRAITS || !t.iter().all(|x| (-1.0..=1.0).contains(x)) {
        return Err(err("INVALID_REQUEST", format!("traits are 1 to {SCHOOL_MAX_TRAITS} numbers in [-1, 1]")));
    }
    Ok(t.to_vec())
}

fn is_action(x: usize) -> bool {
    (1..=SCHOOL_ACTIONS).contains(&x)
}

fn action(x: usize) -> Result<usize, Error> {
    if !is_action(x) {
        return Err(err("INVALID_REQUEST", format!("an Action is numbered 1 to {SCHOOL_ACTIONS}, not {x}")));
    }
    Ok(x)
}

fn gestures(g: &[usize]) -> Result<Vec<usize>, Error> {
    let mut d = g.to_vec();
    d.sort_unstable();
    d.dedup();
    if g.is_empty() || d.len() != g.len() || !g.iter().all(|&x| is_action(x)) {
        return Err(err("INVALID_REQUEST", format!("the allowed Actions are distinct numbers 1 to {SCHOOL_ACTIONS}, at least one")));
    }
    Ok(g.to_vec())
}

/// The declaration's Actions: 1 to 12 numbers from 1 to 12, ascending, each once.
fn actions(a: &[usize]) -> Result<Vec<usize>, Error> {
    if a.is_empty() || !a.iter().all(|&x| is_action(x)) || a.windows(2).any(|w| w[0] >= w[1]) {
        return Err(err("INVALID_REQUEST",
                       format!("a declaration's Actions are numbered 1 to {SCHOOL_ACTIONS} (ascending, each once)")));
    }
    Ok(a.to_vec())
}

/// A trail is personal (S8): its `context` is implicit, whatever the client's.
pub const PERSONAL: &str = "personal";

/// One trail of acts, personal whatever the client's context (S8): held on this machine.
pub struct Trail<'a> {
    client: &'a Client,
    pub name: String,
}

impl Client {
    /// The data scientists' door: a trail of outcomes, no Verb and no Idea.
    pub fn trail(&self, name: &str) -> Result<Trail<'_>, Error> {
        if name.is_empty() {
            return Err(err("INVALID_REQUEST", "a trail is named by a non-empty text"));
        }
        Ok(Trail { client: self, name: name.into() })
    }
}

impl Trail<'_> {
    fn ask(&self, kind: &str, fields: Value) -> Result<Value, Error> {
        let c = self.client; // the held file is named by the trail, and no Idea
        c.held.ask_held(&c.url, &c.session, &self.name, "", kind, fields, Box::new(|f, out| self.send(kind, f, out)))
    }
    /// A held gesture: its JSON and its container to the door, the answer and its container back (`held-wire/1`).
    fn send(&self, kind: &str, mut fields: Value, out: Option<Vec<u8>>) -> Result<(Value, Option<Vec<u8>>), Error> {
        fields["type"] = json!(kind);
        fields["trail"] = json!(self.name);
        fields["context"] = json!(PERSONAL);
        let (mut answer, back) = self.client.request_held(fields, out)?;
        normalise_because(&mut answer);
        Ok((answer, back))
    }
    /// Write: one act, its outcome (-1, 0, 1) and, if you have one, your confidence in it (0 to 1). The new words.
    pub fn write(&self, outcome_: i8, confidence: Option<f32>) -> Result<Value, Error> {
        let mut f = json!({"outcome": outcome(outcome_)?});
        if let Some(c) = confidence {
            if !(0.0..=1.0).contains(&c) {
                return Err(err("INVALID_REQUEST", format!("a confidence is between 0 and 1, not {c}")));
            }
            f["confidence"] = json!(c);
        }
        self.ask("write", f)
    }
    /// Read: the trail's words, and (a personal trail) its acts as a table, read here: `.to_csv()`, `.records()`.
    pub fn read(&self) -> Result<TrailReading, Error> {
        let words = self.ask("read", json!({}))?;
        let lines = self.ask("table", json!({}))?;
        let rows = lines.as_array().map(|a| a.iter().map(|t| TABLE_COLUMNS.iter().map(|c| t[*c].clone()).collect()).collect());
        let table = Traces { columns: TABLE_COLUMNS.map(String::from).to_vec(), rows: rows.unwrap_or_default(), schema: TABLE_SCHEMA.into() };
        Ok(TrailReading { words, table: Some(table) })
    }
    /// Read with a « what if »: outcomes supposed after the last act (`hypothesis`), less the ranks left out
    /// (`omissions`). Nothing is written.
    pub fn read_supposing(&self, hypothesis: &[i8], omissions: &[usize]) -> Result<Value, Error> {
        let mut f = json!({"drop": omissions});
        if !hypothesis.is_empty() {
            let add: Result<Vec<Value>, Error> = hypothesis.iter().map(|o| Ok(json!({"outcome": outcome(*o)?}))).collect();
            f["add"] = json!(add?);
        }
        self.ask("read", f)
    }
    /// Deliberate: is this fingerprint the trail's (at `acts` acts)? The engine's state.
    pub fn deliberate(&self, fingerprint: &str, acts: Option<u64>) -> Result<String, Error> {
        let mut f = json!({"fingerprint": fingerprint});
        if let Some(a) = acts {
            f["acts"] = json!(a);
        }
        Ok(self.ask("deliberate", f)?["state"].as_str().unwrap_or_default().to_string())
    }
    /// Deliberate on moments to advise, 1 to 1 920 [`Ask`], on a school: its advice. Nothing is written.
    pub fn deliberate_moments(&self, acts: &[Ask]) -> Result<Advice, Error> {
        if acts.is_empty() || acts.len() > SCHOOL_MAX_ADVICE {
            return Err(wrong("acts", &format!("1 to {SCHOOL_MAX_ADVICE} Ask to advise")));
        }
        let asked: Result<Vec<Value>, Error> = acts
            .iter()
            .enumerate()
            .map(|(i, a)| {
                if !a.lived.is_empty() || a.governed {
                    return Err(wrong(&format!("moment {i}"), "lived and governed go with decide_moment alone"));
                }
                Ok(json!([a.seat, traits(&a.traits)?, gestures(&a.allowed)?]))
            })
            .collect();
        Self::advice_of(&self.ask("deliberate", json!({"fingerprint": asked?}))?, acts)
    }
    /// The advice an answer carries, or the engine's refusal.
    fn advice_of(a: &Value, acts: &[Ask]) -> Result<Advice, Error> {
        let Some(list) = a["advice"].as_array() else {
            return Err(err("ENGINE", a["error"].as_str().or(a["refused"].as_str()).unwrap_or("no advice").to_string()));
        };
        let advice: Option<Vec<Option<usize>>> = list
            .iter()
            .map(|c| match c {
                Value::Null => Some(None),
                Value::String(s) if s == "silence" => Some(None),
                _ => c.as_u64().map(|g| g as usize).filter(|&g| is_action(g)).map(Some),
            })
            .collect();
        let Some(advice) = advice else {
            return Err(err("ENGINE", format!("advice out of the Actions: each case is a silence or numbered 1 to {SCHOOL_ACTIONS}")));
        };
        if advice.len() != acts.len()
            || advice.iter().zip(acts).any(|(case, ask)| case.is_some_and(|x| !ask.allowed.contains(&x)))
        {
            return Err(err("ENGINE", "expected one allowed Action or silence per moment"));
        }
        Ok(Advice {
            advice,
            audit_failed: a["audit_failed"].as_bool().unwrap_or(false),
            deadline: a["deadline"].as_bool().unwrap_or(false),
        })
    }
    /// Write a [`School`]: its declaration, the first writing of a new trail. The words of an empty trail.
    pub fn write_school(&self, school: &School) -> Result<Value, Error> {
        if school.axes.is_empty() || school.seats == 0 {
            return Err(wrong("a School", "axes named (at least one), seats 1 or more"));
        }
        let receipt = json!([school.axes, actions(&school.actions)?, school.seats,
                             if school.shared_reward { "shared" } else { "own" },
                             if school.advise_everywhere { "any" } else { "known" }]);
        self.ask("decide", json!({"receipt": receipt})) // the wire's form of today: nothing changes there
    }
    /// Write a day lived (at most 600 [`Moment`]): it teaches the school. The words of an empty trail.
    pub fn write_day(&self, moments: &[Moment]) -> Result<Value, Error> {
        self.ask("decide", json!({"receipt": day(moments, 0)?}))
    }
    /// Decide a moment ([`Ask`]): after the moments `lived` since the last call, the school decides it (or, `governed`,
    /// answers it as it governs: a game master's trail only). Its advice: one case.
    pub fn decide_moment(&self, moment: &Ask) -> Result<Advice, Error> {
        let mut receipt = day(&moment.lived, 1)?;
        let mark = if moment.governed { ORIGIN_GOVERNED } else { ORIGIN_DECIDED };
        receipt.push(json!([moment.seat, traits(&moment.traits)?, gestures(&moment.allowed)?, mark]));
        Self::advice_of(&self.ask("decide", json!({"receipt": receipt}))?, std::slice::from_ref(moment))
    }
    /// Decide: the trail's signed receipt and the public key that verifies it.
    pub fn decide(&self) -> Result<Value, Error> {
        let a = self.ask("decide", json!({}))?;
        if a["state"] != "served" {
            return Err(err("ENGINE", format!("the trail was not transmitted: {}", a["state"])));
        }
        self.client.keep_receipt(&a)?;
        Ok(a)
    }
    /// Decide on a receipt presented: the door's verification. Present the receipt inside `decide()`'s answer,
    /// `&answer["receipt"]`, never the whole answer (refused `RECEIPT_MALFORMED`).
    pub fn decide_receipt(&self, receipt: &Value) -> Result<Value, Error> {
        self.client.request(json!({"type": "decide", "receipt": receipt, "context": PERSONAL}), None)
    }
    /// Decide an erratum: the act at `rank` rectified by a sealed act carrying the right `outcome`; the faulty act
    /// stays written and visible, and stops counting.
    pub fn decide_erratum(&self, rank: u64, outcome_: i8) -> Result<Value, Error> {
        self.ask("decide", json!({"erratum": {"rank": rank, "outcome": outcome(outcome_)?}}))
    }
    /// Delete the trail's file on this machine (the engine keeps nothing): 1 if there was one, else 0. No key.
    pub fn forget(&self) -> Result<u64, Error> {
        Ok(self.ask("erase", json!({}))?["erased"].as_u64().unwrap_or(0))
    }
}

#[cfg(test)]
mod advice_checks {
    use super::*;
    #[test]
    fn one_allowed_answer_per_moment() {
        let ask = Ask { seat: 0, traits: vec![0.5], allowed: vec![2, 5], lived: vec![], governed: false };
        for bad in [json!([]), json!([3]), json!([2, 2])] {
            assert!(Trail::advice_of(&json!({"advice":bad}), std::slice::from_ref(&ask)).is_err());
        }
        assert!(Trail::advice_of(&json!({"advice":[5]}), &[ask]).is_ok());
    }
}
