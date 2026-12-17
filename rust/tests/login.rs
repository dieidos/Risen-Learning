//! `Client::login` — the same OAuth as the connector of mcp.dieidos.io (« un seul écosystème »), against a
//! stand-in authorisation server built on its contract (the Python SDK's `test_login.py`): discovery (RFC 9728,
//! 8414), the fixed public client (never a registration, RFC 7591, from the terminal), the device grant (RFC 8628) and the browser on the local loopback (RFC 8252, PKCE
//! S256), the refresh on a 401. No network.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use risen_learning::oauth::{discover, renewed, Tokens, CLIENT_ID_ENV, DEFAULT_CLIENT_ID, DEVICE_GRANT};
use risen_learning::kept_sign_in::{account, SignInKeychain};
use risen_learning::Client;
use serde_json::{json, Value};

#[derive(Default)]
struct State {
    polls: u32,
    refreshed: u32,
    codes: HashMap<String, String>,
    clients: HashMap<String, Vec<String>>,
    calls: Vec<Option<String>>,
    sent: HashMap<String, Option<String>>, // the `resource` (RFC 8707) each request carried
    no_rotation: bool,
    refresh_sent: String,
    resource: Option<String>,
    issuer: Option<String>,
    authorized_by: String,
    device_by: String,
    registrations: u32,
    redirect: Option<String>, // a discovery path answered by a 302 to `/moved…`
    moved_hits: u32,          // where a redirection would lead: valid metadata, never to be read
    jwt: Option<(String, String)>, // JWT access tokens: the one the device grant gives, then the renewed one
    page: Option<String>,          // the device page the authorisation server names
}

/// A JWT access token that ends `exp` seconds from now (only its `exp` is read by the client, to choose when to renew).
fn jwt(exp: i64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let part = |v: Value| URL_SAFE_NO_PAD.encode(v.to_string());
    format!("{}.{}.sig", part(json!({"alg": "EdDSA"})), part(json!({"exp": now + exp})))
}

fn query(s: &str) -> HashMap<String, String> {
    url::form_urlencoded::parse(s.as_bytes()).into_owned().collect()
}

fn reply(state: &Mutex<State>, base: &str, method: &str, target: &str, auth: Option<String>, body: &str, json_body: bool)
    -> (u16, Option<Value>, Vec<(String, String)>) {
    let (path, q) = target.split_once('?').unwrap_or((target, ""));
    let f: HashMap<String, Value> = if json_body {
        serde_json::from_str(body).unwrap_or_default()
    } else {
        query(body).into_iter().map(|(k, v)| (k, json!(v))).collect()
    };
    let s = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let mut st = state.lock().unwrap();
    let resource = f.get("resource").and_then(Value::as_str).map(str::to_string);
    let path = match path.strip_prefix("/moved") {
        Some(rest) => { st.moved_hits += 1; rest }
        None if st.redirect.as_deref() == Some(path) => return (302, None, vec![("Location".into(), format!("{base}/moved{path}"))]),
        None => path,
    };
    match (method, path) {
        ("GET", "/.well-known/oauth-protected-resource") => (200, Some(json!({
            "resource": st.resource.clone().unwrap_or_else(|| format!("{base}/mcp")), "authorization_servers": [base]})), vec![]),
        ("GET", "/.well-known/oauth-authorization-server") => (200, Some(json!({"issuer": st.issuer.clone().unwrap_or_else(|| base.into()),
            "authorization_endpoint": format!("{base}/oauth/authorize"), "token_endpoint": format!("{base}/oauth/token"),
            "registration_endpoint": format!("{base}/oauth/register"), "device_authorization_endpoint": format!("{base}/oauth/device_authorization")})), vec![]),
        ("GET", "/oauth/authorize") => { // the person consents at once: the code goes back to the loopback
            let q = query(q);
            let allowed = &st.clients[&q["client_id"]]; // a fixed client: any port of the loopback (RFC 8252 §7.3)
            assert!((allowed.contains(&q["redirect_uri"]) || (allowed.iter().any(|u| u == "loopback")
                && q["redirect_uri"].starts_with("http://127.0.0.1:"))) && q["code_challenge_method"] == "S256");
            st.authorized_by = q["client_id"].clone();
            st.codes.insert("c1".into(), q["code_challenge"].clone());
            st.sent.insert("authorize".into(), q.get("resource").cloned());
            (302, None, vec![("Location".into(), format!("{}?code=c1&state={}", q["redirect_uri"], q["state"]))])
        }
        ("POST", "/oauth/register") => {
            st.registrations += 1;
            let cid = format!("cl-{}", st.clients.len());
            let uris = f["redirect_uris"].as_array().unwrap().iter().map(|u| u.as_str().unwrap().to_string()).collect();
            st.clients.insert(cid.clone(), uris);
            (200, Some(json!({"client_id": cid})), vec![])
        }
        ("POST", "/oauth/device_authorization") => {
            assert!(st.clients[&s("client_id")].iter().any(|u| u == DEVICE_GRANT));
            st.sent.insert("device_authorization".into(), resource);
            st.device_by = s("client_id");
            (200, Some(json!({"device_code": "dev-1", "user_code": "BCDF-GHJK", "interval": 0, "verification_uri": "https://as/oauth/device",
                "expires_in": 60, "verification_uri_complete": st.page.clone().unwrap_or_else(|| "https://as/oauth/device?user_code=BCDFGHJK".into())})), vec![])
        }
        ("POST", "/oauth/token") => {
            let g = s("grant_type");
            st.sent.insert(g.clone(), resource);
            match g.as_str() {
            DEVICE_GRANT => {
                st.polls += 1;
                match st.polls {
                    1 => (400, Some(json!({"error": "authorization_pending"})), vec![]),
                    2 => (400, Some(json!({"error": "slow_down"})), vec![]),
                    _ => {
                        let access = st.jwt.as_ref().map_or_else(|| "at-device".to_owned(), |(first, _)| first.clone());
                        (200, Some(json!({"access_token": access, "refresh_token": "rt-1", "token_type": "Bearer"})), vec![])
                    }
                }
            }
            "authorization_code" => {
                let chal = URL_SAFE_NO_PAD.encode(ring::digest::digest(&ring::digest::SHA256, s("code_verifier").as_bytes()));
                if st.codes.remove(&s("code")) != Some(chal) {
                    return (400, Some(json!({"error": "invalid_grant"})), vec![]);
                }
                (200, Some(json!({"access_token": "at-browser", "refresh_token": "rt-2", "token_type": "Bearer"})), vec![])
            }
            _ => {
                if s("refresh_token") == "rt-dead" {
                    return (400, Some(json!({"error": "invalid_grant"})), vec![]); // unknown here: dead
                }
                st.refreshed += 1;
                st.refresh_sent = s("refresh_token");
                if let Some((_, renewed)) = &st.jwt {
                    return (200, Some(json!({"access_token": renewed, "refresh_token": "rt-3", "token_type": "Bearer"})), vec![]);
                }
                if st.no_rotation {
                    return (200, Some(json!({"access_token": "at-renewed", "token_type": "Bearer"})), vec![]);
                }
                (200, Some(json!({"access_token": "at-renewed", "refresh_token": "rt-3", "token_type": "Bearer"})), vec![])
            }
        }},
        ("POST", "/mcp") => { // the door: 401 to the first token, then a session
            st.calls.push(auth.clone());
            let accepted = st.jwt.as_ref().map_or_else(|| "Bearer at-renewed".to_owned(), |(_, renewed)| format!("Bearer {renewed}"));
            if auth.as_deref() != Some(accepted.as_str()) {
                return (401, Some(json!({"error": "invalid_token"})), vec![]);
            }
            match s("method").as_str() {
                "initialize" => (200, Some(json!({"jsonrpc": "2.0", "id": f["id"], "result": {}})), vec![("mcp-session-id".into(), "s".into())]),
                "tools/call" => (200, Some(json!({"jsonrpc": "2.0", "id": f["id"],
                    "result": {"content": [{"type": "text", "text": json!({"entries": [], "count": 0}).to_string()}]}})), vec![]),
                _ => (202, None, vec![]),
            }
        }
        _ => (404, Some(json!({})), vec![]),
    }
}

fn serve() -> (String, Arc<Mutex<State>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    // the SDK's public client, registered once (`risen-learning-personal`): any port of the loopback, and the code
    let mut fresh = State::default();
    fresh.clients.insert(DEFAULT_CLIENT_ID.into(), vec!["loopback".into(), DEVICE_GRANT.into()]);
    let state = Arc::new(Mutex::new(fresh));
    let (b, st) = (base.clone(), state.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let (mut len, mut auth, mut is_json) = (0usize, None, false);
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                let (k, v) = h.split_once(':').unwrap();
                match k.to_ascii_lowercase().as_str() {
                    "content-length" => len = v.trim().parse().unwrap(),
                    "authorization" => auth = Some(v.trim().to_string()),
                    "content-type" => is_json = v.trim().starts_with("application/json"),
                    _ => {}
                }
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            let mut parts = first.split_whitespace();
            let (method, target) = (parts.next().unwrap(), parts.next().unwrap());
            let (status, out, headers) = reply(&st, &b, method, target, auth, &String::from_utf8_lossy(&body), is_json);
            let text = out.map(|v| v.to_string()).unwrap_or_default();
            let mut w = stream;
            let mut head = format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n", text.len());
            for (k, v) in headers {
                head.push_str(&format!("{k}: {v}\r\n"));
            }
            let _ = write!(w, "{head}\r\n{text}");
        }
    });
    (base, state)
}

#[test]
fn login_by_the_device_grant_then_the_browser_then_a_renewal() {
    no_post();
    let (base, state) = serve();
    std::env::remove_var(CLIENT_ID_ENV); // the only test here that signs in: the variable is set and read below alone
    let said = std::cell::RefCell::new(Vec::<String>::new());
    Client::login_kept(Some(&base), None, None, &|l| said.borrow_mut().push(l.into()), &|_| {}, None).unwrap();
    let st = state.lock().unwrap();
    assert_eq!(st.polls, 3, "by default the device grant: the poll kept, then slowed");
    assert_eq!((st.device_by.as_str(), st.registrations), (DEFAULT_CLIENT_ID, 0),
        "with no client given, none in the environment: the fixed public client, no registration");
    drop(st);
    assert!(said.borrow().iter().any(|l| l.contains("BCDF-GHJK") && l.contains("user_code=")), "a code to type");

    // the browser and the loopback: the stand-in follows the consent's redirection to the loopback
    let follow = |u: &str| {
        let u = u.to_string();
        std::thread::spawn(move || {
            let r = ureq::AgentBuilder::new().redirects(0).build().get(&u).call();
            let loc = match r {
                Ok(r) | Err(ureq::Error::Status(_, r)) => r.header("Location").unwrap().to_string(),
                Err(e) => panic!("{e}"),
            };
            ureq::get(&loc).call().unwrap();
        });
    };
    {
        let mut st = state.lock().unwrap();
        st.clients.insert("sdk-env".into(), vec!["loopback".into(), DEVICE_GRANT.into()]);
        st.clients.insert("sdk-arg".into(), vec!["loopback".into()]);
    }
    let known = state.lock().unwrap().clients.len();
    std::env::set_var(CLIENT_ID_ENV, "sdk-env");
    Client::login_kept(Some(&base), Some(false), None, &|_| {}, &follow, None).unwrap();
    let st = state.lock().unwrap();
    assert_eq!((st.authorized_by.as_str(), st.clients.len()), ("sdk-env", known),
        "RISEN_LEARNING_CLIENT_ID: the browser and the loopback with that client, no registration");
    drop(st);
    Client::login_kept(Some(&base), Some(false), Some("sdk-arg"), &|_| {}, &follow, None).unwrap();
    let st = state.lock().unwrap();
    assert_eq!((st.authorized_by.as_str(), st.clients.len()), ("sdk-arg", known), "an explicit client_id wins over the variable");
    drop(st);
    let polls = std::mem::replace(&mut state.lock().unwrap().polls, 2); // granted at the next poll
    Client::login_kept(Some(&base), Some(true), None, &|_| {}, &|_| {}, None).unwrap();
    let mut st = state.lock().unwrap();
    assert_eq!((st.device_by.as_str(), st.clients.len()), ("sdk-env", known), "device grant with the variable: that client, no registration");
    st.polls = polls;
    drop(st);
    std::env::remove_var(CLIENT_ID_ENV);
    assert_eq!(DEFAULT_CLIENT_ID, "risen-learning-personal", "the SDK's fixed public client");
    let rl = Client::login_kept(Some(&base), Some(false), None, &|_| {}, &follow, None).unwrap();
    let st = state.lock().unwrap();
    assert_eq!((st.authorized_by.as_str(), st.clients.len(), st.registrations), (DEFAULT_CLIENT_ID, known, 0),
        "device: Some(false): the browser and the loopback, under the fixed public client, no registration");
    drop(st);
    assert_eq!(rl.read(Some("tableau")).unwrap(), json!({"entries": [], "count": 0}), "the session reads the cabinet's door");
    let st = state.lock().unwrap();
    assert_eq!(st.refreshed, 1, "a 401 renews the access token once, by its refresh token");
    assert_eq!(st.calls[0].as_deref(), Some("Bearer at-browser"));
    drop(st);

    let refused = Client::new(Some("k".into()), Some(&base)).read(Some("x")).unwrap_err();
    assert_eq!(refused.code, "UNAUTHORIZED", "a key, not signed in, is refused");
    assert_eq!(state.lock().unwrap().refreshed, 1, "without a renewal");

    let door = format!("{base}/mcp");
    let st = state.lock().unwrap();
    for k in ["authorize", "authorization_code", "device_authorization", DEVICE_GRANT, "refresh_token"] {
        assert_eq!(st.sent.get(k).cloned().flatten().as_deref(), Some(door.as_str()), "RFC 8707: the resource sent to {k}");
    }
}

#[test]
fn a_refresh_without_a_new_refresh_token_keeps_the_previous_one() {
    let (base, state) = serve();
    let door = format!("{base}/mcp");
    state.lock().unwrap().no_rotation = true;
    let before = Tokens { access: "at-browser".into(), refresh: Some("rt-2".into()), client_id: "cl-0".into(),
        token_endpoint: format!("{base}/oauth/token"), resource: Some(door.clone()) };
    let kept = renewed(&before).unwrap();
    assert_eq!((kept.access.as_str(), kept.refresh.as_deref(), kept.resource.as_deref()), ("at-renewed", Some("rt-2"), Some(door.as_str())));
    let again = renewed(&kept).unwrap();
    let st = state.lock().unwrap();
    assert_eq!((again.refresh.as_deref(), st.refresh_sent.as_str()), (Some("rt-2"), "rt-2"), "the next refresh still sends it");
    assert_eq!(st.sent.get("refresh_token").cloned().flatten(), Some(door), "the refresh carries the resource");
}

#[test]
fn discovery_refuses_a_foreign_resource_or_issuer() {
    let (base, state) = serve();
    for foreign in ["https://plugin.example.test/mcp".to_string(), "http://127.0.0.1:1/mcp".into(), format!("{base}/other"), String::new()] {
        state.lock().unwrap().resource = Some(foreign.clone());
        assert_eq!(discover(&base).unwrap_err().code, "DISCOVERY", "a foreign resource is refused: {foreign:?}");
    }
    state.lock().unwrap().resource = Some(format!("{base}/"));
    assert_eq!(discover(&base).unwrap()["resource"], json!(format!("{base}/")), "the door's root is its resource");
    state.lock().unwrap().resource = None;
    assert_eq!(discover(&base).unwrap()["resource"], json!(format!("{base}/mcp")));
    state.lock().unwrap().issuer = Some("https://auth.example.test".into());
    assert_eq!(discover(&base).unwrap_err().code, "DISCOVERY", "an issuer other than the server the door names is refused");
}

#[test]
fn discovery_refuses_a_redirection() {
    let (base, state) = serve();
    for step in ["/.well-known/oauth-protected-resource", "/.well-known/oauth-authorization-server"] {
        state.lock().unwrap().redirect = Some(step.into());
        let e = discover(&base).unwrap_err();
        assert_eq!(e.code, "DISCOVERY", "a 302 at {step} is refused");
    }
    state.lock().unwrap().redirect = None;
    assert_eq!(state.lock().unwrap().moved_hits, 0, "the redirection is never followed");
    assert_eq!(discover(&base).unwrap()["issuer"], json!(base), "direct metadata is accepted");
}

/// No post here: the shared configuration points at a place that does not exist (never this person's post). The
/// SDK's folder, where the renewal's lock is taken (`RISEN_LEARNING_LANES`), is a temporary one of this process:
/// never this person's `~/.risen-learning/lanes`.
fn no_post() {
    std::env::set_var(risen_learning::post::CONFIG_ENV, std::env::temp_dir().join("risen-learning-tests-no-post").join("desktop.json"));
    std::env::set_var("RISEN_LEARNING_LANES", std::env::temp_dir().join(format!("rl-login-tests-{}", std::process::id())));
}

/// A secure store in memory, standing in for the system's: the tests never touch the real one.
#[derive(Clone, Default)]
struct StandIn(Arc<Mutex<HashMap<String, String>>>);
impl SignInKeychain for StandIn {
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

#[test]
fn the_sign_in_is_kept_in_the_keychain_found_renewed_then_erased() {
    no_post();
    let (base, state) = serve();
    let chain = StandIn::default();
    let entry = account(&base, DEFAULT_CLIENT_ID);
    assert!(entry.starts_with("sign-in-v1:") && entry.len() == 11 + 32, "a digest: the name says no door and no person");
    assert_eq!(entry, account(&format!("{base}/"), DEFAULT_CLIENT_ID), "the door's final / does not count");
    assert_ne!(entry, account("https://another.door.test", DEFAULT_CLIENT_ID), "one entry per door");
    assert_ne!(entry, account(&base, "another-client"), "one entry per client");

    state.lock().unwrap().polls = 2; // granted at the next poll
    let said = std::cell::RefCell::new(Vec::<String>::new());
    let rl = Client::login_kept(Some(&base), Some(true), Some(DEFAULT_CLIENT_ID), &|l| said.borrow_mut().push(l.into()), &|_| {},
        Some(Box::new(chain.clone()))).unwrap();
    let kept: Value = serde_json::from_str(&chain.0.lock().unwrap()[&entry]).unwrap();
    assert_eq!((kept["access"].as_str(), kept["refresh"].as_str()), (Some("at-device"), Some("rt-1")), "kept in the keychain");
    assert!(!said.borrow().iter().any(|l| l.contains("No secure store")), "nothing to say: it is kept");
    let engine = said.borrow().iter().filter(|l| l.starts_with("Kept on this machine:")).cloned().collect::<Vec<_>>();
    assert!(engine.len() == 1 && engine[0].contains("never a value"), "kept here, it says once what will leave");
    assert_eq!(rl.read(Some("tableau")).unwrap(), json!({"entries": [], "count": 0}));
    let kept: Value = serde_json::from_str(&chain.0.lock().unwrap()[&entry]).unwrap();
    assert_eq!((kept["access"].as_str(), kept["refresh"].as_str()), (Some("at-renewed"), Some("rt-3")), "the renewed one kept");

    let polls = state.lock().unwrap().polls;
    let again = Client::login_kept(Some(&base), Some(true), Some(DEFAULT_CLIENT_ID), &|_| panic!("no sign-in asked"), &|_| panic!(),
        Some(Box::new(chain.clone()))).unwrap();
    assert_eq!(state.lock().unwrap().polls, polls, "another process finds the kept sign-in: no new sign-in");
    let refreshed = state.lock().unwrap().refreshed;
    assert_eq!(again.read(Some("tableau")).unwrap(), json!({"entries": [], "count": 0}));
    assert_eq!(state.lock().unwrap().refreshed, refreshed, "the kept access token serves as it is");

    let text = chain.0.lock().unwrap()[&entry].clone();
    let mut fields: Vec<String> = serde_json::from_str::<serde_json::Map<String, Value>>(&text).unwrap().keys().cloned().collect();
    fields.sort();
    assert_eq!(fields, ["access", "client_id", "refresh"], "the entry keeps no address");
    let mut forged: Value = serde_json::from_str(&text).unwrap();
    forged["token_endpoint"] = json!("https://elsewhere.test/token");
    chain.0.lock().unwrap().insert(entry.clone(), forged.to_string());
    let refreshed = state.lock().unwrap().refreshed;
    *chain.0.lock().unwrap().get_mut(&entry).unwrap() = {
        let mut f = forged.clone();
        f["access"] = json!("at-stale"); // refused by the door: renewed, where the door's discovery says
        f.to_string()
    };
    let renewed_here = Client::login_kept(Some(&base), Some(true), Some(DEFAULT_CLIENT_ID), &|_| panic!(), &|_| panic!(),
        Some(Box::new(chain.clone()))).unwrap();
    assert_eq!(renewed_here.read(Some("tableau")).unwrap(), json!({"entries": [], "count": 0}),
        "an address slipped into the entry is never used: the renewal reached the door's own token endpoint");
    assert_eq!(state.lock().unwrap().refreshed, refreshed + 1);

    assert!(again.logout().unwrap(), "logout erases the kept sign-in");
    assert!(chain.0.lock().unwrap().is_empty(), "nothing left in the keychain");
    assert!(!again.logout().unwrap(), "a second logout has nothing to erase");
}

/// A secure store that refuses every write (locked, full…).
struct Locked;
impl SignInKeychain for Locked {
    fn get(&self, _: &str) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn set(&self, _: &str, _: &str) -> Result<(), String> {
        Err("locked".into())
    }
    fn delete(&self, _: &str) -> Result<bool, String> {
        Ok(false)
    }
}

#[test]
fn a_keychain_that_refuses_to_keep_the_sign_in_is_said() {
    no_post();
    let (base, state) = serve();
    state.lock().unwrap().polls = 2;
    let said = std::cell::RefCell::new(Vec::<String>::new());
    Client::login_kept(Some(&base), Some(true), Some(DEFAULT_CLIENT_ID), &|l| said.borrow_mut().push(l.into()), &|_| {},
        Some(Box::new(Locked))).unwrap();
    assert!(said.borrow().iter().any(|l| l.contains("refused to keep")), "said, memory only");
}

#[test]
fn a_kept_sign_in_the_door_refuses_is_erased_then_asked_anew() {
    // kept by its refresh token alone, refused by the door (400 invalid_grant): erased, then a new
    // sign-in is asked and kept
    no_post();
    let (base, state) = serve();
    let chain = StandIn::default();
    let entry = account(&base, DEFAULT_CLIENT_ID);
    chain.0.lock().unwrap().insert(entry.clone(), json!({"client_id": DEFAULT_CLIENT_ID, "refresh": "rt-dead"}).to_string());
    state.lock().unwrap().polls = 2; // granted at the next poll
    risen_learning::oauth::replace_someone_here_for_tests(Some(true)); // a person at the terminal: asked anew
    let erased_first = std::cell::Cell::new(None);
    let said = std::cell::RefCell::new(Vec::<String>::new());
    let rl = Client::login_kept(Some(&base), Some(true), Some(DEFAULT_CLIENT_ID),
        &|line| {
            if erased_first.get().is_none() {
                erased_first.set(Some(!chain.0.lock().unwrap().contains_key(&entry)))
            }
            said.borrow_mut().push(line.to_string());
        },
        &|_| {}, Some(Box::new(chain.clone()))).unwrap();
    risen_learning::oauth::replace_someone_here_for_tests(None);
    assert_eq!(erased_first.get(), Some(true), "the dead entry erased before the new sign-in is asked");
    // the refusal said first, before the code to type
    assert_eq!(said.borrow().first().map(String::as_str), Some("The kept sign-in was refused by the door: sign in again."));
    assert!(said.borrow().len() > 1, "then the code to type");
    let kept: Value = serde_json::from_str(&chain.0.lock().unwrap()[&entry]).unwrap();
    assert_eq!(kept["refresh"].as_str(), Some("rt-1"), "the new sign-in kept");
    assert_eq!(rl.read(Some("tableau")).unwrap(), json!({"entries": [], "count": 0}));
}

#[test]
fn a_sign_in_too_long_for_the_keychain_keeps_its_refresh_token_alone() {
    no_post();
    let (base, state) = serve();
    // Windows Credential Manager holds 2,560 bytes (1,280 UTF-16 characters): a stand-in that keeps the same bound
    #[derive(Clone, Default)]
    struct Bounded(StandIn);
    impl SignInKeychain for Bounded {
        fn get(&self, a: &str) -> Result<Option<String>, String> {
            self.0.get(a)
        }
        fn set(&self, a: &str, v: &str) -> Result<(), String> {
            if v.chars().count() > 1280 {
                return Err("CredWrite: the stub received bad data".into());
            }
            self.0.set(a, v)
        }
        fn delete(&self, a: &str) -> Result<bool, String> {
            self.0.delete(a)
        }
    }
    let chain = Bounded::default();
    let long = Tokens { access: "a".repeat(1500), refresh: Some("rt-2".into()), client_id: DEFAULT_CLIENT_ID.into(),
        token_endpoint: format!("{base}/oauth/token"), resource: None };
    assert!(risen_learning::kept_sign_in::save(&chain, &base, &long), "kept, within the bound");
    let entry = account(&base, DEFAULT_CLIENT_ID);
    assert!(!chain.0 .0.lock().unwrap()[&entry].contains("\"access\""), "the refresh token alone");
    let rl = Client::login_kept(Some(&base), Some(true), Some(DEFAULT_CLIENT_ID), &|_| panic!("asked again"), &|_| panic!(),
        Some(Box::new(chain.clone()))).unwrap();
    assert_eq!(state.lock().unwrap().refreshed, 1, "renewed by the refresh token, nothing asked");
    assert!(chain.0 .0.lock().unwrap()[&entry].contains("at-renewed"), "the new one kept");
    assert_eq!(rl.read(Some("tableau")).unwrap(), json!({"entries": [], "count": 0}));
    let too_long = Tokens { access: "a".into(), refresh: Some("r".repeat(1500)), ..long };
    assert!(!risen_learning::kept_sign_in::save(&chain, &base, &too_long), "past the bound even without it: not kept");
}

#[test]
fn without_a_keychain_the_sign_in_stays_in_memory_and_that_is_said() {
    no_post();
    let (base, state) = serve();
    state.lock().unwrap().polls = 2;
    let said = std::cell::RefCell::new(Vec::<String>::new());
    let rl = Client::login_kept(Some(&base), Some(true), Some(DEFAULT_CLIENT_ID), &|l| said.borrow_mut().push(l.into()), &|_| {}, None)
        .unwrap();
    assert!(said.borrow().iter().any(|l| l.contains("No secure store")), "memory only, and said");
    assert_eq!(rl.read(Some("tableau")).unwrap(), json!({"entries": [], "count": 0}), "it serves this process");
    assert!(!rl.logout().unwrap(), "nothing kept, nothing to erase");
}

/// No essay signs in through `login`, `login_with` or `login_as`: they take the secure store (feature `secure-store`),
/// and an essay never touches the real one. They sign in by `login_kept`, with a stand-in secure store or none.
#[test]
fn no_essay_signs_in_through_the_system_keychain() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for call in ["login(", "login_with(", "login_as("] {
            assert!(!text.contains(&format!("Client::{call}")), "{} calls Client::{call}", path.display());
        }
    }
}

///`use_map` opens its Board at the kept sign-in's door, read in the secure store (feature
/// `secure-store`). No essay reaches it: a file of the tests that calls `use_map`, itself or through the journey it
/// includes, is not built with the secure store. No hook for it in the SDK's words.
#[test]
fn no_essay_opens_use_map_at_the_real_kept_sign_in() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for entry in std::fs::read_dir(root.join("tests")).unwrap() {
        let path = entry.unwrap().path();
        if path.ends_with("login.rs") || path.extension().is_none_or(|e| e != "rs") {
            continue; // this guard names what it looks for
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let included: String = text.match_indices("include!(\"").map(|(at, _)| {
            let rest = &text[at + 10..];
            std::fs::read_to_string(root.join("tests").join(&rest[..rest.find('"').unwrap()])).unwrap_or_default()
        }).collect();
        if text.contains("use_map") || included.contains("use_map") {
            assert!(text.contains("#![cfg(not(feature = \"secure-store\"))]"), "{}: use_map, built with the secure store", path.display());
        }
    }
}

#[test]
fn the_kept_entry_is_the_one_vector_the_three_sdks_read() {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../vectors/kept-sign-in-v1.json")).unwrap()).unwrap();
    let meta = json!({"token_endpoint": "https://ai.dieidos.io/oauth/token"});
    for c in v["cases"].as_array().unwrap() {
        let (endpoint, client_id) = (c["endpoint"].as_str().unwrap(), c["client_id"].as_str().unwrap());
        assert_eq!(account(endpoint, client_id), c["account"].as_str().unwrap());
        let name = c["account"].as_str().unwrap();
        assert_eq!(json!([risen_learning::kept_sign_in::service(name), name]), c["keychain"], "one service per entry");
        let chain = StandIn::default();
        chain.set(c["account"].as_str().unwrap(), c["entry"].as_str().unwrap()).unwrap();
        let got = risen_learning::kept_sign_in::load(&chain, endpoint, client_id, &meta).unwrap();
        assert_eq!((got.access.as_str(), got.refresh.as_deref()), (c["access"].as_str().unwrap(), c["refresh"].as_str()));
    }
}

#[test]
fn a_second_process_takes_the_renewed_sign_in_and_renews_nothing() {
    no_post();
    let (base, state) = serve();
    let chain = StandIn::default();
    state.lock().unwrap().polls = 2;
    let one = Client::login_kept(Some(&base), Some(true), Some(DEFAULT_CLIENT_ID), &|_| {}, &|_| {}, Some(Box::new(chain.clone())))
        .unwrap();
    let two = Client::login_kept(Some(&base), Some(true), Some(DEFAULT_CLIENT_ID), &|_| panic!("asked again"), &|_| panic!(),
        Some(Box::new(chain.clone()))).unwrap();
    one.read(Some("tableau")).unwrap();
    let renewed_once = state.lock().unwrap().refreshed;
    assert_eq!(two.read(Some("tableau")).unwrap(), json!({"entries": [], "count": 0}));
    assert_eq!(state.lock().unwrap().refreshed, renewed_once,
        "the second process takes the tokens the first renewed: a refresh token replayed would revoke the family");
}

/// A token near its end is renewed before the call, not after its 401 (the Python SDK's
/// `test_a_token_near_its_end_is_renewed_before_the_call`): a door that refuses an expired token may cut a large body
/// instead of answering 401. Only `exp` is read, to choose when; a token far from its end is not renewed again.
#[test]
fn a_token_near_its_end_is_renewed_before_the_call() {
    no_post();
    let (base, state) = serve();
    let (near, far) = (jwt(3), jwt(3600));
    state.lock().unwrap().jwt = Some((near.clone(), far.clone()));
    let rl = Client::login_kept(Some(&base), Some(true), Some(DEFAULT_CLIENT_ID), &|_| {}, &|_| {}, None).unwrap();
    assert_eq!(rl.read(Some("tableau")).unwrap(), json!({"entries": [], "count": 0}));
    let st = state.lock().unwrap();
    assert_eq!(st.refreshed, 1, "renewed once");
    assert!(!st.calls.contains(&Some(format!("Bearer {near}"))), "the token near its end was never sent: renewed before");
    drop(st);
    rl.read(Some("tableau")).unwrap();
    assert_eq!(state.lock().unwrap().refreshed, 1, "a token far from its end is not renewed again");
}

/// A JWT far from its end is renewed only on a 401, as before.
#[test]
fn a_token_far_from_its_end_is_not_renewed_early() {
    no_post();
    let (base, state) = serve();
    let far = jwt(3600);
    state.lock().unwrap().jwt = Some((far.clone(), far.clone()));
    let rl = Client::login_kept(Some(&base), Some(true), Some(DEFAULT_CLIENT_ID), &|_| {}, &|_| {}, None).unwrap();
    rl.read(Some("tableau")).unwrap();
    let st = state.lock().unwrap();
    assert_eq!(st.refreshed, 0, "not renewed early");
    assert_eq!(st.calls.last(), Some(&Some(format!("Bearer {far}"))));
}

/// the device page is said, then opened once — by the opener given — only when it is https (or http on the
/// loopback), without credentials nor unsafe characters, at the origin of the device authorisation endpoint.
#[test]
fn the_device_page_is_said_then_opened_once_only_at_the_endpoint_origin() {
    no_post();
    let (base, state) = serve();
    let page = format!("{base}/oauth/device?user_code=BCDFGHJK");
    let events = std::cell::RefCell::new(Vec::<String>::new());
    {
        let mut st = state.lock().unwrap();
        st.page = Some(format!("{page}#frag"));
        st.polls = 0;
    }
    Client::login_kept(Some(&base), Some(true), Some(DEFAULT_CLIENT_ID), &|l| events.borrow_mut().push(format!("say {l}")),
        &|u| events.borrow_mut().push(format!("open {u}")), None).unwrap();
    let ev: Vec<String> = events.borrow().iter().filter(|e| e.starts_with("open ") || e.starts_with("say Open ")).cloned().collect();
    assert_eq!(state.lock().unwrap().polls, 3, "authorization_pending, slow_down, then the tokens");
    assert_eq!(ev.len(), 2, "O4: the line said, then ONE opening across the poll: {ev:?}");
    assert!(ev[0].starts_with("say Open ") && ev[1] == format!("open {page}"), "O1/O4: said first, opened re-serialised (no fragment): {ev:?}");

    let port: u16 = base.rsplit(':').next().unwrap().parse().unwrap();
    let refused = [
        ("http off the loopback", "http://dieidos.io/oauth/device?user_code=BCDFGHJK".to_string()),
        ("another origin (https)", "https://as/oauth/device?user_code=BCDFGHJK".to_string()),
        ("localhost.evil", format!("http://localhost.evil:{port}/oauth/device?user_code=BCDFGHJK")),
        ("user@", format!("http://user@127.0.0.1:{port}/oauth/device?user_code=BCDFGHJK")),
        ("a space", format!("{base}/oauth/device?user_code=BCDF GHJK")),
        ("an unencoded &", format!("{base}/oauth/device?user_code=BCDFGHJK&x=1")),
        ("a quote", format!("{base}/oauth/device?user_code=\"BCDFGHJK")),
        ("a control character", format!("{base}/oauth/device?user_code=BCDF\u{7}GHJK")),
        ("another port", format!("http://127.0.0.1:{}/oauth/device?user_code=BCDFGHJK", port + 1)),
    ];
    for (why, bad) in refused {
        {
            let mut st = state.lock().unwrap();
            st.page = Some(bad);
            st.polls = 2; // straight to the tokens: no slow_down to wait out here
        }
        let (told, opened) = (std::cell::RefCell::new(0), std::cell::RefCell::new(0));
        Client::login_kept(Some(&base), Some(true), Some(DEFAULT_CLIENT_ID), &|l| *told.borrow_mut() += usize::from(l.starts_with("Open ")),
            &|_| *opened.borrow_mut() += 1, None).unwrap();
        assert_eq!((*told.borrow(), *opened.borrow()), (1, 0), "O1/O2: not opened, {why}; the line still said");
    }
}

/// (O6): no essay reaches the system's browser — none calls `oauth::device_login` nor an opener of the
/// system; they sign in by `login_kept`, with an opener of their own.
#[test]
fn no_essay_opens_the_system_browser() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let me = std::path::Path::new(file!()).file_name().unwrap().to_owned();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.file_name() == Some(me.as_os_str()) {
            continue; // this file names the calls, to look for them
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for call in ["device_login(", "open_in_browser", "system_open"] {
            assert!(!text.contains(call), "{} calls {call}", path.display());
        }
    }
}
