//! **L2, the named request compiled**.
//!
//! A call of a named request — its name, its arguments — becomes the keeper's question of
//! `relation()` (`"v": 1`): the registry's template is instantiated (its lines judged, `template.rs`),
//! its line compiled by [`crate::question::question`], and the request's own arguments, which are no
//! place of the Langage (a board, a decision flow, a page), are added under the keeper's keys.
//!
//! - **No voice**: the question carries none; the keeper answers at the firm's right (the cabinet the
//!   call is made for, `relation(cabinet, …)`), as the core's `Tenue` does today.
//! - **What has no question at the keeper** stays the core's, on its fold: the Skills and the
//!   Thresholds (`skills_*`, `threshold`, `expected`) — refused `QUERY_UNKNOWN` here, by name.
//! - **The line does not say everything yet**: `? ⇆?:? ?` reads « the acts », and the board or the
//!   decision flow that narrows it is the request's argument (the board is a field, not a place,
//!   Langage 3.1); the plan is still chosen by that argument, as the core does.
//!
//! The questions are those `magasin_relations.py` asks (its `_ask`), key for key: the parity of the
//! questions is tested; the parity of the answers is the branching's (natives 249 and 250, C.4 n° 12).

use crate::question::{question, Phase, Question};
use crate::rules::Refused;
use crate::template::{instantiate, template_with};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn unknown(m: String) -> Refused {
    Refused::new("QUERY_UNKNOWN", 0, 0, m)
}

/// A named request's call → the keeper's question. `registry` is `named-requests-v1.json`.
pub fn named_question(registry: &Value, name: &str, args: &BTreeMap<String, String>) -> Result<Question, Refused> {
    let entry = registry["requests"]
        .as_array()
        .and_then(|rs| rs.iter().find(|r| r["name"].as_str() == Some(name)))
        .ok_or_else(|| unknown(format!("`{name}` is not in the registry")))?;
    let lines: Vec<&str> = entry["lines"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let t = template_with(entry["header"].as_str(), &lines.join("\n"))?;
    // the line's parameters, and the request's own arguments apart
    let (line_args, own): (BTreeMap<String, String>, BTreeMap<String, String>) = args.iter().map(|(k, v)| (k.clone(), v.clone())).partition(|(k, _)| t.params.contains(k));
    let block = instantiate(&t, &line_args)?;
    // the origins of one act, hop by hop, the depth the request's argument (`lineage_multi@1`)
    if name.starts_with("lineage_multi@") && line_args.contains_key("trace") && !lines.iter().any(|l| l.contains("sauts")) {
        let mut j = json!({"v": 1, "q": "lineage_multi", "id": line_args["trace"]});
        if let Some(p) = own.get("depth").and_then(|v| v.parse::<u64>().ok()) {
            j["depth"] = json!(p);
        }
        return Ok(Question { json: j, phase: Phase::C, side: "trace" });
    }
    // a request of several lines: the keeper answers its first line it has a question for (the act,
    // its Traces); the others stay the core's, on its fold — as `magasin_relations.py` does
    let mut asked = None;
    let mut last = None;
    for (_, h, body) in block.lines() {
        match question(h, body) {
            Ok(q) => {
                asked = Some(q);
                break;
            }
            Err(e) => last = Some(e),
        }
    }
    let mut q = asked.ok_or_else(|| unknown(format!("`{name}`: {}", last.map(|e| e.message).unwrap_or_default())))?;
    let own_str = |k: &str| own.get(k).cloned();
    let own_num = |k: &str| own.get(k).and_then(|v| v.parse::<u64>().ok());
    let kind = q.json["q"].as_str().unwrap_or("").to_string();
    match kind.as_str() {
        // the acts, narrowed by the request's own argument: a board (its chain), or a decision flow
        "traces" => {
            let limit = q.json.get("limit").and_then(Value::as_u64).or(own_num("limit"));
            if name.starts_with("traces_of_decide@") {
                q.json = json!({"v": 1, "q": "decide", "decide": own_str("decide_id").unwrap_or_default()});
                q.phase = Phase::C;
            } else if name.starts_with("traces_on_board@") || name.starts_with("chain_on_board@") {
                let plan = if name.starts_with("chain_on_board@") { "chain" } else { "on_board" };
                q.json = json!({"v": 1, "q": plan, "board": own_str("board_id").unwrap_or_default()});
                if let Some(l) = limit {
                    q.json["limit"] = json!(l);
                }
                q.phase = Phase::P;
            } else if let Some(l) = limit {
                q.json["limit"] = json!(l);
            }
        }
        // the act of a named act: its resume (the line's at @2, the argument's at @1) and its page
        "of_action" => {
            if q.json.get("after").is_none() {
                q.json["after"] = json!(own_str("after").unwrap_or_default());
            }
            if let Some(p) = own_num("page") {
                q.json["page"] = json!(p);
            }
        }
        // the depth: the line's (`≤3sauts`, @2), else the argument's (@1)
        "lineage_multi" => {
            if let (Some(p), true) = (own_num("depth"), q.json.get("depth").is_none()) {
                q.json["depth"] = json!(p);
            }
        }
        _ => {}
    }
    Ok(q)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skill_has_no_question_at_the_keeper() {
        let reg = json!({"requests": [{"name": "skills_by_idea@1", "lines": ["? ⊐?:? Ⓣ$idea"]}]});
        let e = named_question(&reg, "skills_by_idea@1", &[("idea".to_string(), "i".to_string())].into()).unwrap_err();
        assert_eq!(e.code, "QUERY_UNKNOWN");
    }
}
