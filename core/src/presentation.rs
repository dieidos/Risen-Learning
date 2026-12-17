//! Prepare anonymous requests and interpret replies locally. Only the request crosses the wire.
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const NODES: usize = 4096;
pub const EDGES: usize = 16384;
pub const VERDICTS: usize = 12;

type Edge = (String, String);

/// The Map's call graph in the code's tokens: walked edges, deduced edges (seen by the index, never walked), and the
/// entries (where the runs come in, the doors, the Ideas called from the outside). An Idea is said by its place.
fn graph_of(facts: &serde_json::Value) -> (Vec<Edge>, Vec<Edge>, BTreeSet<String>) {
    let code = &facts["code"];
    let at = |t: &str| code["places"][t].as_str().unwrap_or(t).to_owned();
    let pairs = |v: &serde_json::Value| -> Vec<Edge> {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| Some((at(e[0].as_str()?), at(e[1].as_str()?))))
            .filter(|(a, b)| a != b)
            .collect()
    };
    let walked: BTreeSet<Edge> = pairs(&facts["graph"])
        .into_iter()
        .chain(pairs(&facts["flows"]))
        .collect();
    let deduced: BTreeSet<Edge> = pairs(&code["deduced"])
        .into_iter()
        .filter(|e| !walked.contains(e))
        .collect();
    let called: BTreeSet<&String> = walked.iter().map(|(_, b)| b).collect();
    let mut entries: BTreeSet<String> = walked
        .iter()
        .map(|(a, _)| a)
        .filter(|a| !called.contains(a))
        .cloned()
        .collect();
    entries.extend(
        facts["callers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c[0].as_str())
            .map(at),
    );
    entries.extend(
        code["doors"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|d| d.as_str())
            .map(at),
    );
    (
        walked.into_iter().collect(),
        deduced.into_iter().collect(),
        entries,
    )
}

fn drawn(below: usize) -> Result<usize, &'static str> {
    let mut bytes = [0; 8];
    loop {
        getrandom::getrandom(&mut bytes).map_err(|_| "RANDOM")?;
        let n = u64::from_le_bytes(bytes);
        let bound = below as u64;
        if n >= bound.wrapping_neg() % bound {
            return Ok((n % bound) as usize);
        }
    }
}

fn fresh_ref() -> Result<String, &'static str> {
    let mut bytes = [0; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| "RANDOM")?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// The held request that presents the graph to the engine (one, or none), at most twelve never-reached functions, and
/// the numbering it was drawn with (number → token, kept here). Every request numbers the nodes anew, in an order drawn
/// at random, under a `ref` drawn for it alone, its edges in an order drawn too within the walked and the deduced. No
/// name, no path, no text of the code leaves; the graph's shape does, under numbers drawn anew for each request, and the
/// door keeps nothing of it.
///
/// # Errors
/// `RANDOM` when the system gives no randomness; `MAP_MALFORMED` for facts that are not JSON.
pub fn silo_requests(
    facts: &str,
    unreached: &[String],
) -> Result<Vec<(serde_json::Value, Vec<String>)>, &'static str> {
    let facts: serde_json::Value = serde_json::from_str(facts).map_err(|_| "MAP_MALFORMED")?;
    let (walked, deduced, entries) = graph_of(&facts);
    let mut seen = BTreeSet::new();
    let asked: Vec<&String> = unreached
        .iter()
        .filter(|t| !entries.contains(*t) && seen.insert(*t))
        .collect();
    let nodes: BTreeSet<&String> = walked
        .iter()
        .chain(&deduced)
        .flat_map(|(a, b)| [a, b])
        .chain(&entries)
        .chain(asked.iter().copied())
        .collect();
    if asked.is_empty()
        || entries.is_empty()
        || nodes.len() > NODES
        || walked.len() + deduced.len() > EDGES
    {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for chunk in asked.chunks(VERDICTS).take(1) {
        // one request, its first twelve: the others stay to look at, said
        let mut order: Vec<String> = nodes.iter().map(|t| (*t).clone()).collect();
        for i in (1..order.len()).rev() {
            order.swap(i, drawn(i + 1)?);
        }
        let number: BTreeMap<&str, usize> = order
            .iter()
            .enumerate()
            .map(|(n, t)| (t.as_str(), n))
            .collect();
        // each group in a drawn order; the deduced stay one range of indices
        let mut edges: Vec<[usize; 2]> = Vec::with_capacity(walked.len() + deduced.len());
        for group in [&walked, &deduced] {
            let mut part: Vec<[usize; 2]> = group
                .iter()
                .map(|(a, b)| [number[a.as_str()], number[b.as_str()]])
                .collect();
            for i in (1..part.len()).rev() {
                part.swap(i, drawn(i + 1)?);
            }
            edges.extend(part);
        }
        let mut entry: Vec<usize> = entries.iter().map(|t| number[t.as_str()]).collect();
        entry.sort_unstable();
        let request = serde_json::json!({
            "type": "graph", "context": "personal", "ref": fresh_ref()?, "nodes": order.len(), "edges": edges,
            "entries": entry, "unreached": chunk.iter().map(|t| number[t.as_str()]).collect::<Vec<_>>(),
            "deduced": (walked.len()..walked.len() + deduced.len()).collect::<Vec<_>>(),
        });
        out.push((request, order));
    }
    Ok(out)
}

/// Match only verdicts for the nodes actually presented, under the same reference.
pub fn graph_reply(
    req: &Value,
    order: &[String],
    got: &Value,
    head: &[(String, String)],
    ids: Vec<String>,
) -> Option<Value> {
    let mut proven = Vec::new();
    let mut not_silo = Vec::new();
    let mut unasked = None;
    if req.is_null() {
        unasked =
            Some("no entry seen, or a graph beyond the engine's bounds: not presented".to_owned());
    } else {
        if req["ref"].as_str()? != got["ref"].as_str()? {
            return None;
        }
        let asked = req["unreached"].as_array()?;
        let mut words = BTreeMap::new();
        for v in got["verdicts"].as_array().into_iter().flatten() {
            if !asked.contains(&v["node"]) {
                continue;
            }
            let node = usize::try_from(v["node"].as_u64()?).ok()?;
            if words.insert(order.get(node)?, v["word"].as_str()).is_some() {
                return None;
            }
        }
        for (token, id) in head {
            match words.get(token) {
                Some(Some("sure")) => proven.push(id),
                Some(Some("raised_hand")) => not_silo.push(id),
                _ => {}
            }
        }
        let beyond = head.len().saturating_sub(asked.len());
        if beyond > 0 {
            unasked = Some(format!(
                "{beyond} beyond the engine's {VERDICTS} per request: not presented"
            ));
        }
    }
    let pending: Vec<_> = ids
        .iter()
        .filter(|i| !proven.contains(i) && !not_silo.contains(i))
        .collect();
    Some(json!({"proven":proven,"not_silo":not_silo,"to_look_at":pending,"unasked":unasked}))
}

const GAMES: usize = 32;
const JOURNEY: usize = 256;

#[derive(Debug)]
pub struct Games {
    pub request: Value,
    pub by_ref: BTreeMap<String, String>,
    pub by_number: Vec<String>,
}

/// Each row is a trial label, a local function token and its output shape.
pub fn trial_games(
    rows: &[(String, String, String)],
    verdicts: &BTreeMap<String, bool>,
) -> (Option<Games>, Option<String>) {
    let mut order = Vec::new();
    let mut grouped = BTreeMap::new();
    for (label, idea, shape) in rows {
        if !grouped.contains_key(label) {
            order.push(label.clone());
        }
        grouped
            .entry(label)
            .or_insert_with(Vec::new)
            .push((idea, shape));
    }
    if order.is_empty() {
        return (None, None);
    }
    let steps = rows.len();
    if order.len() > GAMES || steps > JOURNEY {
        return (None, Some(format!("The engine was not asked: {} trials, {steps} steps; at most {GAMES} trials and {JOURNEY} steps", order.len())));
    }
    let tokens: Vec<_> = rows
        .iter()
        .map(|r| &r.1)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let shuffled = |n: usize| -> Option<Vec<usize>> {
        let mut out: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            out.swap(i, drawn(i + 1).ok()?);
        }
        Some(out)
    };
    let (Some(numbering), Some(placing)) = (shuffled(tokens.len()), shuffled(order.len())) else {
        return (None, None);
    };
    let by_number: Vec<String> = numbering.iter().map(|&i| tokens[i].clone()).collect();
    let number = |token: &str| by_number.iter().position(|t| t == token).unwrap_or(0);
    let Ok(refs) = order
        .iter()
        .map(|_| fresh_ref())
        .collect::<Result<Vec<String>, _>>()
    else {
        return (None, None);
    };
    let games: Vec<serde_json::Value> = placing
        .iter()
        .map(|&k| {
            let mut steps: Vec<serde_json::Value> = grouped[&order[k]]
                .iter()
                .map(|(idea, shape)| {
                    serde_json::json!({
                        "moves": [number(idea)],
                        "shape": crate::tree::shape_vector(shape).to_vec(),
                        "won": false,
                    })
                })
                .collect();
            if let Some(last) = steps.last_mut() {
                last["won"] =
                    serde_json::Value::Bool(verdicts.get(&order[k]).copied().unwrap_or(false));
            }
            serde_json::json!({ "ref": refs[k], "steps": steps })
        })
        .collect();
    let request = serde_json::json!({
        "type": "game", "context": "personal", "moves": tokens.len(), "present": refs[order.len() - 1], "games": games,
    });
    let by_ref = refs.iter().cloned().zip(order.iter().cloned()).collect();
    (
        Some(Games {
            request,
            by_ref,
            by_number,
        }),
        None,
    )
}

/// What the engine said of the trials, in the names known here alone (B4): the trial the last one looks like and how
/// it ended; the trials the engine proposes, said by the functions they call, never played.
pub fn games_said(got: &Value, by_ref: &BTreeMap<String, String>, names: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let seen = &got["anticipation"];
    if let (Some("analogue"), Some(game), Some(at)) = (
        seen["word"].as_str(),
        seen["game"].as_str(),
        seen["at"].as_u64(),
    ) {
        if let Some(label) = by_ref.get(game) {
            let ended = if seen["won"].as_bool() == Some(true) {
                "won"
            } else {
                "lost"
            };
            out.push(format!("  The last trial looks like '{label}' at its step {}; that trial was {ended}: to look at", at.saturating_add(1)));
        }
    }
    let proposals: Vec<&serde_json::Value> = got["simulation"]["proposals"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p.is_object() && p["seen"].as_bool() != Some(true))
        .collect();
    if !proposals.is_empty() {
        out.push(format!(
            "  The engine proposes {} trial(s) to play here; the engine plays none:",
            proposals.len()
        ));
        for p in proposals {
            let moves: Vec<String> = p["moves"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(serde_json::Value::as_u64)
                .filter_map(|m| names.get(usize::try_from(m).ok()?))
                .cloned()
                .collect();
            out.push(format!("    - {}", moves.join(" → ")));
        }
    }
    out
}

/// JSON boundary for the two foreign language bindings. Tables stay local.
pub fn prepare(kind: &str, data: &str) -> Option<String> {
    let out = match kind {
        "graph" => {
            let (facts, tokens): (Value, Vec<String>) = serde_json::from_str(data).ok()?;
            json!(silo_requests(&facts.to_string(), &tokens).ok()?)
        }
        "game" => {
            let (rows, verdicts): (Vec<(String, String, String)>, BTreeMap<String, bool>) =
                serde_json::from_str(data).ok()?;
            let (games, why) = trial_games(&rows, &verdicts);
            json!([games.map(|g| (g.request, g.by_ref, g.by_number)), why])
        }
        _ => return None,
    };
    Some(out.to_string())
}

pub fn reply(kind: &str, data: &str) -> Option<String> {
    let out = match kind {
        "graph" => {
            let (req, order, got, head, ids): (
                Value,
                Vec<String>,
                Value,
                Vec<(String, String)>,
                Vec<String>,
            ) = serde_json::from_str(data).ok()?;
            graph_reply(&req, &order, &got, &head, ids)?
        }
        "game" => {
            let (got, refs, names): (Value, BTreeMap<String, String>, Vec<String>) =
                serde_json::from_str(data).ok()?;
            json!(games_said(&got, &refs, &names))
        }
        _ => return None,
    };
    Some(out.to_string())
}
