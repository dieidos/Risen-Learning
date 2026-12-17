//! Hello, developer world: the eight words, floor by floor, on a minimal file — the base of the two cases. The Rust port
//! of the Python `hello_dev_world.py`.
//!
//!     RUSTFLAGS="-C instrument-coverage" cargo run --example hello_dev_world --features secure-store,observe   (by hand: the real door)
//!     cargo test --test hello_dev_world -- --nocapture             (the stand-ins of the tests)
//!
//!     floor 3   use_idea, use_choice, use_map          a first file; send = use_choice(send), closed by default
//!     floor 5   + map.simulate, map.anticipate         the comparison to the committed graph, and without a piece
//!     floor 8   + duplicate, contradiction, silo       the three rules, each broken once by an agent
//!     floor +   the team: send stays closed to a new caller, and a decision waits; the committed graph
//!
//! The two cases play the same steps on real code: `hello_dev_shop.rs` (one path moves money) and
//! `hello_dev_accounts.rs` (one path deletes accounts). Each step they share is written once, in `dev_steps::world`
//! (each test is a crate of its own: the module all three include is where they can share it).
//! Run by hand, it goes through the real door, as all of the SDK does: you sign in with Google or Microsoft, and the
//! silo's proof crosses https://ai.dieidos.io to the engine, in numbers only. Under the tests alone, `tests/hello_dev_world.rs` plays it against the stand-ins of `tests/hello_common`, on
//! the loopback. The code's index is written by hand, as a SCIP indexer writes it (`dev_steps::index`).
//! function is seen only in a build instrumented for coverage (`src/observe.rs`), so the contradiction runs only there:
//!
//!     RUSTFLAGS="-C instrument-coverage" cargo test --features observe --test hello_dev_world -- --nocapture
#![allow(dead_code)] // some helpers serve only the observed build

#[path = "dev_steps/mod.rs"]
pub mod dev_steps;
#[path = "door_steps/mod.rs"]
pub mod door_steps;

include!("hello_dev_world/journey.rs");

fn main() {
    journey(&door_steps::Way::real());
}
