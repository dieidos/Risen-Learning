//! What a door reaches, in Rust: only in a build instrumented for coverage.
//!
//!     RUSTFLAGS="-C instrument-coverage" cargo test --features observe --test observe
#![cfg(feature = "observe")]

use risen_learning::ideas::{use_idea, Board};

fn lines_sum(n: u32) -> f64 {
    f64::from(n) * 1.5
}

fn priced(n: u32) -> f64 {
    (lines_sum(n) * 1.2 * 100.0).round() / 100.0
}

fn export(n: u32) -> String {
    format!("subtotal;{}", lines_sum(n)) // goes round the pricing door
}

#[test]
fn a_door_its_module_and_the_bypass() {
    let repo = std::env::temp_dir().join(format!("rl-observe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&repo);
    let (p_door, p_export) = (use_idea(priced), use_idea(export));

    let board = Board::open("shop-team", &repo, Some("dev-1"), Some("r1"), None).unwrap().observing(&["observe"]);
    board.run(|| board.trial("observed", || (p_door.impact(3), p_export.impact(3))));
    assert!(board.observed(), "the instrumented build is read");
    let map = board.draw().to_string();
    assert!(map.contains("Modules: priced ⊃ lines_sum"), "{map}");
    let says: Vec<String> = board.found().iter().map(ToString::to_string).collect();
    assert!(
        says.contains(&"bypassed check: export reaches lines_sum without passing through priced (seen: no Map committed yet)".to_owned()),
        "{says:#?}"
    );
    let refused = board.save_map().expect_err("a bypass never enters the Map");
    assert_eq!(refused.to_string(), "BYPASS_NOT_SAVED", "refused by name");
    assert!(!repo.join(".risen-learning").join("map.json").exists(), "nothing written");

    let again = Board::open("shop-team", &repo, None, Some("r2"), None).unwrap().observing(&["observe"]);
    again.run(|| again.trial("observed", || (p_door.impact(3), p_export.impact(3))));
    assert!(again.found().iter().any(|c| c.nature == "bypassed_door"), "nothing was saved: the same bypass is shown again");

    let blind = Board::open("shop-team", repo.join("blind"), None, None, None).unwrap();
    blind.run(|| p_door.impact(3));
    assert!(!blind.observed() && blind.draw().to_string().contains("not observed here"), "a Board naming no crate observes nothing");
    let _ = std::fs::remove_dir_all(&repo);
}
