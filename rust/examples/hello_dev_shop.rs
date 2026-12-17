//! Hello, developer world — the shop: your agents change an online shop's code, and one path moves money. The Rust
//! port of the Python `hello_dev_shop.py`.
//!
//!     RUSTFLAGS="-C instrument-coverage" cargo run --example hello_dev_shop --features secure-store,observe   (by hand: the real door)
//!     cargo test --test hello_dev_shop -- --nocapture             (the stand-ins of the tests)
//!
//!     floor 3   use_idea, use_choice, use_map          a first file; pay = use_choice(pay), closed by default
//!     floor 5   + map.simulate, map.anticipate         the comparison to the committed graph, and without a piece
//!     floor 8   + duplicate, contradiction, silo       the three rules, each broken once by an agent
//!     floor +   the team: pay stays closed to a new caller, and a decision waits; refund() calls pay() from inside:
//!               code 2;
//!               the committed graph
//!
//! The steps it shares with `hello_dev_accounts.rs` (an account service) are written once, in `hello_dev_world.rs`
//! (`dev_steps::world`, so that each test crate has them).
//! Run by hand, it goes through the real door, as all of the SDK does: you sign in with Google or Microsoft, and the
//! silo's proof crosses https://ai.dieidos.io to the engine, in numbers only. Under the tests alone, `tests/hello_dev_shop.rs` plays it against the stand-ins of `tests/hello_common`, on
//! the loopback. The code's index is written by hand, as a SCIP indexer writes it (`dev_steps::index`).
//! function is seen only in a build instrumented for coverage (`src/observe.rs`), so the contradiction runs only there:
//!
//!     RUSTFLAGS="-C instrument-coverage" cargo test --features observe --test hello_dev_shop -- --nocapture
//!
//! The Rust API checks simulation codes directly, without a CLI.
#![allow(dead_code)] // some helpers serve only the observed build

#[path = "dev_steps/mod.rs"]
pub mod dev_steps;
#[path = "door_steps/mod.rs"]
pub mod door_steps;

include!("hello_dev_shop/journey.rs");

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--handoff") {
        let root = std::path::Path::new("shop-rust");
        match args.get(1).map(String::as_str).filter(|_| args.len() == 2) {
            Some("agent-a") => {
                std::fs::create_dir(root).unwrap();
                shop_run(root, false).2.save_map().unwrap();
                println!("agent-a: saved the reference Map with the orders check. Share this project with B. No payment permission travels with it.");
            }
            Some("agent-b") if root.join(".risen-learning/map.json").is_file() => {
                let reference = std::fs::read(root.join(".risen-learning/map.json")).unwrap();
                let (exported, changed, _) = shop_run(root, true);
                assert_eq!(exported, "12.5;4.0");
                assert!(changed.code() == 1 && changed.contradiction.iter().any(|c| c.nature == "bypassed_door"), "{changed}");
                println!("agent-b: compared with A's Map, the new export bypasses orders (code 1): {exported}. The reference Map stays unchanged.");
                println!("{}", world::restore_orders(root, shop_run, &reference));
            }
            _ => panic!("Run --handoff agent-a first, then --handoff agent-b in the same folder."),
        }
        return;
    }
    journey(&door_steps::Way::real());
}
