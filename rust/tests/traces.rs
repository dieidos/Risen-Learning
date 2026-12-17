//! `traces::follow` and `Client::traces` against a stand-in cabinet's door (no network) — the Python
//! client's own test (`python/test_traces.py`): the request `traces`, one page per answer, every page followed;
//! codes only; the door's refusals by their names; the instants in UTC milliseconds; the table at the developer's.

use risen_learning::traces::{follow, instant_ms, Traces};
use risen_learning::Error;
use serde_json::{json, Value};

const COLUMNS: [&str; 9] = ["seq", "rank", "sealed_at", "op", "id", "agent_id", "idea_id", "verb_id", "action"];

fn lines() -> Vec<Value> {
    (0..7i64).map(|s| json!([s, s, 1000 * s, "put", format!("tr-{s:016x}"), "ag-00000000000000aa", "26", "9", "intention"])).collect()
}

/// A cabinet's door: one page per request, after the last seq served.
fn door(asked: &mut Vec<Value>) -> impl FnMut(Value) -> Result<Value, Error> + '_ {
    move |req: Value| {
        asked.push(req.clone());
        let after = req["after"].as_i64();
        let page = req["page"].as_u64().unwrap() as usize;
        let rest: Vec<Value> = lines().into_iter().filter(|r| after.map_or(true, |a| r[0].as_i64().unwrap() > a)).collect();
        let served: Vec<Value> = rest.iter().take(page).cloned().collect();
        let next = if rest.len() > page { served.last().unwrap()[0].clone() } else { Value::Null };
        Ok(json!({"schema": "traces-codes/1", "columns": COLUMNS, "rows": served, "next": next}))
    }
}

#[test]
fn every_page_is_followed_each_line_once_in_order() {
    let mut asked = Vec::new();
    let t = follow(door(&mut asked), None, 3).unwrap();
    assert_eq!(t.records().iter().map(|r| r["seq"].as_i64().unwrap()).collect::<Vec<_>>(), (0..7).collect::<Vec<_>>());
    assert_eq!(asked.iter().map(|a| (a["type"].clone(), a["after"].clone(), a["page"].clone())).collect::<Vec<_>>(),
               vec![(json!("traces"), Value::Null, json!(3)), (json!("traces"), json!(2), json!(3)), (json!("traces"), json!(5), json!(3))]);
    assert_eq!((t.len(), t.schema.as_str(), t.columns.len()), (7, "traces-codes/1", 9));
    assert!(t.records().iter().all(|r| r.keys().cloned().collect::<Vec<_>>().len() == COLUMNS.len()), "codes only");
}

#[test]
fn the_instant_crosses_as_utc_milliseconds_and_none_adds_no_field() {
    let mut asked = Vec::new();
    follow(door(&mut asked), Some(instant_ms("2026-11-01T00:00:00Z").unwrap()), 5000).unwrap();
    assert_eq!(asked[0]["sealed_before"], json!(1_793_491_200_000i64));
    let mut asked = Vec::new();
    follow(door(&mut asked), None, 5000).unwrap();
    assert!(asked[0].get("sealed_before").is_none());
}

#[test]
fn instants_day_offset_fraction_and_no_offset_is_utc() {
    assert_eq!(instant_ms("1970-01-02").unwrap(), 86_400_000);
    assert_eq!(instant_ms("1970-01-01T01:00:00+01:00").unwrap(), 0);
    assert_eq!(instant_ms("1970-01-01T00:00:02").unwrap(), 2000);
    assert_eq!(instant_ms("1970-01-01T00:00:02.5Z").unwrap(), 2500);
    assert_eq!(instant_ms("2026-11-01").unwrap(), 1_793_491_200_000);
    assert_eq!(instant_ms("1969-12-31T23:00:00-01:00").unwrap(), 0);
    for bad in ["hier", "2026-13-01", "2026-11-01T25:00", "2026-1-1"] {
        assert_eq!(instant_ms(bad).unwrap_err().code, "INSTANT", "{bad}");
    }
}

#[test]
fn the_doors_refusal_and_broken_pages_come_back_by_their_names() {
    for code in ["TRACES_DIRECTION_ONLY", "TRACES_ON_THE_POST"] {
        let refused = |_: Value| Err(Error { code: code.into(), message: "the door refuses this lane".into() });
        assert_eq!(follow(refused, None, 10).unwrap_err().code, code);
    }
    let mut n = 0;
    let moved_columns = |_: Value| { n += 1; Ok(json!({"columns": if n == 1 { json!(["seq"]) } else { json!(["other"]) }, "rows": [[n]], "next": n})) };
    assert_eq!(follow(moved_columns, None, 1).unwrap_err().code, "ENGINE");
    let stuck = |_: Value| Ok(json!({"columns": ["seq"], "rows": [[1]], "next": 1}));
    assert_eq!(follow(stuck, None, 1).unwrap_err().code, "ENGINE");
    assert_eq!(follow(|_: Value| Ok(json!({})), None, 0).unwrap_err().code, "PAGE");
}

#[test]
fn csv_and_columns_for_arrow() {
    let t = Traces { columns: vec!["seq".into(), "action".into()], rows: vec![vec![json!(1), json!("a,b")], vec![json!(2), Value::Null]], schema: "traces-codes/1".into() };
    assert_eq!(t.to_csv(), "# traces-codes/1\r\nseq,action\r\n1,\"a,b\"\r\n2,\r\n");
    assert_eq!(Value::Object(t.columns_of()), json!({"seq": [1, 2], "action": ["a,b", null]}));
}

#[test]
fn a_32_bit_confidence_is_written_as_its_shortest_decimal_as_in_python_and_typescript() {
    // essai DS,: 0.8 kept as an f32 came out 0.800000011920929; only the text changes
    let t = Traces {
        columns: vec!["confidence".into()],
        rows: vec![vec![json!(f64::from(0.8_f32))], vec![json!(0.1 + 0.2)], vec![json!(1)]],
        schema: "traces-codes/1".into(),
    };
    assert_eq!(t.to_csv(), "# traces-codes/1\r\nconfidence\r\n0.8\r\n0.30000000000000004\r\n1\r\n");
}
