//! Hello, data scientist world, on HAR, under the tests: the journey of `examples/hello_dts_har.rs`, played against
//! the stand-in door of the common base (`hello_common`), on the loopback, with the tests' held store: no engine to
//! build, no network, no real secure store. Run by hand, the journey goes through the real door:
//! `cargo run --example hello_dts_har --features secure-store`.
//!
//!     cargo test --test hello_dts_har -- --nocapture

mod common;
mod hello_common;
#[path = "../examples/hello_dts_har.rs"]
mod har;

use std::sync::{Arc, Mutex};

use har::door_steps::Way;
use risen_learning::held_lanes::{HeldLanes, Keychain};
use risen_learning::Client;

/// One secure store shared by the two clients of this machine: the same at-rest secret, in memory only.
struct Shared(Arc<Mutex<Option<String>>>);

impl Keychain for Shared {
    fn get(&self) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn set(&self, value: &str) -> Result<(), String> {
        *self.0.lock().unwrap() = Some(value.into());
        Ok(())
    }
}

#[test]
fn hello_data_scientist_world_on_har() {
    hello_common::no_post();
    let door = hello_common::door();
    let lanes = std::env::temp_dir().join(format!("rl-held-test-{}-hello-dts-har", std::process::id()));
    let _ = std::fs::remove_dir_all(&lanes);
    let ci_lanes = std::env::temp_dir().join(format!("rl-held-test-{}-hello-dts-har-ci", std::process::id()));
    let (url, ci_url, root) = (door.url.clone(), door.url.clone(), lanes.clone());
    let key = Arc::new(Mutex::new(None));
    let way = Way {
        stand_in: true,
        sign_in: Box::new(move || Client::login_kept(Some(&url), Some(true), None, &|_| {}, &|_| {}, None).unwrap()
            .session("notebook").held_lanes(HeldLanes::with(Box::new(Shared(key.clone())), Some(root.clone())))),
        asked: door.asked.clone(),
        bearers: door.bearers.clone(),
        printed: Some(Box::new(move || Client::new(Some("stand-in".into()), Some(&ci_url))
            .held_lanes(common::stand_in_held("hello-dts-har-ci")))),
        lanes: vec![lanes, ci_lanes],
        run: String::new(),
    };
    har::journey(&way).expect("valid HAR evidence");
}
