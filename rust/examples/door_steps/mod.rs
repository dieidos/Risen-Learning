//! The steps of the data scientist Hello Worlds (`hello_dts_iris.rs`, `hello_dts_har.rs`), and the door they go
//! through. Run by hand (`cargo run --example hello_dts_iris --features secure-store`), a Hello World goes through the real
//! door, as all of the SDK does: you sign in with Google or Microsoft, and every gesture
//! crosses https://ai.dieidos.io to the engine. Nothing here falls back on a stand-in: a refused or failed sign-in, or a
//! machine without a secure store, stops the journey by name with a non-zero code. No
//! environment variable turns the stand-in on. Under the tests alone, `tests/hello_dts_*.rs` build a `Way` on the
//! stand-in door of `tests/hello_common`, on the loopback, and play the same journey. This file holds no stand-in.
#![allow(dead_code)] // each journey uses what it needs

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use risen_learning::Client;
use serde_json::Value;

/// The door a journey goes through, and what it can see of it.
pub struct Way {
    /// `true` under the tests alone: the stand-in door of `tests/hello_common`, on the loopback.
    pub stand_in: bool,
    /// A signed-in client of the notebook, its held paths on this machine; called again, a new client of the same one.
    pub sign_in: Box<dyn Fn() -> Client>,
    /// Every request that crossed, as the stand-in door read it. On the real door, this SDK keeps no copy of what it
    /// sends: the wire is checked under the tests, and the journey checks what it composes.
    pub asked: Arc<Mutex<Vec<Value>>>,
    /// The bearer of each call, as the stand-in door read it (under the tests alone).
    pub bearers: Arc<Mutex<Vec<String>>>,
    /// A client from a printed token, `Client::new(Some(token), …)`: under the tests alone, since this SDK never prints
    /// the sign-in's token.
    pub printed: Option<Box<dyn Fn() -> Client>>,
    /// Where this machine holds the trails.
    pub lanes: Vec<PathBuf>,
    /// The number drawn for this run's trail names (empty under the tests).
    pub run: String,
}

impl Way {
    /// The real door: `Client::login`, as the SDK ships it. A failed sign-in stops here, by name, non-zero.
    pub fn real() -> Way {
        let sign_in = || match Client::login(None, None) {
            Ok(client) => client.session("notebook"),
            Err(e) => {
                println!("  ✘ sign-in\n      {}: {}", e.code, e.message);
                std::process::exit(1);
            }
        };
        // the person signs in now, once; the next clients find the kept sign-in. What the SDK says is kept, so that the
        // line below says where the sign-in was kept, not where it could have been
        let told = std::cell::RefCell::new(Vec::<String>::new());
        let say = |line: &str| {
            told.borrow_mut().push(line.to_string());
            println!("{line}");
        };
        let first = match Client::login_with(None, None, &say, &open_page) {
            Ok(client) => client.session("notebook"),
            Err(e) => {
                println!("  ✘ sign-in\n      {}: {}", e.code, e.message);
                std::process::exit(1);
            }
        };
        println!("{}", signed_in(&first, &told.borrow()));
        drop(first);
        let mut drawn = [0u8; 4];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut drawn).expect("randomness");
        let lanes = risen_learning::held_lanes::HeldLanes::default().root();
        Way { stand_in: false, sign_in: Box::new(sign_in), asked: Arc::default(), bearers: Arc::default(), printed: None,
              lanes: vec![lanes], run: format!("{:06}", u32::from_le_bytes(drawn) % 1_000_000) }
    }

    /// What answers: the engine, or the stand-in of the tests.
    pub fn door(&self) -> &'static str {
        if self.stand_in { "the stand-in's" } else { "the engine's" }
    }

    /// A trail's name for this run: as is under the tests; with the number drawn on the real door.
    pub fn name(&self, name: &str) -> String {
        if self.stand_in { name.to_owned() } else { format!("{name}-{}", self.run) }
    }
}

/// Where this run is signed in, and where the sign-in is kept: no name, nothing the SDK does not already know.
/// The device page, opened once by the system's browser, as `Client::login` opens it: the page as one argument, no
/// shell, not waited for; the SDK has already said it with its code.
fn open_page(url: &str) {
    use std::process::{Command, Stdio};
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    };
    let _ = cmd.arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// Where the sign-in is kept, from what the SDK said at the sign-in: « memory » when it said so, never inferred from
/// what is merely available.
pub fn signed_in(client: &Client, told: &[String]) -> String {
    let kept = if told.iter().any(|line| line.contains("this process's memory")) {
        "this process's memory"
    } else if client.post_absent().is_none() {
        "this computer's dieidos NodeHost"
    } else {
        "this machine's secure store"
    };
    format!("Signed in to {}, kept in {kept}.", risen_learning::oauth::door_origin(&risen_learning::door(None).unwrap_or_default()))
}

/// The calls this journey announced, at most: by the SDK, a gesture on your own trail costs
/// no credit; only the rate is bounded.
static CALLS: AtomicUsize = AtomicUsize::new(0);

/// Before anything is sent: what goes out, where, and how many calls.
pub fn tell(way: &Way, sent: &str, calls: usize) {
    CALLS.store(calls, Ordering::SeqCst);
    if way.stand_in {
        println!("(the door is the stand-in of the tests: nothing reaches a network)");
        return;
    }
    println!("Through https://ai.dieidos.io, to the engine. You sign in with Google or Microsoft.");
    println!("Sent with every call: your sign-in, the session number, the SDK's name and version, and your network");
    println!("address, as any connection carries. Sent by this journey: {sent}");
    println!("It costs 0 credits; it makes at most {calls} call{}.", if calls == 1 { "" } else { "s" });
}

/// The steps held so far: each one's checks pass, or the journey stops there and says which.
pub struct Journey {
    held: usize,
    not_played: usize,
}

thread_local!(static NOTES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) });

/// What the step running now does not play: the step is then said « not played », with no ✔ (a ✔ only for what is
/// played).
pub fn note(line: &str) {
    NOTES.with(|n| n.borrow_mut().push(line.to_owned()));
}

fn said(panic: &(dyn std::any::Any + Send)) -> String {
    panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned())).unwrap_or_default()
}

impl Journey {
    pub fn new(title: &str) -> Self {
        println!("{title}");
        Journey { held: 0, not_played: 0 }
    }
    pub fn floor(&self, name: &str) {
        println!("\n{name}");
    }
    pub fn step(&mut self, title: &str, body: impl FnOnce()) {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)) {
            Ok(()) => {
                let notes = NOTES.with(|n| n.take());
                if notes.is_empty() {
                    self.held += 1;
                    println!("  ✔ {title}");
                } else {
                    // a part of it is not played: no ✔
                    self.not_played += 1;
                    println!("  ⏸ {title}");
                    for line in notes {
                        println!("      not played: {line}");
                    }
                }
            }
            Err(panic) => {
                println!("  ✘ {title}\n      {}", said(panic.as_ref()));
                std::panic::resume_unwind(panic);
            }
        }
    }
    fn waited(&self) -> String {
        if self.not_played == 0 { String::new() } else { format!(" {} not played.", self.not_played) }
    }
    pub fn end(&self, way: &Way, not_proven: &str) {
        let calls = CALLS.load(Ordering::SeqCst);
        if way.stand_in {
            // the stand-in door counts what crossed; this SDK keeps no count of its own on the real door
            let made = way.asked.lock().unwrap().len();
            assert!(made <= calls, "{made} calls made, {calls} announced");
            println!("\n{} steps, all held.{} {made} call{}, 0 credits.", self.held, self.waited(), if made == 1 { "" } else { "s" });
            println!("Not proven here: {not_proven}");
        } else {
            println!("\n{} steps, all held.{} At most {calls} calls, 0 credits.", self.held, self.waited());
            println!("Each trail of this run was forgotten on this machine; the engine keeps nothing.");
        }
        println!("Your turn: python/examples/your_turn.py, your own evaluation kept on a trail."); // the last line: your own evaluation
    }
}

/// The call is refused by name, before anything crosses the wire (counted on the stand-in door).
pub fn refused<T>(way: &Way, call: impl FnOnce() -> Result<T, risen_learning::Error>) {
    let crossed = way.asked.lock().unwrap().len();
    match call() {
        Err(e) => assert!(e.code == "INVALID_REQUEST" && way.asked.lock().unwrap().len() == crossed,
                          "{e}: a refusal before the door sends nothing"),
        Ok(_) => panic!("not refused"),
    }
}

/// The held files in `lanes` that name one of these trails, or show an act or a school's block in the clear: none,
/// when the held lanes are encrypted. A witness folder is checked first, then erased.
pub fn shown_in_clear(lanes: &Path, names: &[&str]) -> Vec<String> {
    let dss4 = STANDARD.encode(b"DSS4");
    let mut marks: Vec<&[u8]> = names.iter().map(|n| n.as_bytes()).collect();
    marks.extend([b"AIMR".as_slice(), b"DSS4", b"DSL4", &dss4.as_bytes()[..4]]);
    let has = |raw: &[u8], m: &[u8]| raw.windows(m.len()).any(|x| x == m);
    let scan = |folder: &Path| -> Vec<String> {
        std::fs::read_dir(folder).expect("read trail directory").map(|entry| entry.expect("read trail entry"))
            .filter(|f| f.path().extension().is_some_and(|e| e == "lane"))
            .filter(|f| {
                let name = f.file_name().to_string_lossy().into_owned();
                let raw = match std::fs::read(f.path()) {
                    Ok(bytes) => bytes,
                    // Another run may have forgotten its own trail since read_dir.
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound
                        && f.path().symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) => return false,
                    Err(e) => panic!("read trail: {e}"),
                };
                marks.iter().any(|m| has(&raw, m)) || names.iter().any(|n| name.contains(n))
            })
            .map(|f| f.file_name().to_string_lossy().into_owned())
            .collect()
    };
    let witness = temp("witness");
    for (i, m) in marks.iter().enumerate() {
        std::fs::write(witness.join(format!("w{i}.lane")), [&[0u8; 32][..], *m, &[0u8; 32][..]].concat()).unwrap();
    }
    std::fs::write(witness.join(format!("{}.lane", names[0])), [0u8; 64]).unwrap();
    std::fs::write(witness.join("neutral.lane"), [0u8; 64]).unwrap();
    let mut found = scan(&witness);
    let _ = std::fs::remove_dir_all(&witness);
    found.sort();
    let mut expected: Vec<String> = (0..marks.len()).map(|i| format!("w{i}.lane")).collect();
    expected.push(format!("{}.lane", names[0]));
    expected.sort();
    assert_eq!(found, expected, "the clear-text check misses a witness");
    scan(lanes)
}

/// A fresh folder under the temporary one.
pub fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rl-hello-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The `.lane` files left in a folder.
pub fn lane_files(dir: &Path) -> usize {
    std::fs::read_dir(dir).map(|d| d.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "lane")).count()).unwrap_or(0)
}


pub fn receipt_handoff(example: &str) -> bool {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("--handoff") {
        return false;
    }
    let file = format!("{example}-receipt.json");
    match args.get(1).map(String::as_str).filter(|_| args.len() == 2) {
        Some("agent-a") => {
            assert!(!Path::new(&file).exists(), "{file} exists. Start in a fresh directory.");
            false
        }
        Some("agent-b") => {
            let receipt: serde_json::Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
            assert!(receipt.get("signer_id").is_some(), "Expected the signed receipt from agent A.");
            let reader = (Way::real().sign_in)();
            let trail = reader.trail(&format!("verify-{example}")).unwrap();
            let answer = trail.decide_receipt(&receipt).unwrap();
            assert!(answer["verified"] == true && answer["signer_is_engine_in_service"] == true, "agent-b: receipt refused.");
            let mut copy = receipt.clone();
            copy["tolerance"] = serde_json::json!(if receipt["tolerance"] == 0.5 { 0.0 } else { 0.5 });
            assert_eq!(trail.decide_receipt(&copy).unwrap()["verified"], false, "agent-b: altered copy was not rejected.");
            println!("agent-b: verified A's receipt and rejected a changed copy without A's journal.");
            println!("{}", review(example, &receipt));
            true
        }
        _ => panic!("Expected --handoff agent-a or --handoff agent-b"),
    }
}

fn review(example: &str, receipt: &serde_json::Value) -> String {
    let rows = receipt["lesson"].as_array().expect("Expected a signed lesson");
    let iris = example == "iris";
    assert!(rows.len() == if iris { 5 } else { 2 } && rows.iter().enumerate().all(|(i, row)| {
        row.as_array().is_some_and(|r| r.len() == 3)
            && row[1].as_u64() == Some(if i == 4 { 4 } else { 0 })
            && row[2].as_f64().is_some_and(|n| [-1.0, 0.0, 1.0].contains(&n))
    }), "Unexpected evaluation layout. Check the example and receipt.");
    if iris {
        let scores = [0, 1, 2, 4].map(|i| rows[i][2].as_f64().unwrap());
        let count = |n: f64| scores.iter().filter(|&&s| s == n).count();
        return format!("Blackboard | Iris: replace the guess with its correction. Of 4 checked flowers, {} correct, {} wrong, {} silent.",
                       count(1.0), count(-1.0), count(0.0));
    }
    let days: Vec<_> = rows.iter().enumerate().filter(|(_, row)| row[2].as_f64() != Some(1.0))
        .map(|(i, _)| format!("day {}", i + 1)).collect();
    format!("Blackboard | HAR: simulated days to review from A's checks: {}.",
            if days.is_empty() { "none".to_owned() } else { days.join(", ") })
}

pub fn share_receipt(example: &str, receipt: &serde_json::Value, stand_in: bool) {
    if !stand_in {
        println!("{}", review(example, receipt));
    }
    if std::env::args().skip(1).eq(["--handoff", "agent-a"]) {
        let path = format!("{example}-receipt.json");
        let file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap();
        serde_json::to_writer(file, receipt).unwrap();
        println!("agent-a: share {path} with the next reader. The encrypted trail stays local.");
    }
}
