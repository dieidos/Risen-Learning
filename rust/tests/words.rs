//! The eight words: recording calls and requesting a decision. No indexer, no network: the team's
//! door is a stand-in. See `tests/words_root.rs` (it moves into a repository of its own); the terminal is
//! played by the Python suite (`risen-learning map` is one command).
#![cfg(not(feature = "secure-store"))] // with the secure store built in, `use_map` would read the real one

use std::sync::{Arc, Mutex};

use risen_learning::{use_choice, use_idea, use_map, Board, ChoiceRefused};
use serde_json::{json, Value};

fn temp(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rl-words-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

type Asked = Arc<Mutex<Vec<String>>>;

/// The team's door: what a person decided at each point, or nothing; and the points it was asked.
fn door(decided: Value, fail: bool) -> (impl Fn(&Value) -> Result<Value, String> + Send + Sync + 'static, Asked) {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = asked.clone();
    let read = move |request: &Value| {
        let point = request["point"].as_str().unwrap().to_owned();
        seen.lock().unwrap().push(point.clone());
        if fail {
            return Err("no network".to_owned());
        }
        Ok(json!({"ideas": decided.get(&point).cloned().unwrap_or(json!({}))}))
    };
    (read, asked)
}

fn held<R>(run: impl FnOnce() -> R) -> String {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(_) => String::new(),
        Err(panic) => panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned())).unwrap_or_default(),
    }
}

fn twice(x: i64) -> i64 {
    x * 2
}

fn double(x: i64) -> i64 {
    x + x
}

fn ship(country: Option<String>) -> Result<String, ChoiceRefused> {
    if country.is_none() {
        use_choice("no country: which tax applies?")?;
    }
    Ok("shipped".to_owned())
}

#[test]
fn r69_the_replay_says_the_three_rules_then_what_is_new() {
    let (a, b) = (use_idea(twice), use_idea(double));
    let repo = temp("r69");
    let board = Board::open("t", &repo, None, None, None).unwrap();
    board.run(|| {
        board.trial("doubles", || {
            let map = use_map();
            a.impact(3);
            b.impact(3);
            let replayed = map.simulate();
            assert_eq!(replayed.duplicate.iter().map(|c| c.nature.as_str()).collect::<Vec<_>>(), ["duplicate"]);
            assert!(replayed.contradiction.is_empty() && replayed.silo.is_empty());
            assert_eq!(replayed.code(), 1, "a rule broken: the agent corrects it alone");
            let said = replayed.to_string();
            assert!(said.find("duplicate: 1, to correct") < said.find("contradiction") && said.find("silo") < said.find("Nothing new to decide."), "{said}");
            let before = std::fs::read_dir(repo.join(".risen-learning")).unwrap().count();
            assert!(map.anticipate(&[], &["doubles"]).to_string().starts_with("Anticipated before an agent acts, without doubles (nothing is written)"));
            assert_eq!(std::fs::read_dir(repo.join(".risen-learning")).unwrap().count(), before, "nothing is written");
            assert_eq!(map.anticipate(&["doubles"], &[]).facts, map.facts());
            assert_eq!(map.anticipate(&[], &["twice"]).facts, map.anticipate(&[], &["doubles"]).facts, "a function stands for its trials");
            assert!(held(|| map.anticipate(&[], &[])).contains("only or without"));
            assert!(use_choice(()).is_empty(), "a finding of the rules is never a Choice");
            let ignore = repo.join(".risen-learning").join(".gitignore");
            std::fs::write(&ignore, "own-line\n").unwrap();
            board.save_outbox(false).unwrap();
            let lines: Vec<String> = std::fs::read_to_string(&ignore).unwrap().lines().map(str::to_owned).collect();
            assert_eq!(lines, ["own-line", "last-run.json", "outbox.json", "trials.json", "findings.json", "verdicts.json", "save.lock", "*.tmp"], "what stays here is named, even in a .gitignore written first");
        });
    });
}

#[test]
fn r33_the_raised_hand_opens_a_choice_and_the_code_goes_on() {
    let runs = Mutex::new(Vec::new());
    let pack = use_idea(|order: i64| {
        runs.lock().unwrap().push(order);
        assert_eq!(use_choice("the customer's address"), Ok(()), "it gives nothing back");
        "packed".to_owned()
    });
    let board = Board::open("t", temp("r33"), None, None, None).unwrap();
    let waiting = board.run(|| {
        assert_eq!(pack.impact(1), "packed");
        use_choice(())
    });
    assert_eq!(*runs.lock().unwrap(), [1], "it blocks nothing and runs nothing again");
    assert_eq!(waiting.iter().map(|c| c.nature.as_str()).collect::<Vec<_>>(), ["raised_hand"]);
    assert_eq!(waiting[0].to_string(), "raised hand: {closure}: the customer's address (new: no Map committed yet)".replace("{closure}", &board.name(&board.idea(&pack.key))));
    assert!(!serde_json::to_string(&board.outbox(false)).unwrap().contains("address"), "the words stay on this screen");
    assert_eq!(use_choice("outside a probed call"), Ok(()));
    // the run kept writes the outbox the plugin reads, with no call of the developer's
    board.keep_run().unwrap();
    let posted = std::fs::read_to_string(std::env::temp_dir().join(format!("rl-words-r33-{}", std::process::id())).join(".risen-learning").join("outbox.json")).unwrap();
    let natures: Vec<Value> = serde_json::from_str::<Vec<Value>>(&posted).unwrap().iter().map(|e| e["choice"]["nature"].clone()).collect();
    assert_eq!(natures, [json!("raised_hand")], "the raised hand leaves with the run, for the plugin");
    assert!(!posted.contains("address"), "without the words");
}

#[test]
fn r70_alone_then_together() {
    let repo = temp("r70");
    let p_ship = use_idea(ship);
    let first = Board::open("t", &repo, None, None, None).unwrap();
    assert_eq!(first.run(|| p_ship.impact(None)), Ok("shipped".to_owned()));
    let hand = first.run(|| use_choice(())).into_iter().find(|c| c.nature == "raised_hand").unwrap();
    first.save_outbox(false).unwrap();

    let (yes, asked) = door(json!({&hand.point: {"6": {"open": true}}}), false);
    let board = Board::open("t", &repo, None, None, None).unwrap().door(yes);
    board.run(|| {
        assert_eq!(p_ship.impact(None), Ok("shipped".to_owned()));
        assert!(!use_choice(()).iter().any(|c| c.nature == "raised_hand"), "a yes: the agent goes on alone");
        let _ = p_ship.impact(None);
    });
    assert_eq!(*asked.lock().unwrap(), std::slice::from_ref(&hand.point), "the precedents are read once");

    let (no, _) = door(json!({&hand.point: {"6": {"open": false}}}), false);
    let board = Board::open("t", &repo, None, None, None).unwrap().door(no);
    let refused = board.run(|| p_ship.impact(None)).unwrap_err();
    assert_eq!(refused.source, hand.point, "refused, with its source");
    assert_eq!(board.run(|| p_ship.impact(Some("FR".to_owned()))), Ok("shipped".to_owned()), "no hand raised: it runs");

    let (silent, _) = door(json!({}), true);
    let board = Board::open("t", &repo, None, None, None).unwrap().door(silent);
    assert_eq!(board.run(|| p_ship.impact(None)), Ok("shipped".to_owned()), "no network: Silence, nothing refused");
    assert_eq!(board.run(|| use_choice(())).iter().map(|c| c.nature.as_str()).collect::<Vec<_>>(), ["raised_hand"]);
}

#[test]
fn r70_the_held_function() {
    let repo = temp("held");
    let delete = use_choice(use_idea(|user: String| format!("deleted {user}")));
    assert!(delete.held());
    assert!(held(|| delete.impact("ada".to_owned())).ends_with("no Map is open (use_map())"));
    let alone = Board::open("t", &repo, Some("agent-a"), None, None).unwrap();
    assert!(held(|| alone.run(|| delete.impact("ada".to_owned()))).ends_with("no approval service (door)"));
    let point = alone.found().into_iter().find(|c| c.nature == "first_caller").unwrap().point;
    let (let_in, _) = door(json!({&point: {"6": {"open": true}}}), false);
    let board = Board::open("t", &repo, Some("agent-a"), None, None).unwrap().door(let_in);
    assert_eq!(board.run(|| delete.impact("ada".to_owned())), "deleted ada");
}

#[test]
fn r70_the_rules_are_a_finding_with_an_exit_code_and_open_no_choice() {
    let (a, b) = (use_idea(twice), use_idea(double));
    let board = Board::open("t", temp("rules"), None, None, None).unwrap();
    board.run(|| board.trial("doubles", || (a.impact(4), b.impact(4))));
    let rules: Vec<String> = board.found().into_iter().filter(|c| c.replay.is_some()).map(|c| c.nature).collect();
    assert_eq!(rules, ["duplicate"]);
    assert!(board.outbox(false).iter().all(|e| e["choice"]["nature"] != "duplicate"), "the plugin never sees a finding");
    assert_eq!(board.run(|| use_map().simulate().code()), 1);
}

#[test]
fn accepting_a_finding_is_not_correcting_it() {
    let (a, b) = (use_idea(twice), use_idea(double));
    let repo = temp("accepted");
    let simulate = |save: bool| {
        let board = Board::open("t", &repo, None, None, None).unwrap();
        board.run(|| {
            board.trial("doubles", || {
                a.impact(4);
                b.impact(4);
            });
            let sim = use_map().simulate();
            if save {
                board.save_map().unwrap();
            }
            sim
        })
    };
    assert_eq!(simulate(true).code(), 1);
    let next = simulate(false);
    assert_eq!(next.code(), 0);
    assert!(next.corrected.is_empty());
    assert!(next.to_string().contains("Accepted in the Map: 1"));
    assert!(!simulate(false).to_string().contains("Accepted in the Map"));
}

#[test]
fn c2_the_finding_says_what_the_agent_corrected() {
    // (C.2): the next simulation says what the agent corrected; the findings stay here, without a name
    let (a, b) = (use_idea(twice), use_idea(double));
    let repo = temp("c2");
    let simulated = |calls: &dyn Fn()| {
        let board = Board::open("t", &repo, None, None, None).unwrap();
        board.run(|| {
            board.trial("doubles", calls);
            use_map().simulate()
        })
    };
    let first = simulated(&|| {
        a.impact(4);
        b.impact(4);
    });
    assert!(first.code() == 1 && first.corrected.is_empty());
    let kept = std::fs::read_to_string(repo.join(".risen-learning").join("findings.json")).unwrap();
    assert!(["twice", "double", "doubles"].iter().all(|w| !kept.contains(w)), "ids and tokens, never a name");
    let second = simulated(&|| {
        a.impact(4);
    });
    assert_eq!(second.code(), 0);
    // still probed in this process (b), so named on this screen; a process that no longer probes it says
    // « an Idea no longer run », as Python's test_a_removed_idea_is_not_named shows
    assert_eq!(second.corrected, ["duplicate: double and twice give the same results"]);
    assert!(second.to_string().contains("Corrected since the last simulation: 1"));
    assert!(simulated(&|| {
        a.impact(4);
    })
    .corrected
    .is_empty(), "said once");
    simulated(&|| {
        a.impact(5);
        b.impact(5);
    });
    let board = Board::open("t", &repo, None, None, None).unwrap();
    assert!(board.run(|| use_map().simulate()).corrected.is_empty(), "no trial ran: a duplicate is not checked");
}

/// a Choice kept from an earlier outbox is made again from its expected fields alone, its words in the
/// plain form: the words `save_outbox(true)` wrote, and any field added by hand, never reach the plugin.
#[test]
fn c1_an_outbox_written_with_names_keeps_no_word_after_the_next_run() {
    let root = temp("c1");
    let p_ship = use_idea(ship);
    let named = Board::open("c1", &root, None, None, None).unwrap();
    let _ = named.run(|| p_ship.impact(None));
    named.save_outbox(true).unwrap();
    let box_path = root.join(".risen-learning").join("outbox.json");
    let mut entries: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(&box_path).unwrap()).unwrap();
    assert!(entries[0]["content"].as_str().unwrap().contains("tax"), "written with names");
    entries[0]["choice"]["note"] = json!("added by hand");
    let mut bad = entries[0].clone();
    bad["choice"]["id"] = json!("not an id");
    bad["content"] = json!("secret words");
    entries.push(bad);
    std::fs::write(&box_path, serde_json::to_string(&entries).unwrap()).unwrap();
    let calm = use_idea(twice);
    let again = Board::open("c1", &root, None, None, None).unwrap();
    let _ = again.run(|| calm.impact(1)); // a probed call that raises nothing: the earlier hand is kept
    again.keep_run().unwrap();
    let after = std::fs::read_to_string(&box_path).unwrap();
    assert!(!after.contains("tax") && !after.contains("added by hand") && !after.contains("secret"), "{after}");
    let kept: Vec<Value> = serde_json::from_str(&after).unwrap();
    assert_eq!(kept.len(), 1, "{after}");
    let _ = std::fs::remove_dir_all(&root);
}
