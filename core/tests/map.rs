//! The Map vectors are what the core says today: facts, Choices, lines, verdicts, thread, and the merged Map.

use risen_learning_core::map::{choices, thread, Facts};
use risen_learning_core::{judge, judged_lines, Context, Ledger, Salt, State, Tree};
use serde_json::Value;

fn vectors() -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../vectors/probe-map-v1.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn played(salt: &Salt, steps: &Value) -> Ledger {
    let mut ledger = Ledger::new(salt.clone());
    for step in steps.as_array().unwrap() {
        if step["do"] == "observe" {
            ledger.observe(step["id"].as_u64().unwrap(), step["key"].as_str().unwrap()).unwrap();
        } else if step["do"] == "enter" {
            let input = Tree::from_json(&step["input"].to_string()).unwrap();
            let context = Context::from_json(&step["context"].to_string()).unwrap();
            ledger.enter(step["key"].as_str().unwrap(), &input, context).unwrap();
        } else {
            let output = Tree::from_json(&step["output"].to_string()).unwrap();
            ledger.leave(step["id"].as_u64().unwrap(), State::Done, Some(&output)).unwrap();
        }
    }
    ledger
}

fn json_of(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn two_days_of_a_shop() {
    let v = vectors();
    let salt = Salt::from_hex(v["salt"].as_str().unwrap()).unwrap();
    let first = played(&salt, &v["day1"]["steps"]);
    let facts1 = first.facts(Some("r1"));
    assert_eq!(json_of(&facts1.to_json()), v["day1"]["facts"]);
    assert_eq!(Facts::from_json(&facts1.to_json()).unwrap(), facts1, "a Map reads back as it was written");
    let open: Vec<Value> = choices(&salt, first.passages(), &facts1, &Facts::default()).iter().map(|c| c.to_value()).collect();
    assert_eq!(Value::Array(open), v["day1"]["choices"]);
    let lines = judged_lines(&facts1).unwrap();
    assert_eq!(lines, v["day1"]["lines"].as_str().unwrap());
    assert!(judge(&lines).iter().all(|(_, level, _)| *level == 'D'), "every line of the Map is decided Dieidos");
    assert_eq!(thread(first.passages(), 2).unwrap(), v["day1"]["thread"]["is"]);

    let second = played(&salt, &v["day2"]["steps"]);
    let open: Vec<Value> = second.choices(&facts1, Some("r2")).iter().map(|c| c.to_value()).collect();
    assert_eq!(Value::Array(open), v["day2"]["choices"]);
    assert_eq!(json_of(&facts1.merged(&second.facts(Some("r2"))).to_json()), v["day2"]["merged"]);
}

#[test]
fn the_same_passages_give_the_same_map() {
    let v = vectors();
    let salt = Salt::from_hex(v["salt"].as_str().unwrap()).unwrap();
    let (a, b) = (played(&salt, &v["day1"]["steps"]), played(&salt, &v["day1"]["steps"]));
    assert_eq!(a.facts(Some("r1")).to_json(), b.facts(Some("r1")).to_json(), "the same inputs must give identical bytes");
    assert_eq!(a.facts(Some("r1")).lines(), b.facts(Some("r1")).lines());
}

#[test]
fn a_committed_map_that_is_not_one_is_refused() {
    assert_eq!(Facts::from_json("{}").unwrap_err().name(), "MAP_MALFORMED");
    assert_eq!(Facts::from_json("not json").unwrap_err().name(), "MAP_MALFORMED");
}

#[test]
fn nothing_new_opens_nothing() {
    let v = vectors();
    let salt = Salt::from_hex(v["salt"].as_str().unwrap()).unwrap();
    let first = played(&salt, &v["day1"]["steps"]);
    let committed = first.facts(Some("r1"));
    assert!(played(&salt, &v["day1"]["steps"]).choices(&committed, Some("r1b")).is_empty(), "the same run again: silence");
}

#[test]
fn a_map_of_some_trials_only_writes_nothing() {
    use risen_learning_core::map::Selection;
    let v = vectors();
    let salt = Salt::from_hex(v["salt"].as_str().unwrap()).unwrap();
    let mut both = played(&salt, &v["day1"]["steps"]);
    // a second trial on the same ledger: only load_order, under another label
    let other = Context { trial: Some("another".to_owned()), ..Context::default() };
    let id = both.enter("shop.load_order", &Tree::from_json(r#"["l",[["i","2"]]]"#).unwrap(), other).unwrap();
    both.leave(id, State::Done, Some(&Tree::from_json(r#"["i","200"]"#).unwrap())).unwrap();
    let before = both.passages().len();

    let whole = both.facts(Some("r1"));
    let only_first = both.facts_of(Some("r1"), &Selection::from_json(r#"{"with": ["two lines"]}"#).unwrap());
    let without_first = both.facts_of(Some("r1"), &Selection::from_json(r#"{"without": ["two lines"]}"#).unwrap());
    assert_eq!(only_first, played(&salt, &v["day1"]["steps"]).facts(Some("r1")), "with: the first trial alone");
    assert_eq!(without_first.ideas.len(), 1, "without: only what the other trial ran");
    assert!(without_first.flows.is_empty());
    assert_ne!(whole, only_first);
    assert_eq!(both.passages().len(), before, "nothing was written");
    assert_eq!(both.facts_of(Some("r1"), &Selection::all()), whole);

    let open = both.choices_of(&Facts::default(), Some("r1"), &Selection::from_json(r#"{"without": ["another"]}"#).unwrap());
    assert!(open.iter().all(|c| c.thread.iter().all(|i| *i <= 7)), "threads keep the run's own numbers");
    assert_eq!(Selection::from_json(r#"{"only": []}"#).unwrap_err().name(), "CONTEXT_MALFORMED");
}

#[test]
fn the_hold_reads_the_point_of_the_first_caller_choice() {
    let v = vectors();
    let salt = Salt::from_hex(v["salt"].as_str().unwrap()).unwrap();
    let first = played(&salt, &v["day1"]["steps"]);
    let open = first.choices(&Facts::default(), Some("r1"));
    let caller = open.iter().find(|c| c.nature == "first_caller" && c.subject[0] == first.idea("shop.load_order")).unwrap();
    assert_eq!(first.caller_point("shop.load_order", "alice"), caller.point, "the hold reads the Choice's own point");
    assert_ne!(first.caller_point("shop.load_order", "agent-a"), caller.point, "another caller, another point");
}

#[test]
fn a_map_of_any_number_of_ideas_is_dieidos() {
    // 9 Ideas, as soon as a real project's tests run: once written 8 + 1, the line of one voice was refused
    for n in 1..=41u64 {
        let mut facts = Facts::default();
        for i in 0..n {
            facts.ideas.insert(format!("{i:016x}"), 1);
        }
        assert!(judged_lines(&facts).is_ok(), "{n} Ideas: {}", facts.lines());
    }
}

#[test]
fn each_choice_says_the_rule_it_breaks() {
    use risen_learning_core::map::replay_of;
    assert_eq!(replay_of("duplicate"), Some("duplicate"));
    assert_eq!(replay_of("repeated_work"), Some("duplicate"));
    assert_eq!(replay_of("changed_trial"), Some("contradiction"));
    assert_eq!(replay_of("bypassed_door"), Some("contradiction"));
    assert_eq!(replay_of("never_reached"), Some("silo"));
    assert_eq!(replay_of("pruning"), Some("silo"));
    for new in ["first_flow", "first_caller", "renamed", "door_named", "door_gone", "raised_hand"] {
        assert_eq!(replay_of(new), None, "{new} is new, for a person to decide");
    }
}

#[test]
fn a_ledger_reads_back_as_it_was_written() {
    let v = vectors();
    let salt = Salt::from_hex(v["salt"].as_str().unwrap()).unwrap();
    let first = played(&salt, &v["day1"]["steps"]);
    let back = Ledger::from_json(salt.clone(), &first.to_json()).unwrap();
    assert_eq!(back.to_json(), first.to_json());
    assert_eq!(back.facts(Some("r1")).to_json(), first.facts(Some("r1")).to_json(), "the last run's Map, without running");
    assert!(Ledger::from_json(salt, "[{\"id\": 2}]").is_err());
}

#[test]
fn a_probe_keeps_its_graph_upstream_and_downstream() {
    // main → handler → total (probed) → tax → rate, and a recursion walk ⇄ visit under it
    let salt = Salt::from_hex(&"11".repeat(32)).unwrap();
    let mut ledger = Ledger::new(salt);
    let id = ledger.enter("total", &Tree::from_json(r#"["l", [["i", "1"]]]"#).unwrap(), Context::default()).unwrap();
    ledger.climb(id, &["handler".to_owned(), "main".to_owned()]).unwrap();
    assert!(ledger.climb(id, &["other".to_owned()]).is_err(), "the stack is read once");
    ledger.observe_call(id, None, "tax").unwrap();
    ledger.observe_call(id, Some("tax"), "rate").unwrap();
    ledger.observe_call(id, None, "walk").unwrap();
    ledger.observe_call(id, Some("walk"), "visit").unwrap();
    ledger.observe_call(id, Some("visit"), "walk").unwrap();
    ledger.leave(id, State::Done, Some(&Tree::from_json(r#"["i", "2"]"#).unwrap())).unwrap();
    assert!(ledger.observe_call(id, None, "late").is_err(), "an ended passage observes nothing more");

    let facts = ledger.facts(None);
    let t = |key: &str| ledger.idea(key);
    let (up, down) = facts.around(&t("total"));
    assert_eq!(up, vec![t("main"), t("handler")], "upstream, from the entry");
    assert_eq!(down.len(), 4);
    assert!(down.contains(&t("rate")) && down.contains(&t("walk")) && down.contains(&t("visit")));
    let ordered = facts.ordered();
    let at = |key: &str| ordered.nodes.iter().position(|n| *n == t(key)).unwrap();
    assert!(at("main") < at("handler") && at("handler") < at("total") && at("total") < at("tax") && at("tax") < at("rate"));
    assert_eq!(ordered.cycles.len(), 1, "the recursion folds into one node");
    let json = json_of(&facts.to_json());
    assert_eq!(json["cycles"].as_array().unwrap().len(), 1);
    assert_eq!(Facts::from_json(&facts.to_json()).unwrap(), facts, "the graph reads back as it was written");
    let lines = judged_lines(&facts).unwrap();
    assert!(lines.starts_with(&format!("[sdk] [voix i{}", t("main"))), "the lines start upstream");
    assert!(!lines.contains(&format!("[sdk.i{} → sdk.i{}]", t("visit"), t("walk"))), "no call inside a folded cycle");
    let back = Ledger::from_json(Salt::from_hex(&"11".repeat(32)).unwrap(), &ledger.to_json()).unwrap();
    assert_eq!(back.facts(None), facts, "the last run keeps the graph");
}
