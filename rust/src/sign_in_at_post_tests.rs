//! One place, one renewal for every program, and a sign-out that leaves nothing. The NodeHost and the door are played here
//! by one loopback server: nothing real is reached, never the real secure store.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use serde_json::{json, Value};

use super::{NOT_ANSWERING, RESTART_WAIT_MS};
use crate::kept_sign_in::{account, SignInKeychain};
use crate::oauth::DEFAULT_CLIENT_ID as SDK;
use crate::post::{Post, PROVE_CONTEXT};
use crate::{Client, Error, Place, PostSlot, ENGINE_SENDS};

const KEY: &str = "stand-in-key";

fn jwt(name: &str, client_id: &str) -> String {
    format!("h.{}.s", URL_SAFE_NO_PAD.encode(json!({"n": name, "client_id": client_id}).to_string()))
}

fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64()
}

/// What happens while the door renews.
#[derive(Clone, Copy, PartialEq)]
enum During {
    Nothing,
    SignOut,
    Silence,
}

/// The NodeHost (`kept`, `down`, `refuse`) and the door: a refresh token serves once, a second use ends the family.
struct State {
    kept: Option<Value>,
    down: bool,
    refuse: Option<&'static str>,
    live: String,
    renewals: u32,
    ended: bool,
    revoked: Vec<String>,
    during: During,
}

type Shared = Arc<Mutex<State>>;

#[derive(Clone, Default)]
struct Store(Arc<Mutex<HashMap<String, String>>>, bool);

impl SignInKeychain for Store {
    fn get(&self, a: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(a).cloned())
    }
    fn set(&self, a: &str, v: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(a.into(), v.into());
        Ok(())
    }
    fn delete(&self, a: &str) -> Result<bool, String> {
        if self.1 {
            return Err("locked".into());
        }
        Ok(self.0.lock().unwrap().remove(a).is_some())
    }
}

struct Here {
    url: String,
    state: Shared,
    store: Store,
}

/// One request answered; `None` closes the connection without an answer, as a stopped NodeHost.
fn answered(state: &Shared, at: &str, path: &str, body: &str) -> Option<(u16, Value)> {
    let form = |k: &str| url::form_urlencoded::parse(body.as_bytes()).find(|(n, _)| n == k).map(|(_, v)| v.into_owned());
    let sent = || serde_json::from_str::<Value>(body).unwrap_or_default();
    if path == "/token" && form("grant_type").as_deref() == Some("refresh_token") {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let mut s = state.lock().unwrap();
    if let Some(route) = path.strip_prefix("/sdk/v1/") {
        if s.down {
            return None;
        }
        return Some(match route {
            "prove" => {
                let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, KEY.as_bytes());
                let tag = ring::hmac::sign(&key, format!("{PROVE_CONTEXT}{}", sent()["nonce"].as_str().unwrap()).as_bytes());
                let proof: String = tag.as_ref().iter().map(|b| format!("{b:02x}")).collect();
                (200, json!({"post": "dieidos", "entry_version": 2, "proof": proof}))
            }
            "health" => (200, json!({"firm": "f"})),
            "token/get" => s.kept.clone().map_or((404, json!({"error": "TOKEN_ABSENT"})), |k| (200, k)),
            "token/put" => match s.refuse {
                Some(why) => (403, json!({"error": why})),
                None => {
                    let mut kept = sent();
                    kept["expires_at"] = json!(now() + 600.0);
                    s.kept = Some(kept);
                    (200, json!({"kept": true}))
                }
            },
            _ => (200, json!({"deleted": s.kept.take().is_some()})),
        });
    }
    Some(match path {
        "/.well-known/oauth-protected-resource" => (200, json!({"resource": at, "authorization_servers": [at]})),
        "/.well-known/oauth-authorization-server" => (200, json!({"issuer": at, "token_endpoint": format!("{at}/token"),
            "revocation_endpoint": format!("{at}/revoke"), "device_authorization_endpoint": format!("{at}/device")})),
        "/device" => (200, json!({"device_code": "d", "user_code": "U", "verification_uri": at, "interval": 0, "expires_in": 5})),
        "/revoke" => {
            s.revoked.push(form("token").unwrap());
            (200, json!({}))
        }
        _ if form("grant_type").as_deref() != Some("refresh_token") =>
            (200, json!({"access_token": jwt("new", SDK), "refresh_token": "n0", "token_type": "Bearer"})),
        _ => {
            match s.during {
                During::Nothing => {}
                During::SignOut => s.kept = None,
                During::Silence => s.down = true,
            }
            if s.ended || form("refresh_token").as_deref() != Some(s.live.as_str()) {
                s.ended = true;
                return Some((400, json!({"error": "invalid_grant"})));
            }
            s.renewals += 1;
            s.live = format!("r{}", s.renewals);
            (200, json!({"access_token": jwt(&s.live, SDK), "refresh_token": s.live, "token_type": "Bearer"}))
        }
    })
}

impl Here {
    /// A NodeHost that keeps a sign-in ending in `ttl` seconds, or none.
    fn new(ttl: Option<f64>) -> Self {
        Self::keeping(ttl, SDK)
    }

    fn keeping(ttl: Option<f64>, client_id: &str) -> Self {
        std::env::set_var("RISEN_LEARNING_LANES", std::env::temp_dir().join(format!("rl-c4-{}", std::process::id())));
        RESTART_WAIT_MS.store(600, Ordering::Relaxed);
        let kept = ttl.map(|t| json!({"access_token": jwt("a0", client_id), "refresh_token": "r0", "expires_at": now() + t}));
        let state = Arc::new(Mutex::new(State { kept, down: false, refuse: None, live: "r0".into(), renewals: 0, ended: false,
            revoked: Vec::new(), during: During::Nothing }));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (at, shared) = (url.clone(), state.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let (at, shared) = (at.clone(), shared.clone());
                std::thread::spawn(move || {
                    let mut stream = stream.unwrap();
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let (mut first, mut length) = (String::new(), 0);
                    reader.read_line(&mut first).unwrap();
                    loop {
                        let mut line = String::new();
                        reader.read_line(&mut line).unwrap();
                        if line.trim().is_empty() {
                            break;
                        }
                        if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                            length = n.trim().parse().unwrap();
                        }
                    }
                    let mut body = vec![0; length];
                    reader.read_exact(&mut body).unwrap();
                    let path = first.split_whitespace().nth(1).unwrap_or_default();
                    if let Some((status, out)) = answered(&shared, &at, path, &String::from_utf8(body).unwrap()) {
                        let out = out.to_string();
                        let _ = write!(stream, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len());
                    }
                });
            }
        });
        Self { url, state, store: Store::default() }
    }

    fn client(&self) -> Client {
        Client::new(None, Some(&self.url)).with_post(Post::new(&format!("{}/sdk/v1/", self.url), KEY).unwrap())
    }

    fn login(&self) -> Result<(Client, Vec<String>), Error> {
        let said = std::cell::RefCell::new(Vec::new());
        let client = self.client().login_here(Some(true), SDK, &|l| said.borrow_mut().push(l.to_owned()), &|_| {},
            Some(Box::new(self.store.clone())))?;
        Ok((client, said.into_inner()))
    }

    fn in_store(&self) {
        let entry = json!({"access": "old", "refresh": "old", "client_id": SDK}).to_string();
        self.store.set(&account(&self.url, SDK), &entry).unwrap();
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    fn refresh_kept(&self) -> Option<String> {
        self.state().kept.as_ref().map(|k| k["refresh_token"].as_str().unwrap().to_owned())
    }

    fn store_is_empty(&self) -> bool {
        self.store.0.lock().unwrap().is_empty()
    }
}

#[test]
fn a_second_program_finds_the_sign_in_without_a_code() {
    let here = Here::new(Some(600.0));
    let (client, said) = here.login().unwrap();
    assert_eq!(client.access_token.borrow().as_deref(), Some(jwt("a0", SDK).as_str()));
    assert_eq!(said, [ENGINE_SENDS]);
    assert_eq!(here.state().renewals, 0);
    let door = Client::kept_in(Box::new(here.store.clone()), here.client(), &here.url).unwrap().expect("the post's");
    assert!(door.place.get() == Place::Post);
}

#[test]
fn another_clients_sign_in_is_never_taken() {
    let here = Here::keeping(Some(600.0), "another");
    assert!(Client::kept_in(Box::new(here.store.clone()), here.client(), &here.url).unwrap().is_none());
    here.login().unwrap();
    assert_eq!(here.refresh_kept().as_deref(), Some("n0"));
}

#[test]
fn programs_that_renew_together_renew_once() {
    let here = Here::new(Some(-5.0));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                let (client, _) = here.login().unwrap();
                assert_eq!(client.tokens.borrow().as_ref().unwrap().refresh.as_deref(), Some("r1"));
            });
        }
    });
    let state = here.state();
    assert!(state.renewals == 1 && !state.ended);
}

#[test]
fn a_sign_out_is_never_undone_by_an_open_program() {
    let here = Here::new(Some(600.0));
    let ((one, _), (other, _)) = (here.login().unwrap(), here.login().unwrap());
    assert!(one.logout().unwrap());
    assert_eq!(here.state().revoked, ["r0"]);
    assert_eq!(other.renew().unwrap_err().code, "UNAUTHORIZED");
    assert!(!other.signed_in() && here.refresh_kept().is_none());
    assert_eq!(here.state().renewals, 0);
}

#[test]
fn a_sign_out_during_the_exchange_is_not_undone() {
    let here = Here::new(Some(600.0));
    let (client, _) = here.login().unwrap();
    here.state().during = During::SignOut;
    assert_eq!(client.renew().unwrap_err().code, "UNAUTHORIZED");
    assert!(here.refresh_kept().is_none());
}

#[test]
fn a_nodehost_that_restarts_during_a_renewal_keeps_the_new_sign_in() {
    let here = Here::new(Some(600.0));
    let (client, _) = here.login().unwrap();
    here.state().during = During::Silence;
    let state = here.state.clone();
    let up = std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let mut s = state.lock().unwrap();
        if s.down {
            s.down = false;
            return;
        }
    });
    client.renew().unwrap();
    up.join().unwrap();
    assert_eq!(here.refresh_kept().as_deref(), Some("r1"));
    assert!(here.store_is_empty());
}

#[test]
fn a_silent_nodehost_never_shows_a_spent_token_twice() {
    let here = Here::new(Some(600.0));
    let (client, _) = here.login().unwrap();
    here.state().during = During::Silence;
    client.renew().unwrap();
    assert_eq!(here.refresh_kept().as_deref(), Some("r0"), "what it still shows was spent");
    assert!(here.store_is_empty(), "never in the secure store in its place");
    assert_eq!(client.renew().unwrap_err().code, "POST_ABSENT");
    assert_eq!(here.state().renewals, 1, "silent before a renewal: nothing is spent");
    {
        let mut s = here.state();
        (s.down, s.during) = (false, During::Nothing);
    }
    client.renew().unwrap();
    assert_eq!(here.refresh_kept().as_deref(), Some("r2"));
    assert!(!here.state().ended);
}

#[test]
fn a_refused_sign_in_is_forgotten_there() {
    let here = Here::new(Some(600.0));
    let (client, _) = here.login().unwrap();
    here.state().live = "elsewhere".into();
    assert!(client.renew().is_err());
    assert!(here.refresh_kept().is_none());
}

#[test]
fn a_silent_nodehost_is_never_replaced_by_the_secure_store() {
    let here = Here::new(None);
    here.in_store();
    here.state().down = true;
    let (client, said) = here.login().unwrap();
    assert_eq!(said.last().map(String::as_str), Some(NOT_ANSWERING));
    assert!(client.place.get() == Place::Memory && !here.store_is_empty());
    assert!(here.store.get(&account(&here.url, SDK)).unwrap().unwrap().contains("old"));
    assert!(Client::kept_in(Box::new(here.store.clone()), here.client(), &here.url).unwrap().is_none());
}

#[test]
fn a_new_sign_in_leaves_one_place() {
    let here = Here::new(None);
    here.in_store();
    here.login().unwrap();
    assert_eq!(here.refresh_kept().as_deref(), Some("n0"));
    assert!(here.store_is_empty());
}

#[test]
fn the_wrong_account_is_told_which_one() {
    let here = Here::new(None);
    here.state().refuse = Some("TOKEN_WRONG_FIRM");
    let e = here.login().err().expect("refused");
    assert!(e.code == "TOKEN_WRONG_FIRM" && e.message.contains("the account that opens your Wall"));
}

#[test]
fn a_sign_out_empties_both_places_and_ends_both_at_the_door() {
    let here = Here::new(Some(600.0));
    let (client, _) = here.login().unwrap();
    here.in_store();
    assert!(client.logout().unwrap());
    assert!(here.refresh_kept().is_none() && here.store_is_empty());
    let mut revoked = here.state().revoked.clone();
    revoked.sort();
    assert_eq!(revoked, ["old", "r0"]);
    assert!(!client.logout().unwrap());
}

#[test]
fn a_sign_out_after_resume_empties_both_places_too() {
    let here = Here::new(Some(600.0));
    here.in_store();
    let post = Post::new(&format!("{}/sdk/v1/", here.url), KEY).unwrap();
    let client = Client::resume_in(Box::new(here.store.clone()), Some(&here.url), Some(post)).unwrap();
    assert!(client.logout().unwrap());
    assert!(here.refresh_kept().is_none() && here.store_is_empty());
    let mut revoked = here.state().revoked.clone();
    revoked.sort();
    assert_eq!(revoked, ["old", "r0"]);
}

#[test]
fn a_silent_nodehost_is_to_be_started_never_called_absent() {
    let silent = Post::new("http://127.0.0.1:9/sdk/v1/", KEY).unwrap();
    let e = Client::resume_in(Box::new(Store::default()), Some("http://127.0.0.1:9"), Some(silent)).err().unwrap();
    assert!(e.code == "POST_ABSENT" && e.message.contains("start it, then try again"), "{}", e.message);
}

#[test]
fn a_sign_out_names_the_place_that_may_still_keep_it() {
    let mut here = Here::new(Some(600.0));
    let (client, _) = here.login().unwrap();
    here.in_store();
    here.state().down = true;
    let e = client.logout().unwrap_err();
    assert!(e.code == "LOGOUT_INCOMPLETE" && e.message.contains("dieidos NodeHost"));
    assert!(here.store_is_empty(), "the other place is emptied all the same");
    here.state().down = false;
    here.store.1 = true;
    let (client, _) = here.login().unwrap();
    here.in_store();
    let e = client.logout().unwrap_err();
    assert!(e.code == "LOGOUT_INCOMPLETE" && e.message.contains("the secure store"));
    assert!(here.refresh_kept().is_none());
}

#[test]
fn a_client_told_to_use_no_post_looks_for_none() {
    let client = Client::new(None, Some("http://127.0.0.1:9")).no_post();
    assert_eq!(client.post_now().err().as_deref(), Some("NOT_USED"));
    assert!(matches!(&*client.held_at.borrow(), PostSlot::Absent(_)));
}
