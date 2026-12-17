//! the SDK's side: the held function (`use_choice(idea)`) read at the team's door, and the outbox for the plugin. The door is a
//! stand-in that answers in the agreed form.
#![cfg(not(feature = "secure-store"))] // with the secure store built in, `use_map` would read the real one

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use risen_learning::{use_choice, use_idea, Board};
use serde_json::{json, Value};

fn temp(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rl-b2-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn pay(amount: i64) -> String {
    format!("paid {amount}")
}

/// What a held call says when it does not run: its panic, `held: …`; empty when it ran.
fn held<R>(run: impl FnOnce() -> R) -> String {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(_) => String::new(),
        Err(panic) => panic.downcast_ref::<String>().cloned().unwrap_or_default(),
    }
}

#[derive(Default)]
struct Door {
    open: HashMap<String, Value>,
    asked: Vec<Value>,
    fail: bool,
    everyone: bool,
}

fn door(shared: &Arc<Mutex<Door>>) -> impl Fn(&Value) -> Result<Value, String> + Send + Sync + 'static {
    let shared = shared.clone();
    move |req: &Value| {
        let mut d = shared.lock().unwrap();
        d.asked.push(req.clone());
        if d.fail {
            return Err("ENGINE_SILENT".to_owned());
        }
        if d.everyone {
            return Ok(json!({"ideas": {"6": {"open": true}}}));
        }
        let point = req["point"].as_str().unwrap();
        Ok(json!({"ideas": d.open.get(point).cloned().unwrap_or(json!({}))}))
    }
}

#[test]
fn a_caller_is_held_until_the_team_lets_it_in() {
    let repo = temp("held");
    let shared = Arc::new(Mutex::new(Door::default()));
    let p_pay = use_choice(use_idea(pay));
    assert_eq!(held(|| p_pay.impact(1)), "held: pay does not run: no Map is open (use_map())");

    let nobody = Board::open("t", repo.as_path(), None, None, None).unwrap().door(door(&shared));
    assert_eq!(held(|| nobody.run(|| p_pay.impact(1))), "held: pay does not run: no caller (who) to read the door for");

    let board = Board::open("t", repo.as_path(), Some("agent-a"), None, None).unwrap().door(door(&shared));
    assert_eq!(held(|| board.run(|| p_pay.impact(10))), "held: pay does not run for agent-a: nobody has let this caller in yet");
    let caller: Vec<_> = board.found().into_iter().filter(|c| c.nature == "first_caller").collect();
    assert_eq!(caller.len(), 1, "the held call opens its « first caller » Choice");
    assert_eq!(shared.lock().unwrap().asked, vec![json!({"type": "read", "point": caller[0].point})]);
    assert_eq!(board.passages().iter().map(|p| p.state.name()).collect::<Vec<_>>(), ["cancelled"]);
    let box_ = board.outbox(false);
    assert_eq!(box_.len(), 1);
    assert_eq!(box_[0]["content"], format!("a first caller of an Idea of the code (point {})", caller[0].point));
    let keys: Vec<&String> = box_[0]["choice"].as_object().unwrap().keys().collect();
    assert_eq!(keys, ["id", "nature", "point", "trial", "trial_end"]);
    assert!(box_[0]["choice"]["trial"].as_i64().unwrap() > 1_700_000_000_000);

    // a person, not the author, says yes on the Wall
    shared.lock().unwrap().open.insert(caller[0].point.clone(), json!({"6": {"open": true}}));
    let board = Board::open("t", repo.as_path(), Some("agent-a"), None, None).unwrap().door(door(&shared));
    assert_eq!(board.run(|| p_pay.impact(10)), "paid 10");
    board.run(|| p_pay.impact(11));
    let asked = shared.lock().unwrap().asked.len();
    assert_eq!(asked, 2, "the door is read once per point and Board");

    // held by default
    shared.lock().unwrap().open.insert(caller[0].point.clone(), json!({"6": {"open": true}, "13": {"open": false}}));
    let board = Board::open("t", repo.as_path(), Some("agent-a"), None, None).unwrap().door(door(&shared));
    assert!(held(|| board.run(|| p_pay.impact(1))).ends_with("not open under Idea 13"));
    let board = Board::open("t", repo.as_path(), None, None, None).unwrap().door(door(&shared));
    assert!(held(|| board.run(|| p_pay.impact(1))).ends_with("no caller (who) to read the door for"));
    shared.lock().unwrap().fail = true;
    let board = Board::open("t", repo.as_path(), Some("agent-a"), None, None).unwrap().door(door(&shared));
    assert!(held(|| board.run(|| p_pay.impact(1))).ends_with("the approval service did not answer (ENGINE_SILENT)"));
    let plain = Board::open("t", repo.as_path(), Some("agent-a"), None, None).unwrap();
    assert!(held(|| plain.run(|| p_pay.impact(3))).ends_with("no approval service (door)"), "held by default: no approval service");
}

#[test]
fn only_a_call_from_the_outside_asks() {
    let repo = temp("outside");
    let shared = Arc::new(Mutex::new(Door { everyone: true, ..Door::default() }));
    let p_pay = Arc::new(use_idea(pay));
    let inner = p_pay.clone();
    let p_checkout = use_choice(use_idea(move |amount: i64| inner.impact(amount)));
    let board = Board::open("t", repo.as_path(), Some("agent-b"), None, None).unwrap().door(door(&shared));
    assert_eq!(board.run(|| p_checkout.impact(5)), "paid 5");
    assert_eq!(shared.lock().unwrap().asked.len(), 1);
    let pay_token = board.idea(&p_pay.key);
    assert_eq!(board.passages().iter().filter(|p| p.idea == pay_token).count(), 1);
}

#[test]
fn the_outbox_keeps_ranks_and_never_a_label() {
    let repo = temp("outbox");
    let p_pay = use_idea(pay);
    let board = Board::open("t", repo.as_path(), Some("dev-1"), Some("r1"), None).unwrap();
    board.run(|| board.trial("checkout", || p_pay.impact(1)));
    let path = board.save_outbox(false).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    let ranks: HashMap<String, i64> =
        serde_json::from_str(&std::fs::read_to_string(&repo.join(".risen-learning/trials.json")).unwrap()).unwrap();
    assert!(!written.contains("checkout") && ranks.contains_key("checkout"), "the trial's label never leaves");
    assert!(board.outbox(false).iter().all(|e| e["choice"]["trial"] == ranks["checkout"]));
    let next = Board::open("t", repo.as_path(), Some("dev-1"), None, None).unwrap();
    next.run(|| next.trial("next", || p_pay.impact(2)));
    let named = next.outbox(true);
    assert!(named.iter().any(|e| e["content"].as_str().unwrap().contains("pay")));
    assert!(named.iter().any(|e| e["choice"]["trial"].as_i64().unwrap() > ranks["checkout"]));
}
