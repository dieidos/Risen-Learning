//! **What the lines remit to the guardian** — the inverse of [`crate::facts`].
//!
//! The store's `.aimer` is the Langage in its formal form; its lines are the readable form (SPEC v2,
//! principle 11). `facts` draws the guardian's rows as lines; `remit` forms, from lines, the fields
//! of the eight collections that a person or a machine **remits** to the guardian. The crate never
//! writes a row: the guardian alone writes, after a yes (Rules 4.2.f, 4.3.c).
//!
//! **The parity defines the format**: rows → lines → fields gives back the rows' fields, for every
//! field a line carries. What a line does not carry is said by [`NOT_DRAWN`], never lost in silence.
//!
//! Two readings are normalised, and said here:
//! - an Idea inside its Modality (`idea.modality = m`) and a Modality that lists its Idea
//!   (`modality.idea_ids ∋ i`) are drawn alike, `▽m Ⓣi`. The remit writes the junction by addition,
//!   as format v4 decides: a branch of `modality.idea_ids` (`join`), and `∅h` withdraws it (`unjoin`);
//! - a Trace whose Idea is a Friction (`Ⓨb ⇆t4:7 △f`) remits no `idea_id`: it is the Friction's
//!   `trace_ids` that carry it.

use crate::syntax::*;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// The fields a collection's row carries that no line draws: they travel in the seal
/// (`[empreinte]`, `[clé]`) or stay out of the Langage. A field not listed and not drawn is a gap of
/// the format, which the parity test names.
pub const NOT_DRAWN: &[(&str, &str)] = &[
    ("trace", "act_seal"),
    ("trace", "content_hash"),
    ("trace", "timestamp"),
    ("trace", "created_at"),
    ("trace", "updated_at"),
    ("trace", "board_id"),
    ("trace", "journey_id"),
    ("trace", "source"),
    ("trace", "client_id"),
    ("skill", "status"),
    ("skill", "board_id"),
    ("skill", "receipt_json"),
    ("skill", "body_digest"),
    ("skill", "created_at"),
    ("skill", "client_id"),
    ("friction", "type"),
    ("friction", "message"),
    ("friction", "tension"),
    ("friction", "timestamp"),
    ("friction", "resolved_at"),
    ("friction", "client_id"),
    ("threshold", "scope"),
    ("threshold", "client_id"),
    ("perspective", "scope"),
    ("perspective", "content"),
    ("perspective", "updated_at"),
    ("agent", "avatar_url"),
    ("agent", "updated_at"),
    // the SDK's `Function`: the Map's lines carry the token and its calls; the rest stays at the post
    ("function", "client_id"),
    ("function", "probed"),
    ("function", "runs"),
];

/// One row's fields, as remitted to the guardian.
#[derive(Debug, Clone, PartialEq)]
pub struct Remit {
    /// One of the eight collections (`trace`, `skill`, `threshold`, `friction`, `modality`,
    /// `idea`, `perspective`, `agent`), or the SDK's `function`.
    pub collection: &'static str,
    /// `put`, or `join` / `unjoin` for a branch of a junction.
    pub op: &'static str,
    pub fields: Map<String, Value>,
}

fn id_of(r: &Ref) -> Option<String> {
    r.id.given().cloned()
}
fn end_id(e: &End, kind: Kind) -> Option<String> {
    match e {
        End::Ref(r) if r.kind == kind => id_of(r),
        _ => None,
    }
}

/// A line that carries the source of an inherited number (Langage 4.2.j, [Proposed]): a count `[compte x=n@…]`, or
/// a bound `≥120h@empreinte:…` / `@marqueur:…`.
pub fn inherits(body: &Body) -> bool {
    let Body::Edge { quals, .. } = body else { return false };
    quals.iter().any(|q| match q {
        Qual::Count { source, .. } => source.is_some(),
        Qual::Bound { value, .. } => value.split_once('@').is_some_and(|(_, s)| ["empreinte:", "marqueur:", "règle:", "regle:"].iter().any(|p| s.starts_with(p))),
        _ => false,
    })
}

/// The points of the lines `remit` holds back: the inherited numbers, until a field carries their source (O24).
pub fn held_back(block: &Block) -> Vec<usize> {
    block.lines().filter(|(_, _, b)| inherits(b)).map(|(p, _, _)| p).collect()
}

/// **A block is a lot** (the compiler plans, the guardian executes). The rows of a text,
/// grouped as the guardian should write them: **one lot per block** of the Langage (C.1: a blank line closes a block,
/// each block is a system), in the order written. A lot is what one `record_append_batch` carries: written
/// atomically, sealed once. The measure that founds it (2 000 Traces): 41 rows per
/// second one line per call, 487 by lots of 10, 1 011 by lots of 100, 7 018 by lots of 1 000.
///
/// What it does NOT do: it opens no file, forms no wire record (the holder and the table are the port's), and it
/// holds back, like [`remit`], a line that carries the source of an inherited number. A block of `[supposé]`,
/// `[à-blanc]`, `[cible]` or `[issue …]` writes nothing (§ 6.8, Rule 4.1.g): it gives no lot.
pub fn lots(block: &Block) -> Vec<Vec<Remit>> {
    let mut out = Vec::new();
    let mut cur: Vec<Item> = Vec::new();
    let mut silent = false;
    let flush = |cur: &mut Vec<Item>, silent: &mut bool, out: &mut Vec<Vec<Remit>>| {
        if !cur.is_empty() && !*silent {
            let (rows, _) = remit(&Block { items: std::mem::take(cur), names: block.names.clone() });
            if !rows.is_empty() {
                out.push(rows);
            }
        }
        cur.clear();
        *silent = false;
    };
    for it in &block.items {
        match it {
            Item::Break => flush(&mut cur, &mut silent, &mut out),
            Item::Decl(g) => {
                if g.iter().any(|x| matches!(x.word.as_str(), "supposé" | "à-blanc" | "cible" | "issue")) {
                    silent = true;
                }
                cur.push(it.clone());
            }
            _ => cur.push(it.clone()),
        }
    }
    flush(&mut cur, &mut silent, &mut out);
    out
}

/// The lines of a block → the rows' fields, in the order written, and the instance names by
/// identifier (the `names` of `facts::from_json`).
pub fn remit(block: &Block) -> (Vec<Remit>, BTreeMap<String, String>) {
    let mut out: Vec<Remit> = Vec::new();
    let mut by_id: BTreeMap<String, usize> = BTreeMap::new();
    // a Trace that ends on a Friction: the Friction's trace_ids
    let mut born_of: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for item in &block.items {
        let Item::Line { body, .. } = item else { continue };
        if let Body::Edge { edge: Edge { kind: Kind::Trace, id: Some(Slot::Given(t)), .. }, to: Some(End::Ref(Ref { kind: Kind::Friction, id: Slot::Given(f) })), .. } = body {
            born_of.entry(f.clone()).or_default().push(t.clone());
        }
    }
    // § 6.8: a block under `[supposé]`, `[à-blanc]` or `[cible]` writes nothing — its lines are never remitted; nor an
    // issue not chosen (Rule 4.1.g [Proposed])
    // (found by the lot 10 c review,: they were). The group holds within its block (C.1): a blank line ends it.
    let mut silent = false;
    for item in &block.items {
        match item {
            Item::Break => silent = false,
            Item::Decl(g) if g.iter().any(|x| matches!(x.word.as_str(), "supposé" | "à-blanc" | "cible" | "issue")) => silent = true,
            _ => {}
        }
        if silent && matches!(item, Item::Line { .. }) {
            continue;
        }
        // v26 (O24): a line carrying the source of an inherited number is read, judged and drawn, never remitted —
        // the collections have no field for the source, and a row without it would say the number was computed here
        if let Item::Line { body, .. } = item {
            if inherits(body) {
                continue;
            }
        }
        match item {
            Item::Line { body, .. } => {
                let (collection, op, f) = match body {
                    Body::Edge { from, edge, to, quals, .. } => {
                        let mut f = Map::new();
                        let mut withdrawn = false;
                        if let Some(Slot::Given(id)) = &edge.id {
                            f.insert("id".into(), json!(id));
                        }
                        let action = edge.action.as_ref().and_then(Slot::given).map(|a| json!(a.to_string()));
                        let coll = match edge.kind {
                            Kind::Trace => {
                                if let Some(a) = end_id(from, Kind::Agent) {
                                    f.insert("agent_id".into(), json!(a));
                                }
                                if let Some(i) = to.as_ref().and_then(|t| end_id(t, Kind::Idea)) {
                                    f.insert("idea_id".into(), json!(i));
                                }
                                if let Some(v) = action {
                                    f.insert("verb_id".into(), v);
                                }
                                if let Some(a) = &edge.act {
                                    f.insert("action".into(), json!(act_code(a)));
                                }
                                let mut origins = Vec::new();
                                for q in quals {
                                    match q {
                                        Qual::Skill(s) => {
                                            f.insert("skill_id".into(), json!(s));
                                        }
                                        Qual::Origin(o) => origins.push(json!(o)),
                                        Qual::Degree(d) => {
                                            f.insert("threshold".into(), json!(d));
                                        }
                                        Qual::ValidatedBy(h) => {
                                            f.insert("validated_by".into(), json!(h));
                                        }
                                        Qual::RefusedBy(h) => {
                                            f.insert("refused_by".into(), json!(h));
                                        }
                                        // ∅h is the Retract op itself: no field
                                        Qual::WithdrawnBy(_) => withdrawn = true,
                                        Qual::Outcome(o) => {
                                            f.insert("outcome".into(), json!(o));
                                        }
                                        // the palindrome is drawn beside the proposal, not a field
                                        Qual::Modality(_) | Qual::Partner(_) | Qual::Count { .. } | Qual::WithdrawWithin { .. } | Qual::IdeaRef(_) | Qual::Hole | Qual::DegreeHole | Qual::Bound { .. } | Qual::Amount(_) | Qual::Palindrome(_) => {}
                                    }
                                }
                                if !origins.is_empty() {
                                    f.insert("derived_from".into(), Value::Array(origins));
                                }
                                "trace"
                            }
                            Kind::Skill => {
                                if let Some(a) = end_id(from, Kind::Agent) {
                                    f.insert("agent_id".into(), json!(a));
                                }
                                if let Some(i) = to.as_ref().and_then(|t| end_id(t, Kind::Idea)) {
                                    f.insert("idea_id".into(), json!(i));
                                }
                                if let Some(v) = action {
                                    f.insert("verb_id".into(), v);
                                }
                                for q in quals {
                                    match q {
                                        Qual::Modality(m) => { f.insert("modality".into(), json!(m)); }
                                        Qual::WithdrawnBy(_) => withdrawn = true,
                                        _ => {}
                                    }
                                }
                                "skill"
                            }
                            Kind::Threshold => {
                                if let Some(m) = to.as_ref().and_then(|t| end_id(t, Kind::Modality)) {
                                    f.insert("modality".into(), json!(m));
                                }
                                // the deadline (a date) and the budget (hours) of C.2 n° 3
                                for q in quals {
                                    if let Qual::Bound { ge: false, value } = q {
                                        if is_date(value) {
                                            f.insert("deadline".into(), json!(value));
                                        } else if let Some(h) = value.strip_suffix('h').and_then(|h| h.replace(',', ".").parse::<f64>().ok()) {
                                            f.insert("budget_hours".into(), json!(h));
                                        }
                                    }
                                }
                                match end_id(from, Kind::Agent) {
                                    Some(a) => {
                                        f.insert("agent_id".into(), json!(a));
                                        if let Some(Qual::IdeaRef(i)) = quals.iter().find(|q| matches!(q, Qual::IdeaRef(_))) {
                                            f.insert("idea_id".into(), json!(i));
                                        }
                                    }
                                    None => {
                                        if let Some(i) = end_id(from, Kind::Idea) {
                                            f.insert("idea_id".into(), json!(i));
                                        }
                                    }
                                }
                                "threshold"
                            }
                            Kind::Perspective => {
                                if let Some(i) = end_id(from, Kind::Idea) {
                                    f.insert("idea_id".into(), json!(i));
                                }
                                "perspective"
                            }
                            _ => continue,
                        };
                        // ∅h withdraws the row (4.1.c): the guardian keeps it in the journal, as a retraction
                        let op = if withdrawn { "retract" } else { "put" };
                        (coll, op, f)
                    }
                    Body::Junction { head, branches, measure } => {
                        let Some(hid) = id_of(head) else { continue };
                        match head.kind {
                            Kind::Friction => {
                                let mut f = Map::new();
                                f.insert("id".into(), json!(hid));
                                let pick = |k: Kind| -> Vec<Value> { branches.iter().filter(|b| b.kind == k).filter_map(id_of).map(Value::String).collect() };
                                let agents = pick(Kind::Agent);
                                if !agents.is_empty() {
                                    f.insert("agent_ids".into(), Value::Array(agents));
                                }
                                if let Some(i) = pick(Kind::Idea).into_iter().next() {
                                    f.insert("idea_id".into(), i);
                                }
                                let skills = pick(Kind::Skill);
                                if !skills.is_empty() {
                                    f.insert("skill_ids".into(), Value::Array(skills));
                                }
                                if let Some(ts) = born_of.get(&hid) {
                                    f.insert("trace_ids".into(), json!(ts));
                                }
                                ("friction", "put", f)
                            }
                            Kind::Modality => {
                                let ideas: Vec<String> = branches.iter().filter(|b| b.kind == Kind::Idea).filter_map(id_of).collect();
                                if ideas.is_empty() {
                                    let mut f = Map::new();
                                    f.insert("id".into(), json!(hid));
                                    ("modality", "put", f)
                                } else {
                                    // a branch is added by `join`, withdrawn by `unjoin` (∅h); ✓h and ✗h say who measured it
                                    let op = if matches!(measure, Some(Qual::WithdrawnBy(_))) { "unjoin" } else { "join" };
                                    for i in ideas {
                                        let mut f = Map::new();
                                        f.insert("id".into(), json!(hid));
                                        f.insert("idea_ids".into(), json!([i]));
                                        match measure {
                                            Some(Qual::ValidatedBy(h)) => {
                                                f.insert("validated_by".into(), json!(h));
                                            }
                                            Some(Qual::RefusedBy(h)) => {
                                                f.insert("refused_by".into(), json!(h));
                                            }
                                            // ∅h is the unjoin itself
                                            _ => {}
                                        }
                                        out.push(Remit { collection: "modality", op, fields: f });
                                    }
                                    continue;
                                }
                            }
                            _ => continue,
                        }
                    }
                    _ => continue,
                };
                if let Some(id) = f.get("id").and_then(Value::as_str) {
                    by_id.insert(id.to_string(), out.len());
                }
                out.push(Remit { collection, op, fields: f });
            }
            // the declarations remit nothing: they are the Langage's, not the guardian's
            Item::Decl(_) | Item::Gate(_) | Item::Cartouche(_) | Item::Break => {}
            Item::Facing { id, text } => {
                if let Some(&k) = by_id.get(id) {
                    let t = text.trim().trim_start_matches('«').trim_end_matches('»').trim();
                    out[k].fields.insert("facing".into(), json!(t));
                }
            }
            Item::Header(h) => out.extend(functions_of(h)),
            Item::Vocabulary(_) => {}
        }
    }
    let names = block.names.iter().map(|((_, id), n)| (id.clone(), n.clone())).collect();
    (out, names)
}

/// The rows' fields as the lines carry them: each `keeper.fields` of the receipts reduced to what
/// a line draws, identifiers as the Langage writes them, the Idea in its Modality as a `join`. The
/// parity test compares this with [`remit`].
pub fn drawn_fields(receipts: &[Value]) -> Vec<Remit> {
    use crate::facts::ident_of;
    let mut sorted: Vec<&Value> = receipts.iter().collect();
    sorted.sort_by_key(|r| r["keeper"]["seq"].as_u64().unwrap_or(0));
    let trace_to_friction: Vec<String> = sorted
        .iter()
        .filter(|r| r["keeper"]["collection"] == "friction")
        .flat_map(|r| r["keeper"]["fields"]["trace_ids"].as_array().cloned().unwrap_or_default())
        .filter_map(|v| v.as_str().map(ident_of))
        .collect();
    let mut out = Vec::new();
    for r in sorted {
        let k = &r["keeper"];
        let Some(f) = k["fields"].as_object() else { continue };
        if k["op"] == "retract" {
            continue;
        }
        let coll = k["collection"].as_str().unwrap_or("");
        let collection: &'static str = match coll {
            "trace" => "trace",
            "skill" => "skill",
            "threshold" => "threshold",
            "friction" => "friction",
            "modality" => "modality",
            "idea" => "idea",
            "perspective" => "perspective",
            "agent" => "agent",
            _ => continue,
        };
        if collection == "agent" {
            continue; // an Agent is drawn by its name alone, at its first appearance
        }
        let mut g = Map::new();
        for (key, v) in f {
            if NOT_DRAWN.contains(&(collection, key.as_str())) {
                continue;
            }
            let v = match v {
                Value::String(s) if key.ends_with("id") && key != "verb_id" => json!(ident_of(s)),
                Value::Array(a) => Value::Array(a.iter().map(|x| x.as_str().map_or(x.clone(), |s| json!(ident_of(s)))).collect()),
                other => other.clone(),
            };
            g.insert(key.clone(), v);
        }
        if collection == "trace" && g.get("id").and_then(Value::as_str).is_some_and(|t| trace_to_friction.iter().any(|x| x == t)) {
            g.remove("idea_id");
        }
        if collection == "idea" {
            // the Idea in its Modality is the Modality's branch
            if let (Some(i), Some(m)) = (g.get("id").cloned(), g.get("modality").and_then(Value::as_str).map(ident_of)) {
                let mut j = Map::new();
                j.insert("id".into(), json!(m));
                j.insert("idea_ids".into(), json!([i]));
                out.push(Remit { collection: "modality", op: "join", fields: j });
            }
            continue;
        }
        if collection == "modality" {
            if let Some(ids) = g.remove("idea_ids").and_then(|v| v.as_array().cloned()) {
                let m = g.get("id").cloned().unwrap_or(json!("x"));
                for i in ids {
                    let mut j = Map::new();
                    j.insert("id".into(), m.clone());
                    j.insert("idea_ids".into(), json!([i]));
                    out.push(Remit { collection: "modality", op: "join", fields: j });
                }
                continue;
            }
        }
        out.push(Remit { collection, op: "put", fields: g });
    }
    out
}

/// The machine that speaks the developer's Map (`[sdk]`), and the form of a function's voice in it: `i` and the
/// function's token, 16 lowercase hexadecimal digits (the Map's salt).
const SDK: &str = "sdk";

/// A voice of the Map: `i` and a token. Any other voice of `[sdk]` (an architecture schema's) is not a function.
pub fn function_token(voice: &str) -> Option<&str> {
    let t = voice.strip_prefix('i')?;
    (t.len() == 16 && t.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).then_some(t)
}

/// ** · the SDK's `Function`, outside the canvas of the eight.** The Map's lines remit the graph of the
/// code, with no new form: `[sdk] [voix iA iB …]` is a `put` of one row per voice (`id` = the token);
/// `[sdk.iA → sdk.iB]` is a `join` of `B` into `A`'s `calls`. Withdrawing an edge has no line: a function that
/// leaves the code is retracted whole, by the post.
fn functions_of(h: &Header) -> Vec<Remit> {
    let mut out = Vec::new();
    let Speaker::Machine(from) = &h.from else { return out };
    match &h.to {
        None if from == SDK => {
            for g in h.groups.iter().filter(|g| g.word == "voix") {
                for t in g.args.split_whitespace().filter_map(function_token) {
                    let mut f = Map::new();
                    f.insert("id".into(), json!(t));
                    out.push(Remit { collection: "function", op: "put", fields: f });
                }
            }
        }
        Some((Arrow::Call, Speaker::Machine(to), None)) => {
            let voice = |m: &str| m.strip_prefix("sdk.").and_then(function_token).map(str::to_string);
            if let (Some(a), Some(b)) = (voice(from), voice(to)) {
                let mut f = Map::new();
                f.insert("id".into(), json!(a));
                f.insert("calls".into(), json!([b]));
                out.push(Remit { collection: "function", op: "join", fields: f });
            }
        }
        _ => {}
    }
    out
}

/// The rows of `Function` (`{id, calls?}`, as the keeper folds them) → the fields their lines carry, in the order
/// [`crate::facts::function_lines`] draws them: the voices, then each call. The parity test compares this with
/// [`remit`].
pub fn function_fields(rows: &[Value]) -> Vec<Remit> {
    let (voices, calls) = crate::facts::function_graph(rows);
    let mut out: Vec<Remit> = voices
        .iter()
        .map(|t| Remit { collection: "function", op: "put", fields: Map::from_iter([("id".to_string(), json!(t))]) })
        .collect();
    for (a, b) in calls {
        let f = Map::from_iter([("id".to_string(), json!(a)), ("calls".to_string(), json!([b]))]);
        out.push(Remit { collection: "function", op: "join", fields: f });
    }
    out
}

/// A date as the Langage writes it (4.1.i): `2026-12-01`, an hour by `T09:30`, in UTC.
fn is_date(v: &str) -> bool {
    let b = v.as_bytes();
    let day = b.len() >= 10 && b[..10].iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() });
    day && (b.len() == 10 || (b.len() == 16 && b[10] == b'T' && b[13] == b':' && [11, 12, 14, 15].iter().all(|i| b[*i].is_ascii_digit())))
}
