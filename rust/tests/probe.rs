//! The probes' fingerprints, against the vectors every language reads. No network.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use risen_learning::probe::{fingerprint, shape, Bytes, Opaque, Probed, Salt, Tree};
use serde_json::Value;

fn vectors() -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../vectors/probe-fingerprints-v1.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn salt(v: &Value) -> Salt {
    Salt::from_hex(v["salt"].as_str().unwrap()).unwrap()
}

/// A Rust value from a vector's `native` description, as the tree a Rust value of that kind gives.
fn native(d: &Value) -> Tree {
    match d {
        Value::Array(items) => items.iter().map(native).collect::<Vec<Tree>>().tree(),
        Value::Object(o) => {
            if let Some(f) = o.get("$float").and_then(Value::as_str) {
                return match f {
                    "nan" => f64::NAN,
                    "inf" => f64::INFINITY,
                    "-inf" => f64::NEG_INFINITY,
                    "-0" => -0.0,
                    other => other.parse().unwrap(),
                }
                .tree();
            }
            if let Some(i) = o.get("$int").and_then(Value::as_str) {
                return i.parse::<u128>().unwrap().tree();
            }
            if let Some(hex) = o.get("$bytes").and_then(Value::as_str) {
                let bytes: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
                return Bytes(&bytes).tree();
            }
            if let Some(pairs) = o.get("$map").and_then(Value::as_array) {
                return Tree::Map(pairs.iter().map(|p| (native(&p[0]), native(&p[1]))).collect());
            }
            if let Some(items) = o.get("$set").and_then(Value::as_array) {
                return items.iter().map(|x| x.as_str().unwrap().to_owned()).collect::<BTreeSet<String>>().tree();
            }
            o.iter().map(|(k, v)| (k.clone(), native(v))).collect::<BTreeMap<String, Tree>>().tree()
        }
        other => other.tree(), // null, a boolean, an integer, text
    }
}

#[test]
fn every_case_holds_for_its_tree_and_for_its_rust_value() {
    let v = vectors();
    let salt = salt(&v);
    for case in v["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let tree = Tree::from_json(&case["tree"].to_string()).unwrap();
        assert_eq!(fingerprint(&tree, &salt), case["fingerprint"].as_str().unwrap(), "the tree of {name}");
        assert_eq!(shape(&tree), case["shape"].as_str().unwrap(), "the tree of {name}");
        if let Some(n) = case.get("native") {
            let value = native(n);
            assert_eq!(fingerprint(&value, &salt), case["fingerprint"].as_str().unwrap(), "the Rust value of {name}");
            assert_eq!(shape(&value), case["shape"].as_str().unwrap(), "the Rust value of {name}");
        }
    }
}

#[test]
fn rust_values_agree_with_one_another() {
    let salt = salt(&vectors());
    assert_eq!(fingerprint(&3, &salt), fingerprint(&3.0, &salt));
    assert_eq!(fingerprint(&3u8, &salt), fingerprint(&3i128, &salt));
    assert_eq!(fingerprint(&(1, "a", None::<u8>), &salt), fingerprint(&serde_json::json!([1, "a", null]), &salt));
    assert_ne!(fingerprint(&true, &salt), fingerprint(&1, &salt));
    assert_ne!(fingerprint("ab", &salt), fingerprint(&Bytes(b"ab"), &salt));
    let ordered: BTreeMap<&str, i32> = [("a", 1), ("b", 2)].into();
    let hashed: HashMap<&str, i32> = [("b", 2), ("a", 1)].into();
    assert_eq!(fingerprint(&ordered, &salt), fingerprint(&hashed, &salt));
    assert_eq!(shape(&Opaque("Connection")), "o");
    assert_eq!(shape(&vec![Some(1.5), None]), "l[f|n]");
}

#[test]
fn another_salt_is_another_fingerprint() {
    let a = Salt::from_hex("000102030405060708090a0b0c0d0e0f").unwrap();
    let b = Salt::from_hex(&"11".repeat(16)).unwrap();
    assert_ne!(fingerprint(&3, &a), fingerprint(&3, &b));
    assert_eq!(Salt::from_hex("00ff").err().map(|r| r.name()), Some("SALT_MALFORMED"));
}
