//! Hello, developer world — the account service: your agents maintain user accounts, and one path deletes them. The
//! Rust port of the Python `hello_dev_accounts.py`.
//!
//!     RUSTFLAGS="-C instrument-coverage" cargo run --example hello_dev_accounts --features secure-store,observe   (by hand: the real door)
//!     cargo test --test hello_dev_accounts -- --nocapture             (the stand-ins of the tests)
//!
//!     floor 3   use_idea, use_choice, use_map          a first file; use_choice("…") where the agent would guess
//!     floor 5   + map.simulate, map.anticipate         the comparison to the committed graph, and without a piece
//!     floor 8   + duplicate, contradiction, silo       the three rules, each broken once by an agent
//!     floor +   the team: delete_account under approval, an agent's
//!               change read from map.simulate() alone; the readings
//!
//! The steps it shares with `hello_dev_shop.rs` (an online shop) are written once, in `hello_dev_world.rs`
//! (`dev_steps::world`, so that each test crate has them).
//! Run by hand, it goes through the real door, as all of the SDK does: you sign in with Google or Microsoft, and the
//! silo's proof crosses https://ai.dieidos.io to the engine, in numbers only. Under the tests alone, `tests/hello_dev_accounts.rs` plays it against the stand-ins of `tests/hello_common`, on
//! the loopback. The code's index is written by hand, as a SCIP indexer writes it (`dev_steps::index`).
//! skipped function is seen only in a build instrumented for coverage (`src/observe.rs`), so the two scenes that need
//! one run only there:
//!
//!     RUSTFLAGS="-C instrument-coverage" cargo test --features observe --test hello_dev_accounts -- --nocapture
//!
//! The instrumented Cargo test uses the same journey and checks the recorded calls.
#![allow(dead_code)] // some helpers serve only the observed build

#[path = "dev_steps/mod.rs"]
pub mod dev_steps;
#[path = "door_steps/mod.rs"]
pub mod door_steps;

include!("hello_dev_accounts/journey.rs");

fn handoff(who: &str) -> Result<(), Box<dyn std::error::Error>> {
    const QUESTION: &str = "No activity date. Keep the account open?";
    fn review(_: ()) -> Result<(), ChoiceRefused> {
        use_choice(QUESTION)
    }
    let root = Path::new("accounts-rust");
    let dir = root.join(".risen-learning");
    if who == "agent-a" {
        std::fs::create_dir(root)?;
    } else if who != "agent-b" || dir.is_symlink() || ["salt", "map.json", "map.aimer"].iter().any(|name| {
        let path = dir.join(name);
        path.is_symlink() || !path.is_file()
    }) {
        return Err("Run --handoff agent-a first, then --handoff agent-b in the same project.".into());
    }
    // Board::run keeps the replay in memory. Only A saves a Map.
    let board = Board::open("accounts-team", root, Some(who), None, None)?;
    let review = use_idea(review);
    board.run(|| review.impact(()))?;
    let pending = board.passages().iter().any(|p| p.marks.iter().any(|(kind, _)| *kind == "raised_hand"));
    let raised = waiting(&board).iter().filter(|c| c.nature == "raised_hand").count();
    if !pending || raised != usize::from(who == "agent-a") {
        return Err("The question does not match the reference Map. Account unchanged.".into());
    }
    if who == "agent-a" {
        board.save_map()?;
        println!("agent-a: No activity date. Keep the account open? Saved one open question on the Blackboard.");
    } else {
        println!("agent-b: found A's question on the Blackboard. {QUESTION} No duplicate. Decision pending. Account unchanged.");
    }
    Ok(())
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--handoff") {
        if let Err(e) = handoff(if args.len() == 2 { &args[1] } else { "" }) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    journey(&door_steps::Way::real());
}
