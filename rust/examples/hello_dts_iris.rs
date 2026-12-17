//! Hello, data scientist world, on Iris: create an iris. Fisher's 150 flowers teach a school, a new flower asks it —
//! the Rust port of the Python `hello_dts_iris.py`.
//!
//!     cargo run --example hello_dts_iris --features secure-store   through the door https://ai.dieidos.io: you sign in with Google or Microsoft
//!     cargo test --test hello_dts_iris -- --nocapture          the same journey against the stand-in door of the tests
//!
//!     floor iris     iris.csv read under its sha256; 150 flowers teach the school; a created iris asks it; on the wire
//!     floor trail    the school's answers checked against the species and kept: write, read, deliberate, decide
//!     floor + 4      the administration parameters: token, session, trail, endpoint
//!     floor +        refusals before the wire, the encrypted file, forget
//!
//! The twelve parameters, on Iris. Run by hand, it goes through the real door to the engine, as all of the SDK does, and
//! falls back on nothing; under the tests, the stand-in of `tests/hello_common` plays the door, on the loopback. The measure on held-out flowers is in DATA-SCIENTISTS.md.

#[path = "door_steps/mod.rs"]
pub mod door_steps;

use door_steps::{Journey, Way};
use risen_learning::{Ask, Moment, School};
use serde_json::Value;

// Fisher's irises, shipped once for the three languages (`python/examples/data/`, source and licence in IRIS-SOURCE.md)
const IRIS_CSV: &[u8] = include_bytes!("data/iris.csv");
const IRIS_SHA256: &str = "0fed2a99db77ec533a62dc66894d3ec6df3b58b6a8f3cf4a6b47e4086b7f97dc";
const SPECIES: [&str; 3] = ["Iris-setosa", "Iris-versicolor", "Iris-virginica"]; // Actions 1, 2, 3, in this order
const AXES: [&str; 4] = ["sepal length", "sepal width", "petal length", "petal width"];
const ORIGIN: &str = "lived"; // every moment's origin: never a flower's row, never its species

/// The 150 flowers in centimetres, each with its Action number: read only if the bytes' sha256 is the published one.
fn iris_measures(raw: &[u8]) -> Result<Vec<([f32; 4], usize)>, String> {
    let found: String = ring::digest::digest(&ring::digest::SHA256, raw).as_ref().iter().map(|b| format!("{b:02x}")).collect();
    if found != IRIS_SHA256 {
        return Err(format!("IRIS_ALTERED: sha256 {found}, not {IRIS_SHA256}: nothing is read"));
    }
    Ok(std::str::from_utf8(raw).unwrap().lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| {
        let cells: Vec<&str> = l.split(',').collect();
        let cm = [0, 1, 2, 3].map(|d| cells[d].parse::<f32>().unwrap());
        (cm, SPECIES.iter().position(|s| *s == cells[4]).unwrap() + 1)
    }).collect())
}

/// An answer of the school as the Python prints it: its Action's number, or 'Silence'.
fn said(advice: &[Option<usize>]) -> String {
    let cases: Vec<String> = advice.iter().map(|a| a.map_or("'Silence'".to_owned(), |a| a.to_string())).collect();
    format!("[{}]", cases.join(", "))
}

/// A flower to ask the school about: seat 0, its traits, the three species allowed.
fn ask(traits: Vec<f32>) -> Ask {
    Ask { seat: 0, traits, allowed: vec![1, 2, 3], ..Default::default() }
}

/// An answer checked against the flower's species: 0 a silence, 1 the species, -1 another one.
fn checked(answer: Option<usize>, species: usize) -> i8 {
    answer.map_or(0, |a| if a == species { 1 } else { -1 })
}

/// The four measures brought to [0, 1] by the 150 flowers' smallest and largest value.
fn iris_scale(rows: &[([f32; 4], usize)]) -> impl Fn(&[f32; 4]) -> Vec<f32> {
    let lo = [0, 1, 2, 3].map(|d| rows.iter().map(|(x, _)| x[d]).fold(f32::INFINITY, f32::min));
    let hi = [0, 1, 2, 3].map(|d| rows.iter().map(|(x, _)| x[d]).fold(f32::NEG_INFINITY, f32::max));
    move |cm| (0..4).map(|d| ((cm[d] - lo[d]) / (hi[d] - lo[d])).clamp(0.0, 1.0)).collect()
}

/// The journey, on the door `way` goes through.
pub fn journey(way: &Way) {
    let mut j = Journey::new("Hello, data scientist world, on Iris");
    door_steps::tell(way, concat!("the four measures' names once, then numbers: the measures of Fisher's public iris ",
                                  "dataset; your outcomes and confidences. No species name."), 24);
    let rl = (way.sign_in)();
    let (iris, answers, other) = (way.name("iris"), way.name("iris-answers"), way.name("other"));

    j.floor("floor iris (create an iris: four measures, three species)");
    let flowers = iris_measures(IRIS_CSV).expect("invalid bundled Iris data");
    let to_traits = iris_scale(&flowers);
    let garden = rl.trail(&iris).unwrap();

    j.step("iris.csv is read only under its published sha256; another copy is refused by name", || {
        assert_eq!(flowers.len(), 150);
        let altered = String::from_utf8(IRIS_CSV.to_vec()).unwrap().replacen("5.1,3.5", "5.1,3.6", 1);
        assert!(iris_measures(altered.as_bytes()).unwrap_err().starts_with("IRIS_ALTERED"));
    });

    let day: Vec<Moment> = flowers.iter().map(|(cm, species)| Moment {
        seat: 0, traits: to_traits(cm), action: *species, allowed: vec![1, 2, 3], reward: 1.0, origin: ORIGIN.into(), ..Default::default()
    }).collect();

    j.step("the measures are the traits, the species the Actions 1, 2, 3: 150 flowers teach the school", || {
        garden.write_school(&School { axes: AXES.map(String::from).to_vec(), actions: vec![1, 2, 3], ..Default::default() }).unwrap();
        garden.write_day(&day).unwrap();
    });

    j.step("create an iris, the sepal of flower 100 and the petal of flower 0: a species, or silence", || {
        let created = [flowers[100].0[0], flowers[100].0[1], flowers[0].0[2], flowers[0].0[3]];
        let advice = garden.deliberate_moments(&[ask(to_traits(&created))]).unwrap().advice;
        assert!(advice.len() == 1 && advice[0].is_none_or(|a| (1..=3).contains(&a)));
        let answer = advice[0].map_or("Silence".to_owned(), |a| a.to_string());
        println!("    {created:?} cm: {answer} ({} advice)", way.door());
    });

    j.step("on the wire: the four measures' names once, then numbers only; no flower's row, no species name", || {
        // the stand-in door read what crossed; on the real door, what this journey composed and handed to the SDK
        let composed = vec![serde_json::json!({"receipt": [AXES]}), serde_json::json!({"receipt": day.iter()
            .map(|m| serde_json::json!([m.seat, m.traits, m.action, m.allowed, m.reward, m.origin])).collect::<Vec<_>>()})];
        let asked = if way.stand_in { way.asked.lock().unwrap().clone() } else { composed };
        let sent = serde_json::to_string(&asked).unwrap();
        assert!(!SPECIES.iter().chain(&["setosa", "versicolor", "virginica"]).any(|name| sent.contains(name)));
        let days: Vec<&Vec<Value>> = asked.iter().filter_map(|r| r["receipt"].as_array()).filter(|r| r.len() == 150).collect();
        assert!(!days.is_empty() && days.iter().all(|day| day.iter().all(|m| m[5] == ORIGIN)));
        assert_eq!(AXES.iter().map(|axis| sent.matches(axis).count()).sum::<usize>(), 4, "each measure's name, once");
    });

    j.floor("floor trail (keep what the school answered)");
    let notebook = rl.trail(&answers).unwrap();
    let asked = [0usize, 50, 100]; // one flower of each species, asked again
    let (mut three, mut before) = (None, None);

    j.step("write(outcome, confidence): each answer checked against the flower's species, then the person's guess", || {
        let advice = garden.deliberate_moments(&asked.iter().map(|&i| ask(to_traits(&flowers[i].0))).collect::<Vec<_>>())
            .unwrap().advice;
        let checks: Vec<i8> = advice.iter().zip(asked).map(|(a, i)| checked(*a, flowers[i].1)).collect();
        for outcome in &checks {
            notebook.write(*outcome, Some(1.0)).unwrap(); // checked: the species is the published one
        }
        three = Some(notebook.read().unwrap()["fingerprint"].as_str().unwrap().to_owned()); // the fingerprint at its first three acts
        notebook.write(1, Some(0.5)).unwrap(); // flower 120: « right, I think », unchecked
        assert_eq!(notebook.read().unwrap()["acts"], 4);
        let species: Vec<Option<usize>> = asked.iter().map(|&i| Some(flowers[i].1)).collect();
        println!("    answers {}, species {} ({} advice)", said(&advice), said(&species), way.door());
    });

    j.step("read_supposing(hypothesis, omissions): « what if » the guess were left out and one more answer right; nothing written", || {
        let was = notebook.read().unwrap();
        let supposed = notebook.read_supposing(&[1], &[3]).unwrap();
        assert!(supposed["acts"] == was["acts"] && notebook.read().unwrap()["fingerprint"] == was["fingerprint"]);
        before = Some(was);
    });

    j.step("deliberate(fingerprint, acts): this fingerprint is the notebook's, now and at its first three acts", || {
        let was = before.as_ref().unwrap();
        assert_eq!(notebook.deliberate(was["fingerprint"].as_str().unwrap(), was["acts"].as_u64()).unwrap(), "confronted");
        assert_eq!(notebook.deliberate(three.as_deref().unwrap(), Some(3)).unwrap(), "confronted");
    });

    j.step("decide_erratum(rank, outcome): the guess, checked, rectified by a sealed act; it stays written", || {
        let advice = garden.deliberate_moments(&[ask(to_traits(&flowers[120].0))]).unwrap().advice;
        let words = notebook.decide_erratum(3, checked(advice[0], flowers[120].1)).unwrap();
        assert!(words["acts"] == 5 && words["rectified"] == serde_json::json!([3]));
        assert_eq!(notebook.read().unwrap().records().unwrap()[3]["outcome"], 1);
    });

    j.step("decide() then decide_receipt(receipt): the notebook sealed; its receipt holds, an altered copy does not", || {
        let receipt = notebook.decide().unwrap()["receipt"].clone();
        let held = notebook.decide_receipt(&receipt).unwrap();
        assert_eq!((&held["verified"], &held["signer_is_engine_in_service"]), (&serde_json::json!(true), &serde_json::json!(true)));
        let mut altered = receipt.clone();
        altered["tolerance"] = serde_json::json!(0.5);
        let refused = notebook.decide_receipt(&altered).unwrap();
        assert_eq!((&refused["verified"], &refused["signer_is_engine_in_service"]), (&serde_json::json!(false), &serde_json::json!(true)));
        door_steps::share_receipt("iris", &receipt, way.stand_in);
    });

    j.floor("floor + 4 (the administration parameters)");

    j.step("sign-in: Client::login carries the sign-in on each call", || {
        assert!(way.bearers.lock().unwrap().iter().all(|b| b == "Bearer stand-in"), "every call carried the sign-in");
        match &way.printed {
            Some(printed) => {
                let ci = printed().session("ci");
                assert_eq!(ci.trail("ci-trail").unwrap().write(1, None).unwrap()["acts"], 1);
                assert_eq!(ci.trail("ci-trail").unwrap().forget().unwrap(), 1);
            }
            None => {},
        }
    });


    j.step("session: the notebook's name, given at sign-in", || {
        assert_eq!(rl.session_id(), "notebook");
    });

    j.step("trail: one name, one trail; another name holds nothing of it", || {
        assert!(notebook.read().unwrap()["acts"] == 5 && rl.trail(&other).unwrap().read().unwrap()["acts"] == 0);
    });

    j.step("endpoint: the door's address, https://ai.dieidos.io unless told", || {
        assert!(risen_learning::door(None).unwrap().starts_with("https://"));
        assert_eq!(risen_learning::door(Some("https://door.example")).unwrap(), "https://door.example");
    });

    j.floor("floor + (what holds around)");

    j.step("malformed gestures are refused by name, before the door", || {
        door_steps::refused(way, || notebook.write(2, None));
        door_steps::refused(way, || notebook.write(1, Some(1.5)));
        door_steps::refused(way, || notebook.read_supposing(&[0, 3], &[]));
        door_steps::refused(way, || garden.deliberate_moments(&[Ask { seat: 0, traits: vec![0.5], allowed: vec![0], ..Default::default() }]));
        door_steps::refused(way, || rl.trail("").map(|_| ()));
    });

    j.step("held here, encrypted: no file names a trail or shows an act in the clear", || {
        for d in &way.lanes {
            assert_eq!(door_steps::shown_in_clear(d, &[&iris, &answers]), Vec::<String>::new());
        }
    });

    j.step("forget(): each trail's file goes from this machine", || {
        assert!(garden.forget().unwrap() == 1 && notebook.forget().unwrap() == 1);
        assert!(!way.stand_in || way.lanes.iter().all(|d| door_steps::lane_files(d) == 0)); // on your machine, your other trails stay
    });

    j.end(way, "the engine's own words, fingerprints, receipts and advice (the stand-in's).");
}

#[allow(dead_code)] // under the tests, the journey alone is played
fn main() {
    if !door_steps::receipt_handoff("iris") {
        journey(&Way::real());
    }
}
