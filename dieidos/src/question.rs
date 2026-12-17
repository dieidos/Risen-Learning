//! **A request compiled into the guardian's question**.
//!
//! A request with holes, in service, goes to the guardian as a question of `relation()`
//! (`rig-core/src/db/record/relation.rs`), always with `"v": 1`; an unknown kind or version is
//! `QUERY_UNKNOWN` there. The compiler forms the question; it never asks it — the native 249
//! (`record_relation`) does, on the core. Each question is classed in the P·C·E·M grid of the SPEC
//! (§ 6.4): its phase, and the side that measures.
//!
//! | Line | `relation()` | Phase |
//! |---|---|---|
//! | `? ⇆t1 ?` | `trace` (`id`) | P |
//! | `? ⇆? Ⓣi` | `idea_traces` (`idea`) | E |
//! | `Ⓨa ⇆? ?` | `by_agent` (`agent`) | C |
//! | `? ⇆?:?!code ?` | `of_action` (`action`, `after`, `page`) | C |
//! | `? ⇆? ⇆t1 ≤3sauts` | `lineage_multi` (`id`, `depth`) | C |
//! | `[… ≤500lignes] ? ⇆? ?` | `traces` (`limit`) | P |
//! | `▽? Ⓣf` | `idea_modalities` (`id`) | P, au `bridge` |
//!
//! The lexicon's recall, `▽? Ⓣf` (« in which Modalities is the form f classed? »), is the
//! question the keeper's lexicon patch adds to `relation()` (C.4 n° 9, on a copy of `rig-core`,
//! versed by « Diagrammes - ZDR »): read on the Modalities, folded by `join` and `unjoin`.

use crate::rules::Refused;
use crate::syntax::*;
use serde_json::{json, Value};

/// The P·C·E·M phase of a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Read, changing nothing.
    P,
    /// Concentrate on a place.
    C,
    /// Gather around an Idea or a person.
    E,
}

/// A compiled question: what goes to `relation()`, and its class.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub json: Value,
    pub phase: Phase,
    /// `trace` (Trace, Agent), `skill` (Skill, Threshold, Friction), `bridge` (Idea, Modality), `out` (outside them), or `cross` — the words of the contract (QF15).
    pub side: &'static str,
}

fn unknown(m: &str) -> Refused {
    Refused::new("QUERY_UNKNOWN", 0, 0, m.to_string())
}

fn given(e: &End, kind: Kind) -> Option<&String> {
    match e {
        End::Ref(Ref { kind: k, id: Slot::Given(id) }) if *k == kind => Some(id),
        _ => None,
    }
}

fn hole(e: &End) -> bool {
    matches!(e, End::Hole)
}

/// A request line (its header gives the landmarks) → the guardian's question.
pub fn question(header: &Header, body: &Body) -> Result<Question, Refused> {
    let marks = &header.marks;
    let q = |json: Value, phase: Phase, side: &'static str| Ok(Question { json, phase, side });
    match body {
        Body::Provenance { trace, hops } => q(json!({"v": 1, "q": "lineage_multi", "id": trace, "depth": hops}), Phase::C, "trace"),
        Body::Edge { from, edge, to: Some(to), quals, word: None } if edge.kind == Kind::Trace && quals.iter().all(|x| matches!(x, Qual::Hole)) => {
            let id = edge.id.as_ref().and_then(Slot::given);
            let action_hole = matches!(edge.action, Some(Slot::Hole));
            match (id, hole(from), hole(to)) {
                // ? ⇆t1 ?
                (Some(t), true, true) => q(json!({"v": 1, "q": "trace", "id": t}), Phase::P, "trace"),
                (None, _, _) if edge.act.is_some() && action_hole && hole(from) && hole(to) => {
                    let mut j = json!({"v": 1, "q": "of_action", "action": act_code(edge.act.as_deref().unwrap_or_default())});
                    if let Some(a) = &marks.after {
                        j["after"] = json!(a);
                    }
                    if let Some(n) = marks.max_lines {
                        j["page"] = json!(n);
                    }
                    q(j, Phase::C, "trace")
                }
                (None, true, false) => match given(to, Kind::Idea) {
                    // ? ⇆? Ⓣi
                    Some(i) => q(json!({"v": 1, "q": "idea_traces", "idea": i}), Phase::E, "cross"),
                    None => Err(unknown("an act's arrival the guardian is not asked by")),
                },
                (None, false, true) => match given(from, Kind::Agent) {
                    // Ⓨa ⇆? ?
                    Some(a) => q(json!({"v": 1, "q": "by_agent", "agent": a}), Phase::C, "trace"),
                    None => Err(unknown("an act's departure the guardian is not asked by")),
                },
                // [… ≤500lignes] ? ⇆? ?
                (None, true, true) => {
                    let mut j = json!({"v": 1, "q": "traces"});
                    if let Some(n) = marks.max_lines {
                        j["limit"] = json!(n);
                    }
                    q(j, Phase::P, "trace")
                }
                _ => Err(unknown("a request the guardian has no question for")),
            }
        }
        // ▽? Ⓣf — the lexicon's recall: under which Modalities a form is classed (§ 6.4, P, au `bridge`)
        Body::Junction { head: Ref { kind: Kind::Modality, id: Slot::Hole }, branches, measure: None } => match branches.as_slice() {
            [Ref { kind: Kind::Idea, id: Slot::Given(f) }] => q(json!({"v": 1, "q": "idea_modalities", "id": f}), Phase::P, "bridge"),
            _ => Err(unknown("the recall names one Idea: `▽? Ⓣf`")),
        },
        Body::Junction { .. } => Err(unknown("a junction the guardian has no question for")),
        _ => Err(unknown("a request the guardian has no question for")),
    }
}

// ─────────────────────────────── the shared passage (lot 11 b) ───────────────────────────────

/// **Several voices, one passage** (the room reads once, every voice hears). The
/// compiled questions of N voices become what the guardian reads in ONE passage: each distinct question once, in the
/// order first asked, and for each voice the place of its answer.
///
/// The measure that founds it (100 000 Traces, 64 voices): a question costs about
/// 25 ms whatever it asks — the file is refreshed and checked at every call; asked in one passage, the 64 answers cost
/// 33 to 353 ms instead of 1 600 to 2 000 ms, field for field the same. Identical questions are the part the compiler
/// can remove before the guardian is called: 64 voices asking the same thing open its rows once.
///
/// The compiler plans; the guardian executes: this opens no file and calls no one.
#[derive(Debug, Clone, PartialEq)]
pub struct Passage {
    /// The distinct questions, in the order first asked: what goes to the guardian, in one call.
    pub questions: Vec<Value>,
    /// For each voice, in the order given, the index of its answer among `questions`.
    pub of: Vec<usize>,
}

impl Passage {
    /// The answers of the guardian, one per distinct question, given back voice by voice. `None` when the guardian
    /// did not answer every question of the passage.
    pub fn voices<'a>(&self, answers: &'a [Value]) -> Option<Vec<&'a Value>> {
        (answers.len() == self.questions.len()).then(|| self.of.iter().map(|i| &answers[*i]).collect())
    }
}

/// The passage of several compiled questions: identical ones (the same JSON, key for key) are asked once.
pub fn passage(questions: &[Question]) -> Passage {
    let mut distinct: Vec<Value> = Vec::new();
    let mut of = Vec::with_capacity(questions.len());
    for q in questions {
        let i = match distinct.iter().position(|d| *d == q.json) {
            Some(i) => i,
            None => {
                distinct.push(q.json.clone());
                distinct.len() - 1
            }
        };
        of.push(i);
    }
    Passage { questions: distinct, of }
}

/// One partition read as a passage (lot 11 b, Rule 6.5 of the volume I): the voices of a `[chœur …] [voix …]` header,
/// their questions compiled, the identical ones asked once.
#[derive(Debug, Clone, PartialEq)]
pub struct Partition {
    /// The point of the partition's first voice line.
    pub point: usize,
    /// The voices that asked a question the guardian knows, in the order written, one per line.
    pub voices: Vec<String>,
    /// What goes to the guardian in one call, and where each voice finds its answer.
    pub passage: Passage,
    /// The voices whose line compiles to no question of the guardian, with the refusal, by its name.
    pub refused: Vec<(String, Refused)>,
}

/// **The partitions of a block, each as one passage.** A partition is a run of lines that speak in a voice (their
/// header carries `[voix …]`) under the same header: the compiler gathers their questions, and the guardian answers
/// them in one call (`relation_many`). A voice line that compiles to no question is set apart, by its refusal: it does
/// not stop the others.
pub fn partitions(block: &Block) -> Vec<Partition> {
    voice_runs(block)
        .into_iter()
        .map(|run| {
            let (mut voices, mut asked, mut refused) = (Vec::new(), Vec::new(), Vec::new());
            for (_, h, b) in run.iter() {
                let v = h.voice.clone().unwrap_or_default();
                match question(h, b) {
                    Ok(q) => {
                        voices.push(v);
                        asked.push(q);
                    }
                    Err(e) => refused.push((v, e)),
                }
            }
            Partition { point: run[0].0, voices, passage: passage(&asked), refused }
        })
        .collect()
}

/// The runs of a block that speak in a voice: consecutive lines whose header carries `[voix …]` and is the same,
/// the voice set apart. Shared by the passage of a partition (lot 11 b) and the choir's classes (lot 14 a).
pub(crate) fn voice_runs(block: &Block) -> Vec<Vec<(usize, &Header, &Body)>> {
    let mut out: Vec<Vec<(usize, &Header, &Body)>> = Vec::new();
    let mut run: Vec<(usize, &Header, &Body)> = Vec::new();
    let same = |a: &Header, b: &Header| {
        let (mut a, mut b) = (a.clone(), b.clone());
        a.voice = None;
        b.voice = None;
        a == b
    };
    for (p, h, b) in block.lines() {
        if h.voice.is_none() {
            if !run.is_empty() {
                out.push(std::mem::take(&mut run));
            }
            continue;
        }
        if run.last().is_some_and(|(_, h0, _)| !same(h0, h)) {
            out.push(std::mem::take(&mut run));
        }
        run.push((p, h, b));
    }
    if !run.is_empty() {
        out.push(run);
    }
    out
}

// ─────────────────────────────── the organisation and the paths (lot 13 c, 13 d) ───────────────────────────────

fn speaker_name(s: &Speaker) -> String {
    match s {
        Speaker::Machine(m) | Speaker::Human(m) => m.clone(),
    }
}

/// **Lot 13 d · asking the organisation** (v35, 4.3.a, [Decided] at v37). A header
/// with a hole on one side (`[trinity → ?]`, `[? → cœur]`, `[a ↛ ?]`) or a machine's depot asked (`[m] [dépôt ?]`)
/// is a request to the call matrix and to D.1 ter — never to the store. `None` when the header asks nothing.
pub fn organisation(header: &Header) -> Option<Value> {
    let from = speaker_name(&header.from);
    if header.groups.iter().any(|g| g.word == "dépôt" && g.args.trim() == "?") {
        return Some(json!({"v": 1, "q": "repo", "machine": from}));
    }
    let (arrow, to, _) = header.to.as_ref()?;
    let to = speaker_name(to);
    let kind = match arrow {
        Arrow::Call => "calls",
        Arrow::Forbidden => "forbidden",
        _ => return None,
    };
    match (from.as_str(), to.as_str()) {
        ("?", "?") => None,
        ("?", t) => Some(json!({"v": 1, "q": kind, "to": t, "ask": ["from"]})),
        (f, "?") => Some(json!({"v": 1, "q": kind, "from": f, "ask": ["to"]})),
        _ => None,
    }
}

/// **The answer to the organisation, by the compiler itself** (13 d): the matrix of D.1 bis and the Depot column of
/// D.1 ter are the compiler's own tables (the oracle reads the same contract), so no keeper is asked. A forbidden path
/// asked (`[a ↛ ?]`) answers the machines of D.1 ter the matrix inscribes no path to.
pub fn answer_organisation(q: &Value) -> Value {
    use crate::analyse::{repo_of, paths_of};
    use crate::rules::MACHINES;
    let s = |k: &str| q[k].as_str().unwrap_or_default().to_string();
    match q["q"].as_str() {
        Some("repo") => json!({"machine": s("machine"), "repo": repo_of(&s("machine"))}),
        Some("calls") if q.get("from").is_some() => json!({"from": s("from"), "to": paths_of(&s("from"), true)}),
        Some("calls") => json!({"to": s("to"), "from": paths_of(&s("to"), false)}),
        Some("forbidden") if q.get("from").is_some() => {
            let f = s("from");
            let (callees, callers) = (paths_of(&f, true), paths_of(&f, false));
            let barred: Vec<&str> = MACHINES.iter().copied().filter(|m| *m != f && !callees.contains(m) && !callers.contains(m)).collect();
            json!({"from": f, "to": barred})
        }
        Some("forbidden") => {
            let t = s("to");
            let (callees, callers) = (paths_of(&t, true), paths_of(&t, false));
            let barred: Vec<&str> = MACHINES.iter().copied().filter(|m| *m != t && !callees.contains(m) && !callers.contains(m)).collect();
            json!({"to": t, "from": barred})
        }
        _ => Value::Null,
    }
}

/// **Lot 13 c · asking what the paths say** (v35, 6.1, [Decided] at v37). Under
/// `[cœur → moteur]`, a path with a hole (the agent, the Idea, or the Modality) and a bare word is a question to the
/// engine, the word a filter: `Ⓨa Ⓣi ▽?:sûr` asks which Modalities say Sure, `Ⓨ? Ⓣi ▽m:sûr` which agents. The records'
/// store is never read (condition 8). `None` when the line is no such question.
pub fn paths_question(header: &Header, body: &Body) -> Option<Value> {
    let Body::Prediction { agent, idea, words, ask: false, .. } = body else { return None };
    let to_engine = matches!(&header.to, Some((Arrow::Call, Speaker::Machine(m), _)) if m == "moteur") && matches!(speaker_name(&header.from).as_ref(), "cœur" | "coeur"); // the core's relay asks the engine
    if !to_engine {
        return None;
    }
    let id = |e: &End| match e {
        End::Ref(Ref { id: Slot::Given(x), .. }) => Some(x.clone()),
        _ => None,
    };
    let mut ask: Vec<&str> = Vec::new();
    if id(agent).is_none() {
        ask.push("agent");
    }
    if id(idea).is_none() {
        ask.push("idea");
    }
    let (m, w) = words.first()?;
    let Word::Filter(code) = w else { return None };
    if m == "?" {
        ask.push("modality");
    }
    if ask.is_empty() {
        return None;
    }
    let mut j = json!({"v": 1, "q": "paths", "word": code, "ask": ask});
    if let Some(a) = id(agent) {
        j["agent"] = json!(a);
    }
    if let Some(i) = id(idea) {
        j["idea"] = json!(i);
    }
    if m != "?" {
        j["modality"] = json!(m);
    }
    Some(j)
}

// ─────────────────────────────── the general plan (lot 13 a) ───────────────────────────────

/// The fields a plan may never ask, give or join on: the free texts of the ZDR table (ORG_TEXT — `Trace.content`,
/// `perspective.content`, `Agent.name`, `Idea.title`; the guardian's condition 2, volume III § 17.0, read by
/// « Volume III » on). `summary` is a CODE of a Trace, not a text; a field no collection has (`facing`, a note)
/// is the guardian's `ZDR_FIELD_REFUSED`, like any unknown field.
pub const TEXT_FIELDS: &[&str] = &["content", "name", "title"];

/// **The general plan of a line with holes**. Where
/// [`question`] knows seven cases, the plan reads ANY line with holes that says a fact of the store, as the remit
/// reads a line that writes one: the same collection, the same fields ([`crate::remit::remit`]) — what the line
/// gives is the plan's `where`, what its holes stand for is its `ask`.
///
/// ```text
/// Ⓨa ⊐? Ⓣi   →  {"v":1,"q":"rows","collection":"skill","source":"cabinet",
///                 "where":{"agent_id":"a","idea_id":"i"},"ask":["id"]}
/// △? Ⓨa      →  {"v":1,"q":"rows","collection":"friction","source":"cabinet","has":{"agent_ids":"a"},"ask":["id"]}
/// ```
///
/// What holds it (the guardian's eight conditions, volume II § 10): fields only, never a text ([`TEXT_FIELDS`]); no
/// join — one collection per plan, `has` is membership in a list of identifiers; the Ideas and the Modalities are read
/// at the platform's store (`source`); the order is the journal's, the limit and the landmarks are the header's; the
/// engine's paths are not the store's (`QUERY_UNKNOWN`). In service a plan only passes as the plan of a NAMED request:
/// [`form`] is what such a request freezes. The compiler plans; the guardian executes.
pub fn plan(header: &Header, body: &Body) -> Result<Question, Refused> {
    // what a path says is the engine's, never asked of the records' store (condition 8)
    if matches!(body, Body::Prediction { .. } | Body::Vote { .. }) {
        return Err(unknown("a path is asked of the engine, not of the records' store"));
    }
    // an act written without an identifier (`Ⓨa ⇆:? Ⓣi`) is what the engine proposes, not a row of the store
    if matches!(body, Body::Edge { edge: Edge { kind: Kind::Trace, id: None, .. }, .. }) {
        return Err(unknown("a proposal is asked of the engine, not of the records' store"));
    }
    // following the provenance is a walk, not rows: the guardian's own question
    if matches!(body, Body::Provenance { .. }) {
        return question(header, body);
    }
    let mut ask: Vec<&'static str> = Vec::new();
    let mut has = serde_json::Map::new();
    let (collection, mut given): (&'static str, serde_json::Map<String, Value>) = match body {
        // ? ⇆? △f — the acts a Friction was born of are the Friction's own `trace_ids`
        Body::Edge { edge: Edge { kind: Kind::Trace, .. }, to: Some(End::Ref(Ref { kind: Kind::Friction, id: Slot::Given(f) })), .. } => {
            ask.push("trace_ids");
            ("friction", [("id".to_string(), json!(f))].into_iter().collect())
        }
        Body::Edge { from, edge, to, .. } => {
            let block = Block { items: vec![Item::Line { header: header.clone(), body: body.clone() }], names: Default::default() };
            let Some(row) = crate::remit::remit(&block).0.into_iter().next() else {
                return Err(unknown("a line the store keeps no row of"));
            };
            if matches!(edge.id, Some(Slot::Hole)) {
                ask.push("id");
            }
            if matches!(edge.action, Some(Slot::Hole)) {
                ask.push("verb_id");
            }
            if hole(from) {
                match edge.kind {
                    Kind::Trace | Kind::Skill => ask.push("agent_id"),
                    // a Threshold stands on an Idea, or is expected of an Agent: the hole asks which
                    Kind::Threshold => ask.extend(["agent_id", "idea_id"]),
                    _ => ask.push("idea_id"),
                }
            }
            if to.as_ref().is_some_and(hole) {
                ask.push(if edge.kind == Kind::Threshold { "modality" } else { "idea_id" });
            }
            (row.collection, row.fields)
        }
        // ▽? Ⓣi · △? Ⓨa — the junctions a node is a branch of
        Body::Junction { head: Ref { kind, id: Slot::Hole }, branches, measure: None } => {
            let (collection, lists): (&'static str, &[(Kind, &str)]) = match kind {
                Kind::Modality => ("modality", &[(Kind::Idea, "idea_ids")]),
                Kind::Friction => ("friction", &[(Kind::Agent, "agent_ids"), (Kind::Idea, "idea_id"), (Kind::Skill, "skill_ids")]),
                _ => return Err(unknown("a junction the store keeps no row of")),
            };
            let [Ref { kind: k, id: Slot::Given(b) }] = branches.as_slice() else {
                return Err(unknown("a junction asked by its branch names one branch"));
            };
            let Some((_, field)) = lists.iter().find(|(lk, _)| lk == k) else {
                return Err(unknown("a branch this junction does not carry"));
            };
            ask.push("id");
            let mut given = serde_json::Map::new();
            if field.ends_with("_ids") {
                has.insert((*field).into(), json!(b));
            } else {
                given.insert((*field).into(), json!(b));
            }
            (collection, given)
        }
        // ▽m ? · △f ? — the branches of a junction
        Body::Junction { head: Ref { kind, id: Slot::Given(id) }, branches, measure: Some(Qual::Hole) } if branches.is_empty() => {
            let collection = match kind {
                Kind::Modality => {
                    ask.push("idea_ids");
                    "modality"
                }
                Kind::Friction => {
                    ask.extend(["agent_ids", "idea_id", "skill_ids", "trace_ids"]);
                    "friction"
                }
                _ => return Err(unknown("a junction the store keeps no row of")),
            };
            (collection, [("id".to_string(), json!(id))].into_iter().collect())
        }
        _ => return Err(unknown("a request the store has no plan for")),
    };
    // v33 (13 b): `=?` asks the degree of an act (a Trace's `threshold`); `[empreinte ?]` asks each row's print
    if let Body::Edge { quals, .. } = body {
        if quals.iter().any(|q| matches!(q, Qual::DegreeHole)) {
            ask.push("threshold");
        }
    }
    if header.seal.print.as_deref() == Some("?") {
        ask.push("print");
    }
    // a hole written where a field's value stands (`✓?`, `issue:?`) asks that field: never a literal `?`
    for field in ["validated_by", "refused_by", "outcome"] {
        if given.get(field).and_then(Value::as_str) == Some("?") {
            given.remove(field);
            ask.push(field);
        }
    }
    if ask.is_empty() {
        ask.push("id");
    }
    ask.dedup();
    debug_assert!(ask.iter().all(|a| !TEXT_FIELDS.contains(a)) && given.keys().all(|k| !TEXT_FIELDS.contains(&k.as_str())));
    let source = if matches!(collection, "idea" | "modality") { "platform" } else { "cabinet" };
    let phase = if given.contains_key("id") {
        Phase::P
    } else if given.contains_key("idea_id") || given.contains_key("agent_id") || !has.is_empty() {
        Phase::E
    } else {
        Phase::C
    };
    let side = match collection {
        "trace" | "agent" => "trace",
        "skill" | "threshold" | "friction" => "skill",
        "idea" | "modality" => "bridge",
        _ => "out",
    };
    let mut j = json!({"v": 1, "q": "rows", "collection": collection, "source": source, "where": given, "ask": ask});
    if !has.is_empty() {
        j["has"] = Value::Object(has);
    }
    let m = &header.marks;
    if let Some(n) = m.max_lines {
        j["limit"] = json!(n);
    }
    if let Some(a) = &m.after {
        j["after"] = json!(a);
    }
    if let Some(p) = m.at_point {
        j["at_point"] = json!(p);
    }
    if let Some(t) = m.before {
        j["before"] = json!(t);
    }
    Ok(Question { json: j, phase, side })
}

/// **The form of a plan**: the plan without the values it was given — its collection, the fields it gives, the fields
/// it asks. Two lines that differ only by their identifiers have one form; it is what a named request freezes, and
/// what a guardian in service recognises (condition 1: in service, only the plan of a named request passes).
/// `rows/skill?agent_id,idea_id>id` ; a question of the guardian's own catalogue has its name for form.
pub fn form(plan: &Value) -> String {
    let keys = |k: &str| plan[k].as_object().map(|o| o.keys().cloned().collect::<Vec<_>>().join(",")).unwrap_or_default();
    if plan["q"] != "rows" {
        return plan["q"].as_str().unwrap_or_default().to_string();
    }
    let ask = plan["ask"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(",")).unwrap_or_default();
    let has = keys("has");
    let has = if has.is_empty() { String::new() } else { format!("∋{has}") };
    format!("rows/{}?{}{}>{}", plan["collection"].as_str().unwrap_or_default(), keys("where"), has, ask)
}
