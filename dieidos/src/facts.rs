//! A receipt's facts → its lines. The facts are the contract `receipt-facts.schema.json`: the engine's half (`certify::receipt_facts`: the seal word, what the receipt attests) and
//! the keeper's half (`row_receipt`: the collection line, its rank, its chained print, the fields
//! Dieidos reads). The lines are drawn from these facts alone, never from the chunks.
//!
//! Each receipt is one line, under a header that carries its seal: `[rang n] [empreinte …] [clé …]`.
//! What a line does not carry is not drawn: an Agent, an Idea outside any Modality, an erased person
//! (`fields: null`) or a retraction come out as their header alone.

use crate::rules::Refused;
use crate::syntax::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Who keeps the lines, and where.
#[derive(Debug, Clone)]
pub struct Context {
    /// `cœur` or `poste` (internal register); `service` (public).
    pub keeper: String,
    /// The cabinet (or, in public, the team), when the caller names it.
    pub cabinet: Option<String>,
}

impl Default for Context {
    fn default() -> Self {
        Context { keeper: "cœur".into(), cabinet: None }
    }
}

/// What the facts give: the block, and the ranks drawn plain — a line whose engine seal does not
/// hold (unverifiable, broken) is merely possible for the reader.
#[derive(Debug, Clone)]
pub struct Drawn {
    pub block: Block,
    pub verified: BTreeSet<usize>,
}

fn bad(m: impl Into<String>) -> Refused {
    Refused::new("ZDR_FIELD_REFUSED", 0, 0, m)
}

/// A keeper's identifier as a Dieidos identifier: lower case, `[a-z0-9-]`; `13` stays `13`, a UUID stays
/// readable; nothing is guessed beyond that (an empty one is `x`).
pub fn ident_of(raw: &str) -> String {
    let mut s = String::new();
    for c in raw.chars().flat_map(char::to_lowercase) {
        let ok = c.is_ascii_lowercase() || c.is_ascii_digit() || crate::parse::is_greek(c);
        if ok {
            s.push(c);
        } else if !s.ends_with('-') {
            s.push('-');
        }
    }
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "x".to_string()
    } else {
        s
    }
}

fn s<'a>(f: &'a Value, k: &str) -> Option<&'a str> {
    f.get(k).and_then(Value::as_str)
}

fn list(f: &Value, k: &str) -> Vec<String> {
    f.get(k)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(ident_of).collect())
        .unwrap_or_default()
}

fn node(kind: Kind, id: Option<&str>) -> End {
    match id {
        Some(i) => End::Ref(Ref { kind, id: Slot::Given(ident_of(i)) }),
        None => End::Hole,
    }
}

fn r(kind: Kind, id: &str) -> Ref {
    Ref { kind, id: Slot::Given(id.to_string()) }
}

/// The receipts (each `{engine?, keeper, joined_by?}`) → their lines, in the journal's order
/// (`seq`). `names` gives instance names by keeper identifier.
pub fn from_facts(receipts: &[Value], names: &BTreeMap<String, String>, ctx: &Context) -> Result<Drawn, Refused> {
    let mut sorted: Vec<&Value> = receipts.iter().collect();
    sorted.sort_by_key(|r| r["keeper"]["seq"].as_u64().unwrap_or(0));
    // a Trace without an Idea arrives on the Friction that names it
    let mut born_of: BTreeMap<String, String> = BTreeMap::new();
    for rc in &sorted {
        let k = &rc["keeper"];
        if s(k, "collection") == Some("friction") {
            if let (Some(f), Some(id)) = (k.get("fields").filter(|f| !f.is_null()), k["fields"]["id"].as_str()) {
                for t in list(f, "trace_ids") {
                    born_of.insert(t, ident_of(id));
                }
            }
        }
    }
    let speaker = Speaker::Machine(ctx.keeper.clone());
    let public = ctx.keeper == "service";
    let mut block = Block::default();
    let mut verified = BTreeSet::new();
    let mut rank = 0usize;
    for rc in sorted {
        let k = rc.get("keeper").ok_or_else(|| bad("a receipt without its keeper"))?;
        let engine = rc.get("engine").filter(|e| !e.is_null());
        // the line's own header (`row_receipt`, Fil 1): its cabinet, its folder; else the caller's
        let head = k.get("header").filter(|h| h.is_object());
        let mut places = Vec::new();
        if let Some(c) = head.and_then(|h| s(h, "cabinet")).or(ctx.cabinet.as_deref()) {
            places.push(if public { Place::Team(ident_of(c)) } else { Place::Cabinet(ident_of(c)) });
        }
        if let Some(d) = head.and_then(|h| s(h, "folder")) {
            places.push(Place::Folder(ident_of(d)));
        }
        let seal = Seal {
            rank: k.get("rank").and_then(Value::as_u64),
            print: s(k, "print").map(str::to_lowercase),
            key: engine
                .and_then(|e| e["attested"]["signer_id"].as_str())
                .map(ident_of),
            // the keeper's row carries no sealing time yet (`record.rs`): `[scellé]` waits for it
            sealed: None,
            point: None,
            // 10 f: the replayer's key, from the guardian's attestation row
            // apart — `keeper.replayed.signer_id` (its `at` and `print` let the replay be checked offline; they are not drawn).
            // Absent, the receipt was not replayed: a field the keeper does not give is never guessed.
            replayed: k.get("replayed").and_then(|r| r["signer_id"].as_str()).map(ident_of),
        };
        let header = Header::of(speaker.clone(), None, places, seal, Marks::default());
        let fields = k.get("fields").filter(|f| !f.is_null() && s(k, "op") != Some("retract"));
        let Some(f) = fields else {
            block.items.push(Item::Header(header));
            continue;
        };
        let id = s(f, "id").map(ident_of);
        let name_of = |kind: Kind, block: &mut Block| {
            if let (Some(i), Some(raw)) = (id.clone(), s(f, "id")) {
                if let Some(n) = names.get(raw) {
                    block.names.insert((kind, i), n.clone());
                }
            }
        };
        let verb = s(f, "verb_id").and_then(|v| v.parse::<u8>().ok()).filter(|v| (1..=ACTIONS).contains(v));
        let body = match s(k, "collection") {
            Some("trace") => {
                name_of(Kind::Trace, &mut block);
                let to = match (s(f, "idea_id"), id.as_ref().and_then(|i| born_of.get(i))) {
                    (Some(i), _) => node(Kind::Idea, Some(i)),
                    (None, Some(fr)) => End::Ref(r(Kind::Friction, fr)),
                    (None, None) => End::Hole,
                };
                let mut quals = Vec::new();
                if let Some(sk) = s(f, "skill_id") {
                    quals.push(Qual::Skill(ident_of(sk)));
                }
                if let Some(o) = list(f, "derived_from").into_iter().next() {
                    quals.push(Qual::Origin(o));
                }
                if let Some(d) = f.get("threshold").and_then(Value::as_u64).filter(|d| *d <= u64::from(MAX_DEGREE)) {
                    quals.push(Qual::Degree(d as u8));
                }
                // the outcome of a folder, on the act that closes it (C.2 n° 3), before the measure (C.6)
                if let Some(o) = s(f, "outcome").filter(|o| matches!(*o, "won" | "lost" | "abandoned")) {
                    quals.push(Qual::Outcome(o.to_string()));
                }
                if let Some(v) = s(f, "validated_by").or_else(|| head.and_then(|h| s(h, "validated_by"))) {
                    quals.push(Qual::ValidatedBy(ident_of(v)));
                }
                let act = s(f, "action").filter(|a| act_known(a)).map(act_name);
                Some(Body::Edge {
                    from: node(Kind::Agent, s(f, "agent_id")),
                    edge: Edge {
                        kind: Kind::Trace,
                        id: Some(id.clone().map_or(Slot::Hole, Slot::Given)),
                        action: verb.map(Slot::Given),
                        act,
                    },
                    to: Some(to),
                    quals,
                    word: None,
                })
            }
            Some("skill") => {
                name_of(Kind::Skill, &mut block);
                Some(Body::Edge {
                    from: node(Kind::Agent, s(f, "agent_id")),
                    edge: Edge {
                        kind: Kind::Skill,
                        id: Some(id.clone().map_or(Slot::Hole, Slot::Given)),
                        action: verb.map(Slot::Given),
                        act: None,
                    },
                    to: Some(node(Kind::Idea, s(f, "idea_id"))),
                    quals: vec![],
                    word: None,
                })
            }
            Some("threshold") => {
                name_of(Kind::Threshold, &mut block);
                let modality = node(Kind::Modality, s(f, "modality"));
                let edge = Edge {
                    kind: Kind::Threshold,
                    id: Some(id.clone().map_or(Slot::Hole, Slot::Given)),
                    action: None,
                    act: None,
                };
                // the deadline and the budget (C.2 n° 3): a bound glued to the Threshold
                let bound = s(f, "deadline")
                    .filter(|d| !d.is_empty() && !d.contains(char::is_whitespace))
                    .map(|d| Qual::Bound { ge: false, value: d.to_string() })
                    .or_else(|| f.get("budget_hours").and_then(Value::as_f64).map(|h| Qual::Bound { ge: false, value: format!("{}h", fmt_hours(h)) }));
                Some(match s(f, "agent_id") {
                    Some(a) => Body::Edge {
                        from: node(Kind::Agent, Some(a)),
                        edge,
                        to: Some(modality),
                        quals: bound.into_iter().chain([Qual::IdeaRef(ident_of(s(f, "idea_id").unwrap_or("x")))]).collect(),
                        word: None,
                    },
                    None => Body::Edge {
                        from: node(Kind::Idea, s(f, "idea_id")),
                        edge,
                        to: Some(modality),
                        quals: bound.into_iter().collect(),
                        word: None,
                    },
                })
            }
            Some("friction") => {
                name_of(Kind::Friction, &mut block);
                let mut branches: Vec<Ref> = list(f, "agent_ids").iter().map(|a| r(Kind::Agent, a)).collect();
                if let Some(i) = s(f, "idea_id") {
                    branches.push(r(Kind::Idea, &ident_of(i)));
                }
                branches.extend(list(f, "skill_ids").iter().map(|x| r(Kind::Skill, x)));
                id.clone().map(|i| Body::Junction { head: r(Kind::Friction, &i), branches, measure: None })
            }
            Some("modality") => {
                name_of(Kind::Modality, &mut block);
                let branches = list(f, "idea_ids").iter().map(|i| r(Kind::Idea, i)).collect();
                // a branch by addition (format v4): `join` says its measure (✓h, ✗h); `unjoin` is ∅h,
                // drawn when the receipt says who withdrew it, else the row is its header alone
                let who = |k: &str| s(f, k).or_else(|| head.and_then(|h| s(h, k))).map(ident_of);
                let measure = match s(k, "op") {
                    Some("join") => who("validated_by").map(Qual::ValidatedBy).or_else(|| who("refused_by").map(Qual::RefusedBy)),
                    Some("unjoin") => match who("validated_by") {
                        Some(h) => Some(Qual::WithdrawnBy(h)),
                        None => {
                            block.items.push(Item::Header(header));
                            continue;
                        }
                    },
                    _ => None,
                };
                id.clone().map(|i| Body::Junction { head: r(Kind::Modality, &i), branches, measure })
            }
            Some("idea") => {
                name_of(Kind::Idea, &mut block);
                match (s(f, "modality"), id.clone()) {
                    // the inclusion: an Idea is drawn inside its Modality
                    (Some(m), Some(i)) => Some(Body::Junction { head: r(Kind::Modality, &ident_of(m)), branches: vec![r(Kind::Idea, &i)], measure: None }),
                    _ => None,
                }
            }
            Some("perspective") => {
                name_of(Kind::Perspective, &mut block);
                Some(Body::Edge {
                    from: node(Kind::Idea, s(f, "idea_id")),
                    edge: Edge { kind: Kind::Perspective, id: Some(id.clone().map_or(Slot::Hole, Slot::Given)), action: None, act: None },
                    to: None,
                    quals: vec![],
                    word: None,
                })
            }
            Some("agent") => {
                name_of(Kind::Agent, &mut block);
                None
            }
            other => return Err(bad(format!("an unknown collection: {other:?}"))),
        };
        match body {
            Some(body) => {
                rank += 1;
                let holds = engine.is_none_or(|e| e["seal"]["word"].as_str() == Some("verified"));
                if holds {
                    verified.insert(rank);
                }
                block.items.push(Item::Line { header, body });
                if let (Some(text), Some(i)) = (s(f, "facing"), id.clone()) {
                    block.items.push(Item::Facing { id: i, text: format!("« {text} »") });
                }
            }
            None => block.items.push(Item::Header(header)),
        }
    }
    // the facts say what the keeper wrote; the grammar still judges it — in the guardian's reading (10 f, with
    // « Volume III »): the facts are the keeper's attestation, which alone may carry `[rejoué …]`
    let text = crate::write(&block, crate::Form::Glyph);
    let judged = crate::lower::parse_journal(&text)?;
    Ok(Drawn { block: judged, verified })
}

/// The contract's fixture form: `{"receipts": [...], "names": {id: name}}`, or one receipt.
pub fn from_json(doc: &Value, ctx: &Context) -> Result<Drawn, Refused> {
    let names: BTreeMap<String, String> = doc
        .get("names")
        .and_then(Value::as_object)
        .map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect())
        .unwrap_or_default();
    match doc.get("receipts").and_then(Value::as_array) {
        Some(rs) => from_facts(rs, &names, ctx),
        None => from_facts(std::slice::from_ref(doc), &names, ctx),
    }
}

/// Hours as the Langage writes them: `40`, `7,5` (the decimal comma of 4.1.h).
fn fmt_hours(h: f64) -> String {
    if h.fract() == 0.0 {
        format!("{}", h as i64)
    } else {
        format!("{h}").replace('.', ",")
    }
}

/// ** · the SDK's `Function` drawn back.** The keeper's rows (`{id, calls?}`, folded: one per function,
/// `calls` its set) → the voices, sorted, and every call between two of them, sorted. A call to a token with no row
/// is not drawn: the graph is what the post holds.
pub fn function_graph(rows: &[Value]) -> (Vec<String>, Vec<(String, String)>) {
    let token = |v: &Value| v.as_str().filter(|t| crate::remit::function_token(&format!("i{t}")).is_some()).map(str::to_string);
    let voices: BTreeSet<String> = rows.iter().filter_map(|r| token(&r["id"])).collect();
    let mut calls = BTreeSet::new();
    for r in rows {
        let Some(a) = token(&r["id"]) else { continue };
        for b in r["calls"].as_array().into_iter().flatten().filter_map(token) {
            if voices.contains(&b) {
                calls.insert((a.clone(), b));
            }
        }
    }
    (voices.into_iter().collect(), calls.into_iter().collect())
}

/// The lines of the developer's Map from the keeper's `Function` rows: `[sdk] [voix iA iB …]`, then
/// `[sdk.iA → sdk.iB]` per call. Order is the reader's: upstream to downstream is computed on reading, never stored
pub fn function_lines(rows: &[Value]) -> String {
    let (voices, calls) = function_graph(rows);
    if voices.is_empty() {
        return String::new();
    }
    let mut out = format!("[sdk] [voix {}]
", voices.iter().map(|t| format!("i{t}")).collect::<Vec<_>>().join(" "));
    for (a, b) in calls {
        out.push_str(&format!("[sdk.i{a} → sdk.i{b}]
"));
    }
    out
}
