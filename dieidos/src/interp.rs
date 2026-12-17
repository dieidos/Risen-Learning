//! **The interpreter, offline**: replay lines up to a point, then filter.
//!
//! Dieidos has no loop, no expression, no variable: to interpret is to **replay** the lines up to
//! a point and **unify** a request with holes against the state obtained. The fold proper belongs
//! to the guardian (§ 6.2); offline — a notebook, the verifier, a bench, the lexicon read at a
//! date — the same rules are replayed here on the lines of a file, read only.
//!
//! The rules of the fold (§ 6.2):
//! - **edges**: the last line of an identifier wins, field by field;
//! - **junctions** are written by addition (4.1.c): `▽x Ⓣy` adds a branch, `▽x Ⓣy ∅h` withdraws
//!   it; `✗h` leaves the branch possible, refused, and `✓h` confirms it;
//! - **∅h on an edge** withdraws it: the line stays in the journal, the edge leaves the state;
//! - a **proposed** line (an edge without identifier, a junction asked of a person) is not
//!   written: it never enters the state.
//!
//! The point (`journal.at(n)`) is the counted line of the file (§ 6.1, one word, two readings):
//! every line outside the cartouche counts, headers alone and facing texts do not.

use crate::syntax::*;
use std::collections::{BTreeMap, BTreeSet};

/// How a branch of a junction stands, by the last measure on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Branch {
    /// Added, not measured.
    Added,
    /// `✓h` — confirmed by h.
    Confirmed(String),
    /// `✗h` — refused by h: the branch stays possible, the refusal kept.
    Refused(String),
}

/// The state at a point: the written edges, by kind and identifier, and the junctions' branches.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    /// The point this state stands at.
    pub point: usize,
    pub edges: BTreeMap<(Kind, String), Body>,
    pub junctions: BTreeMap<(Kind, String), BTreeMap<(Kind, String), Branch>>,
}

/// The lines of a block, numbered by their point (1-based), the proposed ones included.
pub fn points(block: &Block) -> Vec<(usize, &Header, &Body)> {
    block.lines().collect()
}

/// A line asked of a person (`[… → humain h …]`): proposed, never written (4.3.c).
fn asked_of_a_person(h: &Header) -> bool {
    matches!(&h.to, Some((_, Speaker::Human(_), _)))
}

fn merge_edge(old: &Body, new: &Body) -> Body {
    // the last line wins, field by field: what the new line does not say, the old one keeps
    match (old, new) {
        (Body::Edge { from: f0, edge: e0, to: t0, quals: q0, word: w0 }, Body::Edge { from: f1, edge: e1, to: t1, quals: q1, word: w1 }) => {
            let from = if matches!(f1, End::Hole) { f0.clone() } else { f1.clone() };
            let edge = Edge {
                kind: e1.kind,
                id: e1.id.clone().or_else(|| e0.id.clone()),
                action: e1.action.clone().or_else(|| e0.action.clone()),
                act: e1.act.clone().or_else(|| e0.act.clone()),
            };
            let to = t1.clone().or_else(|| t0.clone());
            let mut quals: Vec<Qual> = q0.iter().filter(|q| !q1.iter().any(|n| n.rank() == q.rank())).cloned().collect();
            quals.extend(q1.iter().cloned());
            quals.sort_by_key(|q| q.rank().unwrap_or(u8::MAX));
            Body::Edge { from, edge, to, quals, word: w1.clone().or_else(|| w0.clone()) }
        }
        _ => new.clone(),
    }
}

/// The state before a sealing time (`journal.as_of(t)`, the landmark `avant t` of 4.3.f): the
/// journal replayed up to the last point whose line the guardian sealed (`[scellé ms]`) strictly
/// before `t`. A line without a sealing time follows the sealed line before it; none sealed
/// before `t`, the state is empty (point 0).
pub fn as_of(block: &Block, before: u64) -> State {
    let mut n = 0;
    for (p, header, _) in points(block) {
        match header.seal.sealed {
            Some(t) if t < before => n = p,
            Some(_) => break,
            None => {}
        }
    }
    at(block, n)
}

/// The state at point `n` (`journal.at(n)`): the lines 1 to `n` replayed by the rules of the fold.
pub fn at(block: &Block, n: usize) -> State {
    let mut st = State { point: n, ..State::default() };
    for (p, header, body) in points(block) {
        if p > n {
            break;
        }
        match body {
            Body::Edge { edge: Edge { kind, id: Some(Slot::Given(id)), .. }, quals, .. } => {
                let key = (*kind, id.clone());
                if quals.iter().any(|q| matches!(q, Qual::WithdrawnBy(_))) {
                    st.edges.remove(&key);
                    continue;
                }
                let merged = match st.edges.get(&key) {
                    Some(old) => merge_edge(old, body),
                    None => body.clone(),
                };
                st.edges.insert(key, merged);
            }
            Body::Junction { head: Ref { kind, id: Slot::Given(h) }, branches, measure } => {
                if asked_of_a_person(header) {
                    continue;
                }
                let set = st.junctions.entry((*kind, h.clone())).or_default();
                for b in branches {
                    let Slot::Given(bid) = &b.id else { continue };
                    let key = (b.kind, bid.clone());
                    match measure {
                        Some(Qual::WithdrawnBy(_)) => {
                            set.remove(&key);
                        }
                        Some(Qual::ValidatedBy(who)) => {
                            set.insert(key, Branch::Confirmed(who.clone()));
                        }
                        Some(Qual::RefusedBy(who)) => {
                            set.insert(key, Branch::Refused(who.clone()));
                        }
                        _ => {
                            set.entry(key).or_insert(Branch::Added);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    st
}

/// The state after every line.
pub fn present(block: &Block) -> State {
    at(block, usize::MAX)
}

/// `journal.diff(a, b)`: the lines of `b` that `a` does not have, in the order of `b`'s points —
/// the diff of two receipts draws only the added lines. When `a` is a prefix of `b` (two
/// receipts of one journal), that is the lines after `a`'s last point.
pub fn diff<'b>(a: &Block, b: &'b Block) -> Vec<&'b Body> {
    let la: Vec<&Body> = a.lines().map(|(_, _, x)| x).collect();
    let lb: Vec<&Body> = b.lines().map(|(_, _, x)| x).collect();
    if lb.len() >= la.len() && la.iter().zip(&lb).all(|(x, y)| x == y) {
        return lb[la.len()..].to_vec();
    }
    lb.into_iter().filter(|x| !la.contains(x)).collect()
}

fn slot_fits<T: PartialEq>(q: &Slot<T>, v: Option<&T>) -> bool {
    match q {
        Slot::Hole => true,
        Slot::Given(x) => v == Some(x),
    }
}

fn end_fits(q: &End, v: &End) -> bool {
    match (q, v) {
        (End::Hole, _) => true,
        (End::Ref(qr), End::Ref(vr)) => qr.kind == vr.kind && slot_fits(&qr.id, vr.id.given()),
        _ => false,
    }
}

/// `ask`: a request with holes, unified with the state — one line per match, in the order of the
/// state's identifiers. An edge request (`? ⇆? Ⓣi`, `Ⓨa ⇆?:? ?`) matches the written edges; a
/// junction request (`▽? Ⓣf`, `▽m ?`) the junctions' branches, each answered as its own line.
pub fn ask(state: &State, request: &Body) -> Vec<Body> {
    match request {
        Body::Edge { from, edge, to, quals, .. } => state
            .edges
            .values()
            .filter(|b| match b {
                Body::Edge { from: f, edge: e, to: t, quals: qs, .. } => {
                    e.kind == edge.kind
                        && edge.id.as_ref().is_none_or(|s| slot_fits(s, e.id.as_ref().and_then(Slot::given)))
                        && edge.action.as_ref().is_none_or(|s| slot_fits(s, e.action.as_ref().and_then(Slot::given)))
                        && end_fits(from, f)
                        && match (to, t) {
                            (None, _) => true,
                            (Some(q), Some(v)) => end_fits(q, v),
                            (Some(_), None) => false,
                        }
                        && quals.iter().all(|q| match q {
                            Qual::Hole | Qual::DegreeHole => true,
                            given => qs.contains(given),
                        })
                }
                _ => false,
            })
            .cloned()
            .collect(),
        Body::Junction { head, branches, .. } => {
            let mut out = Vec::new();
            for ((hk, hid), set) in &state.junctions {
                if *hk != head.kind || !slot_fits(&head.id, Some(hid)) {
                    continue;
                }
                for ((bk, bid), how) in set {
                    let fits = branches.is_empty() || branches.iter().any(|b| b.kind == *bk && slot_fits(&b.id, Some(bid)));
                    if !fits {
                        continue;
                    }
                    let measure = match how {
                        Branch::Added => None,
                        Branch::Confirmed(h) => Some(Qual::ValidatedBy(h.clone())),
                        Branch::Refused(h) => Some(Qual::RefusedBy(h.clone())),
                    };
                    out.push(Body::Junction {
                        head: Ref { kind: *hk, id: Slot::Given(hid.clone()) },
                        branches: vec![Ref { kind: *bk, id: Slot::Given(bid.clone()) }],
                        measure,
                    });
                }
            }
            out
        }
        _ => Vec::new(),
    }
}

/// `listen`: a bounded listening (`⇢ … ≤n/d`), offline. The cursor is the last point answered;
/// each answer gives at most `max` lines after it that fill the request's holes, and moves the
/// cursor. Time is the caller's logical clock: the listening lives while `now < until`.
#[derive(Debug, Clone)]
pub struct Listening {
    pub request: Body,
    pub after: usize,
    pub max: usize,
    pub until: u64,
}

impl Listening {
    pub fn new(request: Body, max: usize, until: u64) -> Self {
        Listening { request, after: 0, max, until }
    }

    /// The next answer: the lines after the cursor that the request's holes accept, at most `max`;
    /// nothing once the listening has lived its life.
    pub fn next(&mut self, block: &Block, now: u64) -> Vec<Body> {
        if now >= self.until {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (p, _, body) in points(block) {
            if p <= self.after {
                continue;
            }
            let one = State { point: p, ..State::default() };
            let fits = match body {
                Body::Edge { edge: Edge { kind, id: Some(Slot::Given(id)), .. }, .. } => {
                    let mut st = one.clone();
                    st.edges.insert((*kind, id.clone()), body.clone());
                    !ask(&st, &self.request).is_empty()
                }
                Body::Junction { head: Ref { kind, id: Slot::Given(h) }, branches, .. } => {
                    let mut st = one.clone();
                    let set = st.junctions.entry((*kind, h.clone())).or_default();
                    for b in branches {
                        if let Slot::Given(bid) = &b.id {
                            set.insert((b.kind, bid.clone()), Branch::Added);
                        }
                    }
                    !ask(&st, &self.request).is_empty()
                }
                _ => false,
            };
            if fits {
                out.push(body.clone());
                self.after = p;
                if out.len() == self.max {
                    break;
                }
            }
        }
        out
    }
}

/// The identifiers a state names: every written edge, every junction head and branch.
pub fn names(state: &State) -> BTreeSet<(Kind, String)> {
    let mut out: BTreeSet<(Kind, String)> = state.edges.keys().cloned().collect();
    for (h, set) in &state.junctions {
        out.insert(h.clone());
        out.extend(set.keys().cloned());
    }
    out
}

// ─────────────────────────────── the rows of a path, and Sure checked in place (lot 10 d) ───────────────────────────────

/// A row of a path (Rule 6.1.e, [Proposed]): row n is the n-th verdict of this way, whatever its
/// point in the journal. A verdict is a person's measure, ✓h or ✗h, on a named Trace from the Agent to the Idea; a
/// row keeps its number when it is withdrawn, and says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The point of the line that made it a row.
    pub point: usize,
    /// The Trace's identifier.
    pub trace: String,
    /// `∅h` on that Trace, after it: withdrawn — the row stays numbered, it no longer founds anything.
    pub withdrawn: bool,
}

fn given_of(e: &End, kind: Kind) -> Option<&str> {
    match e {
        End::Ref(Ref { kind: k, id: Slot::Given(id) }) if *k == kind => Some(id),
        _ => None,
    }
}

/// The rows of the path (agent, idea), lines 1 to `n`, in the order of their points.
pub fn rows(block: &Block, n: usize, agent: &str, idea: &str) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    for (p, _, body) in points(block) {
        if p > n {
            break;
        }
        let Body::Edge { from, edge: Edge { kind: Kind::Trace, id: Some(Slot::Given(t)), .. }, to: Some(to), quals, .. } = body else { continue };
        if given_of(from, Kind::Agent) != Some(agent) || given_of(to, Kind::Idea) != Some(idea) {
            continue;
        }
        if quals.iter().any(|q| matches!(q, Qual::WithdrawnBy(_))) {
            if let Some(r) = out.iter_mut().find(|r| &r.trace == t) {
                r.withdrawn = true;
            }
        } else if quals.iter().any(|q| matches!(q, Qual::ValidatedBy(_) | Qual::RefusedBy(_))) && !out.iter().any(|r| &r.trace == t) {
            out.push(Row { point: p, trace: t.clone(), withdrawn: false });
        }
    }
    out
}

/// A Sure that no longer holds at a point: its reason names a row that is missing or withdrawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SureUndone {
    /// The point of the path's line that says Sure.
    pub point: usize,
    pub agent: String,
    pub idea: String,
    pub modality: String,
    pub reason: (u32, u32),
    /// The rows of the reason that do not found it any more (absent or withdrawn).
    pub missing: Vec<u32>,
}

/// **Sure checked in place**. The two
/// rows of a Sure's reason found it by construction: withdraw one — under `[supposé]`, by ∅h — and the Sure is
/// undone. Every path line saying Sure in lines 1 to `n` is checked against the rows as they stand at `n`. This calls
/// no one: « Peut-être, si… », whose sources are sorts, not rows, is not checked here.
pub fn sure_undone(block: &Block, n: usize) -> Vec<SureUndone> {
    let mut out = Vec::new();
    for (p, _, body) in points(block) {
        if p > n {
            break;
        }
        let Body::Prediction { agent, idea, words, .. } = body else { continue };
        let (Some(a), Some(i)) = (given_of(agent, Kind::Agent), given_of(idea, Kind::Idea)) else { continue };
        let rs = rows(block, n, a, i);
        for (m, w) in words {
            if let Word::Sure(x, y) = w {
                let missing: Vec<u32> = [*x, *y].into_iter().filter(|k| rs.get((*k as usize).wrapping_sub(1)).is_none_or(|r| r.withdrawn)).collect();
                if !missing.is_empty() {
                    out.push(SureUndone { point: p, agent: a.to_string(), idea: i.to_string(), modality: m.clone(), reason: (*x, *y), missing });
                }
            }
        }
    }
    out
}

// ─────────────────────────────── the sum of the sub-frames (lot 10 e) ───────────────────────────────

/// A folded frame whose count is not the sum of its slices (Rule 2.3.c, [Proposed]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SumMismatch {
    /// The point of the line `|x|=n`.
    pub point: usize,
    /// The frame folded, a place's identifier.
    pub frame: String,
    pub written: u64,
    /// What its slices add up to.
    pub sum: u64,
}

/// The places of a header, outermost first, as identifiers: cabinet (or team), folder, conversation.
fn frame_path(h: &Header) -> Vec<&str> {
    h.places
        .iter()
        .filter_map(|p| match p {
            Place::Cabinet(x) | Place::Team(x) | Place::Folder(x) | Place::Conversation(x) => Some(x.as_str()),
            _ => None,
        })
        .collect()
}

/// **The sum of the sub-frames**. The count of a
/// folded frame `|x|=n` is the sum of the counts of its slices — the places it contains — plus the lines written at
/// the frame itself (O26, recommended). A line of a slice counts one; a slice folded in its turn, `|d|=k`, counts k.
/// The check applies only where the file writes something of the frame's slices: a frame folded alone has nothing
/// to add up. A count inherited from another receipt (`@empreinte:…`) enters only by difference: it needs the donor,
/// hence a corpus, and is not checked here.
pub fn fold_sums(block: &Block) -> Vec<SumMismatch> {
    let lines: Vec<(usize, &Header, &Body)> = points(block);
    let mut out = Vec::new();
    for (p, h, body) in &lines {
        let Body::Fold { of, count: Some(n) } = body else { continue };
        let path = frame_path(h);
        if path.last() != Some(&of.as_str()) {
            continue; // the fold of a part (`|⇆|=212`) or of a node, not of a place
        }
        let depth = path.len();
        let (mut sum, mut slices) = (0u64, 0usize);
        for (q, h2, b2) in &lines {
            if q == p {
                continue;
            }
            let p2 = frame_path(h2);
            if p2.len() < depth || p2[..depth] != path[..] {
                continue;
            }
            if p2.len() > depth {
                slices += 1;
            }
            sum += match b2 {
                // a slice folded in its turn counts its own count
                Body::Fold { of: o2, count: Some(k) } if p2.len() > depth && p2.last() == Some(&o2.as_str()) => *k,
                _ => 1,
            };
        }
        if slices > 0 && sum != *n {
            out.push(SumMismatch { point: *p, frame: of.clone(), written: *n, sum });
        }
    }
    out
}

// ─────────────────────────────── a branch replayed on the trunk (§ 6.9) ───────────────────────────────

/// A date the Langage writes (`2026-10-16`, `2026-10-16T15:00`, UTC), in milliseconds since 1970.
pub fn date_ms(d: &str) -> Option<u64> {
    let b = d.as_bytes();
    let num = |r: std::ops::Range<usize>| -> Option<i64> { d.get(r)?.parse().ok() };
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, m, day) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hh, mm) = match b.len() {
        10 => (0, 0),
        16 if b[10] == b'T' && b[13] == b':' => (num(11..13)?, num(14..16)?),
        _ => return None,
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&day) || hh > 23 || mm > 59 {
        return None;
    }
    // days from the civil date (H. Hinnant's algorithm)
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(((days * 24 + hh) * 60 + mm) * 60_000).ok()
}

/// The time a line carries (§ 6.9): its seal's `[scellé]`, else the date it carries (a magnitude that
/// is a date, at the end of an act); `None` when it carries none.
pub fn line_time(h: &Header, b: &Body) -> Option<u64> {
    if let Some(t) = h.seal.sealed {
        return Some(t);
    }
    match b {
        Body::Edge { quals, .. } => quals.iter().find_map(|q| match q {
            Qual::Amount(a) => date_ms(a),
            _ => None,
        }),
        _ => None,
    }
}

/// The lines of a block with their time in their thread: a line without a time takes the time of the
/// last dated line of its thread, else `start` (O12, [Decided]).
fn timed(block: &Block, start: u64) -> Vec<(u64, &Item)> {
    let mut last = start;
    block
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Line { header, body } => {
                if let Some(t) = line_time(header, body) {
                    last = t;
                }
                Some((last, it))
            }
            _ => None,
        })
        .collect()
}

/// A branch opened at the trunk's point `p` (its `p`-th line), replayed on the trunk that goes on
/// (§ 6.9, [Decided]): the trunk up to `p`, then the trunk after `p` and the branch, interleaved by
/// each line's time — a stable merge by (time, trunk before branch, order of reading). A line without
/// a time takes the time of the last dated line of its thread; in the branch, before any dated line,
/// the time of the trunk's line at `p` (the branch's thread begins with the trunk up to `p`); in the
/// trunk, 0. The trunk never sees the branch: this reads both and writes neither. Deterministic.
pub fn replay_branch(trunk: &Block, p: usize, branch: &Block) -> Block {
    let tl = timed(trunk, 0);
    let p = p.min(tl.len());
    let at_p = if p == 0 { 0 } else { tl[p - 1].0 };
    let bl = timed(branch, at_p);
    let mut out = Block { items: tl[..p].iter().map(|(_, it)| (*it).clone()).collect(), names: trunk.names.clone() };
    for (k, v) in &branch.names {
        out.names.entry(k.clone()).or_insert_with(|| v.clone());
    }
    // (time, 0 = trunk / 1 = branch, order of reading)
    let mut rest: Vec<(u64, u8, usize, &Item)> = tl[p..].iter().enumerate().map(|(i, (t, it))| (*t, 0, i, *it)).collect();
    rest.extend(bl.iter().enumerate().map(|(i, (t, it))| (*t, 1, i, *it)));
    rest.sort_by_key(|x| (x.0, x.1, x.2));
    out.items.extend(rest.into_iter().map(|x| x.3.clone()));
    out
}
