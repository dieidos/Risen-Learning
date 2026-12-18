//! The Board (local half), the Map and the Choices. No network.

use std::cell::RefCell;

use risen_learning::{use_choice, use_idea, Board};
use risen_learning_core::map::Selection;

type Order = Vec<(String, u32, f64)>;

fn load_order(n: u32) -> Order {
    vec![("pen".to_owned(), n, 1.5), ("notebook".to_owned(), 1, 4.0)]
}

fn total(order: Order) -> f64 {
    (order.iter().map(|(_, q, p)| f64::from(*q) * p).sum::<f64>() * 100.0).round() / 100.0
}

fn format_amount(x: f64) -> String {
    format!("{x:.2}")
}

fn format_total(x: f64) -> String {
    format!("{x:.2}")
}

#[test]
fn two_days_of_a_shop() {
    let repo = std::env::temp_dir().join(format!("rl-board-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&repo);

    let p_load = use_idea(load_order);
    let p_total = use_idea(total);
    let p_amount = use_idea(format_amount);
    let p_ftotal = use_idea(format_total);
    let discount = RefCell::new(false);
    let p_csv = use_idea(|order: Order| {
        let first = p_total.impact(order.clone());
        let again = p_total.impact(order); // repeated work, as agents leave it
        let factor = if *discount.borrow() { 0.9 } else { 1.0 };
        let (first, again) = ((first * factor * 100.0).round() / 100.0, (again * factor * 100.0).round() / 100.0);
        format!("total;{};{}", p_amount.impact(first), p_ftotal.impact(again))
    });

    let board = Board::open("shop-team", &repo, Some("alice"), Some("r1"), None).unwrap();
    let (day1, open1, waiting1) = board.run(|| {
        board.trial("two lines", || p_csv.impact(p_load.impact(3)));
        (board.draw(), board.found(), use_choice(()))
    });
    let salt = std::fs::read_to_string(repo.join(".risen-learning/salt")).unwrap();
    assert_eq!(salt.trim().len(), 64, "the salt is made once, in the repository");
    let mut natures: Vec<&str> = open1.iter().map(|c| c.nature.as_str()).collect();
    natures.sort_unstable();
    assert_eq!(natures, ["duplicate", "first_caller", "first_caller", "first_flow", "first_flow", "first_flow", "repeated_work"]);
    let mut waiting: Vec<&str> = waiting1.iter().map(|c| c.nature.as_str()).collect();
    waiting.sort_unstable();
    assert_eq!(waiting, ["first_caller", "first_caller", "first_flow", "first_flow", "first_flow"], "the rules' findings are the agent's");
    let all: Vec<String> = open1.iter().map(ToString::to_string).collect();
    assert!(open1.iter().any(|c| c.to_string() == "duplicate: format_amount and format_total give the same results (seen: no Map committed yet)"), "{all:#?}");
    assert!(day1.to_string().contains("New, to decide: 5"), "{day1}");
    assert!(!day1.lines.contains("total") && day1.lines.starts_with("[sdk] [voix i"), "tokens, never a name");
    assert_eq!(board.thread_of(&p_csv).unwrap().to_string(), "two_days_of_a_shop#1 <- load_order#1", "the export comes from the loaded order");

    board.save_map().unwrap();
    board.keep_run().unwrap();
    let mut files: Vec<String> = std::fs::read_dir(repo.join(".risen-learning")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    files.sort();
    assert_eq!(files, [".gitignore", "last-run.json", "map.aimer", "map.json", "outbox.json", "salt", "save.lock", "trials.json", "verdicts.json"], "the last run and the outbox stay out of git");
    let files = ["map.aimer", "map.json", "salt"];
    let text: String = files.iter().map(|f| String::from_utf8_lossy(&std::fs::read(repo.join(".risen-learning").join(f)).unwrap()).into_owned()).collect();
    for word in ["total", "pen", "notebook", "alice", "load_order"] {
        assert!(!text.contains(word), "nothing in the files is a name or a value: {word}");
    }
    assert!(board.found().is_empty() && board.run(|| use_choice(())).is_empty(), "once saved, nothing is new");

    // a line of the committed Map touched by hand is refused by its name
    let lines_file = repo.join(".risen-learning/map.aimer");
    let kept = std::fs::read(&lines_file).unwrap();
    let lines = dieidos::file::read(&kept).unwrap();
    std::fs::write(&lines_file, dieidos::file::write(&lines.replacen("[sdk.", "[sdk ", 1))).unwrap();
    assert!(Board::open("shop-team", &repo, None, None, None).is_err(), "out of the grammar: the Language's refusal");
    let fewer: String = lines.lines().take(lines.lines().count() - 1).map(|l| format!("{l}\n")).collect();
    std::fs::write(&lines_file, dieidos::file::write(&fewer)).unwrap(); // a flow taken out: still Dieidos, no longer the Map
    let said = Board::open("shop-team", &repo, None, None, None).err().map(|e| e.to_string());
    let said = said.unwrap();
    assert!(said.contains("one changed without the other") && said.contains("risen-learning map --save") && said.ends_with(": MAP_LINES_EDITED"), "{said}");
    // a merge took one file and not the other: `map.json` moves, `map.aimer` stays behind
    let map_file = repo.join(".risen-learning/map.json");
    let kept_map = std::fs::read_to_string(&map_file).unwrap();
    let mut moved: serde_json::Value = serde_json::from_str(&kept_map).unwrap();
    moved["flows"].as_array_mut().unwrap().pop();
    std::fs::write(&map_file, moved.to_string()).unwrap();
    std::fs::write(&lines_file, &kept).unwrap();
    let said = Board::open("shop-team", &repo, None, None, None).err().unwrap().to_string();
    assert!(said.contains("risen-learning map --save"), "{said}");
    let facts = risen_learning_core::map::Facts::from_json(&moved.to_string()).unwrap();
    std::fs::write(&lines_file, risen_learning_core::map_file(&facts).unwrap()).unwrap(); // what `map --save` writes again
    assert!(Board::open("shop-team", &repo, None, None, None).is_ok(), "read again");
    std::fs::write(&map_file, kept_map).unwrap();
    let mut altered = kept.clone();
    altered[200] ^= 1;
    std::fs::write(&lines_file, altered).unwrap();
    let said = Board::open("shop-team", &repo, None, None, None).err().map(|e| e.to_string());
    assert_eq!(said.as_deref(), Some("FILE_REFUSED"), "one byte");
    std::fs::write(&lines_file, kept).unwrap();

    // a merge lost a file of the saved Map: refused, and nothing is written (0.1.1 wrote a smaller Map, or drew a salt)
    let folder = repo.join(".risen-learning");
    let contents = || {
        let read = |e: std::io::Result<std::fs::DirEntry>| e.map(|e| (e.file_name(), std::fs::read(e.path()).unwrap())).unwrap();
        std::fs::read_dir(&folder).unwrap().map(read).collect::<std::collections::BTreeMap<_, _>>()
    };
    let saved = contents();
    for (missing, code) in [
        (&["map.json"][..], "MAP_MALFORMED"),
        (&["salt"][..], "SALT_MALFORMED"),
        (&["salt", "map.json"][..], "SALT_MALFORMED"),
        (&["salt", "map.aimer"][..], "SALT_MALFORMED"),
    ] {
        for name in missing {
            std::fs::remove_file(folder.join(name)).unwrap();
        }
        let before = contents();
        let said = Board::open("shop-team", &repo, None, None, None).err().expect("refused").to_string();
        assert!(said.ends_with(code) && said.contains("from git") && missing.iter().all(|f| *f == "map.aimer" || said.contains(f)), "{said}");
        assert_eq!(contents(), before, "nothing written, no salt drawn: without {missing:?}");
        for name in missing {
            std::fs::write(folder.join(name), &saved[std::ffi::OsStr::new(name)]).unwrap();
        }
    }
    // lines kept under another name, by an earlier version or a merge tool: a Map was saved here all the same
    let [json, lines] = ["map.json", "map.aimer"].map(|f| folder.join(f));
    std::fs::rename(&lines, folder.join("map.older")).unwrap();
    std::fs::remove_file(&json).unwrap();
    let before = contents();
    let said = Board::open("shop-team", &repo, None, None, None).err().expect("refused").to_string();
    assert!(said.ends_with("MAP_MALFORMED") && contents() == before, "{said}");
    std::fs::rename(folder.join("map.older"), &lines).unwrap();
    std::fs::write(&json, &saved[std::ffi::OsStr::new("map.json")]).unwrap();

    // two agents open the same Map: the second to save is refused, and writes nothing (0.1.1 lost the first one's)
    let shared = repo.join("two-agents");
    let [a, b] = [(); 2].map(|()| Board::open("shop-team", &shared, None, None, None).unwrap());
    a.run(|| a.trial("one", || p_total.impact(load_order(3))));
    b.run(|| b.trial("two", || p_load.impact(3)));
    a.save_map().unwrap();
    a.save_map().expect("its own save is what it knows");
    let first = std::fs::read(shared.join(".risen-learning/map.json")).unwrap();
    let moved = b.save_map().expect_err("another agent saved meanwhile").to_string();
    assert!(moved.contains("nothing was saved") && moved.ends_with("ACTS_MOVED"), "{moved}");
    assert_eq!(std::fs::read(shared.join(".risen-learning/map.json")).unwrap(), first);

    // a save in progress, whatever the age of its file: refused; a salt replaced since, or another Map's: refused
    let aside = shared.join(".risen-learning");
    let held = risen_learning_core::lock::take(&aside.join("save.lock"), std::time::Duration::ZERO).unwrap().expect("free");
    std::fs::File::options().write(true).open(aside.join("save.lock")).unwrap().set_modified(std::time::UNIX_EPOCH).unwrap();
    let busy = a.save_map().expect_err("another save in progress").to_string();
    assert!(busy.contains("another save is in progress") && busy.ends_with("ACTS_MOVED"), "{busy}");
    drop(held);
    a.save_map().expect("the lock released");
    // opened between the two files of a save: waited for while it holds the lock, refused when none does
    let finished = std::fs::read(aside.join("map.aimer")).unwrap();
    std::fs::write(aside.join("map.aimer"), &saved[std::ffi::OsStr::new("map.aimer")]).unwrap();
    let stopped = Board::open("shop-team", &shared, None, None, None).err().expect("a save that stopped there").to_string();
    assert!(stopped.ends_with("MAP_LINES_EDITED"), "{stopped}");
    let slow = risen_learning_core::lock::take(&aside.join("save.lock"), std::time::Duration::ZERO).unwrap().expect("free");
    let late = Board::open("shop-team", &shared, None, None, None).err().expect("a save slower than the wait").to_string();
    assert!(late.contains("another save is in progress") && late.ends_with("ACTS_MOVED"), "{late}");
    drop(slow);
    let held = risen_learning_core::lock::take(&aside.join("save.lock"), std::time::Duration::ZERO).unwrap().expect("free");
    std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(500));
            std::fs::write(aside.join("map.aimer"), &finished).unwrap();
            drop(held);
        });
        Board::open("shop-team", &shared, None, None, None).expect("the save over");
    });
    // another program reads a local file for a while: waited for, the run is kept
    #[cfg(windows)]
    a.run(|| a.trial("again", || p_load.impact(3)));
    #[cfg(windows)]
    a.keep_run().unwrap();
    #[cfg(windows)]
    for name in ["last-run.json", "trials.json", "outbox.json", "verdicts.json"] {
        let file = aside.join(name);
        let reader = std::os::windows::fs::OpenOptionsExt::share_mode(std::fs::File::options().read(true), 1).open(&file).unwrap();
        std::thread::scope(|s| {
            s.spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(800));
                drop(reader);
            });
            let late = Board::open("shop-team", &shared, None, None, None).unwrap();
            late.run(|| late.trial("late", || p_load.impact(3)));
            late.keep_run().expect(name);
        });
    }
    let own = std::fs::read(aside.join("salt")).unwrap();
    std::fs::write(aside.join("salt"), "ab".repeat(32)).unwrap();
    let swapped = a.save_map().expect_err("the salt replaced").to_string();
    assert!(swapped.contains("salt changed") && swapped.ends_with("ACTS_MOVED"), "{swapped}");
    let foreign = Board::open("shop-team", &shared, None, None, None).err().expect("another Map's salt").to_string();
    assert!(foreign.contains("same commit") && foreign.ends_with("SALT_MALFORMED"), "{foreign}");
    std::fs::write(aside.join("salt"), own).unwrap();
    let left = std::fs::read_dir(&aside).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().ends_with(".tmp"));
    assert_eq!(left.count(), 0, "nothing half written is left");

    std::fs::remove_file(folder.join("map.aimer")).unwrap();
    Board::open("shop-team", &repo, None, None, None).unwrap().save_map().unwrap();
    assert_eq!(contents()[std::ffi::OsStr::new("map.aimer")], saved[std::ffi::OsStr::new("map.aimer")], "written again, the same");

    // day 2: an agent changes the export, and runs it itself
    *discount.borrow_mut() = true;
    let board2 = Board::open("shop-team", &repo, Some("agent-a"), Some("r2"), Some("pr-7")).unwrap();
    board2.run(|| board2.trial("two lines", || p_csv.impact(p_load.impact(3))));
    let open2 = board2.found();
    let mut says: Vec<String> = open2.iter().map(ToString::to_string).collect();
    says.sort();
    assert_eq!(says, [
        // the discount was written inside the export: that is where the change first appears
        "changed result: two_days_of_a_shop now returns something else, in « two lines » (seen since r1)",
        "new caller: agent-a runs load_order (new since r1)",
        "new caller: agent-a runs two_days_of_a_shop (new since r1)",
    ]);
    assert_eq!(board2.choices_of_change("pr-7").len(), 3);
    assert!(board2.choices_of_change("pr-8").is_empty());
    assert!(use_choice(()).is_empty(), "outside a Board, nothing to say");

    // the Map of some trials only, compared, with nothing written
    let repo3 = repo.join("r16");
    let two = Board::open("shop-team", &repo3, None, None, None).unwrap();
    two.run(|| {
        two.trial("pricing", || p_total.impact(load_order(3)));
        two.trial("export", || p_csv.impact(load_order(3)));
    });
    let count = two.passages().len();
    let only_pricing = two.map_of(&Selection { with: Some(["pricing".to_owned()].into()), ..Selection::all() });
    let no_export = two.map_of(&Selection { without: two.trials_of(&p_csv), ..Selection::all() });
    assert_eq!(only_pricing.facts, no_export.facts, "without a probed function's trials is with the others");
    assert!(only_pricing.choices.iter().all(|c| c.nature != "first_flow"), "one trial: no flow of the other");
    assert!(two.found().iter().any(|c| c.nature == "first_flow"), "the whole run still has its flows");
    assert_eq!(two.passages().len(), count, "nothing was written");
    assert!(!repo3.join(".risen-learning/map.json").exists());
    let _ = std::fs::remove_dir_all(&repo);
}
