use risen_learning_core::{
    map::Facts,
    presentation::{prepare, reply},
};
use serde_json::{json, Value};

fn view(f: &Facts) -> Value {
    serde_json::from_str(&f.to_json()).unwrap()
}

fn base() -> Facts {
    let mut f = Facts::default();
    f.salt_mark = Some("0123456789abcdef".into());
    f.ideas.insert("shared".into(), 5);
    f
}

#[test]
fn additive_over_one_base_in_any_order() {
    let f = base();
    let mut parts = Vec::new();
    for i in 0..100 {
        let mut branch = f.clone();
        branch.ideas.insert("shared".into(), 6);
        branch.graph.insert(("shared".into(), i.to_string()), 1);
        parts.push((i.to_string(), view(&branch)));
    }
    let merge = |p| prepare("batch", &json!([view(&f), p]).to_string()).unwrap();
    let first = merge(parts.clone());
    parts.reverse();
    parts.push(parts[0].clone());
    assert_eq!(first, merge(parts.clone()));
    let got = Facts::from_json(&first).unwrap();
    assert_eq!(got.ideas["shared"], 105);
    assert_eq!(got.graph.len(), 100);
    parts[0].1["ideas"]["shared"] = json!(8);
    assert!(prepare("batch", &json!([view(&f), parts]).to_string()).is_none());
}

#[test]
fn incompatible_branches_are_not_additive() {
    let f = base();
    let mut a = view(&f);
    a["results"] = json!([["one", "input", "left"]]);
    for (field, value) in [
        ("extra", json!(true)),
        ("ideas", json!({})),
        ("ideas", json!({"shared":4})),
        ("salt_mark", json!("different")),
        ("revision", json!("new")),
        ("results", json!([["one", "input", "right"]])),
    ] {
        let mut b = view(&f);
        b[field] = value;
        assert!(prepare("batch", &json!([view(&f), [["1", a], ["2", b]]]).to_string()).is_none());
    }
}

#[test]
fn a_shared_entry_does_not_hide_the_failed_branch() {
    let answer = json!({"simulation":{"episodes":2,"lesson":4,"proposals":[{"moves":[0,1],"seen":false,"won":false},{"moves":[0,2],"seen":false,"won":false}]}});
    let games = json!({"games":[{"steps":[{"moves":[0]},{"moves":[1],"won":true}]},
                                {"steps":[{"moves":[0]},{"moves":[2],"won":false}]}]});
    let names = ["enter", "passed", "failed"];
    let result = reply("game", &json!([answer, {}, names, games]).to_string()).unwrap();
    assert!(result.find("failed").unwrap() < result.find("passed").unwrap());
}

#[test]
fn advice_uses_only_final_verdict_and_keeps_every_suggestion() {
    let got = json!({"simulation":{"episodes":2,"lesson":3,"proposals":[{"moves":[0],"seen":false,"won":false},{"moves":[1],"seen":false,"won":false},{"moves":[2],"seen":false,"won":false}]}});
    let request = json!({"games":[{"steps":[{"moves":[0],"won":false},{"moves":[0],"won":true}]},
                                  {"steps":[{"moves":[2],"won":false}]}]});
    let names = ["alpha-first", "beta-second", "zzz-failed"];
    let show = |x: Value| reply("game", &x.to_string()).unwrap();
    let plain = show(json!([got, {}, names]));
    let ranked = show(json!([got, {}, names, request]));
    assert!(plain.find("second").unwrap() < plain.find("failed").unwrap());
    assert!(ranked.find("failed").unwrap() < ranked.find("first").unwrap());
    assert!(ranked.find("first").unwrap() < ranked.find("second").unwrap());
    let sorted = |s: &str| {
        let mut lines: Vec<String> = serde_json::from_str(s).unwrap();
        lines.sort();
        lines
    };
    assert_eq!(sorted(&plain), sorted(&ranked));
}

#[test]
fn similar_counts_are_checked_before_suggestions_are_shown() {
    let step = json!({"moves":[0],"won":false});
    let request = json!({"present":"now","games":[
        {"ref":"now","steps":[step,step]},
        {"ref":"a","steps":[step,step,{"moves":[0],"won":true}]},
        {"ref":"b","steps":[step,step,step]}]});
    let mut got = json!({"anticipation":{"word":"silence","source":"similar","passed":1,"failed":1},
        "simulation":{"episodes":2,"lesson":2,"proposals":[{"moves":[0],"seen":false,"won":false}]}});
    let show = |g: &Value| reply("game", &json!([g, {}, ["check"], request]).to_string()).unwrap();
    assert!(show(&got).contains("Similar trials ended differently: 1 passed, 1 failed."));
    got["anticipation"]["failed"] = json!(2);
    assert_eq!(show(&got), "[]");
    got["anticipation"]["failed"] = json!(1);
    got["simulation"]["lesson"] = json!(9);
    assert_eq!(show(&got), "[]");
    got["simulation"]["lesson"] = json!(2);
    for bad in [json!(-1),json!(true),json!(2),json!(null)] {
        got["anticipation"]["failed"] = bad;
        assert_eq!(show(&got), "[]");
    }
    got["anticipation"]["failed"] = json!(1);
    got["simulation"]["proposals"][0]["moves"] = json!([0,2]);
    assert_eq!(show(&got), "[]");
}

#[test]
fn similar_counts_read_the_engines_window_when_none_is_named() {
    let step = json!({"moves":[0],"won":false});
    let won = json!({"moves":[0],"won":true});
    // a present of three steps: at two steps, a trial of three can follow it; at three, it could not
    let request = json!({"present":"now","games":[
        {"ref":"now","steps":[step,step,step]},
        {"ref":"a","steps":[step,step,won]},
        {"ref":"b","steps":[step,step,step]}]});
    let got = json!({"anticipation":{"word":"silence","source":"similar","passed":1,"failed":1},
        "simulation":{"episodes":3,"lesson":3,"proposals":[]}});
    let show = |r: &Value| reply("game", &json!([got, {}, ["check"], r]).to_string()).unwrap();
    assert!(show(&request).contains("Similar trials ended differently: 1 passed, 1 failed."));
    let mut three = request.clone();
    three["window"] = json!(3);
    assert_eq!(show(&three), "[]");
    // a present of five steps: the window is four, so a trial of four cannot follow it; at two named, it can
    let five = json!({"present":"now","games":[
        {"ref":"now","steps":[step,step,step,step,step]},
        {"ref":"a","steps":[step,step,step,won]},
        {"ref":"b","steps":[step,step,step,step]}]});
    assert_eq!(show(&five), "[]");
    let mut two = five.clone();
    two["window"] = json!(2);
    assert!(show(&two).contains("Similar trials ended differently: 1 passed, 1 failed."));
    // and a window never grows past four
    let long = json!({"present":"now","games":[
        {"ref":"now","steps":vec![step.clone(); 30]},
        {"ref":"a","steps":[step,step,step,step,won]},
        {"ref":"b","steps":[step,step,step,step,step]}]});
    assert!(show(&long).contains("Similar trials ended differently: 1 passed, 1 failed."));
}

#[test]
fn an_unknown_verdict_never_becomes_a_lost_trial() {
    let rows = [("a".to_string(),"f".to_string(),"number".to_string())];
    let (game, reason) = risen_learning_core::presentation::trial_games(&rows, &Default::default());
    assert!(game.is_none());
    assert!(reason.unwrap().contains("unknown"));
}

#[test]
fn a_win_needs_the_actual_step() {
    let request = json!({"games":[{"ref":"a","steps":[{"won":false},{"won":false}]}]});
    let a = json!({"word":"analogue","game":"a","at":1,"won":true,"in":1});
    let got = json!({"anticipation":a});
    assert_eq!(reply("game",&json!([got,{"a":"trial"},["name"],request]).to_string()).unwrap(),"[]");
}

#[test]
fn a_position_the_door_would_refuse_is_not_said() {
    let (step, won) = (json!({"moves":[0],"won":false}), json!({"moves":[0],"won":true}));
    let request = json!({"present":"now","games":[
        {"ref":"now","steps":vec![step.clone(); 5]},
        {"ref":"a","steps":[step,step,step,step,step,won]}]});
    let said = |game: &str, at: u64, request: &Value| {
        let a = if game == "a" { json!({"word":"analogue","game":game,"at":at,"won":true,"in":6-at}) } else { json!({"word":"analogue","game":game,"at":at,"won":false}) };
        let got = json!({"anticipation":a});
        reply("game",&json!([got,{"a":"trial","now":"present"},["name"],request]).to_string()).unwrap() != "[]"
    };
    // the window is four steps here: the present game but its first one
    assert_eq!((0..6).filter(|at| said("a", *at, &request)).collect::<Vec<_>>(), [4, 5], "a full window before it");
    assert!((0..5).all(|at| !said("now", at, &request)), "the present is never compared with itself");
    let mut named = request.clone();
    named["window"] = json!(2);
    assert_eq!((0..5).filter(|at| said("now", *at, &named)).collect::<Vec<_>>(), [2, 3]);
}

#[test]
fn the_cap_is_visible_when_there_are_more_functions() {
    let names: Vec<_> = (0..13).map(|i| format!("name{i}")).collect();
    let proposals: Vec<_> = (0..12).map(|i| json!({"moves":[i],"seen":false,"won":false})).collect();
    let got = json!({"simulation":{"episodes":1,"lesson":1,"proposals":proposals}});
    for n in [12,13] {
        let output = reply("game", &json!([got,{},&names[..n]]).to_string()).unwrap();
        assert_eq!(output.contains("partial"), n > 12);
    }
}
