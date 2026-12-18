//! The steps the two developer Hello Worlds share (`hello_dev_shop.rs`, `hello_dev_accounts.rs`), written once and
//! played on a minimal file by `hello_dev_world.rs`, as the Python `hello_dev_world.py` holds them. Each prints the same
//! lines whatever the case; the case gives its functions, its values and its words. What you write for each step is
//! the case's own (`snippets.rs`, keyed by the step's title).
//!
//! Here rather than in `hello_dev_world.rs`: each example and each `tests/*.rs` is a crate of its own, and
//! `examples/dev_steps` is the one module every developer Hello World includes. The functions run inside the calling
//! crate, so a probe's path and the crates a Board observes stay the case's.

use std::path::Path;

use risen_learning::probe::Probed;
use risen_learning::{use_choice, use_idea, use_map, Board, Simulation};

use super::{block, heard, lines_of, natures, parsed, scene, shows, temp, Journey, Way};

/// A function's own name, as Python's `__name__`: the last segment of its path.
fn name_of<F>(_: &F) -> &'static str {
    std::any::type_name::<F>().rsplit("::").next().unwrap_or_default()
}

/// use_idea: the first file printed `first`; the wrapped `f` answers `args` as `f` itself; an `Err` comes back the same.
pub fn wrapped<A, R, F>(j: &mut Journey, said: &str, first: &[&str], seen: &[&str], f: F, args: A, answer: R)
where
    A: Probed + Clone,
    R: Probed + Clone + PartialEq + std::fmt::Debug + 'static,
    F: Fn(A) -> R + Copy,
{
    j.step("use_idea: a wrapped function behaves the same — same return, same exception", || {
        assert_eq!(said.lines().take(first.len()).collect::<Vec<_>>(), first, "{said}");
        shows(seen);
        let probed = use_idea(f);
        assert!(probed.impact(args.clone()) == f(args.clone()) && f(args) == answer);
        assert_eq!(use_idea(parsed).impact("x".to_owned()), parsed("x".to_owned()));
    });
}

/// use_choice(use_idea(f)): with no approval service and no caller declared, line `line` of the first file is Held.
pub fn closed(j: &mut Journey, said: &str, line: usize, title: &str, seen: &str) {
    j.step(title, || {
        assert_eq!(said.lines().nth(line), Some("Held"), "{said}");
        shows([seen]);
    });
}

/// use_map(): the graph is kept at the git root; none of `values` is written in it.
pub fn kept(j: &mut Journey, repo: &Path, folder: &str, values: &[&str], searched: &str) {
    j.step("use_map(): the call graph, kept at the git root — never a value, never a string of your code", || {
        let names = super::kept(repo, folder, values);
        shows([format!(".risen-learning/: {}", names.join(", ")), format!("searched in them: {searched} — none found")]);
    });
}

pub fn simulated(j: &mut Journey, said: &str) {
    j.floor("floor 5 — map.simulate and map.anticipate");

    j.step("map.simulate(): the three rules in order, then the new calls; exit code 0 to 3", || {
        assert!(said.contains("duplicate: none") && said.contains("contradiction: none") && said.contains("silo: not checked"), "{said}");
        shows(block(said, "Simulation of", Some("Anticipated")));
    });
}

/// map.anticipate(without=`name`): the run replayed without it; `also` runs inside the step.
pub fn anticipated(j: &mut Journey, said: &str, name: &str, until: Option<&str>, also: impl FnOnce()) {
    j.step("map.anticipate(without=…): the run replayed without one function; nothing is written", || {
        assert!(said.contains(&format!("Anticipated before an agent acts, without {name} (nothing is written)")), "{said}");
        shows(block(said, "Anticipated", until));
        also();
    });
}

/// map.anticipate writes nothing: `.risen-learning/` is the same before and after.
pub fn unwritten<A, R, F, G>(case: &str, original: F, copy: G, args: A, trial: &str)
where
    A: Probed + Clone,
    R: Probed + Clone + 'static,
    F: Fn(A) -> R,
    G: Fn(A) -> R,
{
    let root = temp(&format!("{case}-anticipate"));
    let without = name_of(&copy);
    let (a, b) = (use_idea(original), use_idea(copy));
    let listed = || std::fs::read_dir(root.join(".risen-learning")).unwrap().flatten().map(|e| e.file_name()).collect::<Vec<_>>();
    let board = Board::open("team", &root, None, None, None).unwrap();
    board.run(|| board.trial(trial, || {
        let map = use_map();
        a.impact(args.clone());
        b.impact(args);
        let before = listed();
        assert!(map.anticipate(&[], &[without]).to_string().contains(&format!("without {without}")));
        assert_eq!(listed(), before);
    }));
}

/// An agent's copy of `original`: code 1; the agent keeps `original` alone: code 0.
pub fn duplicates<A, R, F, G>(j: &mut Journey, case: &str, original: F, copy: G, args: A, trial: &str)
where
    A: Probed + Clone,
    R: Probed + Clone + 'static,
    F: Fn(A) -> R,
    G: Fn(A) -> R,
{
    j.floor("floor 8 — the three rules, each broken once by an agent");
    scene();
    heard("“My agent redoes what exists.”");

    j.step("Duplicates are caught.  (code 1: the agent keeps one, alone; then code 0)", || {
        let root = temp(&format!("{case}-duplicate"));
        let (kept, extra) = (name_of(&original), name_of(&copy));
        let (a, b) = (use_idea(original), use_idea(copy));
        let board = Board::open("team", &root, None, None, None).unwrap();
        let replayed = board.run(|| board.trial(trial, || {
            a.impact(args.clone());
            b.impact(args.clone());
            use_map().simulate()
        }));
        assert!(natures(&replayed.duplicate) == ["duplicate"] && replayed.code() == 1, "{replayed}");
        let board = Board::open("team", &root, None, None, None).unwrap();
        let again = board.run(|| board.trial(trial, || {
            a.impact(args);
            use_map().simulate()
        }));
        assert!(again.code() == 0 && again.corrected.len() == 1, "{again}");
        let mut out = vec![format!("an agent adds {extra}(), which answers like {kept}():")];
        out.extend(block(&replayed.to_string(), "  duplicate:", Some("  contradiction:")));
        out.push(format!("  code {}", replayed.code()));
        out.push(format!("the agent keeps {kept}() alone; map.simulate():"));
        out.extend(lines_of(&again.to_string(), &["duplicate:", "Corrected"]).iter().map(|l| format!("  {l}")));
        out.push(format!("  code {}", again.code()));
        shows(out);
    });
}

/// An agent goes round the access check: what `run` gave before and after, and code 1. `run(root, shortcut)` plays
/// one revision (the team's, or the agent's shortcut) and gives what the call gave, the simulation and the Board.
/// Seen only in a build instrumented for coverage (`src/observe.rs`): the cases call it under the feature `observe`.
pub fn contradiction(
    j: &mut Journey,
    case: &str,
    run: impl Fn(&Path, bool) -> (String, Simulation, Board),
    reaches: &str,
    called: &str,
    values: (&str, &str),
    told: &str,
) {
    scene();
    heard("“Tests pass, the code drifts.”");

    j.step("Contradictions are flagged.  (an agent skipped the access check: code 1)", || {
        let root = temp(&format!("{case}-contradiction"));
        let (before, _, board) = run(&root, false);
        board.save_map().unwrap(); // `risen-learning map --save`
        let reference = (case == "shop").then(|| std::fs::read(root.join(".risen-learning/map.json")).unwrap());
        let (after, replayed, _) = run(&root, true);
        assert!(natures(&replayed.contradiction).contains(&"bypassed_door") && replayed.code() == 1, "{replayed}");
        assert!(replayed.to_string().contains(reaches), "{replayed}");
        assert_eq!((before.as_str(), after.as_str()), values);
        let rewritten = reaches.split(' ').next().unwrap_or_default();
        let mut out = vec![
            format!("an agent rewrites {rewritten}() to read the store itself; nothing fails:"),
            format!("  {called} was '{before}', is now '{after}' — {told}"),
        ];
        out.extend(block(&replayed.to_string(), "  contradiction:", Some("  silo:")));
        out.push(format!("  code {}", replayed.code()));
        if let Some(reference) = reference {
            out.push(restore_orders(&root, &run, &reference));
        }
        shows(out);
    });
}

pub fn restore_orders(root: &Path, run: impl Fn(&Path, bool) -> (String, Simulation, Board), reference: &[u8]) -> String {
    let (exported, fixed, _) = run(root, false);
    assert_eq!(exported, "12.5");
    assert!(fixed.contradiction.is_empty() && fixed.code() == 0, "{fixed}");
    assert_eq!(std::fs::read(root.join(".risen-learning/map.json")).unwrap(), reference);
    format!("  orders restored: export('ada') = '{exported}', no contradiction (code {}). Same Map.", fixed.code())
}

/// What nothing reaches: « to look at » (code 0) until the engine proves it (code 1); only numbers cross. `index(root)`
/// writes the code's index under `root`; `f` is the function the tests call, of crate `krate` (the one observed).
#[allow(clippy::too_many_arguments)]
pub fn silo<A, R, F>(
    j: &mut Journey,
    way: &Way,
    case: &str,
    index: impl FnOnce(&Path),
    f: F,
    args: A,
    team: &str,
    krate: &str,
    trial: &str,
    unsaid: &str,
    first: &[&str],
) where
    A: Probed + Clone,
    R: Probed + Clone + 'static,
    F: Fn(A) -> R,
{
    heard("“Code that nothing calls anymore.”");

    j.step("Silos are flagged.  (« to look at » until the engine proves it; proven, the agent takes it out)", || {
        let root = temp(&format!("{case}-silo"));
        index(&root);
        // the code's entry, named as the team names it (`.risen-learning/doors`): a release build reads no stack above
        // the wrapped function, and without an entry the graph is not presented to the engine
        std::fs::create_dir_all(root.join(".risen-learning")).unwrap();
        std::fs::write(root.join(".risen-learning/doors"), format!("{krate}::main\n")).unwrap();
        let probed = use_idea(f);
        // observing this crate, as Python observes the repository: in a debug build, the stack above the wrapped function
        // gives the run's entry too
        let board = Board::open(team, &root, None, None, None).unwrap().observing(&[krate]);
        let engine = (way.sign_in)().context("personal");
        let mut replayed = board.run(|| board.trial(trial, || {
            probed.impact(args);
            let map = use_map();
            let simulation = map.simulate();
            map.anticipate(&[trial], &[]);
            simulation
        }));
        assert_eq!(replayed.silo.len() + replayed.proven.len(), 1);
        assert!(replayed.silo.iter().chain(&replayed.proven).all(|c| c.nature == "never_reached") && replayed.code() == 0, "{replayed}");
        let seen: Vec<String> = block(&replayed.to_string(), "  silo:", Some("  ")).into_iter().take(2).collect();
        // on your own space (`context("personal")`): the stand-in's door under the tests, the engine's by hand
        replayed.prove(&engine).unwrap();
        assert!(replayed.silo.is_empty() && replayed.proven.len() == 1 && replayed.code() == 1, "{replayed}");
        // what crossed, as the stand-in door read it; on the real door this SDK keeps no copy of what it sends
        assert!(!serde_json::to_string(&*way.asked.lock().unwrap()).unwrap().contains(unsaid), "only numbers cross");
        let mut out: Vec<String> = first.iter().map(|l| (*l).to_owned()).collect();
        out.extend(seen.iter().map(|l| l.trim().to_owned()));
        out.push("  code 0: automatic advice does not block the merge".to_owned());
        out.push("the engine proves it (only numbers cross):".to_owned());
        out.extend(lines_of(&replayed.to_string(), &["silo:", "Proven", "proven"]).iter().map(|l| format!("  {l}")));
        out.push(format!("  code {}", replayed.code()));
        shows(out);
    });
}

/// Once `risen-learning map --save` is committed, use_choice(()) says only what is new: a caller never seen.
pub fn committed<A, R, F>(j: &mut Journey, case: &str, f: F, args: A, trial: &str)
where
    A: Probed + Clone,
    R: Probed + Clone + 'static,
    F: Fn(A) -> R,
{
    j.step("the committed graph: once saved, only new callers are reported", || {
        let root = temp(&format!("{case}-committed"));
        let a = use_idea(f);
        let board = Board::open("team", &root, Some("dev-1"), Some("r1"), None).unwrap();
        board.run(|| board.trial(trial, || a.impact(args.clone())));
        board.save_map().unwrap();
        let board = Board::open("team", &root, Some("dev-1"), Some("r2"), None).unwrap();
        assert!(board.run(|| board.trial(trial, || {
            a.impact(args.clone());
            use_choice(())
        })).is_empty());
        let board = Board::open("team", &root, Some("agent-a"), Some("r2"), None).unwrap();
        let new = board.run(|| board.trial(trial, || {
            a.impact(args);
            use_choice(())
        }));
        assert_eq!(natures(&new), ["first_caller"]);
        shows(["dev-1 again: nothing to decide".to_owned(), format!("agent-a, a caller never seen: {}", new[0])]);
    });
}
