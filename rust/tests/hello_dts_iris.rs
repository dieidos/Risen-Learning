//! Hello, data scientist world, on Iris, under the tests: the journey of `examples/hello_dts_iris.rs`, played against
//! the stand-in door of the common base (`hello_common`), on the loopback, with the tests' held store: no engine to
//! build, no network, no real secure store. Run by hand, the journey goes through the real door:
//! `cargo run --example hello_dts_iris --features secure-store`.
//!
//!     cargo test --test hello_dts_iris -- --nocapture

mod common;
mod hello_common;
#[path = "../examples/hello_dts_iris.rs"]
mod iris;

use iris::door_steps::Way;
use risen_learning::Client;

#[test]
fn hello_data_scientist_world_on_iris() {
    hello_common::no_post();
    let door = hello_common::door();
    let (url, ci_url) = (door.url.clone(), door.url.clone());
    let lanes = vec![std::env::temp_dir().join(format!("rl-held-test-{}-hello-dts-iris", std::process::id())),
                     std::env::temp_dir().join(format!("rl-held-test-{}-hello-dts-iris-ci", std::process::id()))];
    let way = Way {
        stand_in: true,
        sign_in: Box::new(move || Client::login_kept(Some(&url), Some(true), None, &|_| {}, &|_| {}, None).unwrap()
            .session("notebook").held_lanes(common::stand_in_held("hello-dts-iris"))),
        asked: door.asked.clone(),
        bearers: door.bearers.clone(),
        printed: Some(Box::new(move || Client::new(Some("stand-in".into()), Some(&ci_url))
            .held_lanes(common::stand_in_held("hello-dts-iris-ci")))),
        lanes,
        run: String::new(),
    };
    iris::journey(&way);
}
