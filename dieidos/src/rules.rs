//! The rules that are not syntax: the table of pairs, the permitted fields, the call matrix,
//! the bound of a listening, the human gate — each refusal by its name.

use crate::syntax::*;
use serde::{Deserialize, Serialize};
use std::fmt;

/// A refusal, by its name. `line` and `column` are 1-based (0 when it concerns the block).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refused {
    pub code: String,
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl Refused {
    pub fn new(code: &str, line: usize, column: usize, message: impl Into<String>) -> Self {
        Refused {
            code: code.to_string(),
            line,
            column,
            message: message.into(),
        }
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (line {}, column {}): {}", self.code, self.line, self.column, self.message)
    }
}

impl std::error::Error for Refused {}

/// The grammar's own refusals (CDC § 4). The guardian's (`SKILL_TARGET_MISSING`, …) arrive in
/// answers and are carried, never raised here — except `ZDR_FIELD_REFUSED`, the same name on
/// purpose: a field outside the closed list.
pub const REFUSALS: [&str; 16] = [
    "LINE_REFUSED",
    "EDGE_PAIR_REFUSED",
    "ZDR_FIELD_REFUSED",
    "ACTION_OUT_OF_RANGE",
    "DEGREE_OUT_OF_RANGE",
    "NAME_CONFLICT",
    "CROSS_CABINET",
    "CALL_PATH_REFUSED",
    "LISTEN_UNBOUNDED",
    "ENGINE_OUTPUT_REFUSED",
    "PROPOSAL_NOT_VALIDATED",
    "REASON_ORDER",
    "REASON_MISSING",
    "LOCAL_ONLY",
    "REGISTER_MIXED",
    "NAME_INVALID",
];

// ─── The call matrix ────────────────────────────────────────────────────────────────

/// The machines of the internal register.
pub const MACHINES: [&str; 10] = [
    "cœur",
    "poste",
    "trinity",
    "moteur",
    "dehors",
    "lanceur",
    "n8n",
    "navigateur",
    "exploitant",
    // v43: Caddy, the proxy of app.dieidos.io
    "caddy",
];
/// The public register's speakers: `[vous → service]`, `[service]`.
pub const PUBLIC_SPEAKERS: [&str; 2] = ["vous", "service"];

/// Who calls whom (Langage § 0, who can do what). An answer goes back along a call, so
/// `B → A` is permitted wherever `A → B` is. Every path not written here is refused.
const CALLS: [(&str, &str); 12] = [
    ("trinity", "cœur"),
    // the engine is reached only by the core's relay
    ("cœur", "moteur"),
    ("cœur", "poste"),
    ("poste", "cœur"),
    ("humain", "trinity"),
    ("dehors", "trinity"),
    ("lanceur", "cœur"),
    ("n8n", "cœur"),
    ("navigateur", "cœur"),
    ("navigateur", "poste"),
    ("exploitant", "cœur"),
    // v43 (trait 3): Caddy relays the sign-in routes to the core
    ("caddy", "cœur"),
];
/// The order of the layers (4.2.g: the vertical order of the staves is the order of the layers: it is
/// computed), computed from the call matrix: a caller sits above the machine it calls, its depth
/// the longest chain of calls that reaches it. `poste → cœur` is the guardian's answer along the
/// session (`cœur → poste` is the call), so it does not count; a person is at the top. `None` for
/// a name outside the matrix.
pub fn layer(name: &str) -> Option<usize> {
    let name = if name == "humain" || name.starts_with("humain ") { "humain" } else { name };
    let calls: Vec<(&str, &str)> = CALLS.iter().copied().filter(|&e| e != ("poste", "cœur")).collect();
    if name != "humain" && !MACHINES.contains(&name) {
        return None;
    }
    let mut depth: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for _ in 0..calls.len() {
        for &(a, b) in &calls {
            let d = depth.get(a).copied().unwrap_or(0) + 1;
            if depth.get(b).is_none_or(|&x| x < d) {
                depth.insert(b, d);
            }
        }
    }
    Some(depth.get(name).copied().unwrap_or(0))
}

/// A guardian (4.2.g: the guardian's staff is in ink): the core, the poste, and the public
/// register's service — those who write alone, save `local`, which only draws.
pub fn is_guardian(name: &str) -> bool {
    WRITERS.contains(&name) && name != "local"
}

/// Who may write alone, under a header without an arrow: the guardians — and `local`,
/// which only draws.
const WRITERS: [&str; 4] = ["cœur", "poste", "service", "local"];
/// Who may be listened to.
const LISTENED: [&str; 2] = ["cœur", "poste"];

fn name(s: &Speaker) -> &str {
    match s {
        Speaker::Machine(m) => m,
        Speaker::Human(_) => "humain",
    }
}

fn is_public(s: &Speaker) -> bool {
    PUBLIC_SPEAKERS.contains(&name(s))
}

/// Check one header against the matrix.
pub fn check_header(h: &Header, line: usize) -> Result<(), Refused> {
    let from = name(&h.from);
    match &h.to {
        None => {
            if !WRITERS.contains(&from) {
                return Err(Refused::new(
                    "CALL_PATH_REFUSED",
                    line,
                    1,
                    format!("`{from}` does not write alone: only a guardian does"),
                ));
            }
        }
        Some((arrow, to, bound)) => {
            let to = name(to);
            let public = is_public(&h.from) || PUBLIC_SPEAKERS.contains(&to);
            let ok = if public {
                matches!((from, to), ("vous", "service") | ("service", "vous"))
            } else {
                CALLS.iter().any(|&(a, b)| (a, b) == (from, to) || (a, b) == (to, from))
            };
            if !ok {
                return Err(Refused::new(
                    "CALL_PATH_REFUSED",
                    line,
                    1,
                    format!("no path `{from} → {to}` in the call matrix"),
                ));
            }
            match arrow {
                // ⇒ and ↛ are the analysis's to judge (D.1 bis, 4.2.d–e): the old path reads them only
                Arrow::Auth | Arrow::Forbidden => {}
                Arrow::Listen => {
                    if bound.is_none() {
                        return Err(Refused::new(
                            "LISTEN_UNBOUNDED",
                            line,
                            1,
                            "a listening carries its bound in the header",
                        ));
                    }
                    if !(LISTENED.contains(&to) || (public && to == "service")) {
                        return Err(Refused::new(
                            "CALL_PATH_REFUSED",
                            line,
                            1,
                            format!("`{to}` is not listened to: only a guardian is"),
                        ));
                    }
                }
                Arrow::Call => {
                    if bound.is_some() {
                        return Err(Refused::new(
                            "LINE_REFUSED",
                            line,
                            1,
                            "a bound belongs to a listening (`⇢`) only",
                        ));
                    }
                }
            }
        }
    }
    let cabinets = h
        .places
        .iter()
        .filter(|p| matches!(p, Place::Cabinet(_) | Place::Team(_)))
        .count();
    if cabinets > 1 {
        return Err(Refused::new(
            "CROSS_CABINET",
            line,
            1,
            "never two cabinets in one line",
        ));
    }
    let local = from == "local";
    for p in &h.places {
        let wrong = match p {
            Place::Turn(_) | Place::Inner(_) => !local,
            Place::Team(_) => !is_public(&h.from) && !local,
            Place::Cabinet(_) => is_public(&h.from),
            _ => false,
        };
        if wrong {
            return Err(Refused::new(
                "REGISTER_MIXED",
                line,
                1,
                "a place of another register",
            ));
        }
    }
    Ok(())
}

// ─── The table of pairs and the permitted fields ────────────────────────────────────

/// Check one line's body: the pairs, the fields, the engine's two outputs,
/// the human gate, the reasons.
pub fn check_body(h: &Header, b: &Body, line: usize) -> Result<(), Refused> {
    let refuse = |code: &str, msg: String| Err(Refused::new(code, line, 1, msg));
    let from = name(&h.from);
    if from == "moteur" && !matches!(b, Body::Prediction { .. })
        && !matches!(b, Body::Edge { word: Some(_), .. })
    {
        return refuse(
            "ENGINE_OUTPUT_REFUSED",
            "the engine says what a path says, or a decision — nothing else".into(),
        );
    }
    // local: a turn under `[tour …]`, or the inside of an act under `[intérieur …]`
    let inner = h.places.iter().any(|p| matches!(p, Place::Inner(_)));
    if from == "local" && !inner && !matches!(b, Body::Turn { .. }) {
        return refuse("REGISTER_MIXED", "a local block draws turns, or the inside of an act".into());
    }
    match b {
        Body::Edge {
            from: dep,
            edge,
            to,
            quals,
            word,
        } => {
            let (d, a) = (dep.kind(), to.as_ref().and_then(End::kind));
            let pair_ok = match edge.kind {
                Kind::Skill => d.is_none_or(|k| k == Kind::Agent) && a.is_none_or(|k| k == Kind::Idea),
                Kind::Trace => {
                    d.is_none_or(|k| k == Kind::Agent)
                        && a.is_none_or(|k| k == Kind::Idea || k == Kind::Friction)
                }
                Kind::Threshold => {
                    d.is_none_or(|k| k == Kind::Idea || k == Kind::Agent)
                        && a.is_none_or(|k| k == Kind::Modality)
                }
                Kind::Perspective => d.is_none_or(|k| k == Kind::Idea) && to.is_none(),
                _ => false,
            };
            if !pair_ok || (edge.kind != Kind::Perspective && to.is_none()) {
                return refuse(
                    "EDGE_PAIR_REFUSED",
                    format!(
                        "{} does not link {} to {}",
                        edge.kind.glyph(),
                        d.map_or("?", |k| k.glyph()),
                        a.map_or("nothing", |k| k.glyph())
                    ),
                );
            }
            // the permitted fields, edge by edge.
            if edge.act.is_some() && edge.kind != Kind::Trace {
                return refuse("ZDR_FIELD_REFUSED", "a named act is a Trace's field".into());
            }
            if edge.action.is_some() && !matches!(edge.kind, Kind::Trace | Kind::Skill) {
                return refuse(
                    "ZDR_FIELD_REFUSED",
                    format!("{} carries no Action", edge.kind.glyph()),
                );
            }
            for q in quals {
                let permitted = match (edge.kind, q) {
                    (_, Qual::Hole) => true,
                    (Kind::Trace, Qual::DegreeHole) => true,
                    (Kind::Trace, Qual::IdeaRef(_)) => false,
                    (_, Qual::Modality(_) | Qual::Partner(_) | Qual::Count { .. } | Qual::WithdrawWithin { .. }) => edge.kind == Kind::Skill,
                    (Kind::Trace, _) => true,
                    (Kind::Threshold, Qual::IdeaRef(_)) => d == Some(Kind::Agent),
                    // the deadline, the budget, a Threshold's value (4.1.h, 4.1.i)
                    (Kind::Threshold, Qual::Bound { .. }) => true,
                    _ => false,
                };
                if !permitted {
                    return refuse(
                        "ZDR_FIELD_REFUSED",
                        format!("{} does not carry this field", edge.kind.glyph()),
                    );
                }
            }
            if edge.kind == Kind::Threshold
                && d == Some(Kind::Agent)
                && !quals.iter().any(|q| matches!(q, Qual::IdeaRef(_) | Qual::Hole))
            {
                return refuse(
                    "ZDR_FIELD_REFUSED",
                    "an expected level names its reference Idea".into(),
                );
            }
            if word.is_some() && (edge.kind != Kind::Trace || edge.id.is_some()) {
                return refuse(
                    "LINE_REFUSED",
                    "a decision is a proposed Trace, without identifier".into(),
                );
            }
            if let Some(w) = word {
                check_reason(w, line)?;
            }
            // a guardian writing alone gives the identifier; a proposed line is not
            // effective until a named validation made it so.
            let guardian_alone = h.to.is_none() && matches!(from, "cœur" | "poste" | "service");
            if guardian_alone && edge.id.is_none() && edge.kind != Kind::Perspective {
                return refuse(
                    "PROPOSAL_NOT_VALIDATED",
                    "a guardian writes a line with its identifier".into(),
                );
            }
        }
        Body::Junction { head, branches, .. } => {
            for br in branches {
                let ok = match head.kind {
                    Kind::Modality => br.kind == Kind::Idea,
                    Kind::Friction => matches!(br.kind, Kind::Agent | Kind::Idea | Kind::Skill),
                    _ => false,
                };
                if !ok {
                    return refuse(
                        "EDGE_PAIR_REFUSED",
                        format!("{} has no {} branch", head.kind.glyph(), br.kind.glyph()),
                    );
                }
            }
        }
        Body::Prediction {
            agent, idea, words, ..
        } => {
            if agent.kind().is_some_and(|k| k != Kind::Agent)
                || idea.kind().is_some_and(|k| k != Kind::Idea)
            {
                return refuse("LINE_REFUSED", "a path is a person × an Idea".into());
            }
            for (_, w) in words {
                check_reason(w, line)?;
            }
        }
        Body::Turn { .. } => {
            if from != "local" {
                return refuse(
                    "EDGE_PAIR_REFUSED",
                    "a turn is drawn under `[local] [tour …]` only".into(),
                );
            }
        }
        Body::Validation | Body::Refusal | Body::Withdrawal => {
            // a human — `vous`, in the public register
            if !matches!(h.from, Speaker::Human(_)) && from != "vous" {
                return refuse("LINE_REFUSED", "a validation is a human's".into());
            }
        }
        Body::FrictionQuery { .. } | Body::NodeAct { .. } | Body::CollectiveLevel { .. } | Body::Unfold { .. } | Body::Single(_) | Body::Intensification { .. } | Body::Provenance { .. } | Body::Fold { .. } | Body::Vote { .. } => {}
    }
    Ok(())
}

fn check_reason(w: &Word, line: usize) -> Result<(), Refused> {
    if let Some((a, b)) = w.reason() {
        if b <= a {
            return Err(Refused::new(
                "REASON_ORDER",
                line,
                1,
                format!("the reason ({a},{b}) must go further on"),
            ));
        }
    }
    Ok(())
}

/// The block as a whole: one register, never both.
pub fn check_block(block: &Block) -> Result<(), Refused> {
    let mut public = None;
    for (n, h, _) in block.lines() {
        let speakers = std::iter::once(&h.from).chain(h.to.as_ref().map(|t| &t.1));
        for s in speakers {
            let nm = name(s);
            if nm == "local" {
                continue;
            }
            let p = PUBLIC_SPEAKERS.contains(&nm);
            match public {
                None => public = Some(p),
                Some(q) if q != p => {
                    return Err(Refused::new(
                        "REGISTER_MIXED",
                        n,
                        1,
                        "a block is all internal or all public",
                    ))
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// **The gate** a guardian applies to lines it is handed — a LLM's, a client's (usage ⑧:
/// the LLM proposes, the grammar judges). Everything [`crate::parse`] checks, plus: nothing
/// local ever reaches a guardian (the ZDR guard, carried into the language).
pub fn judge(text: &str) -> Result<Block, Refused> {
    gate(crate::parse(text)?)
}

/// The guardian's gate on a block already read (the history reads it by the former reader).
pub fn gate(block: Block) -> Result<Block, Refused> {
    for (n, h, _) in block.lines() {
        if name(&h.from) == "local" {
            return Err(Refused::new(
                "LOCAL_ONLY",
                n,
                1,
                "a local line is drawn, never sent",
            ));
        }
        // the sealing time is the guardian's alone (C.2 n° 7)
        if h.seal.sealed.is_some() || h.seal.point.is_some() || h.seal.replayed.is_some() {
            return Err(Refused::new("SEAL_BY_AUTHOR", n, 1, "`[scellé]` is set by the guardian, never by an author"));
        }
    }
    Ok(block)
}

/// The public register: the guardians and the engine → `service`, the caller →
/// `vous`, `[cabinet c]` → `[équipe c]`. The internal names of the machines never leave.
/// An exchange between two machines of the service reads, in public, as the service writing.
pub fn to_public(block: &Block) -> Block {
    let service = || Speaker::Machine("service".into());
    let you = || Speaker::Machine("vous".into());
    let side = |s: &Speaker| matches!(name(s), "cœur" | "poste" | "moteur" | "service");
    let mut out = block.clone();
    // a person's validation (4.1.c, [Proposed]): in public, « vous » may be a
    // machine, and a machine validates nothing — the bare ✓ under `[humain h → …]` becomes the line it measures, the
    // proposal before it, with its validator named (`[vous → service]   Ⓨa ⇆:3 Ⓣi ✓h`)
    let mut measured: Option<Body> = None;
    for it in out.items.iter_mut() {
        if let Item::Line { header, body } = it {
            match (&header.from, &*body) {
                (_, Body::Edge { .. }) => measured = Some(body.clone()),
                (Speaker::Human(h), Body::Validation) => {
                    if let Some(Body::Edge { from, edge, to, quals, .. }) = measured.take() {
                        let mut quals = quals;
                        quals.push(Qual::ValidatedBy(h.clone()));
                        *body = Body::Edge { from, edge, to, quals, word: None };
                    }
                }
                _ => {}
            }
        }
    }
    for it in out.items.iter_mut() {
        if let Item::Line { header, .. } | Item::Header(header) = it {
            if name(&header.from) == "local" {
                continue;
            }
            let from_service = side(&header.from);
            match header.to.take() {
                None => header.from = if from_service { service() } else { you() },
                Some((arrow, to, bound)) => {
                    // the engine answers through the core's relay, in transit only — in public, the
                    // service answers you, as it did when the engine answered trinity
                    let relayed = name(&header.from) == "moteur" && matches!(name(&to), "cœur" | "coeur");
                    let to_service = side(&to) && !relayed;
                    match (from_service, to_service) {
                        (true, true) => header.from = service(),
                        (true, false) => {
                            header.from = service();
                            header.to = Some((arrow, you(), bound));
                        }
                        // the caller and whom it calls: the developer and the service
                        (false, _) => {
                            header.from = you();
                            header.to = Some((arrow, service(), bound));
                        }
                    }
                }
            }
            for p in header.places.iter_mut() {
                if let Place::Cabinet(c) = p {
                    *p = Place::Team(c.clone());
                }
            }
        }
    }
    out
}
