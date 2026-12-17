use risen_learning_core::presentation::{graph_reply, silo_requests, trial_games, NODES, VERDICTS};
use serde_json::json;

#[test]
fn graph_names_stay_local_and_only_one_batch_is_requested() {
    let facts = json!({"graph":[["private_entry","private_call"]]}).to_string();
    let mut ids: Vec<_> = (0..=VERDICTS).map(|i| format!("private_{i}")).collect();
    let requests = silo_requests(&facts, &ids).unwrap();
    assert_eq!(requests.len(), 1);
    let (request, names) = &requests[0];
    assert!(!request.to_string().contains("private_"));
    assert!(names.contains(&ids[0]));
    assert_eq!(request["unreached"].as_array().unwrap().len(), VERDICTS);
    ids.extend((0..NODES).map(|i| format!("extra_{i}")));
    assert!(silo_requests(&facts, &ids).unwrap().is_empty());
}

#[test]
fn a_reply_cannot_decide_another_request_or_an_unasked_node() {
    let req = json!({"ref":"current", "unreached":[0]});
    let names = ["a".to_owned(), "b".to_owned()];
    let head = [("a".into(), "first".into()), ("b".into(), "other".into())];
    let read = |got| {
        graph_reply(
            &req,
            &names,
            &got,
            &head,
            vec!["first".into(), "other".into()],
        )
    };
    assert!(read(json!({"ref":"stale","verdicts":[]})).is_none());
    let yes = json!({"node":0,"word":"sure"});
    assert!(read(json!({"ref":"current","verdicts":[yes,yes]})).is_none());
    let result = read(json!({"ref":"current","verdicts":[yes,{"node":1,"word":"sure"}]})).unwrap();
    assert_eq!(result["proven"], json!(["first"]));
    assert_eq!(result["to_look_at"], json!(["other"]));
}

#[test]
fn too_many_trials_or_steps_never_send_a_partial_game() {
    let row = (
        "trial".to_string(),
        "token".to_string(),
        "shape".to_string(),
    );
    let rows: Vec<_> = (0..33)
        .map(|i| (i.to_string(), row.1.clone(), row.2.clone()))
        .collect();
    assert!(trial_games(&rows, &Default::default()).0.is_none());
    assert!(trial_games(&vec![row; 257], &Default::default())
        .0
        .is_none());
}

#[test]
fn game_uses_fresh_references_numeric_moves_and_only_a_final_verdict() {
    let rows = [
        (
            "private_trial".into(),
            "private_first".into(),
            "number".into(),
        ),
        (
            "private_trial".into(),
            "private_second".into(),
            "number".into(),
        ),
    ];
    let verdicts = [("private_trial".into(), true)].into_iter().collect();
    let make = || trial_games(&rows, &verdicts).0.unwrap().request;
    let request = make();
    assert!(!request.to_string().contains("private_"));
    let game = &request["games"][0];
    assert!(game["ref"].is_string());
    assert_eq!(request["present"], game["ref"]);
    assert_ne!(make()["present"], request["present"]);
    let steps = game["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    assert!(steps.iter().all(|s| s["moves"][0].is_u64()));
    assert_ne!(steps[0]["moves"], steps[1]["moves"]);
    assert_eq!(steps[0]["won"], false);
    assert_eq!(steps[1]["won"], true);
}
