//! `risen-learning map` on a project folder: the same checks as the Python package's `test_project.py` and
//! `test_map_merge.py`, and the npm package's `test/project.ts`. The command itself runs; no indexer, real git, in
//! throwaway folders, no network.
#![cfg(not(any(feature = "secure-store", feature = "observe")))]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicI64, Ordering};

use risen_learning::{use_idea, Board};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rl-project-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The exit code, and what was said on the two outputs.
fn map(root: &Path, words: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_risen-learning"))
        .arg("map")
        .args(words)
        .current_dir(root)
        .env("RISEN_LEARNING_URL", "http://127.0.0.1:9")
        .env("DIEIDOS_DESKTOP_CONFIG", root.join("no-desktop.json"))
        .output()
        .unwrap();
    (out.status.code().unwrap(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

fn start(x: i64) -> i64 {
    x * 2
}
fn one(x: i64) -> i64 {
    x + 1
}
fn two(x: i64) -> i64 {
    x + 2
}
static GIVES: AtomicI64 = AtomicI64::new(4);
fn price(_: i64) -> i64 {
    GIVES.load(Ordering::SeqCst)
}

fn a_run(root: &Path, body: impl FnOnce()) {
    let board = Board::open("t", root, None, None, None).unwrap();
    board.run(|| board.trial("run", body));
    board.keep_run().unwrap();
}

#[test]
fn no_code_is_said_and_nothing_is_written() {
    let root = folder("none");
    let (code, said) = map(&root, &[]);
    assert!(code == 3 && said.contains("No code found"), "{code} {said}");
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
    assert_eq!(map(&root, &["nowhere"]).0, 3);
}

#[test]
fn what_is_typed_wrong_is_refused() {
    let root = folder("typed");
    for words in [&["--unknown"][..], &["--level=all"], &["--save=yes"], &["a", "b"], &["anticipate"], &["anticipate", "--only"], &["--refuse"]] {
        assert_eq!(map(&root, words).0, 2, "{words:?}");
    }
}

#[test]
fn the_trials_alone() {
    let root = folder("trials");
    let p_one = use_idea(one);
    a_run(&root, || {
        use_idea(start).impact(3);
        p_one.impact(3);
    });
    let (code, said) = map(&root, &[]);
    assert!(code == 0 && said.contains("the Map holds the trials alone") && said.contains("Trials: the run of "), "{code} {said}");
    let (code, said) = map(&root, &["anticipate", "--without", &p_one.key]);
    assert!(code == 0 && said.contains("Anticipated before an agent acts, without") && said.contains("Ideas (passages): none"), "{code} {said}");
    let kept = root.join(".risen-learning");
    std::fs::write(kept.join("verdicts.json"), "[]").unwrap();
    assert!(map(&root, &[]).1.contains("Verdicts unknown"), "a verdict that is missing is never a success");
    map(&root, &["--save"]);
    assert!(["map.json", "map.aimer"].iter().all(|f| kept.join(f).is_file()));
    std::fs::remove_file(kept.join("salt")).unwrap();
    let (code, said) = map(&root, &["--save"]);
    assert!(code == 3 && said.contains("SALT_MALFORMED") && said.contains("from git"), "{code} {said}");
    assert!(!kept.join("salt").exists(), "nothing is written");
}

#[test]
fn save_joins_the_two_sides_of_a_merge() {
    for (theirs, apart) in [(4, 0), (12, 1)] {
        let root = folder(&format!("merge-{theirs}"));
        let git = |words: &[&str]| {
            let own = ["-c", "user.name=t", "-c", "user.email=t@example.org", "-c", "core.autocrlf=false", "-c", "commit.gpgsign=false"];
            let out = Command::new("git").args(own).args(words).current_dir(&root).output().unwrap();
            String::from_utf8_lossy(&out.stdout).into_owned()
        };
        git(&["init", "-q", "-b", "main"]);
        let commit = |name: &str| {
            map(&root, &["--save"]);
            git(&["add", "-A"]);
            git(&["commit", "-qm", name]);
        };
        GIVES.store(4, Ordering::SeqCst);
        a_run(&root, || {
            use_idea(start).impact(3);
            use_idea(price).impact(3);
        });
        commit("start");
        for (branch, gives) in [("mine", 8), ("theirs", theirs)] {
            git(&["checkout", "-q", "-b", branch, "main"]);
            GIVES.store(gives, Ordering::SeqCst);
            a_run(&root, || {
                use_idea(price).impact(3);
                if branch == "mine" {
                    use_idea(one).impact(3);
                } else {
                    use_idea(two).impact(3);
                }
            });
            commit(branch);
        }
        assert!(git(&["merge", "mine"]).contains("CONFLICT"));
        let (code, said) = map(&root, &["simulate"]);
        assert!(code == 3 && said.contains("joins both sides"), "{code} {said}");
        let (code, said) = map(&root, &["--save"]);
        assert!(code == apart && said.contains("Joined both sides"), "{code} {said}");
        assert_eq!(said.contains("Both sides changed 1 result"), apart == 1, "{said}");
        let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join(".risen-learning/map.json")).unwrap()).unwrap();
        assert_eq!(saved["ideas"].as_object().unwrap().len(), 4);
        GIVES.store(8, Ordering::SeqCst);
        a_run(&root, || {
            use_idea(price).impact(3);
        });
        assert_eq!(map(&root, &["simulate"]).0, apart, "the merged code's result is compared");
    }
}
