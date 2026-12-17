//! (defect D.3) and defect D.2, alone in their binary: it moves into a repository. Under `use_map`, each
//! call from the outside is a trial of its own, and every Map of the run `use_map()` opened keeps it, not the first only.
#![cfg(not(feature = "secure-store"))] // with the secure store built in, `use_map` would read the real one

use risen_learning::{use_idea, use_map};

fn f(n: u32) -> u32 {
    n + 1
}

#[test]
fn each_outside_call_is_a_trial_and_the_run_is_kept_to_the_end() {
    let repo = std::env::temp_dir().join(format!("rl-map-trials-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&repo);
    std::fs::create_dir_all(&repo).unwrap();
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&repo).status().unwrap().success());
    std::env::set_current_dir(&repo).unwrap();
    let pf = use_idea(f);
    let pg = use_idea(|n: u32| n * 2);
    let _ = use_map().simulate(); // a first Map, dropped at once (D.2: it kept the run too early, and alone)
    pf.impact(1);
    pg.impact(2);
    {
        let map = use_map();
        let facts: serde_json::Value = serde_json::from_str(&map.anticipate(&[], &["f"]).facts).unwrap();
        assert_eq!(facts["ideas"].as_object().map(|o| o.len()), Some(1), "without f: the one call of the other: {facts}");
    }
    let kept = std::fs::read_to_string(repo.join(".risen-learning").join("last-run.json")).unwrap();
    let passages: Vec<serde_json::Value> = serde_json::from_str(&kept).unwrap();
    assert_eq!(passages.len(), 2, "the run kept at the last Map, with both calls: {kept}");
    let trials: Vec<&str> = passages.iter().filter_map(|p| p["trial"].as_str()).collect();
    assert_eq!(trials.len(), 2);
    assert_ne!(trials[0], trials[1], "each call from the outside is a trial of its own: {trials:?}");
    std::env::set_current_dir(std::env::temp_dir()).unwrap();
    let _ = std::fs::remove_dir_all(&repo);
}
