//! If renewal fails without a terminal, return the error without starting interactive sign-in.
//! With a terminal, report the refusal before prompting. Keep tokens out of errors.
//! Use a loopback service and a temporary credential store.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use risen_learning::kept_sign_in::{account, SignInKeychain};
use risen_learning::oauth::{replace_someone_here_for_tests, DEFAULT_CLIENT_ID};
use risen_learning::Client;
use serde_json::{json, Value};

const REFRESH: &str = "rt-REFRESH-RECOGNISABLE-7f3a";
const ACCESS: &str = "at-ACCESS-RECOGNISABLE-9c1e";
const LINE: &str = "The kept sign-in was refused by the door: sign in again.";
/// Set only by the parent, on the child it starts: which door the child plays against. It selects the child's role and
/// nothing else; whether someone is here is read from the child's own streams.
const CHILD: &str = "RISEN_LEARNING_TEST_CHILD";

/// The door: its discovery, its token endpoint answering `answer` to a renewal (`None`: a cut), every call counted.
fn door(answer: Option<(u16, Value)>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (b, s) = (base.clone(), seen.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let mut len = 0usize;
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                if let Some((k, v)) = h.split_once(':') {
                    if k.eq_ignore_ascii_case("content-length") {
                        len = v.trim().parse().unwrap();
                    }
                }
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            let path = first.split_whitespace().nth(1).unwrap_or("/").to_string();
            let (status, answer) = match path.as_str() {
                "/.well-known/oauth-protected-resource" => (200, json!({"resource": format!("{b}/mcp"), "authorization_servers": [b]})),
                "/.well-known/oauth-authorization-server" => (200, json!({"issuer": b, "authorization_endpoint": format!("{b}/oauth/authorize"),
                    "token_endpoint": format!("{b}/oauth/token"), "device_authorization_endpoint": format!("{b}/oauth/device_authorization")})),
                _ => {
                    s.lock().unwrap().push(format!("{path} {}", String::from_utf8_lossy(&body)));
                    match (&answer, path.as_str()) {
                        (None, "/oauth/token") => continue, // a cut: the connection dropped, no answer
                        (Some((status, a)), "/oauth/token") => (*status, a.clone()),
                        _ => (400, json!({"error": "not_here"})),
                    }
                }
            };
            let text = answer.to_string();
            let mut out = stream;
            let _ = write!(out, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
        }
    });
    (base, seen)
}

/// A secure store in memory, standing in for the system's; its erasure refused when `erase_fails`.
#[derive(Clone, Default)]
struct StandIn(Arc<Mutex<HashMap<String, String>>>, bool);
impl SignInKeychain for StandIn {
    fn get(&self, a: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(a).cloned())
    }
    fn set(&self, a: &str, v: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(a.into(), v.into());
        Ok(())
    }
    fn delete(&self, a: &str) -> Result<bool, String> {
        if self.1 {
            return Err("the secure store refused to erase".into());
        }
        Ok(self.0.lock().unwrap().remove(a).is_some())
    }
}

/// `Client::login_kept` on a kept sign-in held by its refresh token alone: what was said, sent, kept, and the error.
fn login(answer: Option<(u16, Value)>, erase_fails: bool) -> Value {
    let (base, seen) = door(answer);
    let chain = StandIn(Arc::default(), erase_fails);
    let entry = account(&base, DEFAULT_CLIENT_ID);
    chain.0.lock().unwrap().insert(entry.clone(), json!({"client_id": DEFAULT_CLIENT_ID, "refresh": REFRESH}).to_string());
    let said = std::cell::RefCell::new(Vec::<String>::new());
    let result = Client::login_kept(Some(&base), Some(true), Some(DEFAULT_CLIENT_ID), &|l| said.borrow_mut().push(l.into()),
        &|_| said.borrow_mut().push("(the page opened)".into()), Some(Box::new(chain.clone())));
    let mut out = json!({"said": *said.borrow(), "seen": *seen.lock().unwrap(), "kept": chain.0.lock().unwrap().len()});
    match result {
        Ok(_) => out["signed_in"] = json!(true),
        Err(e) => {
            out["code"] = json!(e.code);
            out["text"] = json!(e.to_string());
            out["debug"] = json!(format!("{e:?}"));
        }
    }
    out
}

/// The child: plays one case and prints what it saw. It returns at once when it is not the child.
#[test]
fn child_plays_the_case_it_is_given() {
    let Ok(mode) = std::env::var(CHILD) else { return };
    let answer = match mode.as_str() {
        "cut" => None,
        "503" => Some((503, json!({"error": "temporarily_unavailable"}))),
        _ => Some((400, json!({"error": "invalid_grant", "error_description": "refresh token unknown"}))),
    };
    println!("CHILD {}", login(answer, mode == "erase-fails"));
}

/// This test binary again, as the child, its stdin and stdout pipes: no terminal.
fn spawned(mode: &str) -> Value {
    let lanes = std::env::temp_dir().join(format!("rl-kept-refused-{}-{mode}", std::process::id()));
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_plays_the_case_it_is_given", "--nocapture", "--test-threads=1"])
        .env(CHILD, mode)
        .env("RISEN_LEARNING_LANES", &lanes)
        .env(risen_learning::post::CONFIG_ENV, std::env::temp_dir().join("risen-learning-tests-no-post").join("desktop.json"))
        .env_remove("RISEN_LEARNING_URL")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&lanes);
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find_map(|l| l.find("CHILD ").map(|i| &l[i + 6..]));
    serde_json::from_str(line.unwrap_or_else(|| panic!("no answer from the child: {text}{}", String::from_utf8_lossy(&out.stderr)))).unwrap()
}

#[test]
fn i_without_a_terminal_the_refusal_is_given_back_and_nothing_more_is_sent() {
    let i = spawned("refused");
    assert_eq!(i["code"], "invalid_grant", "{i}");
    assert!(i.get("signed_in").is_none());
    let seen = i["seen"].as_array().unwrap();
    assert_eq!(seen.len(), 1, "the renewal alone: no device request, nothing after the refusal (C5): {i}");
    assert!(seen[0].as_str().unwrap().starts_with("/oauth/token") && seen[0].as_str().unwrap().contains("grant_type=refresh_token"));
    assert_eq!(i["kept"], 0, "erased, then said, then the error (C5)");
    assert_eq!(i["said"], json!([LINE]));
    for v in [REFRESH, ACCESS, "refresh_token="] {
        // the error carries no token, in its text nor its debug form
        assert!(!i["text"].as_str().unwrap().contains(v) && !i["debug"].as_str().unwrap().contains(v), "{v} in {i}");
    }
}

#[test]
fn c2_without_a_terminal_no_renewal_failure_leads_to_a_new_sign_in() {
    for mode in ["503", "cut"] {
        let c = spawned(mode);
        assert!(c.get("signed_in").is_none() && c["code"] != "invalid_grant", "{mode}: {c}");
        assert_eq!(c["seen"].as_array().unwrap().len(), 1, "{mode}: no device request: {c}");
        assert_eq!(c["said"], json!([]), "{mode}: nothing said");
        assert_eq!(c["kept"], 1, "{mode}: kept, only invalid_grant erases");
    }
}

#[test]
fn c5_the_error_is_given_back_even_when_the_erasure_fails() {
    let f = spawned("erase-fails");
    assert_eq!(f["code"], "invalid_grant", "{f}");
    assert_eq!(f["seen"].as_array().unwrap().len(), 1);
    assert_eq!(f["said"], json!([LINE]));
}

#[test]
fn ii_with_a_terminal_nothing_changes() {
    if std::env::var(CHILD).is_ok() {
        return;
    }
    std::env::set_var(risen_learning::post::CONFIG_ENV, std::env::temp_dir().join("risen-learning-tests-no-post").join("desktop.json"));
    let lanes = std::env::temp_dir().join(format!("rl-kept-refused-{}-ii", std::process::id()));
    std::env::set_var("RISEN_LEARNING_LANES", &lanes);
    replace_someone_here_for_tests(Some(true)); // a person at the terminal
    let (base, seen) = door(Some((400, json!({"error": "invalid_grant"}))));
    let chain = StandIn::default();
    chain.0.lock().unwrap().insert(account(&base, DEFAULT_CLIENT_ID), json!({"client_id": DEFAULT_CLIENT_ID, "refresh": REFRESH}).to_string());
    let said = std::cell::RefCell::new(Vec::<String>::new());
    // the stand-in door answers no device grant: the new sign-in is asked, and stops there
    let _ = Client::login_kept(Some(&base), Some(true), Some(DEFAULT_CLIENT_ID), &|l| said.borrow_mut().push(l.into()), &|_| {},
        Some(Box::new(chain)));
    replace_someone_here_for_tests(None);
    let _ = std::fs::remove_dir_all(&lanes);
    assert_eq!(said.borrow().first().map(String::as_str), Some(LINE));
    assert!(seen.lock().unwrap().iter().any(|s| s.starts_with("/oauth/device_authorization")), "then a new sign-in is asked");
}
