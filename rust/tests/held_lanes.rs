//! a person's own paths held on their machine — encrypted at rest, the key in the secure store, written whole or not.
//! The secure store is a stand-in, as in the Python and TypeScript tests; the door is a loopback stand-in that speaks
//! `held-wire/1`: the request's JSON without any byte field in `content`, its bytes in ONE container (`aimer`), the
//! answer's bytes in the result's resource item.

mod common;

use common::{chunks, container, held_door, Asked};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use risen_learning::held_lanes::{HeldLanes, Keychain};
use risen_learning::Client;
use serde_json::{json, Value};

struct Memory(Arc<Mutex<Option<String>>>);

impl Keychain for Memory {
    fn get(&self) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn set(&self, value: &str) -> Result<(), String> {
        *self.0.lock().unwrap() = Some(value.into());
        Ok(())
    }
}

struct Broken;

impl Keychain for Broken {
    fn get(&self) -> Result<Option<String>, String> {
        Err("no keychain".into())
    }
    fn set(&self, _: &str) -> Result<(), String> {
        Err("no keychain".into())
    }
}

/// A secure store that answers slowly (the window two first users met in), and counts its reads and what was drawn into
/// it; `other`: the value it gives back at its second read (as if another process wrote last).
struct Slow {
    kept: Arc<Mutex<Option<String>>>,
    sets: Arc<Mutex<usize>>,
    reads: Arc<Mutex<usize>>,
    other: Option<String>,
}

impl Slow {
    fn new(kept: Option<String>, other: Option<String>) -> (Self, Arc<Mutex<Option<String>>>, Arc<Mutex<usize>>, Arc<Mutex<usize>>) {
        let (k, s, r) = (Arc::new(Mutex::new(kept)), Arc::new(Mutex::new(0)), Arc::new(Mutex::new(0)));
        (Slow { kept: k.clone(), sets: s.clone(), reads: r.clone(), other }, k, s, r)
    }
}

impl Keychain for Slow {
    fn get(&self) -> Result<Option<String>, String> {
        std::thread::sleep(std::time::Duration::from_millis(10));
        let mut reads = self.reads.lock().unwrap();
        *reads += 1;
        if *reads == 2 {
            if let Some(o) = &self.other {
                *self.kept.lock().unwrap() = Some(o.clone());
            }
        }
        Ok(self.kept.lock().unwrap().clone())
    }
    fn set(&self, value: &str) -> Result<(), String> {
        std::thread::sleep(std::time::Duration::from_millis(10));
        *self.sets.lock().unwrap() += 1;
        *self.kept.lock().unwrap() = Some(value.into());
        Ok(())
    }
}

/// A secure store shared with each first user: the same store, each user its own `HeldLanes` (as processes are).
struct Shared(Arc<Slow>);

impl Keychain for Shared {
    fn get(&self) -> Result<Option<String>, String> {
        self.0.get()
    }
    fn set(&self, value: &str) -> Result<(), String> {
        self.0.set(value)
    }
}

/// `n` first users at once, each its own `HeldLanes` on one secure store and one place: each takes the key and writes one
/// act on its own path. Returns the keys.
fn first_users(chain: Arc<Slow>, dir: &std::path::Path, n: usize) -> Vec<String> {
    use base64::Engine as _;
    (0..n)
        .map(|i| {
            let (chain, dir) = (chain.clone(), dir.to_path_buf());
            std::thread::spawn(move || {
                let held = HeldLanes::with(Box::new(Shared(chain)), Some(dir));
                let key = held.key().unwrap();
                let name = HeldLanes::place(&key, URL, "notes", &format!("path-{i}"), "i");
                let act = base64::engine::general_purpose::STANDARD.encode(format!("act {i}"));
                held.save(&key, &name, &json!({"aimer": act, "tag": "a".repeat(64)}), None).unwrap();
                key
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect()
}

fn acts(dir: &std::path::Path, key: &str, n: usize) -> Vec<Option<String>> {
    let held = HeldLanes::with(Box::new(Broken), Some(dir.to_path_buf()));
    (0..n)
        .map(|i| {
            let name = HeldLanes::place(key, URL, "notes", &format!("path-{i}"), "i");
            held.load(key, &name).unwrap().0.and_then(|r| r["aimer"].as_str().map(String::from))
        })
        .collect()
}

/// eight first users at once — one key drawn, the same for all, and the eight acts
/// written are read again under the key that stays; before, each could draw its own and the last one written won.
#[test]
fn k4_eight_first_users_draw_one_key_and_every_act_is_read_again() {
    use base64::Engine as _;
    let dir = temp("key-race");
    let (slow, kept, sets, _) = Slow::new(None, None);
    let keys = first_users(Arc::new(slow), &dir, 8);
    assert_eq!(*sets.lock().unwrap(), 1, "one key drawn");
    let key = kept.lock().unwrap().clone().unwrap();
    assert!(keys.iter().all(|k| *k == key), "the same key for all");
    let want: Vec<Option<String>> = (0..8).map(|i| Some(base64::engine::general_purpose::STANDARD.encode(format!("act {i}")))).collect();
    assert_eq!(acts(&dir, &key, 8), want, "every act is read again");
    assert!(!std::fs::read_dir(&dir).unwrap().any(|e| e.unwrap().path().extension().is_some_and(|x| x == "lock")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn k1_the_key_is_read_once_then_kept_in_memory() {
    let dir = temp("key-kept");
    let (slow, _, _, reads) = Slow::new(None, None);
    let held = HeldLanes::with(Box::new(slow), Some(dir.clone()));
    let first = held.key().unwrap();
    let after = *reads.lock().unwrap();
    assert_eq!(held.key().unwrap(), first);
    assert_eq!(*reads.lock().unwrap(), after, "the second use reads no keychain");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn k3_a_key_present_is_never_written_again() {
    let dir = temp("key-present");
    let present = "cd".repeat(32);
    let (slow, _, sets, _) = Slow::new(Some(present.clone()), None);
    let keys = first_users(Arc::new(slow), &dir, 8);
    assert!(keys.iter().all(|k| *k == present));
    assert_eq!(*sets.lock().unwrap(), 0, "never written again");
    let _ = std::fs::remove_dir_all(&dir);
}

/// add. 8, D2: `keyring` answers NoEntry (None) for no entry and Ok("") for an entry present and empty —
/// the empty one is refused by name, never taken for absent, and nothing is written over it.
#[test]
fn d2_an_entry_present_but_empty_is_refused_by_name_and_nothing_drawn_over_it() {
    for present in ["", "not a key", &"CD".repeat(32), &"cd".repeat(31)] {
        let dir = temp("key-empty");
        let (slow, kept, sets, _) = Slow::new(Some(present.to_string()), None);
        let said = HeldLanes::with(Box::new(slow), Some(dir.clone())).key().unwrap_err();
        assert_eq!(said.code, "SECURE_STORE_UNAVAILABLE", "{present:?}");
        assert!(said.message.contains("present but unread"), "{}", said.message);
        assert_eq!(*sets.lock().unwrap(), 0, "nothing drawn over it");
        assert_eq!(kept.lock().unwrap().as_deref(), Some(present));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn k2_only_the_value_read_again_is_used() {
    let dir = temp("key-again");
    let other = "ab".repeat(32);
    let (slow, _, sets, _) = Slow::new(None, Some(other.clone()));
    let held = HeldLanes::with(Box::new(slow), Some(dir.clone()));
    assert_eq!(held.key().unwrap(), other);
    assert_eq!(*sets.lock().unwrap(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// One secure store for two processes: a file, slow, that counts what was drawn into it.
struct FileChain(PathBuf);

impl Keychain for FileChain {
    fn get(&self) -> Result<Option<String>, String> {
        std::thread::sleep(std::time::Duration::from_millis(50));
        Ok(std::fs::read_to_string(&self.0).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v["key"].as_str().map(String::from)))
    }
    fn set(&self, value: &str) -> Result<(), String> {
        std::thread::sleep(std::time::Duration::from_millis(50));
        let sets = std::fs::read_to_string(&self.0).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v["sets"].as_u64()).unwrap_or(0);
        std::fs::write(&self.0, json!({"key": value, "sets": sets + 1}).to_string()).map_err(|e| e.to_string())
    }
}

/// The child of `k4_two_processes_draw_one_key`: runs only when that test starts it.
#[test]
fn k4_child_process() {
    let Ok(args) = std::env::var("RL_KEY_CHILD") else { return };
    use base64::Engine as _;
    let a: Vec<&str> = args.split('|').collect();
    let (chain, dir, start, i) = (PathBuf::from(a[0]), PathBuf::from(a[1]), a[2].parse::<u128>().unwrap(), a[3]);
    while std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() < start {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let held = HeldLanes::with(Box::new(FileChain(chain)), Some(dir));
    let key = held.key().unwrap();
    let name = HeldLanes::place(&key, URL, "notes", &format!("path-{i}"), "i");
    let act = base64::engine::general_purpose::STANDARD.encode(format!("act {i}"));
    held.save(&key, &name, &json!({"aimer": act, "tag": "a".repeat(64)}), None).unwrap();
    println!("KEY={key}");
}

/// Two processes, one secure store, one place, a first use each at the same instant: one key drawn, both acts read.
#[test]
fn k4_two_processes_draw_one_key_and_both_acts_are_read_again() {
    use base64::Engine as _;
    if std::env::var("RL_KEY_CHILD").is_ok() {
        return;
    }
    let dir = temp("key-processes");
    std::fs::create_dir_all(&dir).unwrap();
    let chain = dir.join("keychain.json");
    let lanes = dir.join("lanes");
    let start = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() + 1500;
    let children: Vec<_> = (0..2)
        .map(|i| {
            std::process::Command::new(std::env::current_exe().unwrap())
                .args(["k4_child_process", "--exact", "--nocapture", "--test-threads=1"])
                .env("RL_KEY_CHILD", format!("{}|{}|{start}|{i}", chain.display(), lanes.display()))
                .output_spawn()
        })
        .collect();
    let outs: Vec<String> = children.into_iter().map(|c| String::from_utf8_lossy(&c.wait_with_output().unwrap().stdout).into_owned()).collect();
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(&chain).unwrap()).unwrap();
    assert_eq!(kept["sets"], 1, "one key drawn: {outs:?}");
    let key = kept["key"].as_str().unwrap().to_string();
    for o in &outs {
        assert!(o.contains(&format!("KEY={key}")), "each process took the key that stays: {o}");
    }
    let want: Vec<Option<String>> = (0..2).map(|i| Some(base64::engine::general_purpose::STANDARD.encode(format!("act {i}")))).collect();
    assert_eq!(acts(&lanes, &key, 2), want);
    let _ = std::fs::remove_dir_all(&dir);
}

trait SpawnPiped {
    fn output_spawn(&mut self) -> std::process::Child;
}

impl SpawnPiped for std::process::Command {
    fn output_spawn(&mut self) -> std::process::Child {
        self.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap()
    }
}

fn tag_of(lane: &[u8]) -> String {
    let k = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, b"engine-held-lane-v1");
    ring::hmac::sign(&k, lane).as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

/// The engine, held, behind a loopback door: a seal appends the act to the bytes it is handed and seals the result
/// (the answer's container holds HLAN, its JSON the `tag`); nothing is kept.
fn door(untagged: Arc<AtomicBool>, in_json: Arc<AtomicBool>) -> (String, Arc<Mutex<Vec<Asked>>>) {
    held_door(move |got| {
        let req = &got.req;
        let mut acts = String::from_utf8(got.chunk("HLAN").pop().unwrap_or_default()).unwrap();
        match req["type"].as_str().unwrap() {
            "consolidate" => (json!({"forms": []}), None),
            "seal" => {
                acts += &format!("{}:{};", req["verb_id"], req["outcome"]);
                let mut a = json!({"acts": acts.matches(';').count(), "fingerprint": "p"});
                if !untagged.load(Ordering::SeqCst) {
                    a["tag"] = json!(tag_of(acts.as_bytes()));
                }
                if in_json.load(Ordering::SeqCst) {
                    a["aimer"] = json!(base64::engine::general_purpose::STANDARD.encode(&acts)); // a door from before held-wire/1
                }
                (a, Some(container(&[("HLAN", acts.as_bytes())])))
            }
            _ => (json!({"acts": acts.matches(';').count(), "fingerprint": "p", "state": "matches"}), None),
        }
    })
}

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rl-held-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

const URL: &str = "http://127.0.0.1:1/mcp";

/// `send` for a gesture: the request's JSON through the client's Write, as `Lane` and `Trail` send it.
fn via<'a>(c: &'a Client, kind: &'a str) -> impl Fn(Value) -> Result<Value, risen_learning::Error> + 'a {
    move |mut f: Value| {
        f["type"] = json!(kind);
        c.request(f, None)
    }
}

#[test]
fn a_personal_path_is_held_encrypted_and_written_whole() {
    let dir = temp("whole");
    let chain = Arc::new(Mutex::new(None));
    let held = HeldLanes::with(Box::new(Memory(chain.clone())), Some(dir.clone()));
    let (untagged, in_json) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let (url, asked) = door(untagged.clone(), in_json.clone());
    let c = Client::new(Some("k".into()), Some(&url));
    let last = || asked.lock().unwrap().last().unwrap().clone();
    let count = || asked.lock().unwrap().len();

    let broken = HeldLanes::with(Box::new(Broken), Some(dir.clone()));
    let refused = broken.ask(URL, "notes", "alice", "i", "read", json!({}), via(&c, "read")).unwrap_err();
    assert_eq!(refused.code, "SECURE_STORE_UNAVAILABLE");
    assert_eq!(count(), 0, "nothing is sent without a keychain");

    held.ask(URL, "notes", "alice", "i", "seal", json!({"verb_id": 3, "outcome": 1, "expect_acts": 0}), via(&c, "seal")).unwrap();
    let first = last();
    assert_eq!(first.req["held"], json!(true), "a new path, held");
    for k in ["aimer", "tag", "school", "expect_acts"] {
        assert!(first.req.get(k).is_none(), "no `{k}` in the request's JSON");
    }
    assert!(first.chunks.is_none(), "an empty lane: no container");
    assert_eq!(chain.lock().unwrap().as_deref().map(str::len), Some(64), "the key drawn once into the keychain");
    let files: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().into_string().unwrap()).collect();
    assert_eq!(files.len(), 1);
    assert!(!files[0].contains("alice") && !files[0].contains("notes"), "named by no one");
    let raw = std::fs::read(dir.join(&files[0])).unwrap();
    assert!(!raw.windows(4).any(|w| w == b"3:1;") && !raw.windows(4).any(|w| w == b"HLAN"), "encrypted at rest");

    // at rest, once opened: the container itself, HLAN then HTAG (the seal in ASCII hex)
    let key = held.key().unwrap();
    let name = HeldLanes::place(&key, URL, "notes", "alice", "i");
    let plain = risen_learning_core::rest::open_at_rest(&unhex(&key), &name, &raw).unwrap();
    assert_eq!(chunks(&plain), vec![("HLAN".into(), b"3:1;".to_vec()), ("HTAG".into(), tag_of(b"3:1;").into_bytes())]);

    let answer = held.ask(URL, "notes", "alice", "i", "seal", json!({"verb_id": 4, "outcome": -1}), via(&c, "seal")).unwrap();
    let second = last();
    assert_eq!(second.chunk("HLAN"), vec![b"3:1;".to_vec()], "the kept bytes, in the container");
    assert_eq!(second.req["tag"], json!(tag_of(b"3:1;")), "the seal, in the JSON");
    assert!(second.req.get("aimer").is_none());
    assert!(answer.get("aimer").is_none() && answer.get("tag").is_none() && answer["acts"] == 2, "read as before");

    let before = std::fs::read(dir.join(&files[0])).unwrap();
    untagged.store(true, Ordering::SeqCst);
    let e = held.ask(URL, "notes", "alice", "i", "seal", json!({"verb_id": 5, "outcome": 1}), via(&c, "seal")).unwrap_err();
    untagged.store(false, Ordering::SeqCst);
    assert_eq!(e.code, "HELD_SEAL_UNTAGGED");
    assert_eq!(std::fs::read(dir.join(&files[0])).unwrap(), before, "never written");

    in_json.store(true, Ordering::SeqCst);
    let e = held.ask(URL, "notes", "alice", "i", "seal", json!({"verb_id": 5, "outcome": 1}), via(&c, "seal")).unwrap_err();
    in_json.store(false, Ordering::SeqCst);
    assert_eq!(e.code, "HELD_NOT_AIMER", "bytes in an answer's JSON: refused, no transition");
    assert_eq!(std::fs::read(dir.join(&files[0])).unwrap(), before, "never written");
    let n = count();
    let e = held.ask(URL, "notes", "alice", "i", "read", json!({"aimer": "QUE="}), via(&c, "read")).unwrap_err();
    assert_eq!((e.code.as_str(), count()), ("HELD_NOT_AIMER", n), "a byte field in the request: nothing sent");

    let (_, old) = held.load(&key, &name).unwrap();
    held.ask(URL, "notes", "alice", "i", "seal", json!({"verb_id": 6, "outcome": 1}), via(&c, "seal")).unwrap();
    let (now, raw_now) = held.load(&key, &name).unwrap();
    let now = now.unwrap();
    assert_eq!(now["aimer"], json!(base64::engine::general_purpose::STANDARD.encode("3:1;4:-1;6:1;")), "load reads as before");
    assert_eq!(held.save(&key, &name, &now, old.as_deref()).unwrap_err().code, "ACTS_MOVED");
    assert_eq!(held.load(&key, &name).unwrap().1, raw_now, "written only over the file that was read");

    let bob = HeldLanes::place(&key, URL, "notes", "bob", "i");
    std::fs::write(dir.join(format!("{bob}.lane")), raw_now.as_ref().unwrap()).unwrap();
    let moved = held.ask(URL, "notes", "bob", "i", "read", json!({}), via(&c, "read")).unwrap_err();
    assert_eq!(moved.code, "REST_UNOPENED", "a file moved to another path does not open");
    std::fs::remove_file(dir.join(format!("{bob}.lane"))).unwrap();
    assert_eq!(held.load(&"00".repeat(32), &name).unwrap_err().code, "REST_UNOPENED", "nor under another key");

    held.ask(URL, "notes", "bob", "i", "read", json!({"drop": [], "master": "alice"}), via(&c, "read")).unwrap();
    let m = last();
    assert!(m.chunk("HLAN").is_empty(), "bob holds nothing");
    assert_eq!(m.chunk("HMST"), vec![b"3:1;4:-1;6:1;".to_vec()], "the master's bytes, in the container");
    assert!(m.req["master"] == "alice" && m.req["master_tag"] == json!(tag_of(b"3:1;4:-1;6:1;")) && m.req.get("master_aimer").is_none(),
            "the master's seal, in the JSON");
    let n = count();
    let none = held.ask(URL, "notes", "bob", "i", "read", json!({"drop": [], "master": "nobody"}), via(&c, "read")).unwrap_err();
    assert_eq!((none.code.as_str(), count()), ("MASTER_NOT_HELD", n), "a master not held here: nothing sent");

    held.consolidate(URL, "notes", &[("alice", "i"), ("carl", "i")], |mut req| {
        req["context"] = json!("personal");
        c.request(req, None)
    }).unwrap();
    let cs = last();
    assert!(cs.req["type"] == "consolidate" && cs.req["held"] == true);
    assert_eq!(cs.req["points"], json!([{"token": "alice", "idea": "i", "tag": tag_of(b"3:1;4:-1;6:1;")},
                                         {"token": "carl", "idea": "i", "tag": null}]), "each path's seal; no bytes in the JSON");
    assert_eq!(cs.chunk("HPNT"), vec![b"3:1;4:-1;6:1;".to_vec(), vec![]], "each path's bytes in order, an empty one empty");

    let n = count();
    let erased = held.ask(URL, "notes", "alice", "i", "erase", json!({}), via(&c, "erase")).unwrap();
    assert_eq!((erased["erased"].clone(), count()), (json!(1), n), "the holder erases; nothing is asked");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_vector_names_the_same_file_and_a_json_file_is_refused_with_its_remedy() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../vectors/held-lane-v1.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let s = |k: &str| v[k].as_str().unwrap().to_string();
    assert_eq!(HeldLanes::place(&s("key"), &s("url"), &s("session"), &s("token"), &s("idea")), s("name"));
    let dir = temp("vector");
    std::fs::create_dir_all(&dir).unwrap();
    // the vector's file was kept before held-wire/1: it opens to JSON
    assert!(s("plain").starts_with('{'));
    std::fs::write(dir.join(format!("{}.lane", s("name"))), unhex(&s("sealed_hex"))).unwrap();
    let held = HeldLanes::with(Box::new(Memory(Arc::new(Mutex::new(Some(s("key")))))), Some(dir.clone()));
    let e = held.load(&s("key"), &s("name")).unwrap_err();
    assert_eq!(e.code, "HELD_NOT_AIMER");
    assert!(e.message.contains("erase") && e.message.contains("seal"), "its remedy said: {}", e.message);

    // no transition: a gesture is refused, nothing sent; the table too; erasing it is the way out
    let (url, asked) = door(Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let c = Client::new(Some("k".into()), Some(&url));
    let (session, token, idea) = (s("session"), s("token"), s("idea"));
    let e = held.ask(&s("url"), &session, &token, &idea, "read", json!({}), via(&c, "read")).unwrap_err();
    assert_eq!((e.code.as_str(), asked.lock().unwrap().len()), ("HELD_NOT_AIMER", 0));
    assert_eq!(held.ask(&s("url"), &session, &token, &idea, "table", json!({}), via(&c, "table")).unwrap_err().code, "HELD_NOT_AIMER");
    let erased = held.ask(&s("url"), &session, &token, &idea, "erase", json!({}), via(&c, "erase")).unwrap();
    assert_eq!(erased["erased"], 1);
    held.ask(&s("url"), &session, &token, &idea, "seal", json!({"verb_id": 1, "outcome": 1}), via(&c, "seal")).unwrap();
    let (record, _) = held.load(&s("key"), &s("name")).unwrap();
    assert_eq!(record.unwrap()["tag"], json!(tag_of(b"1:1;")), "sealed again, as a container");
    let _ = std::fs::remove_dir_all(&dir);
}

// ── a school: its state and its lessons, `[SST4, SLE4 rank 1, …, SLE4 rank n]` ──

fn state(counter: u64) -> Vec<u8> {
    [b"DSS4\x01".as_slice(), &counter.to_be_bytes(), &[7u8; 40]].concat()
}

fn lesson(rank: u64) -> Vec<u8> {
    common::lesson_key::use_test_key(); // the stand-in signs with the test key: in this process alone
    common::lesson_key::lesson(rank)
}

/// One answer: its JSON and its container's chunks.
type Scripted = (Value, Vec<(&'static str, Vec<u8>)>);

/// A door that answers each held call in turn, from this script; `before` runs as each call arrives.
fn scripted(answers: Vec<Scripted>, before: impl Fn(usize) + Send + 'static)
    -> (String, Arc<Mutex<Vec<Asked>>>) {
    let script = Mutex::new(answers.into_iter().collect::<std::collections::VecDeque<_>>());
    let n = Mutex::new(0usize);
    held_door(move |_| {
        let mut i = n.lock().unwrap();
        before(*i);
        *i += 1;
        let (a, chunks) = script.lock().unwrap().pop_front().expect("an answer scripted");
        let back = (!chunks.is_empty()).then(|| container(&chunks.iter().map(|(k, p)| (*k, p.as_slice())).collect::<Vec<_>>()));
        (a, back)
    })
}

struct School {
    dir: PathBuf,
    held: HeldLanes,
    key: String,
    name: String,
}

impl School {
    fn new(tag: &str) -> Self {
        let dir = temp(tag);
        let held = HeldLanes::with(Box::new(Memory(Arc::new(Mutex::new(None)))), Some(dir.clone()));
        let key = held.key().unwrap();
        let name = HeldLanes::place(&key, URL, "s", "school", "");
        School { dir, held, key, name }
    }
    fn file(&self) -> PathBuf {
        self.dir.join(format!("{}.lane", self.name))
    }
    fn ask(&self, c: &Client, kind: &'static str, fields: Value) -> Result<Value, risen_learning::Error> {
        self.held.ask(URL, "s", "school", "", kind, fields, via(c, kind))
    }
    /// The file's container, opened.
    fn at_rest(&self) -> Vec<(String, Vec<u8>)> {
        chunks(&risen_learning_core::rest::open_at_rest(&unhex(&self.key), &self.name, &std::fs::read(self.file()).unwrap()).unwrap())
    }
    /// Keep this plain content as the file, sealed at rest as the SDK seals it.
    fn put(&self, plain: &[u8]) {
        std::fs::create_dir_all(&self.dir).unwrap();
        let sealed = risen_learning_core::rest::seal_at_rest(&unhex(&self.key), &[1u8; 12], &self.name, plain).unwrap();
        std::fs::write(self.file(), sealed).unwrap();
    }
}

impl Drop for School {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn words() -> Value {
    json!({"codes": {"trail": "silence"}, "acts": 0, "fingerprint": "p"})
}

#[test]
fn a_school_is_kept_as_its_state_then_its_lessons_and_only_the_state_crosses() {
    let s = School::new("school-rest");
    let (url, asked) = scripted(vec![
        (words(), vec![("SST4", state(0))]),                       // the declaration: counter 0, no chunk
        (words(), vec![("SST4", state(1)), ("SLE4", lesson(1))]),  // a day: the new state and the new chunk
        (json!({"advice": [5]}), vec![]),                          // Deliberate: no school chunk
        (words(), vec![("SST4", state(2)), ("SLE4", lesson(2))]),  // another day
    ], |_| {});
    let c = Client::new(Some("k".into()), Some(&url));
    s.ask(&c, "decide", json!({"receipt": [["a"], [2], 1, "own"]})).unwrap();
    assert_eq!(s.at_rest(), vec![("SST4".into(), state(0))], "declared: the state alone");
    s.ask(&c, "decide", json!({"receipt": [[0]]})).unwrap();
    s.ask(&c, "deliberate", json!({"fingerprint": [[0]]})).unwrap();
    s.ask(&c, "decide", json!({"receipt": [[0]]})).unwrap();
    assert_eq!(s.at_rest(), vec![("SST4".into(), state(2)), ("SLE4".into(), lesson(1)), ("SLE4".into(), lesson(2))],
               "recomposed: the state replaced, each new chunk after the others");
    let asked = asked.lock().unwrap();
    assert!(asked[0].chunks.is_none(), "a declaration carries no container");
    for (i, want) in [(1, 0), (2, 1), (3, 1)] {
        assert_eq!(asked[i].chunks, Some(vec![("SST4".to_string(), state(want))]),
                   "call {i}: the state alone — no SLE4 ever goes in a request (SCHOOL_LESSONS_REFUSED at the door)");
        assert!(asked[i].req.get("school").is_none() && asked[i].req.get("lesson").is_none());
    }
}

#[test]
fn a_rotation_replaces_the_state_and_keeps_the_lessons() {
    let s = School::new("school-rotation");
    let mut rotated = state(1);
    rotated[4] = 2; // a higher key's number, the same counter
    let (url, _) = scripted(vec![
        (words(), vec![("SST4", state(0))]),
        (words(), vec![("SST4", state(1)), ("SLE4", lesson(1))]),
        (json!({"advice": [5]}), vec![("SST4", rotated.clone())]),
    ], |_| {});
    let c = Client::new(Some("k".into()), Some(&url));
    s.ask(&c, "decide", json!({"receipt": [["a"], [2], 1, "own"]})).unwrap();
    s.ask(&c, "decide", json!({"receipt": [[0]]})).unwrap();
    s.ask(&c, "deliberate", json!({"fingerprint": [[0]]})).unwrap();
    assert_eq!(s.at_rest(), vec![("SST4".into(), rotated), ("SLE4".into(), lesson(1))]);
}

#[test]
fn a_lesson_chunk_outside_a_decide_s_answer_is_held_not_aimer() {
    let s = School::new("school-lesson-out");
    let (url, _) = scripted(vec![
        (words(), vec![("SST4", state(0))]),
        (json!({"advice": [5]}), vec![("SST4", state(1)), ("SLE4", lesson(1))]),
        (words(), vec![("SLE4", lesson(1))]),
        (words(), vec![("SST4", state(1)), ("SLE4", lesson(1)), ("SLE4", lesson(2))]),
    ], |_| {});
    let c = Client::new(Some("k".into()), Some(&url));
    s.ask(&c, "decide", json!({"receipt": [["a"], [2], 1, "own"]})).unwrap();
    let before = std::fs::read(s.file()).unwrap();
    assert_eq!(s.ask(&c, "deliberate", json!({"fingerprint": [[0]]})).unwrap_err().code, "HELD_NOT_AIMER", "a lesson to a Deliberate");
    assert_eq!(s.ask(&c, "decide", json!({"receipt": [[0]]})).unwrap_err().code, "HELD_NOT_AIMER", "a lesson without its state");
    assert_eq!(s.ask(&c, "decide", json!({"receipt": [[0]]})).unwrap_err().code, "HELD_NOT_AIMER", "two lessons for one day");
    assert_eq!(std::fs::read(s.file()).unwrap(), before, "nothing kept");
}

#[test]
fn the_retired_school_format_is_refused_by_its_name_on_the_wire_and_at_rest() {
    // on the wire: SBLK is an unknown kind; a state that starts DSB2 is the retired format
    let s = School::new("school-retired-wire");
    let mut sblk = container(&[("HLAN", b"DSB2\x01old")]);
    sblk[16..20].copy_from_slice(b"SBLK");
    let (url, _) = scripted(vec![(words(), vec![("SST4", [b"DSB2\x01".as_slice(), &[0u8; 48]].concat())])], |_| {});
    let c = Client::new(Some("k".into()), Some(&url));
    assert_eq!(s.ask(&c, "decide", json!({"receipt": [["a"], [2], 1, "own"]})).unwrap_err().code, "SCHOOL_FORMAT_RETIRED");
    assert!(!s.file().exists(), "nothing kept");
    let (url, _) = held_door(move |_| (words(), Some(sblk.clone())));
    let c = Client::new(Some("k".into()), Some(&url));
    assert_eq!(s.ask(&c, "decide", json!({"receipt": [["a"], [2], 1, "own"]})).unwrap_err().code, "HELD_NOT_AIMER");

    // at rest: a file holding SBLK, or a state or a lesson starting DSB2 — refused with its remedy, nothing sent
    let (url, asked) = scripted(vec![], |_| {});
    let c = Client::new(Some("k".into()), Some(&url));
    let mut file_sblk = container(&[("SST4", b"whatever")]);
    file_sblk[16..20].copy_from_slice(b"SBLK");
    for plain in [file_sblk, container(&[("SST4", &[b"DSB2\x01".as_slice(), &[0u8; 48]].concat())]),
                  container(&[("SST4", &state(1)), ("SLE4", b"DSB2\x01old")])] {
        s.put(&plain);
        let e = s.ask(&c, "deliberate", json!({"fingerprint": [[0]]})).unwrap_err();
        assert_eq!(e.code, "SCHOOL_FORMAT_RETIRED");
        assert!(e.message.contains("forget") && e.message.contains("declare"), "its remedy: {}", e.message);
    }
    assert!(asked.lock().unwrap().is_empty(), "nothing sent");
    assert_eq!(s.ask(&c, "erase", json!({})).unwrap()["erased"], 1, "erasing it is the way out");
}

#[test]
fn a_decide_replaces_the_file_only_if_it_is_still_the_one_read() {
    let s = School::new("school-moved");
    let file = s.file();
    let (url, _) = scripted(vec![
        (words(), vec![("SST4", state(0))]),
        (words(), vec![("SST4", state(1)), ("SLE4", lesson(1))]),
    ], move |i| if i == 1 { std::fs::write(&file, b"another gesture wrote here").unwrap() });
    let c = Client::new(Some("k".into()), Some(&url));
    s.ask(&c, "decide", json!({"receipt": [["a"], [2], 1, "own"]})).unwrap();
    assert_eq!(s.ask(&c, "decide", json!({"receipt": [[0]]})).unwrap_err().code, "ACTS_MOVED");
    assert_eq!(std::fs::read(s.file()).unwrap(), b"another gesture wrote here", "never forced");
}

#[test]
fn a_school_s_counter_never_goes_back() {
    let s = School::new("school-recoil");
    let (url, _) = scripted(vec![
        (words(), vec![("SST4", state(0))]),
        (words(), vec![("SST4", state(1)), ("SLE4", lesson(1))]),
        (words(), vec![("SST4", state(0)), ("SLE4", lesson(1))]),
    ], |_| {});
    let c = Client::new(Some("k".into()), Some(&url));
    s.ask(&c, "decide", json!({"receipt": [["a"], [2], 1, "own"]})).unwrap();
    s.ask(&c, "decide", json!({"receipt": [[0]]})).unwrap();
    assert_eq!(s.ask(&c, "decide", json!({"receipt": [[0]]})).unwrap_err().code, "SCHOOL_BLOCK_RECOILED");
    assert_eq!(s.at_rest().len(), 2, "the newer state and its lesson stay");
}

#[test]
fn a_school_is_not_consolidated() {
    let s = School::new("school-consolidate");
    let (url, asked) = scripted(vec![(words(), vec![("SST4", state(0))])], |_| {});
    let c = Client::new(Some("k".into()), Some(&url));
    s.ask(&c, "decide", json!({"receipt": [["a"], [2], 1, "own"]})).unwrap();
    let e = s.held.consolidate(URL, "s", &[("school", "")], |req| c.request(req, None)).unwrap_err();
    assert_eq!((e.code.as_str(), asked.lock().unwrap().len()), ("INVALID_REQUEST", 1), "refused, nothing sent");
}

// ──: In all three SDKs, strict and bounded reading, the container to a held request only ──

#[test]
fn a_school_whose_counter_does_not_count_its_lessons_is_not_kept() {
    let s = School::new("school-k3");
    let (url, _) = scripted(vec![
        (words(), vec![("SST4", state(1))]),                       // a declaration at counter 1, no chunk
        (words(), vec![("SST4", state(0))]),
        (words(), vec![("SST4", state(2)), ("SLE4", lesson(2))]),  // a day that skips a counter
    ], |_| {});
    let c = Client::new(Some("k".into()), Some(&url));
    let declare = json!({"receipt": [["a"], [2], 1, "own"]});
    assert_eq!(s.ask(&c, "decide", declare.clone()).unwrap_err().code, "HELD_NOT_AIMER");
    assert!(!s.file().exists(), "nothing kept");
    s.ask(&c, "decide", declare).unwrap();
    let before = std::fs::read(s.file()).unwrap();
    assert_eq!(s.ask(&c, "decide", json!({"receipt": [[0]]})).unwrap_err().code, "HELD_NOT_AIMER");
    assert_eq!(std::fs::read(s.file()).unwrap(), before, "nothing kept");
}

#[test]
fn an_answer_is_read_strictly_and_within_its_bounds() {
    let s = School::new("answer-strict");
    let mut trailing = container(&[("SST4", &state(0))]);
    trailing.extend([0u8; 16]);
    let four = container(&[("HLAN", b"x"), ("SST4", &state(1)), ("SLE4", &lesson(1)), ("SLE4", &lesson(2))]);
    let answers = std::sync::Mutex::new(vec![four, trailing]);
    let (url, _) = held_door(move |_| (words(), answers.lock().unwrap().pop()));
    let c = Client::new(Some("k".into()), Some(&url));
    let declare = json!({"receipt": [["a"], [2], 1, "own"]});
    assert_eq!(s.ask(&c, "decide", declare.clone()).unwrap_err().code, "HELD_NOT_AIMER", "bytes after the last chunk");
    assert_eq!(s.ask(&c, "decide", declare).unwrap_err().code, "HELD_WIRE_TOO_MANY_CHUNKS", "an answer holds 3 chunks at most");
    assert!(!s.file().exists());
}

#[test]
fn a_kept_file_is_read_strictly_and_within_its_bounds() {
    let (url, asked) = scripted(vec![], |_| {});
    let c = Client::new(Some("k".into()), Some(&url));
    let s = School::new("rest-strict");
    // a school: its state, and no more lesson chunks than its counter
    s.put(&container(&[("SST4", &state(1)), ("SLE4", &lesson(1)), ("SLE4", &lesson(2))]));
    assert_eq!(s.ask(&c, "deliberate", json!({"fingerprint": [[0]]})).unwrap_err().code, "HELD_WIRE_TOO_MANY_CHUNKS");
    let mut trailing = container(&[("SST4", &state(0))]);
    trailing.extend([0u8; 16]);
    s.put(&trailing);
    assert_eq!(s.ask(&c, "deliberate", json!({"fingerprint": [[0]]})).unwrap_err().code, "HELD_NOT_AIMER", "bytes after the last chunk");
    // a trail: HLAN and HTAG, within their ceilings
    s.put(&container(&[("HLAN", b"1:1;"), ("HTAG", b"ab"), ("HTAG", b"cd")]));
    assert_eq!(s.ask(&c, "read", json!({})).unwrap_err().code, "HELD_WIRE_TOO_MANY_CHUNKS");
    s.put(&container(&[("HLAN", &vec![b'x'; 3_000_016])]));
    assert_eq!(s.ask(&c, "read", json!({})).unwrap_err().code, "HELD_WIRE_TOO_LARGE");
    assert!(asked.lock().unwrap().is_empty(), "nothing sent");
}

#[test]
fn the_container_goes_with_the_held_request_only() {
    let dir = temp("held-only");
    let held = HeldLanes::with(Box::new(Memory(Arc::new(Mutex::new(None)))), Some(dir.clone()));
    let (url, asked) = door(Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let c = Client::new(Some("k".into()), Some(&url));
    held.ask(URL, "s", "t", "i", "seal", json!({"verb_id": 1, "outcome": 1}), via(&c, "seal")).unwrap();
    held.ask(URL, "s", "t", "i", "read", json!({}), |mut f: Value| {
        c.write(json!({"type": "fact", "source": "ci", "signal": "ok"}), None)?; // another write, made first
        f["type"] = json!("read");
        c.request(f, None)
    }).unwrap();
    let asked = asked.lock().unwrap();
    assert!(asked[1].req["held"].is_null() && asked[1].chunks.is_none(), "the other write carries no container");
    assert_eq!(asked[2].chunk("HLAN"), vec![b"1:1;".to_vec()], "the held request carries it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_decide_s_lesson_that_does_not_hold_keeps_nothing() {
    // -, C2 and P4: checked before anything is kept — a retired format by its name, the shape and the
    // signature under the pinned key, the rank against the state's counter, the binding against the kept lessons
    use common::lesson_key::{binding, signed, TEST_KID};
    let flipped = {
        let mut l = lesson(1);
        let last = l.len() - 1;
        l[last] ^= 1;
        l
    };
    let retired = [b"DSL3".as_slice(), &lesson(1)[4..]].concat();
    let cases: Vec<(&str, Vec<u8>, &str)> = vec![
        ("signature", flipped, "SCHOOL_BLOCK_REFUSED"),
        ("rank", lesson(2), "SCHOOL_BLOCK_REFUSED"),
        ("kid", signed(1, b"x", binding("t-school"), 9), "SCHOOL_KEY_UNKNOWN"),
        ("dsl3", retired, "SCHOOL_FORMAT_RETIRED"),
    ];
    for (what, bad, named) in cases {
        let s = School::new(&format!("school-c2-{what}"));
        let (url, _) = scripted(vec![(words(), vec![("SST4", state(0))]), (words(), vec![("SST4", state(1)), ("SLE4", bad)])], |_| {});
        let c = Client::new(Some("k".into()), Some(&url));
        s.ask(&c, "decide", json!({"receipt": [["a"], [2], 1, "own"]})).unwrap();
        let before = std::fs::read(s.file()).unwrap();
        assert_eq!(s.ask(&c, "decide", json!({"receipt": [[0]]})).unwrap_err().code, named, "{what}");
        assert_eq!(std::fs::read(s.file()).unwrap(), before, "{what}: neither the state nor the lesson kept");
    }
    // another school's lesson after this school's first one
    let s = School::new("school-c2-binding");
    let other = signed(2, b"x", binding("another trail"), TEST_KID);
    let (url, _) = scripted(vec![
        (words(), vec![("SST4", state(0))]),
        (words(), vec![("SST4", state(1)), ("SLE4", lesson(1))]),
        (words(), vec![("SST4", state(2)), ("SLE4", other)]),
    ], |_| {});
    let c = Client::new(Some("k".into()), Some(&url));
    s.ask(&c, "decide", json!({"receipt": [["a"], [2], 1, "own"]})).unwrap();
    s.ask(&c, "decide", json!({"receipt": [[0]]})).unwrap();
    let before = std::fs::read(s.file()).unwrap();
    assert_eq!(s.ask(&c, "decide", json!({"receipt": [[0]]})).unwrap_err().code, "SCHOOL_BLOCK_REFUSED");
    assert_eq!(std::fs::read(s.file()).unwrap(), before, "nothing kept");
}

#[test]
fn no_journey_played_through_the_real_door_sets_the_test_lesson_key() {
    // the examples (the Hello Worlds played through the real door, with every file they include)
    // keep the pinned list; the test key is set by the tests' stand-in alone (`tests/hello_common`)
    fn walk(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let p = entry.path();
            if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|e| e == "rs") { out.push(p) }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![];
    walk(&root.join("examples"), &mut files);
    let included: Vec<PathBuf> = files.iter().flat_map(|f| {
        let text = std::fs::read_to_string(f).unwrap();
        let dir = f.parent().unwrap().to_path_buf();
        text.lines().filter_map(|l| l.trim().strip_prefix("#[path = \"").and_then(|r| r.strip_suffix("\"]")).map(|r| dir.join(r)))
            .collect::<Vec<_>>()
    }).collect();
    for module in ["snippets.rs", "world.rs"] {
        assert!(files.contains(&root.join("examples/dev_steps").join(module)), "missing {module}");
    }
    for path in &included {
        assert!(path.canonicalize().unwrap().starts_with(root.join("examples").canonicalize().unwrap()),
            "example depends on an external source: {}", path.display());
    }
    for f in files.iter().chain(&included) {
        let text = std::fs::read_to_string(f).unwrap();
        assert!(!text.contains("replace_lesson_keys_for_tests") && !text.contains("lesson_key::"), "{} sets a test key", f.display());
    }
}
