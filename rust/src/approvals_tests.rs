//! A yes is read again at the team's door: what a person withdrew stops the agent, and an outage never lets a call run
//!.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;

use super::{now::pass, *};
use crate::ideas::Board;
use crate::{use_choice, use_idea, ChoiceRefused};

/// The team's door: `says` is "yes", "no", "none", "down" or "silent" (it could not read).
struct Played {
    says: Arc<Mutex<&'static str>>,
    asked: Arc<AtomicUsize>,
    door: Door,
}

fn played(says: &'static str) -> Played {
    let (says, asked) = (Arc::new(Mutex::new(says)), Arc::new(AtomicUsize::new(0)));
    let (s, a) = (says.clone(), asked.clone());
    let door: Door = Arc::new(move |_| {
        a.fetch_add(1, Ordering::SeqCst);
        let says = *lock(&s);
        std::thread::sleep(Duration::from_millis(20));
        match says {
            "down" => Err("TRANSPORT: a text of the network".to_owned()),
            "silent" => Ok(json!({"refused": "TRANSPORT", "why": "a text of the service"})),
            "none" => Ok(json!({"ideas": {}})),
            says => Ok(json!({"ideas": {"5": {"open": says == "yes"}}})),
        }
    });
    Played { says, asked, door }
}

impl Played {
    fn says(&self, says: &'static str) {
        *lock(&self.says) = says;
    }
    fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rl-approvals-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn board(root: &Path, played: &Played) -> Board {
    let door = played.door.clone();
    Board::open("t", root, Some("agent-a"), None, None).unwrap().door(move |req| door(req))
}

fn pay(n: i64) -> String {
    format!("paid {n}")
}

/// What the held call gave, or why it was held.
fn outcome(board: &Board) -> String {
    let held = use_choice(use_idea(pay));
    let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| board.run(|| held.impact(1))));
    ran.unwrap_or_else(|why| why.downcast_ref::<String>().unwrap().rsplit(": ").next().unwrap().to_owned())
}

#[test]
fn a_withdrawn_yes_stops_the_call_after_thirty_seconds() {
    let door = played("yes");
    let board = board(&folder("withdrawn"), &door);
    assert_eq!(outcome(&board), "paid 1");
    door.says("no");
    for _ in 0..2 {
        pass(14_900, 14_900); // a call never prolongs it
        assert_eq!(outcome(&board), "paid 1");
    }
    assert_eq!(door.asked(), 1);
    pass(300, 300);
    assert_eq!(outcome(&board), "not open under Idea 5");
}

#[test]
fn the_thirty_seconds_start_when_the_door_is_asked() {
    let played = played("yes");
    let door = played.door.clone();
    let root = folder("slow");
    let board = Board::open("t", &root, Some("agent-a"), None, None).unwrap().door(move |req| {
        pass(20_000, 20_000); // it takes twenty seconds to answer
        door(req)
    });
    assert_eq!(outcome(&board), "paid 1");
    pass(11_000, 11_000);
    outcome(&board);
    assert_eq!(played.asked(), 2);
}

#[test]
fn what_is_no_yes_is_never_kept() {
    for first in ["no", "none", "down", "silent"] {
        let door = played(first);
        let board = board(&folder(&format!("kept-{first}")), &door);
        assert_ne!(outcome(&board), "paid 1");
        door.says("yes");
        assert_eq!(outcome(&board), "paid 1", "{first}");
    }
}

#[test]
fn an_earlier_yes_never_serves_in_place_of_an_answer() {
    let door = played("yes");
    let board = board(&folder("outage"), &door);
    assert_eq!(outcome(&board), "paid 1");
    door.says("down");
    pass(31_000, 31_000);
    assert_eq!(outcome(&board), "the approval service did not answer (TRANSPORT)", "its name, never its text");
    door.says("silent");
    assert_eq!(outcome(&board), "the approval service did not answer (TRANSPORT)");
    door.says("yes");
    assert_eq!(outcome(&board), "paid 1");
    assert_eq!(name_of("https://a.door refused"), None);
}

#[test]
fn the_computers_sleep_does_not_hide_the_time() {
    let door = played("yes");
    let board = board(&folder("sleep"), &door);
    for (steady, wall) in [(0, 7_200_000), (31_000, 0), (0, -60_000)] {
        door.says("yes");
        assert_eq!(outcome(&board), "paid 1");
        door.says("no");
        pass(steady, wall); // asleep; a clock set back while it ran; set back
        assert_ne!(outcome(&board), "paid 1", "{steady} {wall}");
    }
}

#[test]
fn a_sign_out_or_another_person_ends_every_yes() {
    let door = played("yes");
    let board = board(&folder("person"), &door);
    assert_eq!(outcome(&board), "paid 1");
    door.says("none");
    renewed_for("h.eyJzdWIiOiJhIn0.s", "h.eyJzdWIiOiJhIn0.t");
    assert_eq!(outcome(&board), "paid 1", "the same person's renewal changes nothing");
    renewed_for("h.eyJzdWIiOiJhIn0.s", "h.eyJzdWIiOiJiIn0.s");
    assert_ne!(outcome(&board), "paid 1");
    door.says("yes");
    assert_eq!(outcome(&board), "paid 1");
    door.says("none");
    let client = crate::Client::new(None, Some("http://127.0.0.1:9"));
    client.forget_in_memory();
    assert_ne!(outcome(&board), "paid 1", "signed out");
}

#[test]
fn the_calls_that_wait_share_one_reading() {
    let door = played("down");
    let approvals = Approvals::default();
    let together = std::sync::Barrier::new(5);
    let said: Vec<Option<String>> = std::thread::scope(|s| {
        let calls: Vec<_> = (0..5)
            .map(|_| {
                s.spawn(|| {
                    together.wait();
                    approvals.reason(&door.door, "p")
                })
            })
            .collect();
        calls.into_iter().map(|c| c.join().unwrap()).collect()
    });
    assert!(said.iter().all(Option::is_some), "held when it fails");
    assert_eq!(door.asked(), 1);
    let broken: Door = Arc::new(|_| panic!("a door that breaks"));
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| approvals.reason(&broken, "p"))).is_err());
    door.says("yes");
    assert_eq!(approvals.reason(&door.door, "p"), None, "and nobody waits for ever");
}

fn ask(n: i64) -> Result<i64, ChoiceRefused> {
    use_choice("keep it?")?;
    Ok(n)
}

#[test]
fn the_raised_hands_are_read_again_too() {
    let root = folder("hands");
    let p_ask = use_idea(ask);
    let first = Board::open("t", &root, Some("agent-a"), None, None).unwrap();
    assert!(first.run(|| p_ask.impact(1)).is_ok());
    first.save_outbox(false).unwrap();
    let door = played("yes");
    let board = board(&root, &door);
    let raised = || board.found().iter().any(|c| c.nature == "raised_hand");
    assert!(board.run(|| p_ask.impact(1)).is_ok() && !raised());
    for (says, goes_on) in [("no", false), ("down", false), ("silent", false), ("yes", true), ("down", true)] {
        door.says(says); // an outage does not undo a no, and turns a yes into Silence, which refuses nothing
        pass(31_000, 31_000);
        assert_eq!(board.run(|| p_ask.impact(1)).is_ok(), goes_on, "{says}");
    }
    assert!(raised(), "in Silence the hand is raised again");
}

#[test]
fn no_yes_is_written_on_the_disk() {
    let root = folder("disk");
    let board = board(&root, &played("yes"));
    assert_eq!(outcome(&board), "paid 1");
    board.keep_run().unwrap();
    for file in std::fs::read_dir(root.join(".risen-learning")).unwrap() {
        let text = std::fs::read_to_string(file.unwrap().path()).unwrap_or_default();
        assert!(!text.contains("\"open\"") && !text.contains("yes"));
    }
}
