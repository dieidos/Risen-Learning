//! `RISEN_LEARNING_URL`, the SDK's one setting for another door, and what follows the door —
//! the Python suite's `test_door_setting.py`, the same vector (`vectors/door-origin-v1.json`). Stand-in secure stores and
//! a stand-in door on the loopback; no network. One test touches the environment: it runs alone in its binary.

mod common;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use risen_learning::held_lanes::{HeldLanes, Keychain};
use risen_learning::kept_sign_in::{account, SignInKeychain};
use risen_learning::oauth::{checked_door, checked_endpoint, discover, door_origin, DEFAULT_CLIENT_ID, ENDPOINT_ENV};
use risen_learning::{door, Client, DEFAULT_ENDPOINT};
use serde_json::{json, Value};

fn vector() -> Value {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../vectors/door-origin-v1.json");
    serde_json::from_str(&std::fs::read_to_string(at).unwrap()).unwrap()
}

/// A stand-in door and authorisation server on one loopback origin: the device grant answers `bench-at` at once.
/// Every request's path and Authorization header are recorded.
fn serve(foreign_token_endpoint: bool) -> (String, Arc<Mutex<Vec<(String, Option<String>)>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (b, s) = (base.clone(), seen.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() || line.is_empty() {
                continue;
            }
            let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
            let (mut length, mut auth) = (0usize, None);
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                let h = h.trim_end();
                if h.is_empty() {
                    break;
                }
                let (k, v) = h.split_once(':').unwrap_or((h, ""));
                match k.to_ascii_lowercase().as_str() {
                    "content-length" => length = v.trim().parse().unwrap_or(0),
                    "authorization" => auth = Some(v.trim().to_string()),
                    _ => {}
                }
            }
            let mut body = vec![0u8; length];
            reader.read_exact(&mut body).unwrap();
            s.lock().unwrap().push((path.clone(), auth.clone()));
            let rpc: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
            let (status, answer, extra) = match path.as_str() {
                "/.well-known/oauth-protected-resource" => (200, json!({"resource": format!("{b}/mcp"), "authorization_servers": [b]}), ""),
                "/.well-known/oauth-authorization-server" => (200, json!({"issuer": b,
                    "token_endpoint": if foreign_token_endpoint { "https://elsewhere.test/token".to_string() } else { format!("{b}/token") },
                    "device_authorization_endpoint": format!("{b}/device_authorization")}), ""),
                "/device_authorization" => (200, json!({"device_code": "d", "user_code": "BCDF-GHJK", "interval": 0, "expires_in": 60,
                    "verification_uri": "http://127.0.0.1/device"}), ""),
                "/token" => (200, json!({"access_token": "bench-at", "token_type": "Bearer"}), ""),
                "/mcp" if auth.as_deref() != Some("Bearer bench-at") => (401, json!({"error": "invalid_token"}), ""),
                "/mcp" if rpc["method"] == "initialize" => (200, json!({"jsonrpc": "2.0", "id": rpc["id"], "result": {}}), "mcp-session-id: s\r\n"),
                "/mcp" if rpc["method"] == "tools/call" => (200, json!({"jsonrpc": "2.0", "id": rpc["id"],
                    "result": {"content": [{"type": "text", "text": "{\"entries\": [], \"count\": 0}"}]}}), ""),
                "/mcp" => (202, json!({}), ""),
                _ => (404, json!({}), ""),
            };
            let text = answer.to_string();
            let mut out = stream;
            let _ = write!(out, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len());
        }
    });
    (base, seen)
}

/// A secure store in memory that records every account read or written.
#[derive(Clone, Default)]
struct Spy(Arc<Mutex<HashMap<String, String>>>, Arc<Mutex<Vec<String>>>);
impl SignInKeychain for Spy {
    fn get(&self, a: &str) -> Result<Option<String>, String> {
        self.1.lock().unwrap().push(a.into());
        Ok(self.0.lock().unwrap().get(a).cloned())
    }
    fn set(&self, a: &str, v: &str) -> Result<(), String> {
        self.1.lock().unwrap().push(a.into());
        self.0.lock().unwrap().insert(a.into(), v.into());
        Ok(())
    }
    fn delete(&self, a: &str) -> Result<bool, String> {
        Ok(self.0.lock().unwrap().remove(a).is_some())
    }
}
impl Keychain for Spy {
    fn get(&self) -> Result<Option<String>, String> {
        SignInKeychain::get(self, "held-lanes-v1")
    }
    fn set(&self, v: &str) -> Result<(), String> {
        SignInKeychain::set(self, "held-lanes-v1", v)
    }
}

#[test]
fn the_vector_one_normalisation_in_the_three_sdks() {
    let v = vector();
    for c in v["origins"].as_array().unwrap() {
        assert_eq!(door_origin(c["endpoint"].as_str().unwrap()), c["origin"].as_str().unwrap(), "{c}");
    }
    for c in v["checked"].as_array().unwrap() {
        let got = checked_door(c["url"].as_str().unwrap());
        match c["door"].as_str() {
            Some(d) => assert_eq!(got.unwrap(), d, "{c}"),
            None => assert_eq!(got.unwrap_err().code, "DOOR_REFUSED", "{c}"),
        }
    }
    let names: std::collections::HashSet<String> = v["held_lanes"]["endpoints"].as_array().unwrap().iter()
        .map(|e| HeldLanes::place(&"11".repeat(32), e.as_str().unwrap(), "s", "t", "i")).collect();
    assert_eq!(names.len(), v["held_lanes"]["endpoints"].as_array().unwrap().len(), "one file name per door");
}

#[test]
fn a_token_endpoint_on_another_origin_is_refused() {
    let (base, _) = serve(true);
    assert_eq!(discover(&base).unwrap_err().code, "DISCOVERY");
}

#[test]
fn under_another_door_a_held_path_never_loads_the_first_door_s_file() {
    let spy = Spy::default();
    let root = std::env::temp_dir().join(format!("door-setting-{}", std::process::id()));
    let held = HeldLanes::with(Box::new(spy), Some(root.clone()));
    // held-wire/1: the bytes come back in the answer's container, the seal in its JSON
    let (url, sent) = common::held_door(|_| (json!({"acts": 1, "tag": "ab"}), Some(common::container(&[("HLAN", b"x")]))));
    let c = Client::new(Some("k".into()), Some(&url));
    let seal = |mut f: Value| {
        f["type"] = json!("seal");
        c.request(f, None)
    };
    held.ask("http://127.0.0.1:18835/mcp", "s", "t", "i", "seal", json!({}), seal).unwrap();
    held.ask("http://127.0.0.1:18836/mcp", "s", "t", "i", "seal", json!({}), seal).unwrap();
    let second = sent.lock().unwrap()[1].clone();
    assert!(second.chunks.is_none() && second.req.get("tag").is_none(), "door B sent nothing of door A's path");
    let lanes = std::fs::read_dir(&root).unwrap().filter_map(|e| e.ok()).filter(|e| e.path().extension().is_some_and(|x| x == "lane")).count();
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(lanes, 2);
}

#[test]
fn an_endpoint_given_is_checked_like_the_variable_and_the_server_is_on_https() {
    for u in ["http://localhost:18835", "http://example.test", "https://u:p@example.test", "https://example.test/other",
              "https://bücher.example", "http://127.1:1"] {
        assert_eq!(checked_endpoint(u).unwrap_err().code, "DOOR_REFUSED", "{u}");
        assert_eq!(door(Some(u)).unwrap_err().code, "DOOR_REFUSED", "{u}");
    }
    assert_eq!(checked_endpoint("https://example.test/mcp").unwrap(), "https://example.test/mcp");
    assert_eq!(checked_endpoint("http://127.0.0.1:18835/mcp").unwrap(), "http://127.0.0.1:18835/mcp");
    assert_eq!(checked_door("https://bücher.example").unwrap_err().code, "DOOR_REFUSED");

    // a door that names an authorisation server on plain http off the loopback: refused before the server is asked
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let b = base.clone();
    std::thread::spawn(move || {
        if let Some(Ok(stream)) = listener.incoming().next() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                line.clear();
            }
            let text = json!({"resource": format!("{b}/mcp"), "authorization_servers": ["http://door.example.test"]}).to_string();
            let mut out = stream;
            let _ = write!(out, "HTTP/1.1 200 OK
Content-Type: application/json
Content-Length: {}
Connection: close

{text}", text.len());
        }
    });
    assert_eq!(discover(&base).unwrap_err().code, "DISCOVERY");
}

/// The one test that touches `RISEN_LEARNING_URL`.
#[test]
fn the_variable_checked_then_the_kept_sign_in_of_ai_dieidos_never_reaches_its_door() {
    std::env::set_var(risen_learning::post::CONFIG_ENV, std::env::temp_dir().join("risen-learning-tests-no-post").join("desktop.json"));
    std::env::remove_var(ENDPOINT_ENV);
    assert_eq!(door(None).unwrap(), DEFAULT_ENDPOINT);
    std::env::set_var(ENDPOINT_ENV, "http://localhost:18835");
    assert_eq!(door(None).unwrap_err().code, "DOOR_REFUSED");
    let refused = Client::new(Some("t".into()), None);
    assert_eq!(refused.read(None).unwrap_err().code, "DOOR_REFUSED", "said at the first call, nothing sent");
    std::env::set_var(ENDPOINT_ENV, "http://127.1:18835");
    assert_eq!(door(None).unwrap_err().code, "DOOR_REFUSED");
    assert_eq!(door(Some("https://given.example.test")).unwrap(), "https://given.example.test");

    let (base, seen) = serve(false);
    std::env::set_var(ENDPOINT_ENV, &base);
    let spy = Spy::default();
    let real = account(DEFAULT_ENDPOINT, DEFAULT_CLIENT_ID);
    spy.0.lock().unwrap().insert(real.clone(), json!({"access": "real-at", "refresh": "real-rt", "client_id": DEFAULT_CLIENT_ID}).to_string());
    let said = Arc::new(Mutex::new(Vec::<String>::new()));
    let s2 = said.clone();
    let c = Client::login_kept(None, Some(true), None, &move |l| s2.lock().unwrap().push(l.into()), &|_| {}, Some(Box::new(spy.clone())))
        .unwrap();
    c.read(None).unwrap();
    std::env::remove_var(ENDPOINT_ENV);
    let said = said.lock().unwrap().clone();
    assert_eq!(said[0], format!("service: {base}"));
    assert!(said.iter().any(|l| l.contains("BCDF-GHJK")));
    assert!(!seen.lock().unwrap().iter().any(|(_, a)| a.as_deref().is_some_and(|a| a.contains("real"))));
    assert!(!spy.1.lock().unwrap().contains(&real), "ai.dieidos.io's entry neither read nor written");
    assert!(spy.0.lock().unwrap()[&real].contains("real-at"));
}
