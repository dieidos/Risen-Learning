//! Two processes sharing a sign-in must renew it only once.
//! The loopback service revokes reused refresh tokens. Temporary files stand in for the secure store and lock.

use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use risen_learning::kept_sign_in::{self, account, SignInKeychain, LOCK_DEAD};
use risen_learning::oauth::{renewed, Tokens};
use serde_json::{json, Value};

const CLIENT: &str = "risen-learning-personal";

/// A secure store in a file, shared by the processes of one test.
struct FileKeychain(std::path::PathBuf);

impl FileKeychain {
    fn all(&self) -> Value {
        std::fs::read_to_string(&self.0).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| json!({}))
    }
}

impl SignInKeychain for FileKeychain {
    fn get(&self, a: &str) -> Result<Option<String>, String> {
        Ok(self.all()[a].as_str().map(String::from))
    }
    fn set(&self, a: &str, v: &str) -> Result<(), String> {
        let mut d = self.all();
        d[a] = json!(v);
        let tmp = self.0.with_extension(std::process::id().to_string());
        std::fs::write(&tmp, d.to_string()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.0).map_err(|e| e.to_string())
    }
    fn delete(&self, a: &str) -> Result<bool, String> {
        let mut d = self.all();
        let had = d.as_object_mut().unwrap().remove(a).is_some();
        std::fs::write(&self.0, d.to_string()).map_err(|e| e.to_string())?;
        Ok(had)
    }
}

/// A secure store in memory, for one process.
#[derive(Default)]
struct Memory(Mutex<std::collections::HashMap<String, String>>);

impl SignInKeychain for Memory {
    fn get(&self, a: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(a).cloned())
    }
    fn set(&self, a: &str, v: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(a.into(), v.into());
        Ok(())
    }
    fn delete(&self, a: &str) -> Result<bool, String> {
        Ok(self.0.lock().unwrap().remove(a).is_some())
    }
}

#[derive(Default)]
struct DoorState {
    live: HashSet<String>,
    spent: HashSet<String>,
    revoked: bool,
    renewals: u32,
    n: u32,
}

/// The token endpoint of a door that turns its refresh token: single-use, and a replay revokes the family.
fn door() -> (String, Arc<Mutex<DoorState>>) {
    let state = Arc::new(Mutex::new(DoorState { live: HashSet::from(["r0".to_string()]), ..Default::default() }));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let shared = state.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let state = shared.clone();
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut length = 0usize;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = v.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0u8; length];
                reader.read_exact(&mut body).unwrap();
                let token = url::form_urlencoded::parse(&body).find(|(k, _)| k == "refresh_token").map(|(_, v)| v.into_owned()).unwrap_or_default();
                std::thread::sleep(Duration::from_millis(150)); // two processes are in flight together
                let (status, answer) = {
                    let mut s = state.lock().unwrap();
                    if s.spent.contains(&token) {
                        s.revoked = true;
                    }
                    if s.revoked || !s.live.contains(&token) {
                        ("400 Bad Request", json!({"error": "invalid_grant"}))
                    } else {
                        s.live.remove(&token);
                        s.spent.insert(token);
                        s.n += 1;
                        s.renewals += 1;
                        let n = s.n;
                        s.live.insert(format!("r{n}"));
                        ("200 OK", json!({"access_token": format!("a{n}"), "refresh_token": format!("r{n}"), "token_type": "Bearer", "expires_in": 600}))
                    }
                };
                let raw = answer.to_string();
                let mut out = stream;
                let _ = write!(out, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{raw}", raw.len());
            });
        }
    });
    (base, state)
}

/// The tests of this process that set `RISEN_LEARNING_LANES` run one at a time: the variable is the process's.
static LANES: Mutex<()> = Mutex::new(());

fn temp(name: &str) -> std::path::PathBuf {
    let drawn = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    std::env::temp_dir().join(format!("risen-learning-tests-renewal-{name}-{}-{drawn}", std::process::id()))
}

/// A process of the person: the file secure store, the stand-in door, the moment both start; then a renewal, as the SDK
/// does it (`lock`), or as it did before the lock (`bare`: read again, renew, keep).
#[test]
fn renewal_child_process() {
    let Ok(said) = std::env::var("RL_RENEW_CHILD") else { return };
    let parts: Vec<&str> = said.split('|').collect();
    let (file, endpoint, mode, start, lanes) = (parts[0], parts[1], parts[2], parts[3].parse::<u128>().unwrap(), parts[4]);
    std::env::set_var("RISEN_LEARNING_LANES", lanes);
    let chain = FileKeychain(file.into());
    let current = kept_sign_in::load(&chain, endpoint, CLIENT, &json!({"token_endpoint": format!("{endpoint}/token")})).unwrap();
    while SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() < start {
        std::thread::sleep(Duration::from_millis(1));
    }
    let out = if mode == "lock" {
        kept_sign_in::renewed_kept(&chain, endpoint, &current, renewed)
    } else {
        let other = kept_sign_in::fresher(&chain, endpoint, &current);
        renewed(other.as_ref().unwrap_or(&current)).inspect(|t| {
            kept_sign_in::save(&chain, endpoint, t);
        })
    };
    match out {
        Ok(t) => println!("SAID={}", json!({"access": t.access})),
        Err(e) => println!("SAID={}", json!({"refused": e.code})),
    }
}

fn two_processes(mode: &str) -> (Arc<Mutex<DoorState>>, Vec<Value>) {
    let (endpoint, state) = door();
    let dir = temp(mode);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("keychain.json");
    std::fs::write(&file, json!({ account(&endpoint, CLIENT): json!({"client_id": CLIENT, "refresh": "r0"}).to_string() }).to_string()).unwrap();
    let start = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() + 1500;
    let children: Vec<_> = (0..2)
        .map(|_| {
            std::process::Command::new(std::env::current_exe().unwrap())
                .args(["renewal_child_process", "--exact", "--nocapture", "--test-threads=1"])
                .env("RL_RENEW_CHILD", format!("{}|{endpoint}|{mode}|{start}|{}", file.display(), dir.join("lanes").display()))
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let said = children
        .into_iter()
        .map(|c| {
            let done = c.wait_with_output().unwrap();
            let out = String::from_utf8_lossy(&done.stdout).into_owned();
            // libtest writes the test's own output after its name, on the same line
            let line = out.lines().find_map(|l| l.split_once("SAID=").map(|(_, said)| said)).unwrap_or_else(|| {
                panic!("a child said nothing: {out}
{}", String::from_utf8_lossy(&done.stderr))
            }).to_string();
            serde_json::from_str(&line).unwrap()
        })
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    (state, said)
}

#[test]
fn two_processes_renew_the_kept_sign_in_once() {
    if std::env::var("RL_RENEW_CHILD").is_ok() {
        return;
    }
    let (state, said) = two_processes("lock");
    let s = state.lock().unwrap();
    assert!(s.renewals == 1 && !s.revoked, "one renewal at the door: {said:?}");
    assert!(said.iter().all(|v| v["access"] == "a1"), "the second took the first's tokens: {said:?}");
}

#[test]
fn without_the_lock_two_processes_revoke_the_family() {
    if std::env::var("RL_RENEW_CHILD").is_ok() {
        return;
    }
    let (state, said) = two_processes("bare"); // replay a refresh token without the lock
    assert!(state.lock().unwrap().revoked && said.iter().any(|v| v.get("refused").is_some()), "{said:?}");
}

#[test]
fn the_lock_holds_nothing_a_dead_one_is_taken_away_a_young_one_is_left() {
    if std::env::var("RL_RENEW_CHILD").is_ok() {
        return;
    }
    let lanes = temp("lock").join("absent");
    let _one = LANES.lock().unwrap_or_else(|e| e.into_inner());
    std::env::set_var("RISEN_LEARNING_LANES", &lanes); // the folder made when missing
    let endpoint = "https://ai.example.test";
    let lock = kept_sign_in::renewal_lock_path(endpoint, CLIENT);
    let chain = Memory::default();
    let current = Tokens { access: String::new(), refresh: Some("r0".into()), client_id: CLIENT.into(),
        token_endpoint: format!("{endpoint}/token"), resource: None };
    let renew = |t: &Tokens| -> Result<Tokens, ()> {
        let seen: Vec<_> = std::fs::read_dir(&lanes).unwrap().flatten().collect();
        assert!(seen.len() == 1 && std::fs::metadata(seen[0].path()).unwrap().len() == 0, "an empty file");
        let name = seen[0].file_name().into_string().unwrap();
        assert!(name.starts_with("sign-in-") && !name.contains("risen"), "named by the digest alone: {name}");
        Ok(Tokens { access: "a1".into(), refresh: Some("r1".into()), ..t.clone() })
    };
    assert_eq!(kept_sign_in::renewed_kept(&chain, endpoint, &current, renew).unwrap().access, "a1");
    assert!(!lock.exists(), "let go once the renewal is kept");

    let plain = |t: &Tokens| -> Result<Tokens, ()> { Ok(Tokens { access: "a2".into(), refresh: Some("r2".into()), ..t.clone() }) };
    let next = Tokens { refresh: Some("r1".into()), ..current.clone() };
    let dead = Duration::from_secs(2);
    std::fs::write(&lock, "").unwrap();
    std::thread::sleep(Duration::from_millis(2300)); // older than the dead bound given here
    let began = Instant::now();
    kept_sign_in::renewed_kept_within(&chain, endpoint, &next, plain, Duration::from_secs(10), dead).unwrap();
    assert!(began.elapsed() < Duration::from_secs(2) && !lock.exists(), "a dead lock taken away at once");
    assert!(!std::fs::read_dir(&lanes).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".dead")));

    std::fs::write(&lock, "").unwrap(); // young: waited for, never touched; past the wait, renewed without it
    let late = kept_sign_in::renewed_kept_within(&chain, endpoint, &next, plain, Duration::from_millis(300), LOCK_DEAD).unwrap();
    assert!(late.access == "a2" || late.access == "a1");
    assert!(lock.exists() && std::fs::metadata(&lock).unwrap().len() == 0, "the young lock left as it was");
    let _ = std::fs::remove_dir_all(lanes.parent().unwrap());
}

/// A token endpoint that answers what it is told, as often as asked: (status, body), or `None` to cut.
fn answering(answer: Option<(u16, &'static str)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream);
            let mut length = 0;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = v.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0; length];
            let _ = reader.read_exact(&mut body);
            let mut stream = reader.into_inner();
            if let Some((status, raw)) = answer {
                let _ = write!(stream, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{raw}",
                    raw.len());
            } // else: a cut, the connection dropped with no answer
        }
    });
    base
}

#[test]
fn a_kept_sign_in_the_door_refuses_is_erased_and_nothing_else_erases_it() {
    // 400 invalid_grant erases; anything else keeps; the error said is the door's
    if std::env::var("RL_RENEW_CHILD").is_ok() {
        return;
    }
    let _one = LANES.lock().unwrap_or_else(|e| e.into_inner());
    std::env::set_var("RISEN_LEARNING_LANES", temp("dead").join("lanes"));
    let cases: [(&str, Option<(u16, &'static str)>, bool); 7] = [
        ("400 invalid_grant", Some((400, r#"{"error": "invalid_grant"}"#)), true),
        ("503", Some((503, r#"{"error": "temporarily_unavailable"}"#)), false),
        ("a cut", None, false),
        ("400 invalid_client", Some((400, r#"{"error": "invalid_client"}"#)), false),
        ("an unreadable answer", Some((400, "<html>bad gateway</html>")), false),
        ("401 invalid_grant", Some((401, r#"{"error": "invalid_grant"}"#)), false),
        ("200 invalid_grant", Some((200, r#"{"error": "invalid_grant"}"#)), false),
    ];
    for (name, answer, erased) in cases {
        let base = answering(answer);
        let chain = Memory::default();
        chain.set(&account(&base, CLIENT), &json!({"client_id": CLIENT, "refresh": "r0", "access": "a0"}).to_string()).unwrap();
        let current = Tokens { access: "a0".into(), refresh: Some("r0".into()), client_id: CLIENT.into(),
            token_endpoint: format!("{base}/token"), resource: None };
        let e = kept_sign_in::renewed_kept(&chain, &base, &current, renewed).unwrap_err();
        assert_eq!(e.code == "invalid_grant", erased, "{name}: {}", e.code);
        assert_eq!(chain.get(&account(&base, CLIENT)).unwrap().is_none(), erased, "{name}: the entry {}", if erased { "erased" } else { "kept" });
    }
}

#[test]
fn an_entry_another_process_renewed_meanwhile_is_kept_and_the_token_sent_is_compared() {
    if std::env::var("RL_RENEW_CHILD").is_ok() {
        return;
    }
    let _one = LANES.lock().unwrap_or_else(|e| e.into_inner());
    std::env::set_var("RISEN_LEARNING_LANES", temp("meanwhile").join("lanes"));
    let endpoint = "https://ai.example.test";
    let chain = Memory::default();
    let keep = |refresh: &str, access: &str| {
        chain.set(&account(endpoint, CLIENT), &json!({"client_id": CLIENT, "refresh": refresh, "access": access}).to_string()).unwrap()
    };
    let refused = || risen_learning::Error { code: "invalid_grant".into(), message: "refresh token unknown".into() };
    let current = Tokens { access: "a0".into(), refresh: Some("r0".into()), client_id: CLIENT.into(),
        token_endpoint: format!("{endpoint}/token"), resource: None };
    keep("r0", "a0");
    let _ = kept_sign_in::renewed_kept(&chain, endpoint, &current, |_: &Tokens| {
        keep("r1", "a1"); // another process, past the lock's wait, kept its renewal meanwhile
        Err::<Tokens, _>(refused())
    });
    let kept: Value = serde_json::from_str(&chain.get(&account(endpoint, CLIENT)).unwrap().unwrap()).unwrap();
    assert_eq!(kept["refresh"], "r1", "only the entry that holds the token sent");
    keep("r5", "");
    let sent = std::cell::RefCell::new(None);
    let _ = kept_sign_in::renewed_kept(&chain, endpoint, &current, |t: &Tokens| {
        *sent.borrow_mut() = t.refresh.clone();
        Err::<Tokens, _>(refused())
    });
    assert_eq!(sent.borrow().as_deref(), Some("r5"), "the renewal starts from the fresher entry");
    assert!(chain.get(&account(endpoint, CLIENT)).unwrap().is_none(), "and that token is the one compared");
}
