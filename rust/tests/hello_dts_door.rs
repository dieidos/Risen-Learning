//! The data scientist Hello Worlds go through the real door when run by hand (`cargo run --example hello_dts_iris`),
//! and the stand-in plays it under the tests alone, as
//! `python/test_hello_dts_door.py`. The tests never sign in for real: they never build `Way::real()`.
//!
//!     cargo test --test hello_dts_door

use std::path::Path;

fn read(rel: &str) -> String {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)).unwrap();
    text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n") // the code, not its comments
}

#[test]
fn by_hand_the_journeys_go_through_the_real_door_and_nothing_turns_the_stand_in_on() {
    for file in ["examples/hello_dts_iris.rs", "examples/hello_dts_har.rs", "examples/door_steps/mod.rs"] {
        let code = read(file);
        assert!(!code.contains("env::var") && !code.contains("option_env!"), "{file} reads the environment");
        assert!(!["hello_common", "stand_in_held", "login_kept", "mod common;"].iter().any(|s| code.contains(s)),
                "{file} reaches a stand-in");
    }
    let steps = read("examples/door_steps/mod.rs");
    // the call searched as text, never made here (`login.rs` keeps every test off the secure store)
    let real_door = ["Client", "::", "login(None, None)"].concat();
    assert!(steps.contains(&real_door) && steps.contains("std::process::exit(1)") && steps.contains("It costs 0 credits; it makes at most"),
            "the real door, and a failed sign-in stops by name, non-zero");
    for journey in ["iris", "har"] {
        assert!(read(&format!("examples/hello_dts_{journey}.rs")).contains("journey(&Way::real())"));
    }
}

#[test]
fn the_tests_never_sign_in_for_real() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    for entry in std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.path().is_file()) {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "hello_dts_door.rs" {
            continue;
        }
        let code = std::fs::read_to_string(entry.path()).unwrap_or_default();
        assert!(!code.contains("Way::real") && !code.contains("::main()"), "{name} plays the real door");
    }
}

#[test]
fn har_reads_no_person_s_window() {
    // the windows are made on this machine; the only file read is the labels the journey writes itself, so the
    // eight persons held out of the HAR measure (4, 9, 10, 12, 13, 18, 20, 24) are never read, never sent.
    let code = read("examples/hello_dts_har.rs");
    assert!(!code.contains("Inertial Signals") && !code.contains("UCI HAR Dataset\")") && !code.contains("subject_"));
    let reads = code.matches("std::fs::read").count();
    let own = code.matches("std::fs::read_to_string(folder.join(").count() + code.matches("std::fs::read_to_string(out.join(").count()
        + code.matches("std::fs::read(out.join(").count();
    assert_eq!(reads, own, "every read is of a file this journey wrote");
}
