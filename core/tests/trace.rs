//! A trail's table, read on this machine (question 19): the rows are the public verifier's rows.

use risen_learning_core::trace::{rows, table, table_json};

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn lane() -> (Vec<u8>, serde_json::Value) {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../vectors/vectors-v1.json");
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    let lane = v["trust_lane"].clone();
    (unhex(lane["aimer_hex"].as_str().unwrap()), lane)
}

#[test]
fn the_rows_are_the_verifiers_rows() {
    let (data, lane) = lane();
    let got: Vec<serde_json::Value> = rows(&data)
        .unwrap()
        .into_iter()
        .map(|r| serde_json::json!([r.key, r.world, r.action, r.reward]))
        .collect();
    assert_eq!(serde_json::Value::Array(got), lane["trace_rows"]);
}

#[test]
fn the_table_reads_rank_outcome_confidence() {
    let (data, lane) = lane();
    let t = table(&data).unwrap();
    assert_eq!(t.len(), lane["trace_rows"].as_array().unwrap().len());
    for (i, l) in t.iter().enumerate() {
        assert_eq!(l.rank, i);
        assert_eq!(l.outcome as f64, lane["trace_rows"][i][3].as_f64().unwrap());
    }
}

#[test]
fn a_truncated_or_foreign_file_is_refused_by_name() {
    let (data, _) = lane();
    assert!(rows(&data[..data.len() / 2]).is_err());
    assert!(rows(b"NOPE............").is_err());
    let mut empty = b"AIMR".to_vec();
    empty.extend(3u32.to_le_bytes());
    empty.extend([0u8; 8]);
    assert_eq!(rows(&empty).unwrap(), vec![]);
}

#[test]
fn the_bindings_door_gives_the_same_table() {
    let (data, lane) = lane();
    let t: serde_json::Value = serde_json::from_str(&table_json(&data).unwrap()).unwrap();
    assert_eq!(t.as_array().unwrap().len(), lane["trace_rows"].as_array().unwrap().len());
    assert_eq!(t[0]["rank"], 0);
}

/// A trail's container as the engine writes it: one TRCE chunk, an empty key, the confidence as the world, the
/// mark as the action (0 an act, `r + 1` the rectification of rank `r`), the outcome as the reward.
fn trail_file(rows: &[(f32, u32, f32)]) -> Vec<u8> {
    let mut p = Vec::new();
    for v in [rows.len() as u32, 0, 1, 0] {
        p.extend(v.to_le_bytes());
    }
    for (c, mark, o) in rows {
        p.extend(c.to_le_bytes());
        p.extend(mark.to_le_bytes());
        p.extend(o.to_le_bytes());
    }
    let mut f = b"AIMR".to_vec();
    for v in [3u32, 1, 0] {
        f.extend(v.to_le_bytes());
    }
    f.extend(b"TRCE");
    f.extend((p.len() as u64).to_le_bytes());
    f.extend(0u32.to_le_bytes());
    f.extend(p);
    f
}

#[test]
fn a_trail_s_rectification_names_the_act_it_rectifies() {
    let t = table(&trail_file(&[(1.0, 0, 1.0), (0.5, 0, -1.0), (1.0, 2, 1.0)])).unwrap();
    assert_eq!(t.iter().map(|l| (l.rank, l.outcome, l.rectifies)).collect::<Vec<_>>(),
               vec![(0, 1, None), (1, -1, None), (2, 1, Some(1))]);
    assert_eq!(t[1].confidence, Some(0.5));
    let j: serde_json::Value = serde_json::from_str(&table_json(&trail_file(&[(1.0, 1, 0.0)])).unwrap()).unwrap();
    assert_eq!(j, serde_json::json!([{"rank": 0, "outcome": 0, "confidence": 1.0, "rectifies": 0}]));
}

#[test]
fn a_lane_with_an_ontology_rectifies_nothing() {
    let (data, _) = lane();
    assert!(table(&data).unwrap().iter().all(|l| l.rectifies.is_none()));
}
