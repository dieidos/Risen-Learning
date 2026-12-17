//! `use_idea` and the ledger of passages, against the vectors every language reads. No network.

use std::sync::{Arc, Barrier};

use risen_learning::ideas::{result, use_idea, Session};
use risen_learning::probe::{Salt, Tree};
use risen_learning_core::{Context, Ledger, State};
use serde_json::Value;

fn vectors() -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../vectors/probe-passages-v1.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn salt() -> Salt {
    Salt::from_hex(vectors()["salt"].as_str().unwrap()).unwrap()
}

/// One step of the vectors on a core ledger; a refusal comes back by its name.
fn play(ledger: &mut Ledger, step: &Value) -> String {
    let done = match step["do"].as_str().unwrap() {
        "enter" => Tree::from_json(&step["input"].to_string())
            .and_then(|input| Ok((input, Context::from_json(&step["context"].to_string())?)))
            .and_then(|(input, context)| ledger.enter(step["key"].as_str().unwrap(), &input, context))
            .map(|_| ()),
        "signal" => ledger.signal(step["id"].as_u64().unwrap()),
        _ => match State::from_name(step["state"].as_str().unwrap()) {
            None => return "PASSAGE_STATE".to_owned(),
            Some(state) => {
                let output = step.get("output").map(|o| Tree::from_json(&o.to_string()).unwrap());
                ledger.leave(step["id"].as_u64().unwrap(), state, output.as_ref())
            }
        },
    };
    done.err().map_or(String::new(), |r| r.name().to_owned())
}

#[test]
fn the_vectors_hold() {
    let v = vectors();
    let mut ledger = Ledger::new(salt());
    assert!(v["steps"].as_array().unwrap().iter().all(|s| play(&mut ledger, s).is_empty()));
    assert_eq!(serde_json::from_str::<Value>(&ledger.to_json()).unwrap(), v["ledger"]);
    for r in v["refusals"].as_array().unwrap() {
        assert_eq!(play(&mut ledger, r), r["refused"].as_str().unwrap(), "{}", r["name"]);
    }
    assert_eq!(serde_json::from_str::<Value>(&ledger.to_json()).unwrap(), v["ledger"], "the refusals wrote nothing");
    for (key, token) in v["ideas"].as_object().unwrap() {
        assert_eq!(ledger.idea(key), token.as_str().unwrap(), "an Idea's token is the same in every language");
    }
}

type Lines = Vec<(String, u32, f64)>;

fn total((lines, rate): (Lines, f64)) -> f64 {
    (lines.iter().map(|(_, q, p)| f64::from(*q) * p).sum::<f64>() * (1.0 + rate) * 100.0).round() / 100.0
}

fn order() -> Lines {
    vec![("pen".to_owned(), 3, 1.5), ("notebook".to_owned(), 1, 4.0)]
}

#[test]
fn a_probed_function_is_the_function() {
    let plain = total((order(), 0.2));
    let p_total = use_idea(total);
    assert_eq!(p_total.impact((order(), 0.2)), plain, "outside a session, the plain function");

    let to_csv = |lines: Lines| -> Result<String, std::num::ParseIntError> {
        if lines.is_empty() {
            return "x".parse::<u8>().map(|_| String::new()); // any error will do
        }
        Ok(format!("total;{}", p_total.impact((lines, 0.2))))
    };
    let p_csv = use_idea(&to_csv);

    let session = Session::with(salt(), Some("u1"), Some("r1"), None);
    session.run(|| {
        session.trial("two lines", || {
            assert_eq!(p_csv.impact(order()).unwrap(), format!("total;{plain}"), "the same return");
            assert!(p_csv.impact(Vec::new()).is_err(), "the same error");
        });
        p_total.impact((order(), 0.1));
    });
    let ps = session.passages();
    assert_eq!(ps.iter().map(|p| p.rank).collect::<Vec<_>>(), [1, 1, 2, 2], "every call left one passage");
    assert_eq!((ps[1].context.parent, ps[0].context.parent), (Some(1), None), "a passage knows its caller");
    assert_eq!((ps[2].state, ps[2].output_shape.as_deref(), ps[0].state), (State::Failed, Some("o"), State::Done));
    assert_eq!(ps[0].context.trial.as_deref(), Some("two lines"));
    assert_eq!((ps[0].context.who.as_deref(), ps[0].context.revision.as_deref()), (Some("u1"), Some("r1")));
    assert_eq!(ps[3].context.trial, None, "the trial ends with its block");
    assert_ne!(ps[1].input, ps[3].input, "another rate is another input");
    let text = session.passages_json();
    for word in ["total", "to_csv", "pen", "notebook", "ideas::"] {
        assert!(!text.contains(word), "nothing was named, nothing was kept in clear: {word}");
    }
    assert_eq!(ps[1].idea, session.idea(&p_total.key));
    assert_eq!(ps[1].idea.len(), 16, "the Idea is an opaque token");
    // the prototypes' shape: use_idea(goal) gives impact, and a result comes back
    assert_eq!(p_total.result().as_ref(), Some(&ps[3]), "the result is the last passage of the Idea");
    assert_eq!(use_idea(total).impact((order(), 0.2)), plain, "use_idea(goal) is the probe; its impact is its call");
    assert!(use_idea(total).result().is_none(), "no result before any call in a session");
}

#[test]
fn two_calls_at_once_are_two_passages() {
    let session = Session::new(salt());
    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = (1..=2u32)
        .map(|n| {
            let (session, barrier) = (session.clone(), barrier.clone());
            std::thread::spawn(move || {
                let inner = use_idea(total);
                let slow = use_idea(|n: u32| {
                    barrier.wait();
                    inner.impact((vec![("pen".to_owned(), n, 1.0)], 0.2))
                });
                session.run(|| slow.impact(n))
            })
        })
        .collect();
    let mut results: Vec<f64> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    results.sort_by(f64::total_cmp);
    assert_eq!(results, [1.2, 2.4]);
    let ps = session.passages();
    let inner_idea = session.idea(&use_idea(total).key);
    let (inner, outer): (Vec<_>, Vec<_>) = ps.iter().partition(|p| p.idea == inner_idea);
    assert_eq!((inner.len(), outer.len()), (2, 2), "two simultaneous calls are two passages");
    let mut parents: Vec<u64> = inner.iter().map(|p| p.context.parent.unwrap()).collect();
    let mut outers: Vec<u64> = outer.iter().map(|p| p.id).collect();
    parents.sort_unstable();
    outers.sort_unstable();
    assert_eq!(parents, outers, "each inner passage has its own caller");
}

#[test]
fn a_panic_is_a_failed_passage_and_goes_on() {
    let session = Session::new(salt());
    let boom = use_idea(|n: u32| -> u32 { if n == 0 { panic!("no") } else { n } });
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session.run(|| boom.impact(0))));
    assert!(caught.is_err());
    assert_eq!(session.passages()[0].state, State::Failed);
    assert_eq!(session.run(|| boom.impact(2)), 2, "the session is still usable");
}

/// The sign and the second run: the prototype `1 - useIdea.py`, without the extra argument.
#[test]
fn the_sign_and_the_second_run() {
    let seen = std::cell::RefCell::new(Vec::new());
    let goal = use_idea(|(value, added): (i64, i64)| {
        let addition = result::<i64>(); // nothing in the first run; the first return in the second
        seen.borrow_mut().push(addition == Some(added));
        value * 2
    });
    let quiet = use_idea(|value: i64| value * 2);
    assert_eq!(goal.impact((5, 10)), 10, "outside a session, the plain function");
    assert_eq!(*seen.borrow(), [false], "outside a session the handle gives nothing and nothing runs again");
    assert_eq!(result::<i64>(), None);
    seen.borrow_mut().clear();

    let session = Session::new(salt());
    let (returned, outside) = session.run(|| {
        let returned = session.trial("the sign", || {
            quiet.impact(5);
            goal.impact((5, 10))
        });
        (returned, goal.impact((5, 10))) // no trial: the sign is kept, nothing runs again
    });
    assert_eq!((returned, outside), (10, 10), "the caller receives the first run's return");
    assert_eq!(*seen.borrow(), [false, true, false], "the second run found the first return");
    let ps = session.passages();
    let goals: Vec<_> = ps.iter().filter(|p| p.idea == session.idea(&goal.key)).collect();
    assert_eq!(goals.len(), 3);
    assert!(goals[0].signalled && !goals[1].signalled && goals[2].signalled, "who made the sign");
    assert_eq!(goals[1].context.again, Some(goals[0].id), "the second run says which one it runs again");
    assert_eq!(goals[2].context.again, None, "outside a trial nothing runs again");
    assert_eq!(goals[0].input, goals[1].input, "the same input");
    assert_eq!(ps.iter().filter(|p| p.idea == session.idea(&quiet.key)).count(), 1, "no sign, one run");
    assert_eq!(goal.result().as_ref(), Some(goals[2]), "the result of the Idea is its last run");
}

#[test]
fn a_failed_first_run_is_not_run_again() {
    let session = Session::new(salt());
    let runs = std::cell::Cell::new(0);
    let goal = use_idea(|value: i64| -> Result<i64, String> {
        runs.set(runs.get() + 1);
        let _ = result::<i64>();
        if value < 0 { Err("negative".to_owned()) } else { Ok(value) }
    });
    session.run(|| session.trial("the sign", || {
        assert!(goal.impact(-1).is_err());
        assert_eq!(goal.impact(3), Ok(3));
    }));
    assert_eq!(runs.get(), 3, "the failed call ran once, the good one twice");
    let states: Vec<_> = session.passages().iter().map(|p| (p.state, p.context.again.is_some())).collect();
    assert_eq!(states, [(State::Failed, false), (State::Done, false), (State::Done, true)]);
}
