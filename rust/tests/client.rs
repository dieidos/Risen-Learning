//! The Rust client against a stand-in for the door (loopback, no network), built on its contract
//! (the hosted door's contract): Read & Write, the two tools, keep the production signatures —
//! `write(session_id, author, content: str, space)`, `read(session_id)` — a request is written as JSON
//! in `content` and its answer read back in the session's entries under `reply_to`. No engine tool, no
//! pillar, no `path`, no argument added.

mod common;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use risen_learning::{Client, DEFAULT_ENDPOINT, TOOLS};
use serde_json::{json, Value};

/// A store's sealed bytes, as the stand-in door seals them: an `.aimer`, opaque after its magic.
const STORE_SEALED: &[u8] = b"AIMR\x03 a sealed store";

/// The door's declarations, which it keeps.
fn declared(tool: &str) -> &'static [&'static str] {
    match tool {
        "blackboard.write" => &["session_id", "author", "content", "space", "aimer"], // `aimer`: held-wire/1
        "blackboard.read" => &["session_id"],
        _ => &[],
    }
}

fn run(r: &Value, session: &Value) -> Value {
    let words = json!({"codes": {"results": "sure"}, "acts": 5, "fingerprint": "p"});
    match r["type"].as_str().unwrap() {
        "read" if r.get("drop").is_some() => json!({"codes": {"results": "sure"}, "after": {"results": "to_see"}, "emerged": [],
            "acts": 5, "fingerprint": "p"}),
        // § 10 D4–D5: a string source (the sas), a list, no reason
        "read" => json!({"codes": {"results": "sure"}, "acts": 5, "fingerprint": "p", "because": {
            "results": {"filled": 0, "followed": 2, "source": "refused_p"}, "means": {"source": ["nothing_elected"]}, "goals": null}}),
        "seal" => words,
        "store" => json!({"sealed": session}),
        "erase" => json!({"erased": 1}),
        "recall" => json!({"recalled": session}),
        "confront" => json!({"state": "same"}),
        "transmit" if r["token"] == "nobody" => json!({"error": "no such path"}),
        _ => json!({"state": "served", "receipt": {"version": 5}, "public": "ab".repeat(32)}),
    }
}

/// A one-thread door: 401 without a key, initialize, then each `tools/call`, recorded.
fn door() -> (String, Arc<Mutex<Vec<Value>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let calls = Arc::new(Mutex::new(Vec::new()));
    let rec = calls.clone();
    std::thread::spawn(move || {
        let (mut too_fast, mut seq) = (1, 0u64);
        let mut boxes: HashMap<String, Vec<Value>> = HashMap::new();
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let (mut len, mut auth) = (0usize, String::new());
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                let lower = line.to_ascii_lowercase();
                if let Some(v) = lower.strip_prefix("content-length:") { len = v.trim().parse().unwrap(); }
                if lower.starts_with("authorization:") { auth = line[14..].trim().to_string(); }
                if line == "\r\n" || line.is_empty() { break; }
            }
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            let m: Value = serde_json::from_slice(&body).unwrap();
            let (status, extra, answer) = if auth.is_empty() {
                ("401 Unauthorized", "", Value::Null)
            } else if m["method"] == "initialize" {
                ("200 OK", "mcp-session-id: s1\r\n", json!({"jsonrpc": "2.0", "id": m["id"], "result": {}}))
            } else if m.get("id").is_none() {
                ("202 Accepted", "", Value::Null)
            } else {
                let (name, args) = (m["params"]["name"].as_str().unwrap().to_string(), m["params"]["arguments"].clone());
                rec.lock().unwrap().push(json!({"name": name, "args": args, "auth": auth}));
                let text = |v: Value| json!([{"type": "text", "text": v.to_string()}]);
                let refuse = |code: &str| json!({"isError": true, "content": text(json!({"code": code, "error": "refused"}))});
                let sid = args["session_id"].as_str().unwrap().to_string();
                let result = if sid == "jamais-rattachee" {
                    json!({"isError": true, "content": [{"type": "text", "text": "SESSION_NOT_ATTACHED: rattachez ce tableau dans Claude d'abord"}]})
                } else if name == "blackboard.read" {
                    let b = boxes.get(&sid).cloned().unwrap_or_default();
                    json!({"content": text(json!({"entries": b, "count": b.len()}))})
                } else {
                    let req: Value = serde_json::from_str(args["content"].as_str().unwrap()).unwrap();
                    if req["type"] == "seal" && req["verb_id"] == 99 {
                        refuse("TOKENS_EXHAUSTED")
                    } else if req["type"] == "store" && !req["porrection_rate"].is_number() {
                        // a store without its rate
                        refuse("OFFER_REFUSED")
                    } else if req["token"] == "avatar-lea" {
                        json!({"content": text(json!({"ok": true, "answer": {"refused": "LANE_NOT_YOURS"}}))})
                    } else if req["type"] == "store" || req["type"] == "recall" {
                        // held-wire/1: a store is answered in write's own result, its sealed bytes as the resource item
                        let a = run(&req, &args["session_id"]);
                        let mut content = text(json!({"ok": true, "answer": a}));
                        if req["type"] == "store" {
                            use base64::Engine as _;
                            let blob = base64::engine::general_purpose::STANDARD.encode(common::container(&[("HLAN", STORE_SEALED)]));
                            content.as_array_mut().unwrap().push(json!({"type": "resource", "resource": {"uri": "aimer:held",
                                "mimeType": "application/vnd.dieidos.aimer", "blob": blob}}));
                        }
                        json!({"content": content})
                    } else if req["token"] == "cabinet" {
                        // the cabinet's door (mcp.dieidos.io): the answer in write's own result, nothing posted
                        let mut a = run(&req, &args["session_id"]);
                        a["type"] = json!("answer");
                        json!({"content": text(json!({"ok": true, "answer": a}))})
                    } else if req["type"] == "read" && too_fast > 0 {
                        too_fast -= 1;
                        refuse("TOO_FAST")
                    } else {
                        seq += 1;
                        let mut a = run(&req, &args["session_id"]);
                        a["type"] = json!("answer");
                        a["reply_to"] = json!(seq);
                        let b = boxes.entry(sid).or_default();
                        b.push(json!({"seq": seq, "author": args["author"], "content": req}));
                        b.push(json!({"seq": seq, "author": "trust", "content": a}));
                        let units = if req.get("drop").is_some() { 4 } else { 1 };
                        let price = if req["type"] == "erase" { 0 } else if units == 4 { 5 } else { 2 };
                        json!({"content": text(json!({"ok": true, "ack": {"seq": seq}})),
                               "_meta": {"risen-learning/price": price, "risen-learning/tokens_remaining": 500 - seq,
                                         "risen-learning/usage": {"text_in": 120, "text_out": 80, "engine_calls": 1, "engine_units": units}}})
                    }
                };
                ("200 OK", "", json!({"jsonrpc": "2.0", "id": m["id"], "result": result}))
            };
            let out = if answer.is_null() { String::new() } else { answer.to_string() };
            write!(s, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\n{extra}content-length: {}\r\nconnection: close\r\n\r\n{out}", out.len()).unwrap();
        }
    });
    (url, calls)
}

#[test]
fn the_client_speaks_the_two_tools_with_their_production_signatures() {
    // never a real post of this computer: the shared configuration this suite sees is absent
    std::env::set_var(risen_learning::post::CONFIG_ENV, std::env::temp_dir().join("risen-learning-tests-no-post").join("desktop.json"));
    assert_eq!(DEFAULT_ENDPOINT, "https://ai.dieidos.io");
    assert_eq!(TOOLS, ["blackboard.write", "blackboard.read"]);
    let (url, calls) = door();
    let writes = || calls.lock().unwrap().iter().filter(|c| c["name"] == "blackboard.write").cloned().collect::<Vec<_>>();
    let last_write = || serde_json::from_str::<Value>(writes().last().unwrap()["args"]["content"].as_str().unwrap()).unwrap();
    let rl = Client::new(Some("k-test".into()), Some(&url)).session("aurore").author("site");

    assert_eq!(rl.call("use_presence", json!({})).unwrap_err().code, "UNKNOWN_TOOL");
    assert!(calls.lock().unwrap().is_empty(), "refused before the wire");
    assert_eq!(rl.read(Some("jamais-rattachee")).unwrap_err().code, "SESSION_NOT_ATTACHED", "a refusal named in its text");

    let lane = rl.lane("ines", "relance");
    let s = lane.seal(4, 1, None).unwrap();
    assert_eq!(s["codes"]["results"], "sure");
    assert!(s.get("reply_to").is_none() && s.get("type").is_none(), "the answer comes bare");
    let w = writes().last().unwrap()["args"].clone();
    assert!(w["content"].is_string() && w["author"] == "site" && w["space"] == "public" && w["session_id"] == "aurore");
    assert_eq!(calls.lock().unwrap().last().unwrap()["args"], json!({"session_id": "aurore"}), "the answer is read back");
    assert_eq!(calls.lock().unwrap().last().unwrap()["auth"], "Bearer k-test");
    assert_eq!((rl.last_price.get(), rl.tokens_remaining.get()), (Some(2), Some(499)));
    assert_eq!(rl.last_usage.borrow().as_ref().unwrap()["engine_calls"], 1, "a path's request is metered");
    assert_eq!(lane.read().unwrap()["codes"]["results"], "sure", "TOO_FAST retried");
    let rb = lane.read().unwrap();
    assert_eq!(risen_learning::sources(&rb, "results"), ["refused_p"], "one string (the sas) reads as a one-element list");
    assert_eq!(rb["because"]["results"]["followed"], 2);
    assert_eq!(risen_learning::sources(&rb, "means"), ["nothing_elected"], "a list stays a list");
    assert!(rb["because"]["goals"].is_null() && risen_learning::sources(&rb, "goals").is_empty());
    let wi = lane.what_if(&[4], &[(4, -1)], Some("hugo")).unwrap();
    assert_eq!(wi["after"]["results"].as_str(), Some("to_see"));
    assert!(last_write().get("conduct").is_none(), "no conduct asked");
    assert_eq!(last_write()["add"], json!([{"verb_id": 4, "outcome": -1}]));
    assert_eq!(rl.last_price.get(), Some(5), "a « what if » is priced as such");
    assert!(lane.transmit().unwrap()["public"].is_string());
    assert_eq!(lane.erase().unwrap(), 1);
    let reads = || calls.lock().unwrap().iter().filter(|c| c["name"] == "blackboard.read").count();
    let before = reads();
    let cab = rl.lane("cabinet", "13").read().unwrap();
    assert!(cab["codes"]["results"] == "sure" && cab.get("type").is_none(), "an answer in write's result is read there");
    assert_eq!(reads(), before, "nothing polled");
    assert_eq!(rl.lane("avatar-lea", "13").read().unwrap_err().code, "LANE_NOT_YOURS", "a refused lane, by its name");
    assert_eq!(rl.lane("nobody", "x").transmit().unwrap_err().code, "ENGINE");

    use base64::Engine as _;
    let b64 = base64::engine::general_purpose::STANDARD;
    let got = rl.store().seal("mon-store", json!([[1, 0]]), json!([1, 0]), 0.25).unwrap();
    assert_eq!(got["aimer"], b64.encode(STORE_SEALED), "the sealed bytes handed back as before, base64");
    assert_eq!(last_write()["porrection_rate"], 0.25, "the rate is always sent, never chosen");
    assert_eq!(rl.request(json!({"type": "store", "data": [[1]], "idea": [1]}), Some("mon-store")).unwrap_err().code, "OFFER_REFUSED");
    assert_eq!(writes().last().unwrap()["args"]["session_id"], "mon-store");
    assert!(last_write()["type"] == "store" && last_write().get("path").is_none(), "no path: the door files stores");
    assert_eq!(rl.store().recall_held("mon-store", &b64.encode(STORE_SEALED)).unwrap()["recalled"], "mon-store");
    assert!(last_write().get("aimer").is_none(), "no bytes in the JSON");
    let wire = |w: &Value| common::chunks(&b64.decode(w["args"]["aimer"].as_str().unwrap()).unwrap());
    assert_eq!(wire(writes().last().unwrap()), vec![("HLAN".to_string(), STORE_SEALED.to_vec())], "one HLAN");
    let n = writes().len();
    for bad in ["opaque-store", "QUlN", &b64.encode(b"not an aimer")] {
        assert_eq!(rl.store().recall_held("mon-store", bad).unwrap_err().code, "HELD_NOT_AIMER", "{bad}");
    }
    let over = b64.encode([b"AIMR".as_slice(), &vec![0u8; 3_000_000]].concat());
    assert_eq!(rl.store().recall_held("mon-store", &over).unwrap_err().code, "HELD_WIRE_TOO_LARGE");
    assert_eq!(writes().len(), n, "nothing sent");
    assert!(last_write().get("context").is_none(), "a store names no context the client has none of");
    assert_eq!(rl.read(Some("mon-store")).unwrap()["count"], 0, "a store is answered in write's result: nothing posted");
    let me = Client::new(Some("k-test".into()), Some(&url)).session("aurore").author("site").context("personal")
        .held_lanes(common::stand_in_held("client-store"));
    me.store().seal("mon-personal", json!([[1, 0]]), json!([1, 0]), 0.25).unwrap();
    assert!(last_write()["context"] == "personal" && last_write()["type"] == "store", "a personal store carries its context");
    me.store().recall_held("mon-personal", &b64.encode(STORE_SEALED)).unwrap();
    assert!(last_write()["context"] == "personal" && last_write().get("aimer").is_none(), "a personal recall presents the bytes");
    assert_eq!(wire(writes().last().unwrap()), vec![("HLAN".to_string(), STORE_SEALED.to_vec())]);

    assert_eq!(lane.seal(99, 1, None).unwrap_err().code, "TOKENS_EXHAUSTED");
    assert_eq!(Client::new(None, Some(&url)).read(None).unwrap_err().code, "UNAUTHORIZED");

    for c in calls.lock().unwrap().iter() {
        let name = c["name"].as_str().unwrap();
        assert!(c["args"]["session_id"].is_string(), "{c}");
        for k in c["args"].as_object().unwrap().keys() {
            assert!(declared(name).contains(&k.as_str()), "{name} does not declare `{k}`");
        }
    }
}

// ── waits (as python/test_waits.py): a call refused for speed is waited out and sent again; a refusal keeps its
// name; a personal client names its own paths. A scripted loopback door; the waits are recorded, not slept.

/// One scripted answer to a `tools/call`: an HTTP 429 (with its `Retry-After`, if any), or a tool result's text.
enum Said {
    TooMany(Option<&'static str>),
    Text(String, bool),
    /// `held-wire/1`: the answer's JSON, and its bytes in the result's resource item (a container, base64 once).
    Held(String, Vec<u8>),
}

/// A held answer: `{"ok": true, "answer": answer}`, its bytes in a container of these chunks.
fn held(answer: Value, chunks: &[(&str, &[u8])]) -> Said {
    Said::Held(json!({"ok": true, "answer": answer}).to_string(), common::container(chunks))
}

/// A tool call's container (`aimer`), read: its chunks, or None when the call carried none.
fn wire(call: &Value) -> Option<Vec<(String, Vec<u8>)>> {
    use base64::Engine as _;
    call["arguments"]["aimer"].as_str().map(|a| common::chunks(&base64::engine::general_purpose::STANDARD.decode(a).unwrap()))
}

fn scripted(mut answers: Vec<Said>) -> (String, Arc<Mutex<Vec<Value>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let sent = Arc::new(Mutex::new(Vec::new()));
    let rec = sent.clone();
    answers.reverse();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut len = 0usize;
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") { len = v.trim().parse().unwrap(); }
                if line == "\r\n" || line.is_empty() { break; }
            }
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            let m: Value = serde_json::from_slice(&body).unwrap();
            let (status, extra, out) = if m["method"] == "initialize" {
                ("200 OK", String::from("mcp-session-id: w\r\n"), json!({"jsonrpc": "2.0", "id": m["id"], "result": {}}).to_string())
            } else if m.get("id").is_none() {
                ("202 Accepted", String::new(), String::new())
            } else {
                rec.lock().unwrap().push(m["params"].clone());
                match answers.pop().expect("an answer scripted") {
                    Said::TooMany(after) => ("429 Too Many Requests", after.map_or(String::new(), |a| format!("retry-after: {a}\r\n")), String::new()),
                    Said::Text(t, error) => ("200 OK", String::new(), json!({"jsonrpc": "2.0", "id": m["id"],
                        "result": {"content": [{"type": "text", "text": t}], "isError": error}}).to_string()),
                    Said::Held(t, c) => {
                        use base64::Engine as _;
                        let blob = base64::engine::general_purpose::STANDARD.encode(c);
                        ("200 OK", String::new(), json!({"jsonrpc": "2.0", "id": m["id"], "result": {"content": [
                            {"type": "text", "text": t},
                            {"type": "resource", "resource": {"uri": "aimer:held", "mimeType": "application/vnd.dieidos.aimer", "blob": blob}}],
                            "isError": false}}).to_string())
                    }
                }
            };
            write!(s, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\n{extra}content-length: {}\r\nconnection: close\r\n\r\n{out}", out.len()).unwrap();
        }
    });
    (url, sent)
}

fn recorded(c: Client) -> (Client, Arc<Mutex<Vec<std::time::Duration>>>) {
    let slept = Arc::new(Mutex::new(Vec::new()));
    let rec = slept.clone();
    (c.waiting_with(move |d| rec.lock().unwrap().push(d)), slept)
}

fn secs(slept: &Arc<Mutex<Vec<std::time::Duration>>>) -> Vec<f64> {
    slept.lock().unwrap().iter().map(|d| d.as_secs_f64()).collect()
}

#[test]
fn http_429_waits_what_the_door_says_then_sends_again() {
    let (url, sent) = scripted(vec![Said::TooMany(Some("7")), Said::TooMany(None), Said::Text(json!({"ok": true, "ack": {"seq": 1}}).to_string(), false)]);
    let (c, slept) = recorded(Client::new(Some("k".into()), Some(&url)));
    assert_eq!(c.write(json!({"type": "read"}), None).unwrap()["ack"]["seq"], 1);
    assert_eq!(secs(&slept), [7.0, 2.0]);
    assert_eq!(sent.lock().unwrap().len(), 3);
}

#[test]
fn one_wait_is_never_longer_than_65_seconds() {
    let (url, _) = scripted(vec![Said::TooMany(Some("86400")), Said::Text(json!({"ok": true, "ack": {"seq": 1}}).to_string(), false)]);
    let (c, slept) = recorded(Client::new(Some("k".into()), Some(&url)));
    c.write(json!({"type": "read"}), None).unwrap();
    assert_eq!(secs(&slept), [65.0]);
}

#[test]
fn waits_are_bounded_and_the_refusal_is_named() {
    let (url, _) = scripted(vec![Said::TooMany(None), Said::TooMany(None), Said::TooMany(None)]);
    let (c, slept) = recorded(Client::new(Some("k".into()), Some(&url)).max_waits(2));
    let e = c.write(json!({"type": "read"}), None).unwrap_err();
    assert_eq!((e.code.as_str(), e.retry_after()), ("TOO_FAST", None));
    assert_eq!(secs(&slept), [1.0, 2.0]);
}

#[test]
fn the_gates_too_fast_waits_for_the_next_second() {
    let (url, _) = scripted(vec![Said::Text(json!({"code": "TOO_FAST", "error": "ten a second"}).to_string(), true),
                                 Said::Text(json!({"entries": [], "count": 0}).to_string(), false)]);
    let (c, slept) = recorded(Client::new(Some("k".into()), Some(&url)));
    assert_eq!(c.read(None).unwrap()["count"], 0);
    let s = secs(&slept);
    assert!(s.len() == 1 && s[0] > 0.02 && s[0] <= 1.02, "{s:?}");
}

#[test]
fn a_refusal_keeps_its_name() {
    for (said, code) in [("ACCESS_REFUSED", "ACCESS_REFUSED"), ("SESSION_NOT_ATTACHED: attach it first", "SESSION_NOT_ATTACHED"),
                         ("something went wrong", "REFUSED")] {
        let (url, _) = scripted(vec![Said::Text(said.into(), true)]);
        assert_eq!(Client::new(Some("k".into()), Some(&url)).read(None).unwrap_err().code, code, "{said}");
    }
}

#[test]
fn a_personal_client_names_its_own_paths() {
    // a personal path is held on this machine — a stand-in secure store and folder
    let answer = json!({"codes": {"results": "sure"}, "acts": 1, "fingerprint": "p", "tag": "ab"});
    let (url, sent) = scripted(vec![held(answer.clone(), &[("HLAN", b"A")]), held(answer, &[("HLAN", b"AB")])]);
    let c = Client::new(Some("k".into()), Some(&url)).context("personal").held_lanes(common::stand_in_held("client-personal"));
    let lane = c.lane("honest", "riemann");
    assert_eq!(lane.seal(6, 1, None).unwrap()["acts"], 1);
    let request: Value = serde_json::from_str(sent.lock().unwrap()[0]["arguments"]["content"].as_str().unwrap()).unwrap();
    assert_eq!(request, json!({"type": "seal", "token": "honest", "idea": "riemann", "verb_id": 6, "outcome": 1,
                               "held": true, "context": "personal"}), "held-wire/1: no byte field in the JSON");
    assert!(wire(&sent.lock().unwrap()[0]).is_none(), "an empty lane: no container");
    // the bytes kept from the answer's container go back in the next call's container, the seal in its JSON
    assert!(lane.seal(6, 1, None).unwrap().get("tag").is_none());
    let second = sent.lock().unwrap()[1].clone();
    assert_eq!(wire(&second), Some(vec![("HLAN".to_string(), b"A".to_vec())]));
    let request: Value = serde_json::from_str(second["arguments"]["content"].as_str().unwrap()).unwrap();
    assert!(request["tag"] == "ab" && request.get("aimer").is_none());
}

/// Decide & Deliberate are served by the dieidos plugin, in your AI tool: not in the public API (the
/// client has no `decide` nor `deliberate`; their absence is the compiler's), refused by their generic name before the
/// wire, and not asked at sign-in.
#[test]
fn read_and_write_alone_decide_and_deliberate_are_refused_before_the_wire() {
    assert!(!TOOLS.contains(&"blackboard.decide") && !TOOLS.contains(&"blackboard.deliberate"));
    let rl = Client::new(Some("k".into()), Some("http://127.0.0.1:1")); // never reached: the refusal comes first
    for tool in ["blackboard.decide", "blackboard.deliberate"] {
        assert_eq!(rl.call(tool, json!({"session_id": "aurore"})).unwrap_err().code, "UNKNOWN_TOOL", "{tool}");
    }
    assert_eq!(risen_learning::oauth::SCOPES, "blackboard.read blackboard.write");
}

#[test]
fn f8_a_personal_client_refuses_free_text_here_and_sends_nothing() {
    // zero retention review: the door would refuse it, but only once the text had travelled
    let (url, sent) = scripted(vec![]);
    let me = Client::new(Some("k".into()), Some(&url)).context("personal");
    assert_eq!(me.fact("ci", "failed", serde_json::Map::new()).unwrap_err().code, "CONTRIBUTION_THROUGH_DECIDE");
    for kind in ["ask_po", "answer"] {
        assert_eq!(me.write(json!({"type": kind, "text": "why?"}), None).unwrap_err().code, "CONTRIBUTION_THROUGH_DECIDE", "{kind}");
    }
    assert!(sent.lock().unwrap().is_empty(), "nothing left this machine");
}

/// The data scientists' door: a trail names itself, never a Verb, an Idea or a token; twelve parameters.
#[test]
fn a_trail_speaks_without_a_verb_or_an_idea() {
    let parameters: Vec<&str> = risen_learning::PARAMETERS.iter().flat_map(|(_, k)| k.iter().copied()).collect();
    assert_eq!((parameters.len(), risen_learning::PARAMETERS.len()), (12, 5));
    assert!(!parameters.iter().any(|k| ["verb_id", "idea", "action", "colour"].contains(k)));

    // a client with no context: a trail is personal all the same (S8), held here
    let words = json!({"codes": {"results": "sure"}, "acts": 1, "fingerprint": "p", "tag": "ab"});
    let (url, sent) = scripted(vec![held(words.clone(), &[("HLAN", b"A")]), held(words.clone(), &[]),
                                    Said::Text(json!({"ok": true, "answer": {"state": "served"}}).to_string(), false),
                                    held(words, &[("HLAN", b"AB")])]);
    let c = Client::new(Some("k".into()), Some(&url)).held_lanes(common::stand_in_held("client-trail-wire"));
    let trail = c.trail("isolating-prover").unwrap();
    trail.write(1, Some(1.0)).unwrap();
    trail.read_supposing(&[1, -1], &[0, 1]).unwrap();
    assert_eq!(trail.deliberate("f", Some(2)).unwrap(), "served");
    trail.decide_erratum(4, -1).unwrap();
    let asked: Vec<Value> = sent.lock().unwrap().iter()
        .map(|m| serde_json::from_str::<Value>(m["arguments"]["content"].as_str().unwrap()).unwrap())
        .map(|mut q| {
            assert_eq!(q["context"], "personal", "a trail's context is implicit: personal");
            let o = q.as_object_mut().unwrap();
            for k in ["held", "aimer", "tag", "context"] {
                o.remove(k);
            }
            q
        })
        .collect();
    assert_eq!(asked[0], json!({"type": "write", "trail": "isolating-prover", "outcome": 1, "confidence": 1.0}));
    assert_eq!(asked[1], json!({"type": "read", "trail": "isolating-prover", "drop": [0, 1], "add": [{"outcome": 1}, {"outcome": -1}]}));
    assert_eq!(asked[2], json!({"type": "deliberate", "trail": "isolating-prover", "fingerprint": "f", "acts": 2}));
    assert_eq!(asked[3], json!({"type": "decide", "trail": "isolating-prover", "erratum": {"rank": 4, "outcome": -1}}));
    let calls = sent.lock().unwrap().clone();
    assert!(wire(&calls[0]).is_none(), "a new trail: no container");
    for call in &calls[1..] {
        assert_eq!(wire(call), Some(vec![("HLAN".to_string(), b"A".to_vec())]), "the trail's bytes, one container");
    }

    assert_eq!(trail.write(2, None).unwrap_err().code, "INVALID_REQUEST");
    assert_eq!(trail.write(1, Some(1.5)).unwrap_err().code, "INVALID_REQUEST");
    assert_eq!(trail.read_supposing(&[3], &[]).unwrap_err().code, "INVALID_REQUEST");
    assert_eq!(c.trail("").err().unwrap().code, "INVALID_REQUEST");
    assert_eq!(sent.lock().unwrap().len(), 4, "a malformed gesture never reaches the door");
    assert_eq!(trail.forget().unwrap(), 1, "held and forgotten here, the client given no context");
}

#[test]
fn a_personal_trail_is_held_here_without_an_idea() {
    let answer = json!({"codes": {"results": "sure"}, "acts": 1, "fingerprint": "p", "tag": "ab"});
    let (url, sent) = scripted(vec![held(answer, &[("HLAN", b"A")])]);
    let c = Client::new(Some("k".into()), Some(&url)).context("personal").held_lanes(common::stand_in_held("client-trail"));
    let trail = c.trail("alice-trail").unwrap();
    assert_eq!(trail.write(1, None).unwrap()["acts"], 1);
    let request: Value = serde_json::from_str(sent.lock().unwrap()[0]["arguments"]["content"].as_str().unwrap()).unwrap();
    assert_eq!(request, json!({"type": "write", "trail": "alice-trail", "outcome": 1, "held": true, "context": "personal"}));
    assert_eq!(trail.forget().unwrap(), 1);
    assert_eq!(trail.forget().unwrap(), 0);
}

/// Question 19: the table is read here from the held bytes by the shared core; nothing is sent to read it.
#[test]
fn a_personal_trail_reads_its_table_here() {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../vectors/vectors-v1.json")).unwrap()).unwrap();
    let lane = &v["trust_lane"];
    let hex = lane["aimer_hex"].as_str().unwrap();
    let bytes: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
    let answer = json!({"codes": {"results": "sure"}, "acts": 1, "fingerprint": "p", "tag": "ab"});
    let said = || held(answer.clone(), &[("HLAN", &bytes)]);
    let (url, sent) = scripted(vec![said(), said(), said(), said()]);
    let c = Client::new(Some("k".into()), Some(&url)).context("personal").held_lanes(common::stand_in_held("client-trail-table"));
    let trail = c.trail("bob-trail").unwrap();
    assert!(trail.read().unwrap().records().unwrap().is_empty(), "a trail not held yet has no acts");
    trail.write(1, None).unwrap();
    let reading = trail.read().unwrap();
    assert_eq!(sent.lock().unwrap().len(), 3, "the table adds no request: read, seal, read");
    assert!(reading.to_csv().unwrap().starts_with("# trail-table/1\r\nrank,outcome,confidence,rectifies\r\n"));
    let table = json!(reading.records().unwrap());
    let rows = lane["trace_rows"].as_array().unwrap();
    assert_eq!(table.as_array().unwrap().len(), rows.len());
    for (i, t) in table.as_array().unwrap().iter().enumerate() {
        assert_eq!(t["rank"], i);
        assert_eq!(t["outcome"].as_f64(), rows[i][3].as_f64());
    }
    trail.forget().unwrap();
    let (url, _) = scripted(vec![said()]);
    let bare = Client::new(Some("k".into()), Some(&url)).held_lanes(common::stand_in_held("client-trail-bare"));
    let csv = bare.trail("t").unwrap().read().unwrap().to_csv().unwrap();
    assert!(csv.starts_with("# trail-table/1"), "a trail is personal without a context: its table read here");
}

/// A school on the data scientists' door (EDUCATRICE-COEUR-DU-SDK § 8.7): opened by a declaration, taught by a day,
/// asked for advice, in its parameters only; its block kept beside the trail's file.
#[test]
fn a_school_opens_learns_and_advises_its_block_going_with_every_later_gesture() {
    use risen_learning::{Ask, Moment};
    let words = json!({"codes": {"trail": "silence"}, "acts": 0, "fingerprint": "p"});
    let declared = held(words.clone(), &[("SST4", &school_block(0))]);
    let taught = |n: u64| held(words.clone(), &[("SST4", &school_block(n)), ("SLE4", &lesson_chunk(n))]);
    let advice = json!({"ok": true, "answer": {"advice": [9, "silence"], "audit_failed": false, "deadline": false}});
    let (url, sent) = scripted(vec![declared, taught(1), Said::Text(advice.to_string(), false), taught(0)]);
    let c = Client::new(Some("k".into()), Some(&url)).held_lanes(common::stand_in_held("client-school"));
    let school = c.trail("my-school").unwrap();
    let words = school.write_school(&food_school()).unwrap();
    assert_eq!(words["acts"], 0);
    assert!(words.get("school").is_none(), "the block is kept, not handed back");
    let day: Vec<Moment> = (0..4)
        .map(|i| Moment { seat: i % 2, traits: vec![0.5, -1.0, 1.0], action: 5, allowed: vec![2, 5, 9], reward: 1.0, origin: "lived".into(), ..Default::default() })
        .collect();
    school.write_day(&day).unwrap();
    let a = school.deliberate_moments(&[ask(0, vec![0.5, 0.5, 1.0], vec![2, 5, 9]), Ask { seat: 1, traits: vec![0.0, 1.0, 1.0], allowed: vec![5, 9], ..Default::default() }]).unwrap();
    assert_eq!(a.advice, vec![Some(9), None]);
    assert!(!a.audit_failed && !a.deadline);

    let calls = sent.lock().unwrap().clone();
    let asked: Vec<Value> = calls.iter()
        .map(|m| serde_json::from_str::<Value>(m["arguments"]["content"].as_str().unwrap()).unwrap())
        .collect();
    assert_eq!(asked[0]["receipt"], json!([["food", "near", "ground"], [2, 5, 9], 2, "own", "known"]), "a School, on today's wire");
    assert_eq!(asked[1]["receipt"][0], json!([0, [0.5, -1.0, 1.0], 5, [2, 5, 9], 1.0, "lived"]), "a Moment, on today's wire");
    assert!(asked.iter().all(|a| a.get("school").is_none() && a.get("aimer").is_none()), "no byte field in the JSON");
    assert!(wire(&calls[0]).is_none(), "a declaration: no container");
    assert_eq!(wire(&calls[1]), Some(vec![("SST4".to_string(), school_block(0))]));
    assert!(asked[1].get("school_tag").is_none());
    assert_eq!(asked[1]["receipt"].as_array().map(Vec::len), Some(4));
    assert_eq!(wire(&calls[2]), Some(vec![("SST4".to_string(), school_block(1))]), "Deliberate: the state alone, no lesson");
    assert_eq!(asked[2]["fingerprint"][1], json!([1, [0.0, 1.0, 1.0], [5, 9]]));
    assert!(asked[2].get("acts").is_none());
    // an older block is never kept over a newer one
    assert_eq!(school.write_day(&day).unwrap_err().code, "SCHOOL_BLOCK_RECOILED");
}

/// § 8.9, one block (question 13: no traversal): advice carries the kept school block and nothing else.
#[test]
fn advice_carries_the_school_block_alone() {
    use risen_learning::Moment;
    let words = json!({"codes": {"trail": "silence"}, "acts": 0, "fingerprint": "p"});
    let advice = json!({"ok": true, "answer": {"advice": [5], "audit_failed": false, "deadline": false}}).to_string();
    let (url, sent) = scripted(vec![held(words.clone(), &[("SST4", &school_block(0))]), Said::Text(advice.clone(), false),
                                    held(words, &[("SST4", &school_block(1)), ("SLE4", &lesson_chunk(1))]), Said::Text(advice, false)]);
    let c = Client::new(Some("k".into()), Some(&url)).held_lanes(common::stand_in_held("client-school-one-block"));
    let school = c.trail("my-school").unwrap();
    school.write_school(&food_school()).unwrap();
    let asked_once = [ask(0, vec![0.5, 0.5, 1.0], vec![2, 5, 9])];
    school.deliberate_moments(&asked_once).unwrap();
    let day = vec![Moment { seat: 0, traits: vec![0.5, -1.0, 1.0], action: 5, allowed: vec![2, 5, 9], reward: 1.0, origin: "lived".into(), ..Default::default() }];
    school.write_day(&day).unwrap();
    school.deliberate_moments(&asked_once).unwrap();
    let calls = sent.lock().unwrap().clone();
    let asked: Vec<Value> = calls.iter()
        .map(|m| serde_json::from_str::<Value>(m["arguments"]["content"].as_str().unwrap()).unwrap())
        .collect();
    assert_eq!(wire(&calls[1]), Some(vec![("SST4".to_string(), school_block(0))]), "the school state alone");
    assert_eq!(wire(&calls[3]), Some(vec![("SST4".to_string(), school_block(1))]), "its lessons stay here");
    assert!(asked.iter().all(|a| a.get("traverse").is_none()), "no traversal ever crosses");
}

/// The advice that comes back is a silence (`None`) or an Action numbered 1 to 12; anything else is refused by name.
#[test]
fn advice_out_of_the_actions_is_refused_by_name() {
    for bad in [json!([0]), json!([13]), json!([5, 99]), json!(["maybe"])] {
        let opened = held(json!({"codes": {"trail": "silence"}, "acts": 0, "fingerprint": "p"}), &[("SST4", &school_block(0))]);
        let advice = json!({"ok": true, "answer": {"advice": bad, "audit_failed": false, "deadline": false}}).to_string();
        let (url, _) = scripted(vec![opened, Said::Text(advice, false)]);
        let c = Client::new(Some("k".into()), Some(&url)).held_lanes(common::stand_in_held("client-school-advice-out"));
        let school = c.trail("my-school").unwrap();
        school.write_school(&food_school()).unwrap();
        let e = school.deliberate_moments(&[ask(0, vec![0.5], vec![2, 5, 9])]).unwrap_err();
        assert!(e.code == "ENGINE" && e.message.contains("advice out of the Actions"), "{bad}: {}", e.message);
    }
}

/// The school these tests declare: three axes, the Actions 2, 5, 9, two seats.
fn food_school() -> risen_learning::School {
    risen_learning::School { axes: vec!["food".into(), "near".into(), "ground".into()], actions: vec![2, 5, 9], seats: 2, ..Default::default() }
}

/// A moment to advise or decide, at `seat`.
fn ask(seat: usize, traits: Vec<f32>, allowed: Vec<usize>) -> risen_learning::Ask {
    risen_learning::Ask { seat, traits, allowed, ..Default::default() }
}

/// A school's sealed state as the engine gives it (`school/4-lessons-signed`): the prefix, a key's number, the counter, then
/// opaque bytes.
fn school_block(counter: u64) -> Vec<u8> {
    let mut raw = b"DSS4".to_vec();
    raw.extend(counter.to_be_bytes());
    raw.extend(b"a school, sealed".repeat(3));
    raw
}

/// A lesson born at this counter, signed in clear by the test key (-), which this process alone puts in
/// place of the pinned list.
fn lesson_chunk(counter: u64) -> Vec<u8> {
    common::lesson_key::use_test_key();
    common::lesson_key::lesson(counter)
}

#[test]
fn what_is_not_a_school_s_shape_is_refused_before_anything_crosses() {
    use risen_learning::{Ask, Moment, School};
    let (url, sent) = scripted(vec![]);
    let c = Client::new(Some("k".into()), Some(&url)).held_lanes(common::stand_in_held("client-school-refused"));
    let school = c.trail("my-school").unwrap();
    let refused = |e: risen_learning::Error, what: &str| assert_eq!(e.code, "INVALID_REQUEST", "{what}: {}", e.message);
    refused(school.deliberate_moments(&[]).unwrap_err(), "no Ask");
    refused(school.deliberate_moments(&vec![ask(0, vec![0.5], vec![2]); 1921]).unwrap_err(), "1 921 Ask");
    refused(school.deliberate_moments(&[ask(0, vec![1.5], vec![2])]).unwrap_err(), "a trait out of [-1, 1]");
    refused(school.deliberate_moments(&[ask(0, vec![0.5], vec![2, 2])]).unwrap_err(), "an Action allowed twice");
    refused(school.deliberate_moments(&[ask(0, vec![0.5], vec![0])]).unwrap_err(), "an allowed Action out of 1 to 12");
    let one = Moment { seat: 0, traits: vec![0.5], action: 2, allowed: vec![2], reward: 1.0, origin: "x".into(), ..Default::default() };
    refused(school.deliberate_moments(&[Ask { lived: vec![one.clone()], ..ask(0, vec![0.5], vec![2]) }]).unwrap_err(), "an Ask to advise with lived moments");
    refused(school.deliberate_moments(&[Ask { governed: true, ..ask(0, vec![0.5], vec![2]) }]).unwrap_err(), "an Ask to advise governed");
    refused(school.write_school(&School { axes: vec![], actions: vec![2], ..Default::default() }).unwrap_err(), "no axis");
    refused(school.write_school(&School { axes: vec!["a".into()], actions: vec![2], seats: 0, ..Default::default() }).unwrap_err(), "no seat");
    for bad in [&[][..], &[5, 2], &[2, 2], &[0, 2], &[2, 13]] {
        let e = school.write_school(&School { axes: vec!["a".into()], actions: bad.to_vec(), ..Default::default() }).unwrap_err();
        assert!(e.code == "INVALID_REQUEST" && e.message.contains("ascending, each once"), "{bad:?}: {}", e.message);
    }
    refused(school.write_day(&vec![one.clone(); 601]).unwrap_err(), "601 moments");
    refused(school.write_day(&[Moment { action: 13, ..one.clone() }]).unwrap_err(), "a lived Action out of 1 to 12");
    refused(school.write_day(&[Moment { origin: "⟂decided".into(), ..one.clone() }]).unwrap_err(), "an origin opening with ⟂");
    refused(school.write_day(&[Moment { decided: true, ..one.clone() }]).unwrap_err(), "decided with an origin");
    refused(school.write_day(&[Moment { origin: String::new(), ..one.clone() }]).unwrap_err(), "neither an origin nor decided");
    refused(school.write_day(&[Moment { towards: Some(vec![1.5]), ..one.clone() }]).unwrap_err(), "a towards out of [-1, 1]");
    refused(school.decide_moment(&ask(0, vec![0.5], vec![13])).unwrap_err(), "a moment to decide, an Action out of 1 to 12");
    refused(school.decide_moment(&ask(0, vec![1.5], vec![2])).unwrap_err(), "a moment to decide, a trait out of [-1, 1]");
    refused(school.decide_moment(&Ask { lived: vec![one.clone(); 600], ..ask(0, vec![0.5], vec![2]) }).unwrap_err(), "600 lived and the one to decide");
    assert!(sent.lock().unwrap().is_empty(), "a malformed gesture never reaches the door");
}

/// The Store over held-wire/1 (decision of): a seal's bytes in the result's container only, one HLAN.
#[test]
fn a_store_s_sealed_bytes_travel_in_one_hlan_never_in_the_json() {
    use base64::Engine as _;
    let b64 = base64::engine::general_purpose::STANDARD;
    let sealed = b"AIMR\x03sealed".to_vec();
    let (url, _) = scripted(vec![
        held(json!({"sealed": "s"}), &[("HLAN", &sealed)]),
        Said::Text(json!({"ok": true, "answer": {"sealed": "s", "aimer": b64.encode(&sealed)}}).to_string(), false),
        held(json!({"sealed": "s"}), &[("HLAN", &sealed), ("SST4", b"x")]),
        held(json!({"sealed": "s"}), &[("SST4", b"x")]),
    ]);
    let c = Client::new(Some("k".into()), Some(&url)).no_post();
    let store = c.store();
    assert_eq!(store.seal("s", json!([[1]]), json!([1]), 0.3).unwrap()["aimer"], b64.encode(&sealed));
    assert_eq!(store.seal("s", json!([[1]]), json!([1]), 0.3).unwrap_err().code, "HELD_NOT_AIMER", "`aimer` in the JSON");
    assert_eq!(store.seal("s", json!([[1]]), json!([1]), 0.3).unwrap_err().code, "HELD_WIRE_TOO_MANY_CHUNKS", "one chunk");
    assert_eq!(store.seal("s", json!([[1]]), json!([1]), 0.3).unwrap_err().code, "HELD_NOT_AIMER", "an HLAN, nothing else");
}

/// The four-term form: the school decides one moment after the moments lived since the last call
/// (`decide_moment`); on the wire the moment to decide goes last in four terms, `[seat, traits, allowed, mark]`; one
/// case comes back, the Action drawn, and the school's new block is kept for the next gesture, as a day's is. The
/// moment decided, played (`decided: true`), comes back at the head of the next day, its origin the wire's mark.
#[test]
fn a_school_decides_one_moment_after_the_moments_lived_and_keeps_its_new_block() {
    use risen_learning::{Ask, Moment, School};
    let words = json!({"codes": {"trail": "silence"}, "acts": 0, "fingerprint": "p"});
    let declared = held(words.clone(), &[("SST4", &school_block(0))]);
    let mut drawn = words.clone();
    drawn["advice"] = json!([3]);
    drawn["audit_failed"] = json!(false);
    drawn["deadline"] = json!(false);
    let decided = held(drawn, &[("SST4", &school_block(1)), ("SLE4", &lesson_chunk(1))]);
    let taught = held(words.clone(), &[("SST4", &school_block(2)), ("SLE4", &lesson_chunk(2))]);
    let (url, sent) = scripted(vec![declared, decided, taught]);
    let c = Client::new(Some("k".into()), Some(&url)).held_lanes(common::stand_in_held("client-school-moment"));
    let school = c.trail("my-school").unwrap();
    school.write_school(&School { axes: vec!["a".into(), "b".into(), "ground".into()], actions: vec![1, 2, 3, 4], ..Default::default() }).unwrap();
    let lived = Moment { seat: 0, traits: vec![0.5, 0.5, 1.0], action: 4, allowed: vec![1, 2, 3, 4], reward: 1.0, origin: "lived".into(), ..Default::default() };
    let to_decide = Ask { lived: vec![lived.clone(), lived.clone()], ..ask(0, vec![0.25, 0.75, 0.5], vec![1, 2, 3]) };
    let a = school.decide_moment(&to_decide).unwrap();
    assert_eq!(a.advice, vec![Some(3)], "the advice reaches the caller, one case");
    assert!(!a.audit_failed && !a.deadline);
    school.write_day(&[Moment { origin: String::new(), decided: true, ..lived.clone() }, lived.clone()]).unwrap();

    let calls = sent.lock().unwrap().clone();
    let asked: Vec<Value> = calls.iter()
        .map(|m| serde_json::from_str::<Value>(m["arguments"]["content"].as_str().unwrap()).unwrap())
        .collect();
    assert_eq!(asked[1]["type"], "decide");
    assert_eq!(asked[1]["receipt"][2], json!([0, [0.25, 0.75, 0.5], [1, 2, 3], "⟂decided"]), "the moment to decide goes last, in four terms");
    assert_eq!(asked[1]["receipt"][0].as_array().map(Vec::len), Some(6), "a lived moment keeps its six terms");
    assert_eq!(asked[1]["receipt"].as_array().map(Vec::len), Some(3));
    assert_eq!(wire(&calls[1]), Some(vec![("SST4".to_string(), school_block(0))]));
    assert_eq!(wire(&calls[2]), Some(vec![("SST4".to_string(), school_block(1))]), "the block the decision gave back goes next");
    assert_eq!(asked[2]["receipt"][0][5], "⟂decided", "the moment decided, played, is a lived one (six terms)");
    assert_eq!(asked[2]["receipt"][0][2], json!(4));
    assert_eq!(sent.lock().unwrap().len(), 3, "nothing else crossed");
}

/// `governed: true` asks the school to answer as it governs (a game master's trail only): the wire's mark `⟂governed`.
#[test]
fn a_governed_moment_goes_with_its_own_mark() {
    use risen_learning::Ask;
    let words = json!({"codes": {"trail": "silence"}, "acts": 0, "fingerprint": "p"});
    let mut answered = words.clone();
    answered["advice"] = json!(["silence"]);
    let (url, sent) = scripted(vec![held(words.clone(), &[("SST4", &school_block(0))]),
                                    held(answered, &[("SST4", &school_block(1)), ("SLE4", &lesson_chunk(1))])]);
    let c = Client::new(Some("k".into()), Some(&url)).held_lanes(common::stand_in_held("client-school-governed"));
    let school = c.trail("my-school").unwrap();
    school.write_school(&food_school()).unwrap();
    let a = school.decide_moment(&Ask { governed: true, ..ask(0, vec![0.5], vec![2, 5]) }).unwrap();
    assert_eq!(a.advice, vec![None], "a silence is None");
    let calls = sent.lock().unwrap().clone();
    let asked = serde_json::from_str::<Value>(calls[1]["arguments"]["content"].as_str().unwrap()).unwrap();
    assert_eq!(asked["receipt"], json!([[0, [0.5], [2, 5], "⟂governed"]]));
}

/// The second generation (Banc Créatures, /12): a new school declared while the account's other schools
/// already live keeps its own block, by trail, never over another's; and a declaration or a day the door refuses with
/// its status (`SCHOOL_RATE` 429, `SCHOOL_BUSY` 409) is an error by its name — before, it read as an answer, nothing was
/// kept, and the next day went without its block (« a day needs the school it teaches; this trail has none »).
#[test]
fn a_new_school_beside_living_ones_keeps_its_own_block_and_a_refused_declaration_is_an_error() {
    use risen_learning::{Moment, School};
    let words = json!({"codes": {"trail": "silence"}, "acts": 0, "fingerprint": "p"});
    let lived = || Moment { seat: 0, traits: vec![0.5, 0.5, 1.0], action: 2, allowed: vec![1, 2, 3], reward: 1.0, origin: "lived".into(), ..Default::default() };
    let xy = || School { axes: vec!["x".into(), "y".into(), "ground".into()], actions: vec![1, 2, 3], ..Default::default() };
    let a_block = |n: u64| { let mut b = school_block(n); b.push(b'A'); b };
    let c_block = |n: u64| { let mut b = school_block(n); b.push(b'C'); b };
    let (url, sent) = scripted(vec![
        held(words.clone(), &[("SST4", &a_block(0))]),                                   // A declared
        held(words.clone(), &[("SST4", &a_block(1)), ("SLE4", &lesson_chunk(1))]),        // A's first day
        Said::Text(json!({"ok": true, "answer": {"refused": "SCHOOL_RATE", "status": 429}}).to_string(), false), // C refused
        held(words.clone(), &[("SST4", &c_block(0))]),                                   // C declared
        held(words.clone(), &[("SST4", &c_block(1)), ("SLE4", &lesson_chunk(1))]),        // C's first day
        Said::Text(json!({"ok": true, "answer": {"refused": "SCHOOL_BUSY", "status": 409}}).to_string(), false), // A's day busy
        held(words.clone(), &[("SST4", &a_block(2)), ("SLE4", &lesson_chunk(2))]),        // A's second day
    ]);
    let c = Client::new(Some("k".into()), Some(&url)).held_lanes(common::stand_in_held("client-second-generation"));
    let a = c.trail("school-a").unwrap();
    let new = c.trail("school-c").unwrap();
    a.write_school(&xy()).unwrap();
    a.write_day(&[lived()]).unwrap();
    let refused = new.write_school(&xy()).unwrap_err();
    assert_eq!(refused.code, "SCHOOL_RATE", "a refused declaration is an error by its name: {}", refused.message);
    assert!(refused.message.contains("429"), "{}", refused.message);
    new.write_school(&xy()).unwrap();
    new.write_day(&[lived()]).unwrap();
    assert_eq!(a.write_day(&[lived()]).unwrap_err().code, "SCHOOL_BUSY");
    a.write_day(&[lived()]).unwrap();

    let calls = sent.lock().unwrap().clone();
    assert_eq!(wire(&calls[2]), None, "a new school's declaration carries no block");
    assert_eq!(wire(&calls[3]), None, "nor does its declaration asked again");
    assert_eq!(wire(&calls[4]), Some(vec![("SST4".to_string(), c_block(0))]), "the new school's first day: its own block");
    assert_eq!(wire(&calls[5]), Some(vec![("SST4".to_string(), a_block(1))]), "the living school's block, untouched");
    assert_eq!(wire(&calls[6]), Some(vec![("SST4".to_string(), a_block(1))]), "a day refused busy kept nothing");
}
