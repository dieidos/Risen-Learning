//! in Rust: the Map reads the code, its altitude, and its past. No network. The index is written by
//! hand, as `rust-analyzer scip` writes it.

use std::path::{Path, PathBuf};
use std::process::Command;

use risen_learning::ideas::{use_idea, Board};

fn add(prices: Vec<i64>) -> i64 {
    prices.iter().sum()
}

fn total(prices: Vec<i64>) -> i64 {
    add(prices)
}

fn sum_up(prices: Vec<i64>) -> i64 {
    add(prices)
}

fn field(number: u8, bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![number << 3 | 2];
    let mut n = bytes.len();
    while n > 127 {
        out.push(n as u8 & 0x7f | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
    out.extend(bytes);
    out
}

/// `index.scip` of a shop where `main` calls `total`, which calls `add`; `old` calls `older`, and nothing calls `old`.
/// Its crate is this test's: `code`.
fn shop(root: &Path, total: &str) {
    let occurrence = |line: u8, name: &str, end: Option<u8>| {
        let mut o = field(1, &[line, 4, 9]);
        o.extend(field(2, format!("rust-analyzer cargo code 0.1.0 {name}().").as_bytes()));
        if let Some(end) = end {
            o.extend([3 << 3, 1]);
            o.extend(field(7, &[line, 0, end, 1]));
        }
        field(2, &o)
    };
    let mut document = field(1, b"src/main.rs");
    for (line, name) in [(0, "main"), (3, total), (6, "add"), (9, "old"), (12, "older")] {
        document.extend(occurrence(line, name, Some(line + 2)));
    }
    for (line, name) in [(1, total), (4, "add"), (10, "older")] {
        document.extend(occurrence(line, name, None));
    }
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.rs"), "fn main() {\n}\n").unwrap();
    let mut index = field(1, &field(2, &field(1, b"rust-analyzer")));
    index.extend(field(2, &document));
    std::fs::write(root.join("index.scip"), index).unwrap();
}

fn repository(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rl-code-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    shop(&dir, "total");
    dir
}

fn natures(board: &Board) -> Vec<String> {
    board.found().into_iter().map(|c| c.nature).collect()
}

#[test]
fn the_map_reads_the_code() {
    let root = repository("dead");
    let (p_total, p_sum_up) = (use_idea(total), use_idea(sum_up));
    let board = Board::open("shop-team", &root, None, Some("r1"), None).unwrap();
    board.run(|| board.trial("two lines", || p_total.impact(vec![1, 2])));
    let dead: Vec<_> = board.found().into_iter().filter(|c| c.nature == "never_reached").collect();
    assert_eq!(dead.len(), 1, "a chain opens one Choice, at its head");
    assert!(dead[0].to_string().contains("reaches old "));
    assert_eq!(board.draw().unreached, ["old", "older"], "down to each function");
    board.save_map().unwrap();
    assert!(natures(&board).is_empty(), "committed: silence");

    shop(&root, "sum_up");
    let second = Board::open("shop-team", &root, None, Some("r2"), None).unwrap();
    second.run(|| second.trial("two lines", || p_sum_up.impact(vec![1, 2])));
    assert_eq!(natures(&second), ["renamed"], "a renamed Idea opens one Choice");
    second.save_map().unwrap();
    assert!(natures(&second).is_empty(), "and keeps its history");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_deduced_flow_and_the_past() {
    let root = repository("past");
    let (p_total, p_add) = (use_idea(total), use_idea(add));
    let board = Board::open("shop-team", &root, Some("alice"), None, None).unwrap();
    board.run(|| (p_total.impact(vec![1, 2]), p_add.impact(vec![1])));
    assert!(board.draw().to_string().contains("not observed: total → add"), "told apart from an observed one");
    let around = board.map_around(&p_add);
    assert!(!around.choices.is_empty() && around.choices.iter().all(|c| c.subject.contains(&board.idea(&p_add.key))));
    board.save_map().unwrap();
    let git = |args: &[&str]| {
        let hooks = format!("core.hooksPath={}", root.join("none").display());
        let own = ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", &hooks];
        assert!(Command::new("git").args(own).args(args).current_dir(&root).output().unwrap().status.success());
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "r1"]);
    board.run(|| p_total.impact(vec![3]));
    board.save_map().unwrap();
    let count = board.passages().len();
    let past = board.map_at("HEAD").unwrap();
    assert!(past.to_string().contains("as committed at HEAD") && past.to_string().contains("total (1)"));
    assert_eq!(board.passages().len(), count, "nothing ran");
    assert!(board.map_at("v9").is_err());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn who_triggered_it_and_what_was_not_read() {
    let root = repository("who");
    let p_total = use_idea(total);
    let by = |board: Board| {
        board.run(|| p_total.impact(vec![1]));
        let context = board.passages()[0].context.clone();
        (context.who, context.by)
    };
    let open = |who| Board::open("t", &root, who, None, None).unwrap();
    let said = |who: &str, by: &str| (Some(who.to_owned()), Some(by.to_owned()));
    assert_eq!(by(open(Some("alice"))), said("alice", "developer"), "each passage must identify its trigger");
    assert_eq!(by(open(Some("alice")).by_an_agent()), said("alice", "agent"));
    assert_eq!(by(open(None).by_users(|| Some("c7".to_owned()))), said("c7", "user"));
    assert_eq!(by(open(None).by_users(|| None)), (None, None));

    for name in ["a", "b"] {
        shop(&root.join(name), "total");
    }
    let both = open(None).covering(&[&root.join("a"), &root.join("b")]);
    assert_eq!(both.draw().unreached, ["old", "older"], "one crate seen twice is one crate");
    std::thread::sleep(std::time::Duration::from_millis(50));
    std::fs::write(root.join("src/main.rs"), "fn main() {\n}\n\n").unwrap();
    assert!(open(None).draw().to_string().contains("older than the code"));
    // (F.2): with its digests, the index is judged by what the files hold, whatever their dates
    let listed = risen_learning_core::code::files(&std::fs::read(root.join("index.scip")).unwrap()).unwrap();
    let sum: String = listed
        .iter()
        .filter_map(|f| std::fs::read(root.join(f)).ok().map(|b| (f, b)))
        .map(|(f, b)| {
            let d: String = ring::digest::digest(&ring::digest::SHA256, &b).as_ref().iter().map(|x| format!("{x:02x}")).collect();
            format!("{d}  {f}\n")
        })
        .collect();
    std::fs::write(root.join("index.scip.sum"), sum).unwrap();
    assert!(!open(None).draw().to_string().contains("older than the code"), "same content, a later date: the index holds");
    let lf = std::fs::read(root.join("src/main.rs")).unwrap();
    let crlf: Vec<u8> = lf.iter().flat_map(|&b| if b == b'\n' { vec![b'\r', b'\n'] } else { vec![b] }).collect();
    std::fs::write(root.join("src/main.rs"), &crlf).unwrap();
    assert!(!open(None).draw().to_string().contains("older than the code"), "a clone that writes CRLF holds the same code");
    std::fs::write(root.join("src/main.rs"), &lf).unwrap();
    std::fs::write(root.join("src/main.rs"), "fn main() {\n}\n\n// changed\n").unwrap();
    assert!(open(None).draw().to_string().contains("older than the code"), "changed content: write it again");
    // verification of (F2): beside the digests, a module come since, or a file the index read that is gone
    std::fs::write(root.join("src/main.rs"), &lf).unwrap();
    assert!(!open(None).draw().to_string().contains("older than the code"), "as written again: the index holds");
    std::fs::create_dir_all(root.join("target/debug")).unwrap();
    std::fs::write(root.join("target/debug/build.rs"), "fn x() {}\n").unwrap();
    assert!(!open(None).draw().to_string().contains("older than the code"), "a build's folder is not code come since");
    std::fs::write(root.join("src/legacy.rs"), "pub fn migrate() {}\n").unwrap();
    assert!(open(None).draw().to_string().contains("older than the code"), "a module come since: write it again");
    std::fs::remove_file(root.join("src/legacy.rs")).unwrap();
    std::fs::remove_file(root.join("src/main.rs")).unwrap();
    assert!(open(None).draw().to_string().contains("older than the code"), "a file the index read, gone: write it again");
    std::fs::write(root.join("src/main.rs"), &lf).unwrap();
    std::fs::remove_file(root.join("index.scip.sum")).unwrap();
    std::fs::remove_file(root.join("index.scip")).unwrap();
    assert!(open(None).draw().to_string().contains("no index.scip"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn doors_named_from_the_code_draw_a_map_without_running_anything() {
    let root = repository("doors");
    std::fs::create_dir_all(root.join(".risen-learning")).unwrap();
    std::fs::write(root.join(".risen-learning/doors"), "# the shop's doors\ncode::total\ncode::old  # kept\ncode::ghost\n")
        .unwrap();
    let board = Board::open("shop-team", &root, None, None, None).unwrap();
    let said = board.draw().to_string();
    assert!(said.contains("Doors, from the code: old, total"), "{said}");
    assert!(said.contains("Modules, from the code: ") && said.contains("total ⊃ add"), "{said}");
    assert!(said.contains("Doors the code does not know: code::ghost"), "{said}");
    assert!(!said.contains("not observed here"), "nothing ran, so nothing was to be observed: {said}");
    assert!(board.passages().is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_code_not_read_is_never_nothing_new() {
    let root = repository("unread");
    let doors = root.join(".risen-learning/doors");
    std::fs::create_dir_all(root.join(".risen-learning")).unwrap();
    std::fs::write(&doors, "code::main
").unwrap();
    let open = || Board::open("shop-team", &root, None, None, None).unwrap();
    open().save_map().unwrap();
    assert!(natures(&open()).is_empty() && open().code_unread().is_empty(), "nothing new");
    std::fs::write(&doors, "code::main
code::add
").unwrap();
    assert_eq!(natures(&open()), ["door_named"], "a door named by the agent is a Choice");
    assert!(open().draw().to_string().contains("door named: add is a door since the committed Map"));
    std::fs::write(&doors, "code::add
").unwrap();
    assert!(natures(&open()).contains(&"door_gone".to_owned()), "and so is a door taken away");
    std::thread::sleep(std::time::Duration::from_millis(50));
    std::fs::write(root.join("src/main.rs"), "fn main() {
}

").unwrap();
    assert!(!open().code_unread().is_empty(), "an old index: the code was not read, asked before any Map");
    let said = open().draw().to_string();
    assert!(said.contains("Nothing can be said new") && !said.contains("Nothing new since"), "{said}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_method_read_from_the_index_is_the_one_its_probe_knows() {
    // the probe knows a function by `std::any::type_name`; the index must name a method the same way
    use risen_learning_core::code::key;
    let symbol = "rust-analyzer cargo risen-learning 0.1.0 ideas/impl#[Board]draw().";
    assert_eq!(key("rust-analyzer", "src/ideas.rs", symbol), std::any::type_name_of_val(&Board::draw));
}

#[test]
fn a_salt_from_a_clone_is_read_as_untrusted() {
    // bounded, never through a linked folder (a junction on Windows: no right needed), owner-only on Unix when made
    let root = std::env::temp_dir().join(format!("rl-salt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (big, fresh, away, repo) = (root.join("big"), root.join("fresh"), root.join("away"), root.join("repo"));
    std::fs::create_dir_all(big.join(".risen-learning")).unwrap();
    std::fs::write(big.join(".risen-learning/salt"), "ab".repeat(1024)).unwrap();
    let said = Board::open("t", &big, None, None, None).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(said.contains("at most"), "{said}");
    std::fs::create_dir_all(&fresh).unwrap();
    Board::open("t", &fresh, None, None, None).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(fresh.join(".risen-learning/salt")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    std::fs::create_dir_all(&away).unwrap();
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::write(away.join("salt"), format!("{}\n", "00".repeat(32))).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&away, repo.join(".risen-learning")).unwrap();
    #[cfg(windows)]
    {
        let link = repo.join(".risen-learning");
        let made = Command::new("cmd").arg("/C").arg("mklink").arg("/J").arg(&link).arg(&away).output().unwrap();
        assert!(made.status.success(), "{made:?}");
    }
    let said = Board::open("t", &repo, None, None, None).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(said.contains("a link"), "{said}");
    #[cfg(windows)]
    std::fs::remove_dir(repo.join(".risen-learning")).unwrap(); // the junction alone, never what it leads to
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_doors_file_from_a_clone_is_read_as_untrusted() {
    // it comes with the repository: no hidden character printed back, bounded in lines and bytes, never through a link
    let root = repository("wary");
    std::fs::create_dir_all(root.join(".risen-learning")).unwrap();
    let doors = root.join(".risen-learning/doors");
    let long = "x".repeat(513);
    let many: String = (0..266).map(|i| format!("code::f{i}\n")).collect();
    std::fs::write(&doors, format!("code::total\ncode::g\u{202e}one\ncode::\u{1b}[31mred\n{long}\n{many}")).unwrap();
    let said = Board::open("shop-team", &root, None, None, None).unwrap().draw().to_string();
    assert!(!said.contains('\u{202e}') && !said.contains('\u{1b}') && !said.contains(&long), "{said}");
    assert!(said.contains("code::f254") && !said.contains("code::f255"), "at most 256 doors: {said}");
    std::fs::write(&doors, format!("code::total\n{}", "#".repeat(64 * 1024))).unwrap();
    let big = Board::open("shop-team", &root, None, None, None).unwrap().draw().to_string();
    assert!(!big.contains("Doors, from the code"), "too large: not read: {big}");
    let secret = root.join("elsewhere.txt");
    std::fs::write(&secret, "code::total\nTOKEN=not-for-the-screen\n").unwrap();
    std::fs::remove_file(&doors).unwrap();
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(&secret, &doors).is_ok();
    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_file(&secret, &doors).is_ok();
    if linked {
        let via = Board::open("shop-team", &root, None, None, None).unwrap().draw().to_string();
        assert!(!via.contains("TOKEN") && !via.contains("Doors, from the code"), "{via}");
    }
    let _ = std::fs::remove_dir_all(&root);
}
