//! The Dieidos face of the Rust client: the pangram's round trip, the receipt read from its
//! facts, and the grammar judging a request before anything is sent. No network.

use risen_learning::{dd, Client};
use serde_json::{json, Value};

fn json_at(rel: &str) -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn the_pangram_round_trips() {
    let v = json_at("../dieidos/vectors/dieidos-v3.json");
    let text = v["pangram"]["glyph"].as_str().unwrap();
    let b = dd::parse(text).unwrap();
    assert_eq!(dd::lines(&b), text);
    assert_eq!(dd::write(&dd::parse(v["pangram"]["keyboard"].as_str().unwrap()).unwrap(), dd::Form::Glyph), text);
}

/// 7.0.0 (« Mains levées »): `main-levée(2,4)` is READ as `à-voir(2,4)`, source `refused`, never written.
#[test]
fn an_old_raised_hand_is_read_as_to_see_and_never_written() {
    let v = json_at("../dieidos/vectors/dieidos-v3.json");
    for a in v["aliases"].as_array().unwrap() {
        let b = dd::parse(a["read"].as_str().unwrap()).unwrap();
        assert_eq!(dd::lines(&b), a["written"].as_str().unwrap());
        assert_eq!(dd::lines(&dd::parse(a["keyboard"].as_str().unwrap()).unwrap()), a["written"].as_str().unwrap());
        assert!(!dd::write(&b, dd::Form::Keyboard).contains("raised_hand"));
        assert_eq!(dd::parse(&dd::lines(&b)).unwrap(), b);
    }
}

#[test]
fn the_receipt_is_read_from_its_facts() {
    let facts = json_at("../dieidos/vectors/receipt-facts/pangram.json");
    let (b, plain) = dd::receipt(&json!({"state": "served", "facts": facts})).unwrap();
    let lines = dd::lines(&b);
    assert!(lines.starts_with("[service]") && !lines.contains("cœur"), "{lines}");
    assert_eq!(plain.len(), b.lines().count());
    let (seal, _) = dd::receipt(&json!({"receipt": {"seal": "AB12", "kid": "ed25519-0a1b"}})).unwrap();
    assert_eq!(dd::lines(&seal), "[service] [empreinte ab12] [clé ed25519-0a1b]\n");
    // a v6 receipt names its signer `signer_id`: drawn the same, a `kid` beside it is not read
    let v6 = json!({"receipt": {"version": 6, "seal": "AB12", "signer_id": "ed25519-0a1b", "kid": "ed25519-ffff"}});
    assert_eq!(dd::lines(&dd::receipt(&v6).unwrap().0), "[service] [empreinte ab12] [clé ed25519-0a1b]\n");
}

#[test]
fn a_proposal_is_found_and_a_bad_request_never_sent() {
    let b = dd::parse("[vous -> service]   (Y)a <>:3 (T)i").unwrap();
    assert_eq!(dd::proposals(&b).len(), 1);
    // nothing listens on this port: a request the grammar refuses must fail before the wire
    let c = Client::new(None, Some("http://127.0.0.1:9"));
    match c.dd_ask("? <>? (T)i %", None) {
        Err(dd::DdError::Refused(r)) => assert_eq!(r.code, "LINE_REFUSED"),
        other => panic!("expected the grammar's refusal, got {other:?}"),
    }
    match c.dd_listen("? <>? (T)i", 50, "10 minutes", None, |_| true) {
        Err(dd::DdError::Refused(r)) => assert_eq!(r.code, "LINE_REFUSED"),
        other => panic!("expected the duration's refusal, got {other:?}"),
    }
}

#[test]
fn the_door_answers_in_facts_or_refuses_by_name() {
    // the door answers in facts, as transmit (Langage § 4, SPEC § 10.2): the same lines for both
    let facts = json_at("../dieidos/vectors/receipt-facts/pangram.json");
    let (sent, _) = dd::receipt(&json!({"state": "served", "facts": facts})).unwrap();
    let got = dd::answer(&json!({"facts": facts, "rank": 7})).unwrap();
    assert_eq!(dd::lines(&got), dd::lines(&sent));
    assert_eq!(got, sent);
    assert_eq!(dd::answer(&json!({"refused": "OFFER_REFUSED"})).unwrap_err().code, "OFFER_REFUSED");
    let lines = "[service]   (Y)a <>t9:3 (T)i +h
";
    assert_eq!(dd::lines(&dd::answer(&json!({"dieidos": lines})).unwrap()), dd::lines(&dd::parse(lines).unwrap()));
}
