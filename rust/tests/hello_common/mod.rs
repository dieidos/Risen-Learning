//! The common base, upstream of the Hello Worlds (`hello_dev_world.rs`, `hello_dev_shop.rs`, `hello_dev_accounts.rs`,
//! `hello_dts_iris.rs`, `hello_dts_har.rs`), as the Python `common_base.py` is for Python: the stand-ins, under the
//! tests alone. How a developer's scene prints, and the steps the developer's three share (`world.rs`), are in
//! `examples/dev_steps`, with no stand-in. No engine to build, no real secure store (`tests/common/mod.rs` holds the store),
//! nothing written outside the temporary folder.
//!
//! The stand-ins: the team's door (`wall`, what a person decided on the Wall), and one door on the loopback
//! (`door()`) that plays the OAuth server and the engine — Rust's wire is HTTP, so the stand-in listens on 127.0.0.1,
//! as `tests/client.rs` and `tests/login.rs` do; nothing reaches a network. The engine keeps nothing: what it needs
//! comes back with each request. It writes a real `.aimer` container so that `trail.read()` reads it as the engine's;
//! its words, fingerprints, receipts and advice are NOT the engine's. Its receipt is the one the engine signed in the public
//! vectors, so that a true signature is checked; it is not the trail's.
#![allow(dead_code)] // each journey uses what it needs


use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde_json::{json, Value};


fn said(panic: &(dyn std::any::Any + Send)) -> String {
    panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned())).unwrap_or_default()
}

/// The panic's words, or nothing when `run` did not panic (a held function panics: `held: …`).
pub fn panics<R>(run: impl FnOnce() -> R) -> String {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
        Ok(_) => String::new(),
        Err(panic) => said(panic.as_ref()),
    }
}

/// The call is refused by name, before anything crosses the wire.
pub fn refused<T>(door: &Door, call: impl FnOnce() -> Result<T, risen_learning::Error>) {
    let crossed = door.asked.lock().unwrap().len();
    match call() {
        Err(e) => assert!(e.code == "INVALID_REQUEST" && door.asked.lock().unwrap().len() == crossed,
                          "{e}: a refusal before the door sends nothing"),
        Ok(_) => panic!("not refused"),
    }
}

/// The held files in `lanes` that name one of these trails, or show an act or a school's block in the clear: none,
/// when the held lanes are encrypted.
pub fn shown_in_clear(lanes: &Path, names: &[&str]) -> Vec<String> {
    let dss4 = STANDARD.encode(b"DSS4");
    let mut marks: Vec<&[u8]> = names.iter().map(|n| n.as_bytes()).collect();
    marks.extend([b"AIMR".as_slice(), b"DSS4", b"DSL4", &dss4.as_bytes()[..4]]);
    let has = |raw: &[u8], m: &[u8]| raw.windows(m.len()).any(|x| x == m);
    let scan = |folder: &Path| -> Vec<String> {
        std::fs::read_dir(folder).into_iter().flatten().flatten()
            .filter(|f| f.path().extension().is_some_and(|e| e == "lane"))
            .filter(|f| {
                let (raw, name) = (std::fs::read(f.path()).unwrap(), f.file_name().to_string_lossy().into_owned());
                marks.iter().any(|m| has(&raw, m)) || names.iter().any(|n| name.contains(n))
            })
            .map(|f| f.file_name().to_string_lossy().into_owned())
            .collect()
    };
    // the witness first: the check must find what is in the clear, or its « none » says nothing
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

/// Never a real post of this computer: the shared configuration these journeys see is absent.
pub fn no_post() {
    std::env::set_var(risen_learning::post::CONFIG_ENV, std::env::temp_dir().join("risen-learning-tests-no-post").join("desktop.json"));
}

// ── the team's door ──────────────────────────────────────────────────────────────────────────────────────────────────

/// The team's door, as the plugin and the engine serve it: what a person decided at each point, on the Wall. Installed
/// under the tests alone (`dev_steps::stand_in_wall`); on the real door, a person's yes is given in Claude.
pub fn wall(decided: &Value, request: &Value, fail: bool) -> Result<Value, String> {
    if fail {
        return Err("no network".to_owned());
    }
    let point = request["point"].as_str().unwrap_or_default();
    Ok(json!({"ideas": decided.get(point).cloned().unwrap_or(json!({}))}))
}

// ── the public vectors, and the receipt's seal checked offline ───────────────────────────────────────────────────────

pub fn vectors() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vectors/vectors-v2.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).filter_map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok()).collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The seal of a version 5 or 6 receipt under `public_hex` (SPEC-receipts § 2 and § 5), by `ring`, which the SDK already
/// depends on: the public verifier is not a dependency here. Only the vectors' form is read: no
/// lesson.
pub fn seal_holds(r: &Value, public_hex: &str) -> bool {
    let lesson_empty = r.get("lesson").is_none_or(|l| l.is_null() || l.as_array().is_some_and(Vec::is_empty));
    // the signer by its version's own name, alone: `kid` up to v5, `signer_id` from v6
    let (version, signer, other) = match r["version"].as_u64() {
        Some(5) => (5u32, "kid", "signer_id"),
        Some(6) => (6u32, "signer_id", "kid"),
        _ => return false,
    };
    if !lesson_empty || r.get(other).is_some() {
        return false;
    }
    let mut m = version.to_le_bytes().to_vec();
    for k in [signer, "kind", "structure"] {
        m.extend(r[k].as_str().unwrap_or_default().as_bytes());
        m.push(0);
    }
    m.extend((r["tolerance"].as_f64().unwrap_or(f64::NAN) as f32).to_le_bytes());
    let signature: Vec<f32> = r["signature"].as_array().into_iter().flatten().filter_map(Value::as_f64).map(|v| v as f32).collect();
    m.extend((signature.len() as u32).to_le_bytes());
    signature.iter().for_each(|v| m.extend(v.to_le_bytes()));
    m.extend(0u32.to_le_bytes()); // the lesson's rows: none
    match r["act_digests"].as_object() {
        Some(d) => {
            m.extend(b"CAPA");
            m.extend(unhex(d["capa"].as_str().unwrap_or_default()));
            m.extend(b"TRCE");
            m.extend(unhex(d["trace"].as_str().unwrap_or_default()));
        }
        None => m.extend(b"NACT"),
    }
    let key = ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, unhex(public_hex));
    key.verify(&m, &unhex(r["seal"].as_str().unwrap_or_default())).is_ok()
}

// ── the engine's stand-in ────────────────────────────────────────────────────────────────────────────────────────────

const KEY: &[u8] = b"stand-in-engine";

/// One act: its outcome, its confidence, its mark (0 an act, `r + 1` the rectification of the act at rank `r`).
type Act = (i64, f32, u32);

/// `.aimer` v3: the header, then one TRCE chunk of rows (one world value: the confidence; the action: the mark; the
/// reward: the outcome), as `core/src/trace.rs` reads it.
fn container(acts: &[Act]) -> Vec<u8> {
    let mut payload: Vec<u8> = [acts.len() as u32, 0, 1, 0].iter().flat_map(|n| n.to_le_bytes()).collect();
    for (o, c, m) in acts {
        payload.extend(c.to_le_bytes());
        payload.extend(m.to_le_bytes());
        payload.extend((*o as f32).to_le_bytes());
    }
    let mut out = b"AIMR".to_vec();
    [3u32, 1, 0].iter().for_each(|n| out.extend(n.to_le_bytes()));
    out.extend(b"TRCE");
    out.extend((payload.len() as u64).to_le_bytes());
    out.extend(0u32.to_le_bytes());
    let pad = payload.len().div_ceil(16) * 16 - payload.len();
    out.extend(payload);
    out.extend(vec![0u8; pad]);
    out
}

fn acts_of(aimer: Option<&str>) -> Vec<Act> {
    let Some(data) = aimer.map(|a| STANDARD.decode(a).unwrap()) else { return Vec::new() };
    let u32_at = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
    let f32_at = |at: usize| f32::from_le_bytes(data[at..at + 4].try_into().unwrap());
    (0..u32_at(32) as usize).map(|i| 48 + 12 * i).map(|at| (f32_at(at + 8) as i64, f32_at(at), u32_at(at + 4))).collect()
}

/// The outcomes that count: every act no later act rectifies.
fn counted(acts: &[Act]) -> Vec<i64> {
    acts.iter().enumerate().filter(|(i, _)| !acts.iter().any(|a| a.2 as usize == i + 1)).map(|(_, a)| a.0).collect()
}

fn words(outcomes: &[i64]) -> Value {
    json!({"trail": if outcomes.contains(&1) { "sure" } else { "silence" }})
}

pub fn print_of(outcomes: &[i64]) -> String {
    hex(ring::digest::digest(&ring::digest::SHA256, serde_json::to_string(outcomes).unwrap().as_bytes()).as_ref())
}

fn tagged(aimer: &str) -> String {
    hex(ring::hmac::sign(&ring::hmac::Key::new(ring::hmac::HMAC_SHA256, KEY), aimer.as_bytes()).as_ref())
}

/// The school (EDUCATRICE-COEUR-DU-SDK § 8.7), its sealed state (`school/4-lessons-signed`): `DSS4`, a key's number, the counter (8 bytes, big-endian), then the
/// stand-in's state: the declaration and, per seat, the reward each Action earned. Opaque to the SDK.
fn school_block(counter: u64, state: &Value) -> String {
    let mut body = state.to_string().into_bytes();
    body.resize(body.len().max(28), 0);
    let mut raw = b"DSS4\x01".to_vec();
    raw.extend(counter.to_be_bytes());
    raw.extend(body);
    STANDARD.encode(raw)
}

fn school_state(block: &str) -> (u64, Value) {
    let raw = STANDARD.decode(block).unwrap();
    let body: Vec<u8> = raw[13..].iter().copied().filter(|b| *b != 0).collect();
    (u64::from_be_bytes(raw[5..13].try_into().unwrap()), serde_json::from_slice(&body).unwrap())
}

/// The engine's refusal name and the mark of a moment the school decided (the four-term form).
const SCHOOL_FORM: &str = "SCHOOL_FORM";
const ORIGIN_DECIDED: &str = "⟂decided";

/// A school's gesture: a declaration opens it, a day teaches it, moments ask its advice.
fn school(req: &Value) -> Value {
    let empty = json!({"codes": {"trail": "silence"}, "acts": 0, "fingerprint": "p", "rectified": []});
    let with = |block: String| {
        let mut a = empty.clone();
        a["school"] = json!(block);
        a["sealed"] = json!(true);
        a
    };
    let receipt = &req["receipt"];
    if req["type"] == "decide" && receipt.is_array() && req.get("school").is_none() {
        assert!(!receipt.as_array().unwrap().iter().all(Value::is_array), "a day needs the school it teaches");
        return with(school_block(0, &json!({"declaration": receipt, "learnt": {}})));
    }
    let (counter, mut state) = school_state(req["school"].as_str().unwrap());
    let actions = state["declaration"][1].as_array().unwrap().clone();
    if req["type"] == "decide" {
        // the four-term form: a day's last moment may be one to decide, [seat, traits, allowed, "⟂decided"]
        let day = receipt.as_array().unwrap();
        let asked = day.last().filter(|m| m.as_array().unwrap().len() == 4 && m[3].is_string()).cloned();
        let lived = &day[..day.len() - usize::from(asked.is_some())];
        let refused = |said: String| json!({"error": format!("{SCHOOL_FORM}: {said}")});
        for (i, m) in lived.iter().enumerate() { // the whole day is checked before anything is taught, naming the first fault
            let origin = m[5].as_str().unwrap();
            if origin == ORIGIN_DECIDED {
                if lived[..i].iter().any(|b| b[0] == m[0]) {
                    return refused(format!("moment {i}: only a seat's first moment of the day was decided before"));
                }
                // [traits, allowed, gesture or null], compared as the engine's Decided::is: the gesture only if kept
                let kept = &state["decided"][m[0].to_string()];
                if kept.is_null() || kept[0] != m[1] || kept[1] != m[3] || !(kept[2].is_null() || kept[2] == m[2]) {
                    return refused(format!("moment {i}: a moment decided before is the one this school decided"));
                }
            } else if origin.starts_with('⟂') {
                return refused(format!("moment {i}: an origin opening with ⟂ is reserved"));
            }
            // a day that seals never observes a seat's last moment; before a moment to decide, it may carry its `to`
            if asked.is_none() && m.as_array().unwrap().len() == 7 && !lived[i + 1..].iter().any(|a| a[0] == m[0]) {
                return refused(format!("moment {i}: a seat's last moment of the day is never observed: no `to`"));
            }
        }
        for m in lived {
            let (seat, action, allowed, reward) = (m[0].to_string(), &m[2], m[3].as_array().unwrap(), m[4].as_f64().unwrap());
            assert!(actions.contains(action) && allowed.iter().all(|a| actions.contains(a)), "a day speaks the declared Actions only");
            let learnt = &mut state["learnt"][&seat][action.to_string()];
            *learnt = json!(learnt.as_f64().unwrap_or(0.0) + reward);
        }
        crate::common::lesson_key::use_test_key(); // the stand-in signs with the test key, in this process alone
        let day = serde_json::to_vec(&receipt).unwrap_or_default();
        let lesson = json!(STANDARD.encode(crate::common::lesson_key::signed(counter + 1, &day, crate::common::lesson_key::binding("t-school"), 1))); // the day's lesson
        let Some(asked) = asked else {
            state["decided"] = json!({}); // a day's end empties what waits, as the engine's live_day does
            let mut a = with(school_block(counter + 1, &state));
            a["lesson"] = lesson;
            return a;
        };
        if asked[3] != ORIGIN_DECIDED { // « ⟂governed » is the game master's alone; the stand-in serves no master
            return refused("a governed answer is the game master's".into());
        }
        let (seat, allowed) = (asked[0].to_string(), asked[2].as_array().unwrap());
        assert!(allowed.iter().all(|a| actions.contains(a)), "a moment speaks the declared Actions only");
        // same state, same move: the best-rewarded allowed Action this seat learnt, else the smallest allowed one
        let learnt = state["learnt"][&seat].as_object().cloned().unwrap_or_default();
        let mut known: Vec<(u64, f64)> = learnt.iter()
            .map(|(a, r)| (a.parse::<u64>().unwrap(), r.as_f64().unwrap()))
            .filter(|(a, _)| allowed.contains(&json!(a))).collect();
        known.sort_by_key(|x| x.0);
        let gesture = known.into_iter().reduce(|best, x| if x.1 > best.1 { x } else { best }).map(|x| x.0)
            .unwrap_or_else(|| allowed.iter().map(|v| v.as_u64().unwrap()).min().unwrap());
        if !state["decided"].is_object() {
            state["decided"] = json!({});
        }
        // the mid-day state, as the engine's decide_moment keeps it: the last lived moment if its observe waits (no `to`),
        // played with its gesture; else the moment just decided. Either one is the next call's first, as « ⟂decided »
        state["decided"][&seat] = match lived.last().filter(|m| m.as_array().unwrap().len() == 6) {
            Some(waits) => json!([waits[1], waits[3], waits[2]]),
            None => json!([asked[1], asked[2], null]),
        };
        return json!({"school": school_block(counter + 1, &state), "lesson": lesson, "advice": [gesture],
                      "audit_failed": false, "deadline": false});
    }
    if req["type"] == "deliberate" {
        let advice: Vec<Value> = req["fingerprint"].as_array().unwrap().iter().map(|m| {
            let (seat, allowed) = (m[0].to_string(), m[2].as_array().unwrap());
            let learnt = state["learnt"][&seat].as_object().cloned().unwrap_or_default();
            let known = learnt.iter()
                .map(|(a, r)| (a.parse::<u64>().unwrap(), r.as_f64().unwrap()))
                .filter(|(a, r)| allowed.contains(&json!(a)) && *r > 0.0);
            known.reduce(|best, x| if x.1 > best.1 { x } else { best }).map_or(json!("silence"), |(a, _)| json!(a))
        }).collect();
        return json!({"advice": advice, "audit_failed": false, "deadline": false});
    }
    empty // read, or decide without a key: the words of an empty trail
}

/// The engine's `graph` lane, as `graph.rs` answers: each never-reached node, `sure` when nothing reaches it, `to_see`
/// when only deduced edges do, `raised_hand` when a walked edge does.
fn graph(req: &Value) -> Value {
    let num = |k: &str| req[k].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect::<Vec<_>>();
    let (entries, unreached, deduced) = (num("entries"), num("unreached"), num("deduced"));
    let edges: Vec<(u64, u64)> = req["edges"].as_array().unwrap().iter().map(|e| (e[0].as_u64().unwrap(), e[1].as_u64().unwrap())).collect();
    let reached = |walk: &dyn Fn(usize) -> bool| {
        let mut out: BTreeSet<u64> = entries.iter().copied().collect();
        let mut todo: Vec<u64> = out.iter().copied().collect();
        while let Some(m) = todo.pop() {
            for (i, &(a, b)) in edges.iter().enumerate() {
                if a == m && walk(i) && out.insert(b) {
                    todo.push(b);
                }
            }
        }
        out
    };
    let walked = reached(&|i| !deduced.contains(&(i as u64)));
    let every = reached(&|_| true);
    let verdicts: Vec<Value> = unreached.iter().map(|u| {
        let word = if walked.contains(u) { "raised_hand" } else if every.contains(u) { "to_see" } else { "sure" };
        json!({"node": u, "word": word})
    }).collect();
    json!({"ref": req["ref"], "verdicts": verdicts})
}

fn engine(req: &Value) -> Value {
    let kind = req["type"].as_str().unwrap_or_default();
    if kind == "decide" && req["receipt"].is_object() {
        // checked under the vectors' key, as the door checks it
        let verified = seal_holds(&req["receipt"], vectors()["public_key_hex"].as_str().unwrap());
        // the door's two sentences
        let reason = if verified { "the seal holds: sealed by the engine of this service, not altered" } else { "the seal does not hold: this receipt was altered" };
        return json!({"verified": verified, "signer_is_engine_in_service": true, "reason": reason, "signer_id": req["receipt"]["signer_id"]});
    }
    if kind == "graph" {
        // the silo proof: reachability in memory, nothing kept
        return graph(req);
    }
    assert!(req["held"] == true && req["context"] == "personal" && req["trail"].is_string(), "{req}");
    assert!(["verb_id", "idea", "token"].iter().all(|k| req.get(k).is_none()), "a trail names no Verb, no Idea: {req}");
    if req.get("school").is_some() || (kind == "decide" && req["receipt"].is_array()) {
        return school(req);
    }
    let acts = acts_of(req["aimer"].as_str());
    if let Some(aimer) = req["aimer"].as_str() {
        assert_eq!(req["tag"].as_str(), Some(tagged(aimer).as_str()), "seal broken");
    }
    let sealed = |new: Vec<Act>, more: Value| {
        let aimer = STANDARD.encode(container(&new));
        let kept = counted(&new);
        let mut a = json!({"codes": words(&kept), "acts": new.len(), "fingerprint": print_of(&kept), "tag": tagged(&aimer), "aimer": aimer});
        for (k, v) in more.as_object().unwrap() {
            a[k] = v.clone();
        }
        a
    };
    let count = counted(&acts);
    match kind {
        "write" => {
            let act = (req["outcome"].as_i64().unwrap(), req["confidence"].as_f64().map_or(1.0, |c| c as f32), 0);
            sealed([acts.clone(), vec![act]].concat(), json!({}))
        }
        "decide" if req.get("erratum").is_some() => {
            let rank = req["erratum"]["rank"].as_u64().unwrap();
            assert!((rank as usize) < acts.len(), "an erratum names an act that exists");
            // the act stays written and visible; the rectifying act points at it (mark = rank + 1) and counts at the end
            let act = (req["erratum"]["outcome"].as_i64().unwrap(), 1.0, rank as u32 + 1);
            // `rectified` says every rank rectified so far, in the order sealed, as the engine does
            let mut rectified: Vec<u64> = acts.iter().filter(|a| a.2 > 0).map(|a| a.2 as u64 - 1).collect();
            rectified.push(rank);
            sealed([acts.clone(), vec![act]].concat(), json!({"rectified": rectified}))
        }
        "read" if req.get("drop").is_some() || req.get("add").is_some() => {
            let drop: Vec<u64> = req["drop"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
            let mut kept: Vec<i64> = count.iter().enumerate().filter(|(i, _)| !drop.contains(&(*i as u64))).map(|(_, o)| *o).collect();
            kept.extend(req["add"].as_array().into_iter().flatten().filter_map(|a| a["outcome"].as_i64()));
            json!({"codes": words(&count), "after": words(&kept), "emerged": [], "acts": acts.len(), "fingerprint": print_of(&count)})
        }
        "read" => json!({"codes": words(&count), "acts": acts.len(), "fingerprint": print_of(&count)}),
        "deliberate" => {
            // the fingerprint of the trail, or of its first `acts` acts
            let upto = &acts[..req["acts"].as_u64().map_or(acts.len(), |n| n as usize)];
            json!({"state": if req["fingerprint"] == print_of(&counted(upto)) { "confronted" } else { "not-confronted" }})
        }
        // a receipt the engine really signed (the public vectors'), not this trail's
        "decide" => json!({"state": "served", "public": vectors()["public_key_hex"], "receipt": vectors()["receipt_v6_act"]}),
        _ => panic!("unexpected request {kind} ({} acts)", acts.len()),
    }
}

// ── the door on the loopback: the OAuth server, and the engine behind `blackboard.write` ─────────────────────────────

/// `held-wire/1`: an `.aimer` container of these chunks.
fn wire_container(chunks: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out = b"AIMR".to_vec();
    for n in [3u32, chunks.len() as u32, 0] {
        out.extend(n.to_le_bytes());
    }
    for (kind, payload) in chunks {
        out.extend(kind.as_bytes());
        out.extend((payload.len() as u64).to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend(payload);
        out.resize(out.len() + (16 - payload.len() % 16) % 16, 0);
    }
    out
}

/// A container's chunks, in order.
fn wire_chunks(data: &[u8]) -> Vec<(String, Vec<u8>)> {
    assert!(data.starts_with(b"AIMR") && u32::from_le_bytes(data[4..8].try_into().unwrap()) == 3, "an .aimer container");
    let n = u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
    let (mut at, mut out) = (16, Vec::new());
    for _ in 0..n {
        let size = u64::from_le_bytes(data[at + 4..at + 12].try_into().unwrap()) as usize;
        out.push((String::from_utf8(data[at..at + 4].to_vec()).unwrap(), data[at + 16..at + 16 + size].to_vec()));
        at += 16 + size + (16 - size % 16) % 16;
    }
    out
}

/// The stand-in door: its address; every request that crossed, as the door read it (without its bytes); and the
/// bearer of each tool call.
pub struct Door {
    pub url: String,
    pub asked: Arc<Mutex<Vec<Value>>>,
    pub bearers: Arc<Mutex<Vec<String>>>,
}

fn answer(base: &str, method: &str, path: &str, auth: &str, body: &[u8], asked: &Mutex<Vec<Value>>, bearers: &Mutex<Vec<String>>)
    -> (&'static str, String, Value) {
    match (method, path) {
        ("GET", "/.well-known/oauth-protected-resource") => ("200 OK", String::new(),
            json!({"resource": format!("{base}/mcp"), "authorization_servers": [base]})),
        ("GET", "/.well-known/oauth-authorization-server") => ("200 OK", String::new(), json!({"issuer": base,
            "token_endpoint": format!("{base}/oauth/token"), "device_authorization_endpoint": format!("{base}/oauth/device")})),
        ("POST", "/oauth/device") => ("200 OK", String::new(), json!({"device_code": "d", "user_code": "STAND-IN",
            "verification_uri": format!("{base}/device"), "interval": 0, "expires_in": 60})),
        ("POST", "/oauth/token") => ("200 OK", String::new(), json!({"access_token": "stand-in", "refresh_token": "r", "token_type": "Bearer"})),
        ("POST", "/mcp") => {
            let m: Value = serde_json::from_slice(body).unwrap();
            if m["method"] == "initialize" {
                return ("200 OK", "mcp-session-id: s1\r\n".into(), json!({"jsonrpc": "2.0", "id": m["id"], "result": {}}));
            }
            if m.get("id").is_none() {
                return ("202 Accepted", String::new(), Value::Null);
            }
            assert_eq!(m["params"]["name"], risen_learning::TOOLS[0]);
            bearers.lock().unwrap().push(auth.to_owned());
            let mut req: Value = serde_json::from_str(m["params"]["arguments"]["content"].as_str().unwrap()).unwrap();
            assert!(["aimer", "school", "master_aimer"].iter().all(|k| req.get(k).is_none()), "held-wire/1: no byte field in {req}");
            let mut seen = req.clone();
            seen.as_object_mut().unwrap().retain(|k, _| k != "tag");
            asked.lock().unwrap().push(seen);
            // held-wire/1, as the door and the engine's boundary unwrap it: the container's chunks into the fields
            if let Some(blob) = m["params"]["arguments"]["aimer"].as_str() {
                for (kind, payload) in wire_chunks(&STANDARD.decode(blob).unwrap()) {
                    let field = match kind.as_str() { "HLAN" => "aimer", "SST4" => "school", "HMST" => "master_aimer", k => panic!("chunk {k}") };
                    req[field] = json!(STANDARD.encode(payload));
                }
            }
            // an engine's refusal comes back as its error, never as a broken door
            let mut a = std::panic::catch_unwind(|| engine(&req)).unwrap_or_else(|p| json!({"error": said(p.as_ref())}));
            // and the answer's bytes wrapped back: its container, the result's resource item
            let mut back: Vec<(&str, Vec<u8>)> = Vec::new();
            for (field, kind) in [("aimer", "HLAN"), ("school", "SST4"), ("lesson", "SLE4")] {
                if let Some(Value::String(b)) = a.as_object_mut().and_then(|o| o.remove(field)) {
                    back.push((kind, STANDARD.decode(b).unwrap()));
                }
            }
            let text = json!({"ok": true, "ack": {"seq": 1}, "answer": a}).to_string();
            let mut content = vec![json!({"type": "text", "text": text})];
            if !back.is_empty() {
                content.push(json!({"type": "resource", "resource": {"uri": "aimer:held", "mimeType": "application/vnd.dieidos.aimer",
                    "blob": STANDARD.encode(wire_container(&back))}}));
            }
            ("200 OK", String::new(), json!({"jsonrpc": "2.0", "id": m["id"], "result": {"content": content}}))
        }
        _ => ("404 Not Found", String::new(), json!({})),
    }
}

/// The door, listening on the loopback: one thread, one connection at a time.
pub fn door() -> Door {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (asked, bearers) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let (base, a, b) = (url.clone(), asked.clone(), bearers.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let (mut len, mut auth) = (0usize, String::new());
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                let (k, v) = h.split_once(':').unwrap_or((&h, ""));
                match k.to_ascii_lowercase().as_str() {
                    "content-length" => len = v.trim().parse().unwrap(),
                    "authorization" => auth = v.trim().to_owned(),
                    _ => {}
                }
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            let mut parts = first.split_whitespace();
            let (method, target) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
            let path = target.split('?').next().unwrap_or_default();
            let (status, extra, out) = answer(&base, method, path, &auth, &body, &a, &b);
            let out = if out.is_null() { String::new() } else { out.to_string() };
            let mut w = stream;
            let _ = write!(w, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\n{extra}content-length: {}\r\nconnection: close\r\n\r\n{out}", out.len());
        }
    });
    Door { url, asked, bearers }
}

