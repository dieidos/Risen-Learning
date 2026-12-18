//! three words are enough. `use_map()` opens the run at the root of the git repository, wherever
//! the program starts, and keeps the run when the Map is dropped. Alone in its binary: it moves into a repository.
#![cfg(not(feature = "secure-store"))] // with the secure store built in, `use_map` would read the real one

use risen_learning::{use_choice, use_idea, use_map, ChoiceRefused};

fn to_csv(order: (Vec<(i64, f64)>, Option<String>)) -> Result<String, ChoiceRefused> {
    if order.1.is_none() {
        use_choice("no country: which tax applies?")?;
    }
    Ok(format!("total;{}", order.0.iter().map(|(q, p)| *q as f64 * p).sum::<f64>()))
}

#[test]
fn r68_three_words_are_enough() {
    let repo = std::env::temp_dir().join(format!("rl-words-root-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&repo);
    let deep = repo.join("src").join("shop");
    std::fs::create_dir_all(&deep).unwrap();
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&repo).status().unwrap().success());
    std::env::set_current_dir(&deep).unwrap();
    {
        let map = use_map();
        let csv = use_idea(to_csv);
        csv.impact((vec![(3, 1.5)], Some("FR".to_owned()))).unwrap();
        csv.impact((vec![(1, 4.0)], None)).unwrap();
        let said = map.simulate().to_string();
        let team = repo.file_name().unwrap().to_string_lossy().into_owned();
        assert!(said.starts_with(&format!("Simulation of {team}")), "the team is the repository's folder: {said}");
        assert!(said.contains("duplicate: none") && said.contains("contradiction: none") && said.contains("silo: not checked"), "{said}");
        let waiting: Vec<String> = use_choice(()).iter().map(ToString::to_string).collect();
        assert!(waiting.iter().any(|c| c.starts_with("raised hand: to_csv: no country: which tax applies?")), "{waiting:?}");
    }
    let kept = repo.join(".risen-learning");
    assert!(kept.join("salt").is_file() && kept.join("last-run.json").is_file(), "at the root, wherever it starts");
    assert!(!deep.join(".risen-learning").exists());
    std::env::set_current_dir(std::env::temp_dir()).unwrap();
    let _ = std::fs::remove_dir_all(&repo);
}
