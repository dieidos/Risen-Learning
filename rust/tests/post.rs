//! The post on this computer (NODEHOST-PERSONNEL § 11.3–11.5), against a stand-in post and a stand-in door —
//! the Python SDK's `test_post.py`, in Rust: the store's sealed bytes, the lexicon, the token and the receipts go to the
//! post when its entry answers; without a post, the default; every refusal of the post is named, and only « no post »
//! falls back. And on a firm's board a contribution returns `CONTRIBUTION_THROUGH_DECIDE`, never believed
//! inscribed.

mod common;

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use risen_learning::post::{proof, receipt_id, Post};
use risen_learning::Client;
use serde_json::{json, Value};

const KEY: &str = "kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk";
const FIRM: &str = "p-000000000000000000000000";

/// A store's sealed bytes: an `.aimer` (opaque after its magic).
fn sealed_bytes() -> Vec<u8> {
    b"AIMR\x03\x00sealed bytes\xff".to_vec()
}

fn sealed() -> String {
    base64::engine::general_purpose::STANDARD.encode(sealed_bytes())
}

/// A one-request-per-connection HTTP server on the loopback: `(path, headers, body) -> (status, headers, body)`.
fn serve(handler: impl Fn(&str, &BTreeMap<String, String>, &Value) -> (u16, String, Value) + Send + 'static) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut first = String::new();
            r.read_line(&mut first).unwrap();
            let path = first.split_whitespace().nth(1).unwrap_or("/").to_string();
            let mut headers = BTreeMap::new();
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                if line == "\r\n" || line.is_empty() {
                    break;
                }
                if let Some((k, v)) = line.split_once(':') {
                    headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
                }
            }
            let len: usize = headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
            let (status, extra, out) = handler(&path, &headers, &body);
            let raw = if out.is_null() { String::new() } else { out.to_string() };
            let reason = if status == 200 { "OK" } else { "Refused" };
            let _ = write!(s, "HTTP/1.1 {status} {reason}\r\ncontent-type: application/json\r\n{extra}content-length: {}\r\nconnection: close\r\n\r\n{raw}", raw.len());
        }
    });
    url
}

/// A container's chunks, read.
type Chunks = Vec<(String, Vec<u8>)>;

#[derive(Default)]
struct Door {
    written: Vec<Value>,
    /// Each write's container (`aimer`), read: its chunks.
    wires: Vec<Option<Chunks>>,
    firm_board: bool,
}

fn door(state: Arc<Mutex<Door>>) -> String {
    serve(move |_, _, m| {
        if m["method"] == "initialize" {
            return (200, "mcp-session-id: s\r\n".into(), json!({"jsonrpc": "2.0", "id": m["id"], "result": {}}));
        }
        if m.get("id").is_none() {
            return (202, String::new(), Value::Null);
        }
        let args = &m["params"]["arguments"];
        let result = |v: Value| (200, String::new(), json!({"jsonrpc": "2.0", "id": m["id"], "result": {"content": [{"type": "text", "text": v.to_string()}]}}));
        // held-wire/1: a store's sealed bytes come back as the result's resource item, one HLAN
        let with_blob = |v: Value, c: Vec<u8>| (200, String::new(), json!({"jsonrpc": "2.0", "id": m["id"], "result": {"content": [
            {"type": "text", "text": v.to_string()},
            {"type": "resource", "resource": {"uri": "aimer:held", "mimeType": "application/vnd.dieidos.aimer",
                "blob": base64::engine::general_purpose::STANDARD.encode(c)}}]}}));
        if m["params"]["name"] == "blackboard.read" {
            return result(json!({"entries": [], "count": 0}));
        }
        let req: Value = serde_json::from_str(args["content"].as_str().unwrap()).unwrap();
        let mut d = state.lock().unwrap();
        d.written.push(req.clone());
        d.wires.push(args["aimer"].as_str().map(|a| common::chunks(&base64::engine::general_purpose::STANDARD.decode(a).unwrap())));
        let kind = req["type"].as_str().unwrap_or_default();
        if d.firm_board && !["read", "transmit", "confront"].contains(&kind) {
            return result(json!({"ok": false, "answer": {"refused": "CONTRIBUTION_THROUGH_DECIDE"}}));
        }
        if kind == "store" {
            let answer = json!({"sealed": args["session_id"]});
            return with_blob(json!({"ok": true, "ack": {"seq": d.written.len()}, "answer": answer}), common::container(&[("HLAN", &sealed_bytes())]));
        }
        let answer = match kind {
            "recall" => json!({"recalled": args["session_id"]}),
            "transmit" => json!({"state": "served", "receipt": {"version": 4, "lane": req["idea"]}, "public": "ab".repeat(32)}),
            _ => json!({"ok": true}),
        };
        result(json!({"ok": true, "ack": {"seq": d.written.len()}, "answer": answer}))
    })
}

/// `held_key`: the key the post holds and proves with (`None`: KEY); `prove_as`: an answer to `prove` forced (`404`,
/// `307`, `429`, `wrong`, `short`, `upper`, `long`, `v1`, `array`), to see the SDK refuse it.
#[derive(Default)]
struct Stand {
    items: BTreeMap<String, Value>,
    seen: Vec<(String, BTreeMap<String, String>, Value)>,
    unclaimed: bool,
    refuse: Option<String>,
    held_key: Option<String>,
    prove_as: Option<String>,
}

fn prove(s: &Stand, b: &Value) -> (u16, String, Value) {
    let nonce = b["nonce"].as_str().unwrap_or_default();
    let right = proof(s.held_key.as_deref().unwrap_or(KEY), nonce);
    let given = match s.prove_as.as_deref() {
        Some("404") => return (404, String::new(), json!({"error": "NO"})),
        Some("429") => return (429, String::new(), json!({"error": "NO"})),
        Some("307") => return (307, "location: http://127.0.0.1:9/sdk/v1/prove\r\n".into(), Value::Null),
        Some("wrong") => proof(&"x".repeat(64), nonce),
        Some("short") => right[..63].to_string(),
        Some("upper") => right.to_uppercase(),
        Some("array") => return (200, String::new(), json!([{"post": "dieidos", "entry_version": 2, "proof": right}])),
        _ => right,
    };
    let mut out = json!({"post": "dieidos", "entry_version": if s.prove_as.as_deref() == Some("v1") { 1 } else { 2 }, "proof": given});
    if s.prove_as.as_deref() == Some("long") {
        out["pad"] = json!("p".repeat(1100));
    }
    (200, String::new(), out)
}

fn status_of(code: &str) -> u16 {
    match code {
        "ENTRY_KEY_MISSING" | "ENTRY_KEY_WRONG" | "TOKEN_MISSING" | "TOKEN_REFUSED" => 401,
        "TOKEN_WRONG_FIRM" => 403,
        "POST_UNCLAIMED" | "RECEIPT_EXISTS" => 409,
        "STORE_FULL" => 507,
        _ => 404,
    }
}

fn stand(state: Arc<Mutex<Stand>>) -> String {
    serve(move |path, h, b| {
        let route = path.trim_start_matches("/sdk/v1/").to_string();
        let mut s = state.lock().unwrap();
        s.seen.push((route.clone(), h.clone(), b.clone()));
        if route == "prove" {
            return prove(&s, b);
        }
        let refuse = |c: &str| (status_of(c), String::new(), json!({"error": c, "message": c.to_lowercase()}));
        match h.get("x-dieidos-entry-key") {
            None => return refuse("ENTRY_KEY_MISSING"),
            Some(k) if k != KEY => return refuse("ENTRY_KEY_WRONG"),
            _ => {}
        }
        if let Some(c) = s.refuse.clone() {
            return refuse(&c);
        }
        if !["health", "token/get", "token/delete"].contains(&route.as_str()) {
            if s.unclaimed {
                return refuse("POST_UNCLAIMED");
            }
            match h.get("authorization").map(|a| a.trim_start_matches("Bearer ")) {
                None | Some("") => return refuse("TOKEN_MISSING"),
                Some(t) if t != "person-token" => return refuse("TOKEN_REFUSED"),
                _ => {}
            }
        }
        let name = b["name"].as_str().unwrap_or_default().to_string();
        let id = b["id"].as_str().unwrap_or_default().to_string();
        let out = match route.as_str() {
            "health" => json!({"post": "dieidos", "entry_version": 2, "firm": if s.unclaimed { Value::Null } else { json!(FIRM) }, "limits": {}}),
            "store/put" => {
                let replaced = s.items.insert(format!("store:{name}"), b["sealed"].clone()).is_some();
                json!({"name": name, "size": 14, "digest": "d", "replaced": replaced})
            }
            "store/get" => match s.items.get(&format!("store:{name}")) {
                Some(v) => json!({"name": name, "sealed": v, "size": 14, "digest": "d", "stored_at": "t"}),
                None => return refuse("STORE_UNKNOWN"),
            },
            "store/list" => json!({"stores": s.items.keys().filter_map(|k| k.strip_prefix("store:")).map(|n| json!({"name": n, "size": 14, "stored_at": "t"})).collect::<Vec<_>>()}),
            "store/delete" => json!({"name": name, "deleted": s.items.remove(&format!("store:{name}")).is_some()}),
            "lexicon/put" => {
                s.items.insert("lexicon".into(), b["lexicon"].clone());
                json!({"size": 1, "digest": "d"})
            }
            "lexicon/get" => match s.items.get("lexicon") {
                Some(v) => json!({"lexicon": v, "stored_at": "t"}),
                None => return refuse("LEXICON_ABSENT"),
            },
            "token/put" => {
                s.items.insert("token".into(), json!({"access_token": b["access_token"], "refresh_token": b["refresh_token"], "expires_at": 4102444800u64, "sub": "a"}));
                json!({"kept": true, "expires_at": 4102444800u64})
            }
            "token/get" => match s.items.get("token") {
                Some(v) => v.clone(),
                None => return refuse("TOKEN_ABSENT"),
            },
            "token/delete" => json!({"deleted": s.items.remove("token").is_some()}),
            "receipts/put" => {
                if s.items.contains_key(&format!("receipt:{id}")) {
                    return refuse("RECEIPT_EXISTS");
                }
                s.items.insert(format!("receipt:{id}"), b["receipt"].clone());
                json!({"id": id, "size": 1, "digest": "d"})
            }
            "receipts/get" => match s.items.get(&format!("receipt:{id}")) {
                Some(v) => json!({"id": id, "receipt": v, "stored_at": "t"}),
                None => return refuse("RECEIPT_UNKNOWN"),
            },
            "receipts/list" => json!({"receipts": s.items.keys().filter_map(|k| k.strip_prefix("receipt:")).map(|n| json!({"id": n, "size": 1, "stored_at": "t"})).collect::<Vec<_>>()}),
            _ => return refuse("ROUTE_UNKNOWN"),
        };
        (200, String::new(), out)
    })
}

fn desktop(entry: Value, key: Option<&str>) -> PathBuf {
    desktop_v(entry, key, 2)
}

fn desktop_v(entry: Value, key: Option<&str>, version: u64) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rl-post-{}-{}", std::process::id(), rand_suffix()));
    std::fs::create_dir_all(&dir).unwrap();
    let key_file = dir.join("sdk-entry.key");
    if let Some(k) = key {
        std::fs::write(&key_file, format!("{k}\n")).unwrap();
    }
    let mut entry = entry;
    if entry.get("url").is_some() {
        entry["key_file"] = json!(key_file.to_string_lossy());
    }
    let file = dir.join("desktop.json");
    std::fs::write(&file, json!({"version": version, "post": "dieidos", "entry": entry}).to_string()).unwrap();
    file
}

/// A folder of its own for each configuration: the tests run in parallel, and the clock alone may repeat itself.
fn rand_suffix() -> String {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    format!("{}-{n}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())
}

#[test]
fn without_a_post_d492_holds_and_each_absence_says_why() {
    // never a real post of this computer: `Client::resume` without a post looks for the shared configuration
    std::env::set_var(risen_learning::post::CONFIG_ENV, std::env::temp_dir().join("risen-learning-tests-no-post").join("desktop.json"));
    let d = door(Arc::new(Mutex::new(Door::default())));
    let p = stand(Arc::new(Mutex::new(Stand::default())));
    let absent = std::env::temp_dir().join("rl-absent").join("desktop.json");
    let rl = Client::new(Some("person-token".into()), Some(&d)).context("personal").post_config(&absent)
        .held_lanes(common::stand_in_held("post-absent"));
    let got = rl.store().seal("mon-store", json!([[1]]), json!([1]), 0.3).unwrap();
    assert!(got["aimer"] == sealed() && got.get("post").is_none(), "no post: the sealed bytes come back to the client");
    assert_eq!(rl.post_absent().as_deref(), Some("NO_CONFIG"));
    assert_eq!(rl.store().list().unwrap_err().code, "POST_ABSENT", "no post: the stores kept at a post are refused by name");
    assert_eq!(rl.lexicon().unwrap(), None);
    assert_eq!(rl.keep_lexicon(json!({"4": "mesurer"})).unwrap(), None, "no post: the lexicon is not kept here");
    assert_eq!(rl.lane("me", "task").transmit().unwrap()["state"], "served");
    assert_eq!(rl.receipts().unwrap_err().code, "POST_ABSENT");
    assert!(!rl.logout().unwrap(), "no post: logout forgets the tokens in memory");
    assert_eq!(Client::resume(Some(&d), Post::find(Some(&absent)).ok()).err().map(|e| e.code).as_deref(), Some("POST_ABSENT"));

    for (entry, key, reason) in [
        (json!({"state": "closed", "reason": "SDK_OWNER_UNKNOWN"}), Some(KEY), "SDK_OWNER_UNKNOWN"),
        (json!({"state": "open", "url": "http://192.0.2.1:50052/sdk/v1/"}), Some(KEY), "ENTRY_NOT_LOOPBACK"),
        (json!({"state": "open", "url": format!("{p}/sdk/v1/")}), None, "KEY_UNREADABLE"),
        (json!({"state": "open", "url": "http://127.0.0.1:9/sdk/v1/"}), Some(KEY), "POST_UNREACHABLE"),
        (json!({"state": "open", "url": format!("{p}/sdk/v1/")}), Some("x"), "ENTRY_UNPROVEN"), // it cannot prove it
    ] {
        let rl = Client::new(Some("person-token".into()), Some(&d)).post_config(desktop(entry, key));
        let got = rl.store().seal("mon-store", json!([[1]]), json!([1]), 0.3).unwrap();
        assert_eq!(rl.post_absent().as_deref(), Some(reason));
        assert!(got["aimer"] == sealed() && got.get("post").is_none(), "{reason}");
    }
    let rl = Client::new(Some("person-token".into()), Some(&d)).no_post();
    assert_eq!(rl.post_absent().as_deref(), Some("NOT_USED"));
}

#[test]
fn a_post_keeps_the_store_the_lexicon_the_token_and_the_receipts() {
    let dstate = Arc::new(Mutex::new(Door::default()));
    let d = door(dstate.clone());
    let s = Arc::new(Mutex::new(Stand::default()));
    let p = stand(s.clone());
    let open = desktop(json!({"state": "open", "url": format!("{p}/sdk/v1/")}), Some(KEY));

    s.lock().unwrap().unclaimed = true;
    let rl = Client::new(Some("person-token".into()), Some(&d)).post_config(&open);
    assert_eq!(rl.post_absent().as_deref(), Some("POST_UNCLAIMED"), "a post not yet claimed: as no post");
    s.lock().unwrap().unclaimed = false;

    let rl = Client::new(Some("person-token".into()), Some(&d)).context("personal").post_config(&open)
        .held_lanes(common::stand_in_held("post-open"));
    let got = rl.store().seal("mon-store", json!([[1]]), json!([1]), 0.3).unwrap();
    {
        let st = s.lock().unwrap();
        let (route, h, b) = st.seen.last().unwrap();
        assert_eq!(route, "store/put");
        assert_eq!(b, &json!({"name": "mon-store", "sealed": sealed()}), "the sealed bytes go to the post, identical");
        assert_eq!(h.get("x-dieidos-entry-key").map(String::as_str), Some(KEY));
        assert_eq!(h.get("authorization").map(String::as_str), Some("Bearer person-token"));
        assert!(h.get("host").unwrap().starts_with("127.0.0.1:"));
    }
    assert_eq!(got["post"]["name"], "mon-store");
    rl.store().recall("mon-store").unwrap();
    let (last, wire) = {
        let d = dstate.lock().unwrap();
        (d.written.last().unwrap().clone(), d.wires.last().unwrap().clone())
    };
    assert!(last["type"] == "recall" && last.get("aimer").is_none(), "no bytes in the JSON");
    assert_eq!(wire, Some(vec![("HLAN".to_string(), sealed_bytes())]), "a recall presents the bytes the post keeps (store/get), one HLAN");
    assert_eq!(rl.store().list().unwrap()[0]["name"], "mon-store");
    assert_eq!(rl.store().get("mon-store").unwrap()["sealed"], sealed());
    assert!(rl.store().delete("mon-store").unwrap());
    assert_eq!(rl.store().recall("mon-store").unwrap_err().code, "STORE_UNKNOWN", "deleted: the post knows it no more");

    rl.keep_lexicon(json!({"4": "mesurer"})).unwrap();
    assert_eq!(rl.lexicon().unwrap(), Some(json!({"4": "mesurer"})));

    let t = rl.lane("me", "task").transmit().unwrap();
    let id = receipt_id(&t);
    assert_eq!(id, "r-86ce899ec0feea27f29b17b69ceaba87419720bfce4b8c7ffc7e073b7638efef", "the same id as the Python and TypeScript SDKs");
    assert_eq!(rl.receipt(&id).unwrap()["public"], "ab".repeat(32));
    rl.lane("me", "task").transmit().unwrap(); // RECEIPT_EXISTS: no error
    assert_eq!(rl.receipts().unwrap().as_array().unwrap().len(), 1);

    Post::find(Some(&open)).unwrap().call("token/put", &json!({"access_token": "person-token", "refresh_token": "refresh-1"}), Some("person-token")).unwrap();
    let back = Client::resume(Some(&d), Some(Post::find(Some(&open)).unwrap())).unwrap(); // not expired: discovery may fail
    assert_eq!(back.context_id(), Some("personal"));
    #[cfg(not(feature = "secure-store"))] // a sign-out empties the secure store too: never the real one from here
    {
        assert!(back.logout().unwrap(), "logout: token/delete at the post");
        assert!(!s.lock().unwrap().items.contains_key("token"));
        assert_eq!(Client::resume(Some(&d), Some(Post::find(Some(&open)).unwrap())).err().map(|e| e.code).as_deref(), Some("TOKEN_ABSENT"));
    }
}

#[test]
fn every_refusal_is_named_and_only_no_post_falls_back() {
    let d = door(Arc::new(Mutex::new(Door::default())));
    let s = Arc::new(Mutex::new(Stand::default()));
    let p = stand(s.clone());
    let open = desktop(json!({"state": "open", "url": format!("{p}/sdk/v1/")}), Some(KEY));
    for code in ["STORE_FULL", "TOKEN_WRONG_FIRM", "POST_UNCLAIMED"] {
        let rl = Client::new(Some("person-token".into()), Some(&d)).post_config(&open);
        assert_eq!(rl.post_absent(), None);
        s.lock().unwrap().refuse = Some(code.into());
        let e = rl.store().seal("mon-store", json!([[1]]), json!([1]), 0.3).unwrap_err();
        s.lock().unwrap().refuse = None;
        assert_eq!(e.code, code, "said by its name, never a fallback");
        assert_eq!(rl.post_absent(), None);
    }
    let rl = Client::new(Some("someone-else".into()), Some(&d)).post_config(&open);
    assert_eq!(rl.store().seal("x", json!([[1]]), json!([1]), 0.3).unwrap_err().code, "TOKEN_REFUSED");
    let rl = Client::new(Some("person-token".into()), Some(&d)).post_config(&open);
    assert_eq!(rl.post_absent(), None);
    s.lock().unwrap().refuse = Some("ENTRY_KEY_WRONG".into()); // the post restarted: its key changed
    let got = rl.store().seal("mon-store", json!([[1]]), json!([1]), 0.3).unwrap();
    s.lock().unwrap().refuse = None;
    assert_eq!(rl.post_absent().as_deref(), Some("ENTRY_KEY_WRONG"));
    assert_eq!(got["aimer"], sealed(), "the bytes stay with the client");
    assert_eq!(Post::new("http://example.com/sdk/v1/", KEY).err().as_deref(), Some("ENTRY_NOT_LOOPBACK"), "the key never leaves this computer");
}

/// Since `seen` was cleared: only `prove`, and it carried neither the key nor a token.
fn nothing_given(s: &Arc<Mutex<Stand>>) -> bool {
    s.lock().unwrap().seen.iter().all(|(r, h, _)| r == "prove" && !h.contains_key("x-dieidos-entry-key") && !h.contains_key("authorization"))
}

fn routes(s: &Arc<Mutex<Stand>>) -> Vec<String> {
    s.lock().unwrap().seen.iter().map(|(r, _, _)| r.clone()).collect()
}

#[test]
fn the_entry_proves_itself_before_it_gets_anything() {
    let d = door(Arc::new(Mutex::new(Door::default())));
    let s = Arc::new(Mutex::new(Stand::default()));
    let p = stand(s.clone());
    let opened = || desktop(json!({"state": "open", "url": format!("{p}/sdk/v1/")}), Some(KEY));

    for url in ["http://localhost:50052/sdk/v1/", "http://127.0.0.1/sdk/v1/", "https://127.0.0.1:50052/sdk/v1/",
                "http://u@127.0.0.1:50052/sdk/v1/", "http://127.0.0.2:50052/sdk/v1/"] {
        assert_eq!(Post::new(url, KEY).err().as_deref(), Some("ENTRY_NOT_LOOPBACK"), "{url}");
    }
    assert!(Post::new("http://[::1]:50052/sdk/v1/", KEY).is_ok(), "[::1] in digits, with a port");

    // a good proof: the post found proves first, a nonce of 32 bytes and nothing else
    s.lock().unwrap().seen.clear();
    let post = Post::find_proven(Some(&opened())).unwrap();
    {
        let st = s.lock().unwrap();
        let (route, h, b) = &st.seen[0];
        assert_eq!(route, "prove");
        assert_eq!(b["nonce"].as_str().unwrap().len(), 64);
        assert_eq!(b.as_object().unwrap().len(), 1);
        assert!(!h.contains_key("x-dieidos-entry-key") && !h.contains_key("authorization"));
    }
    assert!(post.proven_at().is_some());

    for how in ["wrong", "404", "v1", "short", "upper", "long", "307", "array"] {
        let rl = Client::new(Some("person-token".into()), Some(&d)).post_config(opened());
        {
            let mut st = s.lock().unwrap();
            st.prove_as = Some(how.into());
            st.seen.clear();
        }
        let got = rl.store().seal("mon-store", json!([[1]]), json!([1]), 0.3).unwrap();
        s.lock().unwrap().prove_as = None;
        assert_eq!(rl.post_absent().as_deref(), Some("ENTRY_UNPROVEN"), "a proof {how}");
        assert!(got["aimer"] == sealed() && nothing_given(&s), "a proof {how}: neither key nor token given");
    }
    s.lock().unwrap().seen.clear();
    let rl = Client::new(Some("person-token".into()), Some(&d))
        .post_config(desktop_v(json!({"state": "open", "url": format!("{p}/sdk/v1/")}), Some(KEY), 1));
    rl.store().seal("mon-store", json!([[1]]), json!([1]), 0.3).unwrap();
    assert_eq!(rl.post_absent().as_deref(), Some("ENTRY_UNPROVEN"), "desktop.json version 1");
    assert!(s.lock().unwrap().seen.is_empty(), "without a request");

    // c. the proof older than 30 seconds is renewed before a call (the clock injected)
    let now = Arc::new(Mutex::new(std::time::Duration::from_secs(1000)));
    let clock = now.clone();
    let post = Post::find(Some(&opened())).unwrap().with_clock(move || *clock.lock().unwrap());
    post.prove().unwrap();
    s.lock().unwrap().seen.clear();
    post.call("health", &json!({}), None).unwrap();
    assert_eq!(routes(&s), ["health"], "a proof of 30 seconds serves");
    *now.lock().unwrap() += std::time::Duration::from_secs(31);
    s.lock().unwrap().seen.clear();
    post.call("health", &json!({}), None).unwrap();
    assert_eq!(routes(&s), ["prove", "health"], "past it, the entry proves again before the call");
    *now.lock().unwrap() += std::time::Duration::from_secs(31);
    {
        let mut st = s.lock().unwrap();
        st.held_key = Some("y".repeat(64)); // another process stands where the post was
        st.seen.clear();
    }
    let stale = post.call("health", &json!({}), None).unwrap();
    s.lock().unwrap().held_key = None;
    assert_eq!(stale, risen_learning::post::Outcome::Absent("ENTRY_UNPROVEN".into()));
    assert!(nothing_given(&s), "a stale proof that no longer holds: the call not sent");

    // b. desktop.json changed between two calls: read again whole; closed is no post, without a request
    let path = opened();
    let rl = Client::new(Some("person-token".into()), Some(&d)).post_config(&path);
    rl.store().seal("mon-store", json!([[1]]), json!([1]), 0.3).unwrap();
    std::fs::write(&path, json!({"version": 2, "post": "dieidos", "entry": {"state": "closed", "reason": "POST_STOPPED"}}).to_string()).unwrap();
    s.lock().unwrap().seen.clear();
    let got = rl.store().seal("mon-store", json!([[1]]), json!([1]), 0.3).unwrap();
    assert_eq!(rl.post_absent().as_deref(), Some("POST_STOPPED"));
    assert!(s.lock().unwrap().seen.is_empty() && got["aimer"] == sealed(), "closed between two calls: without any request");

    // the entry replaced by a false one: another url, another key file, a post that does not hold its key
    let path = opened();
    let rl = Client::new(Some("person-token".into()), Some(&d)).post_config(&path);
    rl.store().seal("mon-store", json!([[1]]), json!([1]), 0.3).unwrap();
    let false_url = stand(s.clone());
    let false_key = path.parent().unwrap().join("false.key");
    std::fs::write(&false_key, "z".repeat(64)).unwrap();
    std::fs::write(&path, json!({"version": 2, "post": "dieidos", "entry": {"state": "open", "url": format!("{false_url}/sdk/v1/"),
        "key_file": false_key.to_string_lossy()}}).to_string()).unwrap();
    s.lock().unwrap().seen.clear();
    let got = rl.store().seal("mon-store", json!([[1]]), json!([1]), 0.3).unwrap();
    assert_eq!(rl.post_absent().as_deref(), Some("ENTRY_UNPROVEN"), "the entry replaced by a false one");
    assert!(nothing_given(&s) && got["aimer"] == sealed());

    // d. after a transport error, the entry proves again before trying again: a post gone gives nothing twice
    let gone = TcpListener::bind("127.0.0.1:0").unwrap();
    let gone_url = format!("http://{}/sdk/v1/", gone.local_addr().unwrap());
    let post = Post::new(&gone_url, KEY).unwrap();
    drop(gone);
    assert_eq!(post.call("health", &json!({}), None).unwrap(), risen_learning::post::Outcome::Absent("POST_UNREACHABLE".into()));
}

#[test]
fn a_firm_board_takes_no_contribution_from_the_sdk() {
    let d = door(Arc::new(Mutex::new(Door { firm_board: true, ..Door::default() })));
    let rl = Client::new(Some("firm-token".into()), Some(&d)).session("tableau-equipe").no_post();
    assert_eq!(rl.fact("ci", "failed", serde_json::Map::new()).unwrap_err().code, "CONTRIBUTION_THROUGH_DECIDE");
    assert_eq!(rl.store().seal("x", json!([[1]]), json!([1]), 0.3).unwrap_err().code, "CONTRIBUTION_THROUGH_DECIDE");
    assert_eq!(rl.lane("me", "task").transmit().unwrap()["state"], "served", "the reading still runs there");
}

/// The owner's rule: what the SDK needs stays with the person. A school's `.aimer` is kept on the person's disk,
/// never at the post nor at the core: the post has no school route, refuses any route it does not list, and a school's
/// gestures send it nothing (the token aside), their bytes never in a body.
#[test]
fn a_school_stays_on_the_person_s_disk_never_at_the_post() {
    use risen_learning::post::ROUTES;
    use risen_learning::{Ask, Moment, School};
    // (a) no school route
    assert!(ROUTES.iter().all(|(r, _)| !r.contains("school")), "{ROUTES:?}");
    // (b) a route not listed is refused, before anything reaches the post
    let s = Arc::new(Mutex::new(Stand::default()));
    let p = stand(s.clone());
    let open = desktop(json!({"state": "open", "url": format!("{p}/sdk/v1/")}), Some(KEY));
    let e = Post::find(Some(&open)).unwrap().call("school/put", &json!({"aimer": "U1NUMw=="}), Some("person-token")).unwrap_err();
    assert_eq!(e.code, "ROUTE_UNKNOWN");
    assert!(s.lock().unwrap().seen.iter().all(|(r, _, _)| !r.contains("school")), "nothing reached the post");
    // (c) a school declared, then Deliberate and Decide, with a post here that records its calls
    let state = |n: u64| [b"DSS4\x01".as_slice(), &n.to_be_bytes(), &[7u8; 40]].concat();
    common::lesson_key::use_test_key();
    let lesson = common::lesson_key::lesson(1);
    let answers = Mutex::new(vec![
        (json!({"codes": {"trail": "silence"}, "acts": 0, "fingerprint": "p"}), Some(common::container(&[("SST4", &state(1)), ("SLE4", &lesson)]))),
        (json!({"advice": [5], "audit_failed": false, "deadline": false}), None),
        (json!({"codes": {"trail": "silence"}, "acts": 0, "fingerprint": "p"}), Some(common::container(&[("SST4", &state(0))]))),
    ]);
    let (url, _) = common::held_door(move |_| answers.lock().unwrap().pop().unwrap());
    let dir = std::env::temp_dir().join(format!("rl-held-test-{}-post-school", std::process::id()));
    let rl = Client::new(Some("person-token".into()), Some(&url)).post_config(&open).held_lanes(common::stand_in_held("post-school"));
    assert_eq!(rl.post_absent(), None, "a post is here");
    s.lock().unwrap().seen.clear();
    let school = rl.trail("school").unwrap();
    school.write_school(&School { axes: vec!["a".into()], actions: vec![2, 5], ..Default::default() }).unwrap();
    school.deliberate_moments(&[Ask { seat: 0, traits: vec![0.5], allowed: vec![2, 5], ..Default::default() }]).unwrap();
    let day = [Moment { seat: 0, traits: vec![0.5], action: 5, allowed: vec![2, 5], reward: 1.0, origin: "lived".into(), ..Default::default() }];
    school.write_day(&day).unwrap();
    let seen = s.lock().unwrap().seen.clone();
    assert!(seen.iter().all(|(r, _, _)| ["prove", "health"].contains(&r.as_str()) || r.starts_with("token/")),
            "no call to the post but the token's: {:?}", seen.iter().map(|(r, _, _)| r).collect::<Vec<_>>());
    for (_, _, b) in &seen {
        let body = b.to_string();
        assert!(!["SST4", "SLE4", "DSS4", "DSL4", "U1NUNA", "U0xFNA"].iter().any(|k| body.contains(k)), "a school byte in {body}");
    }
    let lanes: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "lane")).collect();
    assert_eq!(lanes.len(), 1, "the school's file stays on the person's disk");
    let _ = std::fs::remove_dir_all(&dir);
}
