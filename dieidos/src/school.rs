//! ** · a school read from the Language** (in the SDK Data Science thread).
//!
//! A school is written with the 144 constructions, none added. This module reads its declaration
//! from the lines; the analysis has judged them first ([`judged`], on the socle and the journal, as a branch).
//!
//! | The declaration | The lines |
//! |---|---|
//! | the seats | the voices of a chorus: `[chœur ⇢ cœur …] … [voix s0 s1]` |
//! | the gestures, a list of Actions | the `⇆:n` of the `[cœur]` lines, per seat: `Ⓨs0 ⇆:8 Ⓣi` |
//! | the axes | the bare Modalities under `[local] [créature s]`: `▽intro-extra` |
//! | the reward | `Own` when nothing is written; `Shared` by the Hand: `majeur ▽m:=k`, k the seats sharing |
//! | the advice | `known` by default, or by the engine's line: `▽m:silence@nothing_elected` ; `any`: `▽m:à-voir(a,b)/si:master` |
//!
//! The engine's declaration carries one set of gestures, one set of axes and one word of advice for the whole school:
//! seats that differ are refused by name ([`SEATS_DIFFER`], [`ADVICE_DIFFERS`]), never merged. A Hand sharing between
//! some of the seats only is refused too ([`SHARE_PARTIAL`]): the engine does not know how to share that way.

use crate::lower::{corpus, Role};
use crate::rules::Refused;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// No chorus with its voices: a school has seats.
pub const NO_SEATS: &str = "SCHOOL_NO_SEATS";
/// A seat named in a school's line that is not a voice of the chorus.
pub const SEAT_UNKNOWN: &str = "SCHOOL_SEAT_UNKNOWN";
/// A seat with no gesture, or no axis.
pub const NO_GESTURE: &str = "SCHOOL_NO_GESTURE";
pub const NO_AXIS: &str = "SCHOOL_NO_AXIS";
/// Two seats whose gestures or axes differ: the declaration is one for the whole school.
pub const SEATS_DIFFER: &str = "SCHOOL_SEATS_DIFFER";
/// Two seats whose advice differs, or an advice that is neither `known` nor `any`.
pub const ADVICE_DIFFERS: &str = "SCHOOL_ADVICE_DIFFERS";
pub const ADVICE_UNKNOWN: &str = "SCHOOL_ADVICE_UNKNOWN";
/// A Hand whose level is not the number of seats.
pub const SHARE_PARTIAL: &str = "SCHOOL_SHARE_PARTIAL";

/// A school's declaration, as the engine reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub axes: Vec<String>,
    /// The Actions a seat may take, by number (1 to 12), in ascending order.
    pub gestures: Vec<u8>,
    pub seats: usize,
    pub shared: bool,
    pub known_only: bool,
}

impl Declaration {
    /// The declaration as it goes under `receipt`: axes, gestures, seats, `own` or `shared`, `known` or `any`.
    pub fn receipt(&self) -> Value {
        json!([
            self.axes,
            self.gestures,
            self.seats,
            if self.shared { "shared" } else { "own" },
            if self.known_only { "known" } else { "any" }
        ])
    }
}

/// Judge a school written as a branch on the base (the socle, then the journal), then read its declaration.
pub fn judged(base: &[&str], text: &str) -> Result<Declaration, Refused> {
    corpus(base, &[(text, Role::Branch)])?;
    read(text)
}

fn refused(code: &str, line: usize, message: impl Into<String>) -> Refused {
    Refused::new(code, line, 1, message)
}

/// The header groups opening a line, and the rest of it.
fn groups(line: &str) -> (Vec<&str>, &str) {
    let mut rest = line.trim_start();
    let mut out = Vec::new();
    while rest.starts_with('[') {
        let Some(end) = rest.find(']') else { break };
        out.push(rest[1..end].trim());
        rest = rest[end + 1..].trim_start();
    }
    (out, rest)
}

/// The agent a line speaks of, `Ⓨs0` or `Ⓨs0«Siège 0»`: its id.
fn agent(token: &str) -> Option<&str> {
    let id = token.strip_prefix('Ⓨ')?;
    let end = id.find(['«', '"']).unwrap_or(id.len());
    Some(&id[..end]).filter(|s| !s.is_empty())
}

/// The block a line stands in.
#[derive(Clone, PartialEq)]
enum In {
    Other,
    Chorus,
    Heart,
    Creature(String),
    Hand(String),
}

/// Read a school's declaration from its lines (judged already: see [`judged`]).
pub fn read(text: &str) -> Result<Declaration, Refused> {
    let text = crate::form::to_glyph(&crate::accents::restore_accents(text));
    let mut voices: Option<(usize, Vec<String>)> = None;
    let mut gestures: BTreeMap<String, BTreeSet<u8>> = BTreeMap::new();
    let mut axes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut hand: Option<(usize, usize)> = None; // (line, k)
    let mut advice: BTreeMap<String, (usize, bool)> = BTreeMap::new();
    let mut place = In::Other;
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        if raw.trim().is_empty() {
            place = In::Other;
            continue;
        }
        let (heads, rest) = groups(raw);
        if let Some(first) = heads.first() {
            let word = first.split_whitespace().next().unwrap_or("");
            place = match word {
                "chœur" | "choeur" => {
                    let names: Vec<String> = heads
                        .iter()
                        .filter_map(|g| g.strip_prefix("voix "))
                        .flat_map(|v| v.split_whitespace().map(str::to_string))
                        .collect();
                    voices = Some((n, names));
                    In::Chorus
                }
                "cœur" | "coeur" => In::Heart,
                "local" => match heads.iter().find_map(|g| g.strip_prefix("créature ").or_else(|| g.strip_prefix("creature "))) {
                    Some(s) => In::Creature(s.trim().to_string()),
                    None => In::Other,
                },
                "main" => match first.split_whitespace().nth(1).and_then(|m| m.strip_prefix('▽')) {
                    Some(m) => In::Hand(m.to_string()),
                    None => In::Other,
                },
                "moteur" if first.contains("cœur") || first.contains("coeur") => {
                    read_advice(rest, n, &mut advice)?;
                    In::Other
                }
                _ => In::Other,
            };
            if !rest.is_empty() && place == In::Heart {
                read_heart(rest, n, &mut gestures);
            }
            continue;
        }
        let line = raw.trim();
        match &place {
            In::Heart => read_heart(line, n, &mut gestures),
            In::Creature(s) => {
                for t in line.split_whitespace() {
                    if let Some(m) = t.strip_prefix('▽').filter(|m| !m.contains([':', '=']) && !m.is_empty()) {
                        axes.entry(s.clone()).or_default().push(m.to_string());
                    }
                }
            }
            In::Hand(m) => {
                if let Some(after) = line.strip_prefix("majeur") {
                    let want = format!("▽{m}:=");
                    if let Some(k) = after.trim().strip_prefix(&want).and_then(|k| k.trim().parse::<usize>().ok()) {
                        hand = Some((n, k));
                    }
                }
            }
            In::Chorus | In::Other => {}
        }
    }
    let Some((chorus_line, seats)) = voices.filter(|(_, v)| !v.is_empty()) else {
        return Err(refused(NO_SEATS, 0, "a school's seats are the voices of a chorus: [chœur ⇢ cœur …] [voix s0 s1]"));
    };
    let known: BTreeSet<&String> = seats.iter().collect();
    for s in gestures.keys().chain(axes.keys()).chain(advice.keys()) {
        if !known.contains(s) {
            return Err(refused(SEAT_UNKNOWN, chorus_line, format!("Ⓨ{s} is no voice of the chorus")));
        }
    }
    let first = &seats[0];
    let g = gestures.get(first).cloned().unwrap_or_default();
    let a = axes.get(first).cloned().unwrap_or_default();
    for s in &seats {
        let gs = gestures.get(s).cloned().unwrap_or_default();
        let ax = axes.get(s).cloned().unwrap_or_default();
        if gs.is_empty() {
            return Err(refused(NO_GESTURE, chorus_line, format!("Ⓨ{s} has no gesture: a [cœur] line Ⓨ{s} ⇆:n gives one")));
        }
        if ax.is_empty() {
            return Err(refused(NO_AXIS, chorus_line, format!("Ⓨ{s} has no axis: a bare ▽ under [local] [créature {s}] gives one")));
        }
        if gs != g || ax != a {
            return Err(refused(SEATS_DIFFER, chorus_line, format!("Ⓨ{s} differs from Ⓨ{first}: a school declares one set of gestures and axes")));
        }
    }
    let mut words = advice.values();
    let known_only = match words.next() {
        None => true,
        Some(&(line, w)) => {
            if let Some(&(other, _)) = advice.values().find(|(_, v)| *v != w) {
                return Err(refused(ADVICE_DIFFERS, other.max(line), "the seats' advice differs: a school advises one way"));
            }
            if advice.len() != seats.len() {
                return Err(refused(ADVICE_DIFFERS, line, "the advice is written for some seats only: write it for every seat, or for none"));
            }
            w
        }
    };
    let shared = match hand {
        None => false,
        Some((line, k)) if k == seats.len() => {
            let _ = line;
            true
        }
        Some((line, k)) => {
            return Err(refused(SHARE_PARTIAL, line, format!("the Hand shares between {k} seats of {}: a school shares between all its seats or none", seats.len())))
        }
    };
    Ok(Declaration { axes: a, gestures: g.into_iter().collect(), seats: seats.len(), shared, known_only })
}

/// A `[cœur]` line: `Ⓨs ⇆:n …` gives seat s the Action n.
fn read_heart(line: &str, _n: usize, gestures: &mut BTreeMap<String, BTreeSet<u8>>) {
    let mut toks = line.split_whitespace();
    let Some(s) = toks.next().and_then(agent) else { return };
    for t in toks {
        if let Some(v) = t.strip_prefix("⇆:").and_then(|v| v.parse::<u8>().ok()).filter(|v| (1..=12).contains(v)) {
            gestures.entry(s.to_string()).or_default().insert(v);
        }
    }
}

/// An engine's line to the heart: `Ⓨs Ⓣi ▽m:silence@nothing_elected` (known) or `▽m:à-voir(a,b)/si:master` (any).
fn read_advice(rest: &str, n: usize, advice: &mut BTreeMap<String, (usize, bool)>) -> Result<(), Refused> {
    let mut toks = rest.split_whitespace();
    let Some(s) = toks.next().and_then(agent) else { return Ok(()) };
    for t in toks {
        let Some(voice) = t.strip_prefix('▽').and_then(|v| v.split_once(':')).map(|(_, v)| v) else { continue };
        let word = if voice == "silence@nothing_elected" {
            true
        } else if voice.starts_with("à-voir(") && voice.ends_with("/si:master") {
            false
        } else {
            return Err(refused(ADVICE_UNKNOWN, n, format!("{voice}: a school advises `silence@nothing_elected` (known) or `à-voir(a,b)/si:master` (any)")));
        };
        advice.insert(s.to_string(), (n, word));
    }
    Ok(())
}
