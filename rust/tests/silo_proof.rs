//! 1.v in Rust: the engine proves the silos. No network:
//! `engine` checks each request as the door does (`personal_graph.graph_checked`) and answers as `graph.rs` does.

use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};

use risen_learning::mapping::{prove_silos, silo_requests, Silo};
use serde_json::{json, Value};

fn engine(req: &Value, reference: Option<&str>) -> Value {
    let keys: BTreeSet<&str> = req.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["context", "deduced", "edges", "entries", "nodes", "ref", "type", "unreached"].into());
    let r = req["ref"].as_str().unwrap();
    assert!(r.len() == 32 && r.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
    let n = req["nodes"].as_u64().unwrap() as usize;
    let edges: Vec<(usize, usize)> = req["edges"].as_array().unwrap().iter()
        .map(|e| (e[0].as_u64().unwrap() as usize, e[1].as_u64().unwrap() as usize)).collect();
    assert!(edges.iter().all(|&(a, b)| a < n && b < n));
    assert_eq!(edges.iter().collect::<BTreeSet<_>>().len(), edges.len());
    let num = |k: &str| req[k].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect::<Vec<_>>();
    let (entries, unreached, deduced) = (num("entries"), num("unreached"), num("deduced"));
    assert!(!entries.is_empty() && unreached.len() <= 12 && !unreached.iter().any(|u| entries.contains(u)));
    assert!(deduced.iter().all(|&d| d < edges.len()));
    let reached = |walk: &dyn Fn(usize) -> bool| {
        let mut out: BTreeSet<usize> = entries.iter().copied().collect();
        let mut queue: VecDeque<usize> = out.iter().copied().collect();
        while let Some(m) = queue.pop_front() {
            for (i, &(a, b)) in edges.iter().enumerate() {
                if a == m && walk(i) && out.insert(b) {
                    queue.push_back(b);
                }
            }
        }
        out
    };
    let walked = reached(&|i| !deduced.contains(&i));
    let every = reached(&|_| true);
    let verdicts: Vec<Value> = unreached.iter().map(|u| {
        let word = if walked.contains(u) { "raised_hand" } else if every.contains(u) { "to_see" } else { "sure" };
        json!({"node": u, "word": word})
    }).collect();
    json!({"ref": reference.unwrap_or(r), "verdicts": verdicts})
}

/// main → total walked; total → add deduced; `old` and `lone` alone; `twin` reached by a walk.
fn facts() -> String {
    json!({"graph": [["main", "total", 1], ["main", "twin", 1]], "flows": [], "callers": [],
           "code": {"places": {"iTotal": "total"}, "deduced": [["iTotal", "add"]], "unreached": ["old", "lone", "add", "twin"]}})
        .to_string()
}

fn silo(id: &str, nature: &str, token: &str) -> Silo {
    (id.to_owned(), nature.to_owned(), token.to_owned())
}

#[test]
fn each_silo_gets_the_engines_word() {
    let asked = RefCell::new(Vec::new());
    let silos = [silo("c-old", "never_reached", "old"), silo("c-add", "never_reached", "add"),
                 silo("c-twin", "never_reached", "twin"), silo("c-prune", "pruning", "total")];
    let found = prove_silos(Some("personal"), |req| {
        asked.borrow_mut().push(req.clone());
        Ok(engine(&req, None))
    }, &facts(), &silos).unwrap();
    assert_eq!(found.proven, ["c-old"], "nothing of the graph reaches it: proven");
    assert_eq!(found.not_silo, ["c-twin"], "a walked call reaches it: not a silo");
    assert_eq!(found.to_look_at, ["c-add", "c-prune"], "only a deduced call, or another nature: to look at");
    assert!(found.unasked.is_none() && asked.borrow().len() == 1);
}

#[test]
fn nothing_names_anything() {
    let asked = silo_requests(&facts(), &["old".into(), "add".into()]).unwrap();
    let sent = asked[0].0.to_string();
    for name in ["old", "add", "total", "main", "twin", "lone", "iTotal"] {
        assert!(!sent.contains(&format!("\"{name}\"")), "only numbers cross: {sent}");
    }
    let mut kept = asked[0].1.clone();
    kept.sort();
    assert_eq!(kept, ["add", "main", "old", "total", "twin"], "the numbering stays here");
}

#[test]
fn one_request_of_twelve_the_others_said() {
    // one request; the others stay to look at, and it is said
    let many: Vec<String> = (0..30).map(|i| format!("f{i:02}")).collect();
    let asked = silo_requests(&facts(), &many).unwrap();
    assert_eq!(asked.iter().map(|(r, _)| r["unreached"].as_array().unwrap().len()).collect::<Vec<_>>(), [12]);
    let again = silo_requests(&facts(), &many).unwrap();
    assert_ne!(asked[0].0["ref"], again[0].0["ref"], "a ref for each request");
    let silos: Vec<Silo> = many.iter().map(|t| silo(&format!("c-{t}"), "never_reached", t)).collect();
    let mut count = 0;
    let found = prove_silos(Some("personal"), |req| { count += 1; Ok(engine(&req, None)) }, &facts(), &silos).unwrap();
    assert_eq!(count, 1);
    assert_eq!(found.unasked.as_deref(), Some("18 beyond the engine's 12 per request: not presented"));
}

/// Security: the edges' order is the facts' order, which may echo the files'; each group is drawn anew.
#[test]
fn the_edges_leave_in_a_drawn_order_within_each_group() {
    let chain: Vec<Value> = (0..20).map(|i| json!([format!("w{i:02}"), format!("w{:02}", i + 1), 1])).collect();
    let deduced: Vec<Value> = (0..10).map(|i| json!([format!("w{i:02}"), format!("d{i:02}")])).collect();
    let more = json!({"graph": chain, "flows": [], "callers": [], "code": {"places": {}, "deduced": deduced, "unreached": []}}).to_string();
    let mut seen = Vec::new();
    for _ in 0..2 {
        let asked = silo_requests(&more, &["w05x".into()]).unwrap();
        let (req, order) = &asked[0];
        let named: Vec<(String, String)> = req["edges"].as_array().unwrap().iter()
            .map(|e| (order[e[0].as_u64().unwrap() as usize].clone(), order[e[1].as_u64().unwrap() as usize].clone())).collect();
        assert_eq!(req["deduced"], json!((20..30).collect::<Vec<_>>()), "the deduced stay one range of indices");
        assert!(named[..20].iter().all(|(_, b)| b.starts_with('w')) && named[20..].iter().all(|(_, b)| b.starts_with('d')));
        seen.push((req["edges"].clone(), named));
    }
    assert_ne!(seen[0].0, seen[1].0, "two requests of the same graph never carry the same list of edges");
    assert_ne!(seen[0].1, seen[1].1, "nor the same order of edges, read back in the code's names");
    let sorted = |v: &[(String, String)]| { let mut s = v.to_vec(); s.sort(); s == v };
    assert!(!sorted(&seen[0].1[..20]) || !sorted(&seen[1].1[..20]), "the facts' order does not leave");
}

#[test]
fn without_an_entry_nothing_is_presented() {
    let bare = json!({"graph": [], "flows": [], "callers": [], "code": {"places": {}, "deduced": [], "unreached": ["old"]}}).to_string();
    let found = prove_silos(Some("personal"), |_| panic!("nothing is presented"), &bare, &[silo("c-old", "never_reached", "old")]).unwrap();
    assert!(found.proven.is_empty() && found.to_look_at == ["c-old"] && found.unasked.is_some());
}

#[test]
fn only_on_the_developers_own_space_and_only_its_own_answer() {
    let one = [silo("c-old", "never_reached", "old")];
    let off = prove_silos(Some("firm"), |req| Ok(engine(&req, None)), &facts(), &one).unwrap_err();
    assert_eq!(off.code, "NOT_HELD");
    let wrong = prove_silos(Some("personal"), |req| Ok(engine(&req, Some(&"0".repeat(32)))), &facts(), &one).unwrap_err();
    assert_eq!(wrong.code, "OUT_REFUSED");
}
