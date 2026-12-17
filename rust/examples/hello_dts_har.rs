//! Review simulated activity data and verify the receipt — the Rust port of the Python
//! `hello_dts_har.py`. A school recognises a person's activities and hands back what it does not know; a trail keeps
//! what was decided from it.
//!
//!     cargo run --example hello_dts_har --features secure-store    through the door https://ai.dieidos.io: you sign in with Google or Microsoft
//!     cargo test --test hello_dts_har -- --nocapture           the same journey against the stand-in door of the tests
//!
//!     floor har          the twelve traits of a window; a short day; on the wire
//!     floor school       the school speaks or stays silent; each day it spoke becomes a piece, fingerprinted
//!     floor decides      the school chooses an Action; the move played comes back with what followed it
//!     floor first hand   each day checked against the published labels: write(outcome, confidence)
//!     floor second hand  decide(): the trail sealed, its receipt kept
//!     floor third hand   read_supposing(hypothesis, omissions): « what if », nothing written;
//!                        deliberate(fingerprint, acts); decide_erratum(rank, outcome): the second producer's days
//!                        taken up, nothing erased
//!     floor return       another client reads the trail again: the same word, count and fingerprint
//!     floor + 4          the administration parameters: token, session, trail, endpoint
//!     floor receipts     decide_receipt(receipt): it holds, an altered copy does not; the acts held here are the
//!                        recomputed ones
//!     floor +            refusals before the wire, the encrypted file, forget
//!
//! The twelve parameters, on HAR.
//! Run by hand, it goes through the real door to the engine, as all of the SDK does, and falls back on nothing; under
//! the tests, the stand-in of `tests/hello_common` plays the door, on the loopback. Its windows are made here and close on purpose, not HAR windows: what the school says on them does not measure how right it is on HAR. The full run, on the published dataset and the service, is
//! `python examples/har_trail.py all "path/to/UCI HAR Dataset" OUT` (DATA-SCIENTISTS.md). The few checks of
//! `har_trail.py` (`checks`, `outcome`, `confidence`, `f32`) are written here, with the same logic.

#[path = "door_steps/mod.rs"]
pub mod door_steps;

use std::collections::BTreeMap;
use std::path::Path;

use door_steps::{Journey, Way};
use risen_learning::trail::Advice;
use risen_learning::{Ask, Moment, School};
use serde_json::{json, Value};

// UCI HAR's twelve traits (python/examples/har_data.py reads the dataset; here, windows made up on this machine)
const HAR_TRAITS: [&str; 12] = ["grav_x", "grav_y", "grav_z", "acc_std_x", "acc_std_y", "acc_std_z", "gyr_std_x",
    "gyr_std_y", "gyr_std_z", "acc_mag_std", "gdir_x", "gdir_y"];

/// The twelve traits of one window: 128 samples × 9 signals (body acc x y z, gyro x y z, total acc x y z), scaled.
fn har_traits(w: &[[f64; 9]]) -> Vec<f32> {
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let std = |v: &[f64]| { let m = mean(v); mean(&v.iter().map(|x| (x - m).powi(2)).collect::<Vec<_>>()).sqrt() };
    let log = |v: f64| (v + 1e-4).ln();
    let col = |i: usize| w.iter().map(|s| s[i]).collect::<Vec<_>>();
    let g: Vec<f64> = (6..9).map(|i| mean(&col(i))).collect();
    let n = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
    let norm: Vec<f64> = w.iter().map(|s| (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt()).collect();
    let mut t = g.clone();
    t.extend((0..6).map(|i| log(std(&col(i)))));
    t.extend([log(std(&norm)), g[0] / n, g[1] / n]);
    t.iter().map(|v| ((v / 10.0 * 1e6).round() / 1e6).clamp(-1.0, 1.0) as f32).collect()
}

/// The labels published with the seven windows: walking (1), and the last window walking upstairs (2).
const PUBLISHED: [usize; 7] = [1, 1, 1, 1, 1, 1, 2];
/// The person answers three windows: the school speaks only near what it was taught.
const FIRST_DAY: [usize; 3] = [0, 1, 2];
/// Then two days of two windows, near the first day's.
const DAYS: [[usize; 2]; 2] = [[3, 4], [5, 6]];
const ALLOWED: [usize; 3] = [1, 2, 3]; // the moving activities: walking, upstairs, downstairs
/// Window k+1 followed the choice on k (its `to`); window k+2 is the lived one sent next, window k+3 its `to` when a
/// choice follows (the engine keeps the choice itself only when the lived window before it is observed); the next
/// choice is on k+4. The last session asks nothing more: its lived window is the day's last, never observed, no `to`.
const SESSIONS: [usize; 5] = [0, 4, 8, 12, 16];
/// The labels published with the windows the school chooses on (even k) and the lived ones sent next (k+2).
const LABELS: [(usize, usize); 10] = [(0, 1), (2, 1), (4, 1), (6, 1), (8, 2), (10, 1), (12, 1), (14, 1), (16, 1), (18, 1)];
/// On the stand-in, the wrong choices of the five sessions (measured; the engine says its own).
const STAND_IN_ERRORS: usize = 1;
const ORIGIN: &str = "har"; // one neutral origin: never a person's number nor a window's row
const ALTERED_AT_MOST: usize = 10; // the second producer claims the first ten days

/// Twelve traits of a moving window, made here: no person's window (the stand-in reads only the Action numbers).
fn window(k: usize) -> Vec<f32> {
    vec![k as f32 / 100.0; 12] // round(0.01 * k, 2), as the Python
}

/// Twelve traits made here, not a HAR window, a small step apart on purpose: the school speaks only near what it was
/// taught. What it says on them does not measure how right it is on HAR: `examples/har_trail.py all` does.
fn near(k: usize) -> Vec<f32> {
    (0..12).map(|i| ((((i * 5) % 12) as f64 - 5.5) * 100.0 + k as f64).round() as f32 / 1000.0).collect()
}

fn sha256_hex(data: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, data).as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

// the checks: published files only, no service (as `har_trail.py`) ——————————————————————————————————————————————

fn labels(folder: &Path) -> Vec<usize> {
    std::fs::read_to_string(folder.join("train").join("y_train.txt")).unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect()
}

fn piece_name(row: &Value) -> Result<String, &'static str> {
    let day = row["day_number"].as_u64().ok_or("PIECE_INVALID")?;
    let name = format!("day_{day:03}.json");
    if row["file"].as_str() != Some(&name) {
        return Err("PIECE_INVALID");
    }
    Ok(name)
}

fn read_piece(out: &Path, name: &str, digest: &str) -> Result<Vec<u8>, &'static str> {
    let bytes = std::fs::read(out.join("pieces").join(name)).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "PIECE_MISSING",
        _ => "PIECE_UNREADABLE",
    })?;
    if sha256_hex(&bytes) != digest {
        return Err("PIECE_ALTERED");
    }
    Ok(bytes)
}

/// Day number -> its checks, each true if it holds: one per window the school spoke on, then the fingerprint.
fn checks(folder: &Path, out: &Path, altered: bool) -> Result<BTreeMap<u64, Vec<bool>>, &'static str> {
    let published = labels(folder);
    let summary: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(out.join("pieces.json")).unwrap()).unwrap();
    let days = if altered { &summary[..summary.len().min(ALTERED_AT_MOST)] } else { &summary[..] };
    let mut result = BTreeMap::new();
    for row in days {
        let mut data = read_piece(out, &piece_name(row)?, row["sha256"].as_str().unwrap())?;
        let mut piece: Value = serde_json::from_slice(&data).unwrap();
        if altered {
            // the second producer: the first activity said, changed
            let said = piece["said"].as_array_mut().unwrap();
            let k = said.iter().position(|a| !a.is_null()).unwrap();
            said[k] = json!(said[k].as_u64().unwrap() % 6 + 1);
            data = serde_json::to_vec(&piece).unwrap();
        }
        let said = piece["said"].as_array().unwrap();
        let lines = piece["lines"].as_array().unwrap();
        let mut held: Vec<bool> = said.iter().zip(lines).filter(|(a, _)| !a.is_null())
            .map(|(a, line)| a.as_u64() == Some(published[line.as_u64().unwrap() as usize] as u64)).collect();
        held.push(sha256_hex(&data) == row["sha256"].as_str().unwrap());
        result.insert(row["day_number"].as_u64().unwrap(), held);
    }
    Ok(result)
}

fn outcome(held: &[bool]) -> i8 {
    if held.iter().all(|h| *h) { 1 } else { -1 }
}

fn confidence(held: &[bool]) -> f64 {
    held.iter().filter(|h| **h).count() as f64 / held.len() as f64
}

/// A confidence as the service keeps it: a 32-bit float.
fn f32_of(x: f64) -> f32 {
    x as f32
}

/// The journey, on the door `way` goes through.
pub fn journey(way: &Way) -> Result<(), &'static str> {
    let mut j = Journey::new("Hello, data scientist world, on HAR — simulated movements. UCI HAR measurements are a separate study.");
    door_steps::tell(way, concat!("the twelve traits' names once, then numbers: traits of windows made on this machine, ",
                                  "no person's window; your outcomes and confidences."), 44);
    let rl = (way.sign_in)();
    let names: BTreeMap<&str, String> = ["har", "har-days", "har-second-producer", "har-school", "har-decides", "other"].iter()
        .map(|n| (*n, way.name(n))).collect();
    let allowed_moving = ALLOWED.to_vec(); // on the real door: an Action, or silence
    let folder = door_steps::temp("dts-har");
    std::fs::create_dir_all(folder.join("train")).unwrap();
    let published: Vec<String> = PUBLISHED.iter().map(|l| l.to_string()).collect();
    std::fs::write(folder.join("train").join("y_train.txt"), published.join("\n") + "\n").unwrap();
    let out = folder.join("out");
    std::fs::create_dir_all(out.join("pieces")).unwrap();
    let (days, second) = (rl.trail(&names["har-days"]).unwrap(), rl.trail(&names["har-second-producer"]).unwrap());
    let school = rl.trail(&names["har-school"]).unwrap();
    let asked = |lines: &[usize]| -> Vec<Ask> {
        lines.iter().map(|&k| Ask { seat: 0, traits: near(k), allowed: ALLOWED.to_vec(), ..Default::default() }).collect()
    };
    let twelve = || School { axes: (0..12).map(|i| format!("t{i}")).collect(), actions: vec![1, 2, 3, 4, 5, 6], ..Default::default() };
    let (mut before, mut taken_up) = (None, None);
    let mut silences = 0;

    j.floor("floor har (recognise an activity: a phone at the waist, twelve traits, six Actions)");
    let phone = rl.trail(&names["har"]).unwrap();
    let still = |axis: usize| vec![{ let mut s = [0.0; 9]; s[axis] = 1.0; s }; 128];
    let walking: Vec<[f64; 9]> = still(6).iter().enumerate()
        .map(|(k, s)| { let mut s = *s; for i in 0..6 { s[i] += 0.3 * ((k * (i + 1)) as f64).sin(); } s }).collect();
    let (lie, stand, walk) = (har_traits(&still(8)), har_traits(&still(6)), har_traits(&walking));

    j.step("the twelve traits of a window: where gravity points, how much the body moves", || {
        assert!([&lie, &stand, &walk].iter().all(|t| t.len() == 12));
    });

    j.step("a short day: compare walking advice before and after a labelled example", || {
        let allowed = vec![1, 2, 3, 4, 5, 6];
        let lesson = |traits: &Vec<f32>, action| Moment {
            seat: 0, traits: traits.clone(), action, allowed: allowed.clone(), reward: 1.0, origin: "har".into(), ..Default::default()
        };
        let walking = [Ask { seat: 0, traits: walk.clone(), allowed: vec![1, 2, 3], ..Default::default() }];
        phone.write_school(&School { axes: HAR_TRAITS.map(String::from).to_vec(), actions: allowed.clone(), ..Default::default() }).unwrap();
        phone.write_day(&[lesson(&lie, 6), lesson(&stand, 5)]).unwrap();
        let first = phone.deliberate_moments(&walking).unwrap().advice;
        assert!(if way.stand_in { first == vec![None] } else { first.len() == 1 && first[0].is_none_or(|a| walking[0].allowed.contains(&a)) });
        phone.write_day(&[lesson(&walk, 1)]).unwrap(); // the person's answer, taught
        let after = phone.deliberate_moments(&walking).unwrap().advice;
        assert!(if way.stand_in { after == vec![Some(1)] } else { after.len() == 1 && after[0].is_none_or(|a| walking[0].allowed.contains(&a)) });
        let before = first[0].map_or("Silence".to_owned(), |a| a.to_string());
        let then = after[0].map_or("Silence".to_owned(), |a| a.to_string());
        println!("    walking: before {before}, after {then} ({} advice)", way.door());
    });

    j.step("on the wire: the twelve traits' names once, then numbers; no person, no window's row, one origin", || {
        // the stand-in door read what crossed; on the real door, what this journey composed and handed to the SDK
        let lesson = |t: &Vec<f32>, g: usize| json!([0, t, g, [1, 2, 3, 4, 5, 6], 1.0, "har"]);
        let composed = vec![json!({"receipt": [HAR_TRAITS]}), json!({"receipt": [lesson(&lie, 6), lesson(&stand, 5)]}),
                            json!({"receipt": [lesson(&walk, 1)]})];
        let asked = if way.stand_in { way.asked.lock().unwrap().clone() } else { composed };
        let lessons: Vec<&Value> = asked.iter().filter_map(|r| r["receipt"].as_array())
            .filter(|r| !r.is_empty() && r.iter().all(|m| m.as_array().is_some_and(|m| m.len() == 6 && m[1].as_array().is_some_and(|t| t.len() == 12))))
            .flatten().collect();
        assert!(lessons.len() == 3 && lessons.iter().all(|m| m[5] == "har"));
        let sent = serde_json::to_string(&asked).unwrap();
        assert_eq!(HAR_TRAITS.iter().map(|name| sent.matches(&format!("\"{name}\"")).count()).sum::<usize>(), 12, "each trait's name, once");
    });

    j.floor("floor school (it speaks, or hands the window back)");

    j.step("write_school(School): the declaration opens the school", || {
        school.write_school(&twelve()).unwrap();
    });

    j.step("deliberate_moments(&[Ask]): silence on the first day; the person's answers are taught", || {
        let first = school.deliberate_moments(&asked(&FIRST_DAY)).unwrap().advice;
        silences = first.iter().filter(|a| a.is_none()).count();
        let allowed = &allowed_moving;
        assert!(if way.stand_in { first == vec![None, None, None] } else { first.iter().all(|a| a.is_none_or(|a| allowed.contains(&a))) });
        let day: Vec<Moment> = FIRST_DAY.iter().map(|&k| Moment {
            seat: 0, traits: near(k), action: PUBLISHED[k], allowed: ALLOWED.to_vec(), reward: 1.0, origin: ORIGIN.into(), ..Default::default()
        }).collect();
        school.write_day(&day).unwrap();
    });

    j.step("the next days it speaks; each day it spoke is a piece, its sha256 in pieces.json", || {
        let (mut summary, mut silent) = (Vec::new(), 0);
        for (n, lines) in DAYS.iter().enumerate().map(|(i, l)| (i + 1, l)) {
            let said = school.deliberate_moments(&asked(lines)).unwrap().advice; // a silence is None: no word, never judged
            let allowed = &allowed_moving;
            assert!(if way.stand_in { said == vec![Some(1), Some(1)] } else { said.iter().all(|a| a.is_none_or(|a| allowed.contains(&a))) });
            silent += said.iter().filter(|a| a.is_none()).count();
            if said.iter().all(|a| a.is_none()) {
                continue; // a silent day is no piece
            }
            let data = serde_json::to_vec(&json!({"day": n, "lines": lines, "said": said})).unwrap();
            let file = format!("day_{n:03}.json");
            std::fs::write(out.join("pieces").join(&file), &data).unwrap();
            summary.push(json!({"day_number": n, "file": file, "sha256": sha256_hex(&data)}));
        }
        std::fs::write(out.join("pieces.json"), serde_json::to_string(&summary).unwrap()).unwrap();
        println!("    asked the person {silences} times, then answered alone ({} advice); silent on {silent} of {} windows",
                 way.door(), DAYS.len() * 2);
        assert!(!summary.is_empty(), "the school stayed silent on every window: nothing to judge");
        assert_eq!(school.forget().unwrap(), 1);
    });

    j.floor("floor school decides (it chooses an Action; the move played comes back)");
    let decides = rl.trail(&names["har-decides"]).unwrap();
    let label = |k: usize| LABELS.iter().find(|(w, _)| *w == k).unwrap().1;
    let ask = |k: usize, lived: Vec<Moment>| Ask { seat: 0, traits: window(k), allowed: ALLOWED.to_vec(), lived, governed: false };
    let played = |k: usize, action: usize, reward: f32, to: usize| Moment {
        seat: 0, traits: window(k), action, allowed: ALLOWED.to_vec(), reward, towards: Some(window(to)), decided: true, ..Default::default()
    };
    let lived = |k: usize, action: usize, to: Option<usize>| Moment {
        seat: 0, traits: window(k), action, allowed: ALLOWED.to_vec(), reward: 1.0, origin: ORIGIN.into(), towards: to.map(window), ..Default::default()
    };
    let chose = |a: &Advice| -> usize {
        assert_eq!(a.advice.len(), 1);
        let g = a.advice[0].expect("one Action, never a silence");
        assert!(ALLOWED.contains(&g)); // one Action, nothing else
        g
    };
    let mut chosen: BTreeMap<usize, usize> = BTreeMap::new();

    j.step("decide_moment(Ask): the school chooses an Action", || {
        decides.write_school(&twelve()).unwrap();
        chosen.insert(0, chose(&decides.decide_moment(&ask(0, Vec::new())).unwrap()));
    });

    j.step("each session, the move played comes back with what followed it (towards), then the next window to choose on", || {
        let (mut marks, mut errors) = (Vec::new(), 0);
        for k in SESSIONS {
            let a = chosen[&k];
            let r: f32 = if a == label(k) { 1.0 } else { -1.0 }; // the move played is its own
            if r < 0.0 {
                errors += 1;
            }
            let next = SESSIONS.contains(&(k + 4));
            let day = vec![played(k, a, r, k + 1), lived(k + 2, label(k + 2), next.then_some(k + 3))];
            if next { // the next window to choose on
                chosen.insert(k + 4, chose(&decides.decide_moment(&ask(k + 4, day)).unwrap()));
            } else {
                decides.write_day(&day).unwrap();
            }
            marks.push(format!("{}", r as i8));
        }
        assert!(!way.stand_in || errors == STAND_IN_ERRORS);
        println!("    {} sessions: {}   (1 right, -1 wrong)", SESSIONS.len(), marks.join(" "));
        println!("    {errors} wrong of {} ({} advice)", SESSIONS.len(), way.door());
        println!("    each choice is scored against the label published for its own window, not against what came next");
    });

    j.step("a moment returned that is not the one decided, or towards on the last lived moment: refused by name", || {
        decides.decide_moment(&ask(20, Vec::new())).unwrap();
        for (day, says) in [
            (vec![played(21, 1, 0.0, 22), lived(22, 1, None)], "is the one this school decided"),
            (vec![played(20, 1, 0.0, 21), lived(22, 1, Some(23))], "no `to`"),
        ] {
            let said = decides.write_day(&day).expect_err("refused").to_string();
            assert!(said.contains("SCHOOL_FORM") && said.contains(says), "{said}");
            assert!(!said.contains(&window(21)[0].to_string()) && !said.contains(&window(23)[0].to_string())); // nothing sent is quoted
        }
        assert_eq!(decides.forget().unwrap(), 1);
    });

    j.floor("floor first hand (produce, then seal)");

    j.step("Rust local check: a simulated piece must exist and match its recorded digest", || {
        let rows: Vec<Value> = serde_json::from_slice(&std::fs::read(out.join("pieces.json")).unwrap()).unwrap();
        let row = &rows[0];
        let digest = row["sha256"].as_str().unwrap();
        assert_eq!(piece_name(&json!({"day_number": 1, "file": "../day_001.json"})), Err("PIECE_INVALID"));
        let src = out.join("pieces").join(piece_name(row).expect("generated piece name"));
        let copy = out.join("pieces").join("piece-copy.json");
        assert_eq!(read_piece(&out, "piece-copy.json", digest), Err("PIECE_MISSING"));
        std::fs::copy(src, &copy).unwrap();
        let mut bytes = read_piece(&out, "piece-copy.json", digest).expect("copy must match");
        bytes[0] ^= 1;
        std::fs::write(&copy, bytes).unwrap();
        assert_eq!(read_piece(&out, "piece-copy.json", digest), Err("PIECE_ALTERED"));
        std::fs::remove_file(copy).unwrap();
    });

    let held_checks = checks(&folder, &out, false)?;
    let altered = checks(&folder, &out, true)?;
    j.step("check the recorded predictions against the simulated labels locally", || {
        assert!(!way.stand_in || held_checks == BTreeMap::from([(1, vec![true, true, true]), (2, vec![true, false, true])]));
        assert!(altered.values().all(|h| outcome(h) == -1), "a changed piece is refused");
    });

    j.step("write(outcome, confidence): one act per day, on the person's trail and on the second producer's", || {
        for (trail, checked) in [(&days, &held_checks), (&second, &altered)] {
            for h in checked.values() {
                trail.write(outcome(h), Some(f32_of(confidence(h)))).unwrap();
            }
        }
        assert_eq!((days.read().unwrap()["acts"].clone(), second.read().unwrap()["acts"].clone()), (json!(2), json!(2)));
    });

    j.floor("floor second hand (receive, test, transmit)");

    j.step("decide(): the trail sealed; its receipt is kept in a file of yours, no credential in it", || {
        let taken = days.decide().unwrap();
        std::fs::write(out.join("receipt.json"), json!({"receipt": taken["receipt"]}).to_string()).unwrap();
        assert!(taken["receipt"].is_object());
        assert!(taken["receipt"].get("signer_id").is_some() && taken["receipt"].get("kid").is_none()); // v6 names its signer `signer_id`
    });

    j.floor("floor third hand (take up again)");

    j.step("read_supposing(hypothesis, omissions): « what if », before and after; nothing written", || {
        let was = days.read().unwrap();
        let (alone, supposed) = (days.read_supposing(&[], &[0]).unwrap()["after"].clone(),
                                 second.read_supposing(&[1; 12], &[]).unwrap()["after"].clone());
        assert!(!way.stand_in || (alone == json!({"trail": "silence"}) && supposed == json!({"trail": "sure"})));
        assert!([&alone, &supposed].iter().all(|w| ["sure", "to_see", "silence"].iter().any(|s| w["trail"] == *s)));
        let now = days.read().unwrap();
        assert_eq!((&now["fingerprint"], &now["acts"]), (&was["fingerprint"], &was["acts"]));
        before = Some(was);
    });

    j.step("deliberate(fingerprint, acts): the trail's fingerprint is its own, not the second producer's", || {
        let was = before.as_ref().unwrap();
        let (fingerprint, acts) = (was["fingerprint"].as_str().unwrap(), was["acts"].as_u64());
        assert_eq!(days.deliberate(fingerprint, acts).unwrap(), "confronted");
        assert_eq!(second.deliberate(fingerprint, acts).unwrap(), "not-confronted");
    });

    j.step("decide_erratum(rank, outcome): each refused day taken up by the recomputed outcome, never erased", || {
        let right: Vec<i8> = held_checks.values().map(|h| outcome(h)).collect();
        let mut words = Value::Null;
        for (rank, o) in right.iter().enumerate() {
            words = second.decide_erratum(rank as u64, *o).unwrap();
        }
        assert!(words["acts"] == 4 && words["rectified"] == json!([0, 1]), "{words}"); // every refused day
        taken_up = Some(second.read().unwrap());
    });

    j.floor("floor return (read back)");

    j.step("another client, the same trails: the same word, count and fingerprint", || {
        let again = (way.sign_in)(); // signed in again: a new client, same notebook
        for (name, was) in [("har-days", before.as_ref().unwrap()), ("har-second-producer", taken_up.as_ref().unwrap())] {
            let now = again.trail(&names[name]).unwrap().read().unwrap();
            assert_eq!((&now["codes"], &now["acts"], &now["fingerprint"]), (&was["codes"], &was["acts"], &was["fingerprint"]));
        }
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
        assert!(days.read().unwrap()["acts"] == 2 && rl.trail(&names["other"]).unwrap().read().unwrap()["acts"] == 0);
    });

    j.step("endpoint: the door's address, https://ai.dieidos.io unless told", || {
        assert!(risen_learning::door(None).unwrap().starts_with("https://"));
        assert_eq!(risen_learning::door(Some("https://door.example")).unwrap(), "https://door.example");
    });

    j.floor("floor receipts (verify)");

    j.step("decide_receipt(receipt): the kept receipt holds; an altered copy does not", || {
        let kept: Value = serde_json::from_str(&std::fs::read_to_string(out.join("receipt.json")).unwrap()).unwrap();
        let receipt = &kept["receipt"];
        let held = days.decide_receipt(receipt).unwrap();
        assert_eq!((&held["verified"], &held["signer_is_engine_in_service"]), (&json!(true), &json!(true)));
        let mut copy = receipt.clone();
        copy["tolerance"] = json!(0.5);
        let refused = days.decide_receipt(&copy).unwrap();
        assert_eq!((&refused["verified"], &refused["signer_is_engine_in_service"]), (&json!(false), &json!(true)));
        door_steps::share_receipt("har", receipt, way.stand_in);
    });

    j.step("offline: the acts held on this machine are the outcomes and confidences recomputed from the labels", || {
        let held: Vec<(i64, f32)> = days.read().unwrap().records().unwrap().iter()
            .map(|r| (r["outcome"].as_i64().unwrap(), r["confidence"].as_f64().unwrap() as f32)).collect();
        let want: Vec<(i64, f32)> = held_checks.values().map(|h| (i64::from(outcome(h)), f32_of(confidence(h)))).collect();
        assert_eq!(held, want);
    });

    j.floor("floor + (what holds around)");

    j.step("malformed gestures are refused by name, before the door", || {
        door_steps::refused(way, || days.write(2, None));
        door_steps::refused(way, || days.write(1, Some(1.5)));
        door_steps::refused(way, || days.read_supposing(&[0, 3], &[]));
        door_steps::refused(way, || phone.deliberate_moments(&[Ask { seat: 0, traits: vec![0.5], allowed: vec![0], ..Default::default() }]));
        door_steps::refused(way, || rl.trail("").map(|_| ()));
    });

    j.step("held here, encrypted: no file names a trail or shows an act in the clear", || {
        for d in &way.lanes {
            let held = [&names["har-days"], &names["har-second-producer"], &names["har-school"]].map(String::as_str);
            assert_eq!(door_steps::shown_in_clear(d, &held), Vec::<String>::new());
        }
    });

    j.step("forget(): each trail's file goes from this machine", || {
        assert!(days.forget().unwrap() == 1 && second.forget().unwrap() == 1 && phone.forget().unwrap() == 1);
        assert!(!way.stand_in || way.lanes.iter().all(|d| door_steps::lane_files(d) == 0)); // on your machine, your other trails stay
    });

    j.end(way, "the engine's words, fingerprints, receipts and advice (the stand-in's), and the receipt's own lessons \
           (the stand-in serves the public vectors' receipt, not this trail's); the full run is examples/har_trail.py.");
    Ok(())
}

#[allow(dead_code)] // under the tests, the journey alone is played
fn main() {
    if !door_steps::receipt_handoff("har") {
        if let Err(code) = journey(&Way::real()) {
            eprintln!("HAR evidence rejected: {code}");
            std::process::exit(1);
        }
    }
}
