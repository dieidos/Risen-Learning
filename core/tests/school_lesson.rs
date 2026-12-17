//! A school's signed lesson (CONCEPTION-SCEAU-ECOLE § 8), against the vectors the engine and the three SDKs read. The
//! key is RFC 8032 § 7.1 TEST 1: a published test key, never the service's.
use risen_learning_core::rest::{lesson_binding, verified_lesson, SCHOOL_LESSON_KEYS};
use serde_json::Value;

fn vectors() -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../vectors/school-lesson-v4.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn hex(s: &Value) -> Vec<u8> {
    let s = s.as_str().unwrap();
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn keys(v: &Value) -> Vec<(u8, [u8; 32])> {
    let key: [u8; 32] = hex(&v["test_key"]["public_hex"]).try_into().unwrap();
    vec![(v["test_key"]["kid"].as_u64().unwrap() as u8, key)]
}

#[test]
fn every_valid_lesson_holds_and_gives_its_binding() {
    let v = vectors();
    for l in v["valid"].as_array().unwrap() {
        let binding = verified_lesson(&hex(&l["lesson_hex"]), l["rank"].as_u64().unwrap(), &keys(&v)).unwrap();
        assert_eq!(binding.to_vec(), hex(&v["binding"]["sha256_hex"]), "{}", l["name"]);
    }
}

#[test]
fn every_refused_lesson_is_refused_by_its_name() {
    let v = vectors();
    for l in v["refused"].as_array().unwrap() {
        let said = verified_lesson(&hex(&l["lesson_hex"]), 1, &keys(&v)).unwrap_err().name();
        assert_eq!(said, l["code"].as_str().unwrap(), "{}", l["name"]);
    }
}

#[test]
fn a_lesson_at_another_rank_or_without_its_key_is_refused() {
    let v = vectors();
    let one = hex(&v["valid"][0]["lesson_hex"]);
    assert_eq!(verified_lesson(&one, 2, &keys(&v)).unwrap_err().name(), "SCHOOL_BLOCK_REFUSED");
    assert_eq!(verified_lesson(&one, 1, &[]).unwrap_err().name(), "SCHOOL_KEY_UNKNOWN");
}

#[test]
fn the_published_test_key_is_never_pinned() {
    // RFC 8032 TEST 1 signs the vectors, never a lesson the SDK keeps
    let v = vectors();
    let test: [u8; 32] = hex(&v["test_key"]["public_hex"]).try_into().unwrap();
    assert!(SCHOOL_LESSON_KEYS.iter().all(|(_, k)| *k != test));
    let one = hex(&v["valid"][0]["lesson_hex"]);
    assert!(verified_lesson(&one, 1, SCHOOL_LESSON_KEYS).is_err(), "a test-signed lesson never holds on the pinned list");
}

#[test]
fn the_binding_is_read_from_a_kept_lesson_s_header() {
    let v = vectors();
    let one = hex(&v["valid"][0]["lesson_hex"]);
    assert_eq!(lesson_binding(&one).unwrap().to_vec(), hex(&v["binding"]["sha256_hex"]));
    assert_eq!(lesson_binding(&one[..44]), None);
}
