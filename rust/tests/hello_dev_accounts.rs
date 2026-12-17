//! The journey of `examples/hello_dev_accounts.rs`, under the tests: played against the stand-in door of the common base
//! (`hello_common`), on the loopback, with the tests' held store and the stand-in Wall: no engine to build, no
//! network, no real secure store. Run by hand, the journey goes through the real door:
//! `RUSTFLAGS="-C instrument-coverage" cargo run --example hello_dev_accounts --features secure-store,observe`.
//!
//!     cargo test --test hello_dev_accounts -- --nocapture
#![cfg(not(feature = "secure-store"))] // with the secure store built in, `use_map` would read the real one
#![allow(dead_code)] // some helpers serve only the observed build

mod common;
mod hello_common;
#[path = "../examples/dev_steps/mod.rs"]
pub mod dev_steps;
#[path = "../examples/door_steps/mod.rs"]
pub mod door_steps;

include!("../examples/hello_dev_accounts/journey.rs");

#[test]
fn hello_developer_accounts() {
    hello_common::no_post();
    dev_steps::stand_in_wall(hello_common::wall);
    let door = hello_common::door();
    let url = door.url.clone();
    let way = door_steps::Way {
        stand_in: true,
        sign_in: Box::new(move || risen_learning::Client::login_kept(Some(&url), Some(true), None, &|_| {}, &|_| {}, None).unwrap()
            .session("notebook").held_lanes(common::stand_in_held("hello_dev_accounts"))),
        asked: door.asked.clone(),
        bearers: door.bearers.clone(),
        printed: None,
        lanes: Vec::new(),
        run: String::new(),
    };
    journey(&way);
}
