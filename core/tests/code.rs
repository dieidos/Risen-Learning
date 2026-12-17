//! what the code says of itself, on the Map and pruning.

use std::collections::BTreeMap;

use risen_learning_core::code::{files, key, key_among, proposed, Source, Types};
use risen_learning_core::map::{Choice, Facts};
use risen_learning_core::{judged_lines, Context, Ledger, Salt, State, Tree};

// ------------------------------------------------------------------ a SCIP index by hand: the few fields the core reads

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

/// `(line, symbol, last line when it defines it)`
fn document(path: &str, occurrences: &[(u8, &str, Option<u8>)]) -> Vec<u8> {
    let mut body = field(1, path.as_bytes());
    for (line, symbol, end) in occurrences {
        let mut o = field(1, &[*line, 4, 9]);
        o.extend(field(2, symbol.as_bytes()));
        if let Some(end) = end {
            o.extend([3 << 3, 1]);
            o.extend(field(7, &[*line, 0, *end, 1]));
        }
        body.extend(field(2, &o));
    }
    field(2, &body)
}

fn index(tool: &str, documents: &[Vec<u8>]) -> Vec<u8> {
    let mut out = field(1, &field(2, &field(1, tool.as_bytes())));
    documents.iter().for_each(|d| out.extend(d));
    out
}

const P: &str = "scip-python python shop 0 `shop`/";

/// `main` (an entry) → `total` → `add`, `retry`; `old` → `older`, which nothing reaches.
fn shop(total: &str) -> (Vec<u8>, Source) {
    let s = |name: &str| format!("{P}{name}().");
    let total = s(total);
    let names = [s("main"), s("add"), s("retry"), s("old"), s("older")];
    let [main, add, retry, old, older] = names.each_ref().map(String::as_str);
    let occurrences = [
        (1, main, Some(3)), (2, total.as_str(), None), (5, total.as_str(), Some(8)), (6, add, None), (7, retry, None),
        (10, add, Some(11)), (13, retry, Some(14)), (16, old, Some(18)), (17, older, None), (20, older, Some(21)),
    ];
    let text = "\n@app.command\n".replace("\n@", "@").repeat(1) + &"\n".repeat(20);
    let source = Source { texts: BTreeMap::from([("shop.py".to_owned(), text)]), ..Source::default() };
    (index("scip-python", &[document("shop.py", &occurrences)]), source)
}

fn salt() -> Salt {
    Salt::from_hex(&"5a".repeat(32)).unwrap()
}

fn int(n: i128) -> Tree {
    Tree::List(vec![Tree::int(n)])
}

/// One call from the outside, in a trial.
fn call(l: &mut Ledger, idea: &str, x: i128, y: i128, trial: &str, parent: Option<u64>) -> u64 {
    let context = Context { trial: Some(trial.to_owned()), parent, ..Context::default() };
    let id = l.enter(idea, &int(x), context).unwrap();
    l.leave(id, State::Done, Some(&Tree::int(y))).unwrap();
    id
}

fn natures(choices: &[Choice]) -> Vec<&str> {
    choices.iter().map(|c| c.nature).collect()
}

/// A run of the shop where the function `total` is called this way.
fn run(total: &str) -> Ledger {
    let mut l = Ledger::new(salt());
    let (index, source) = shop(total);
    let names = l.read_code(&index, &source).unwrap();
    assert_eq!(names[&l.idea("shop.py:old")], "shop.py:old", "the screen's names, by token");
    l.place(&format!("shop.{total}"), &format!("shop.py:{total}"));
    call(&mut l, &format!("shop.{total}"), 2, 20, "two lines", None);
    l
}

// ----------------------------------------------------------------------------------------------------------- the tests

#[test]
fn a_function_is_known_as_its_observer_knows_it() {
    let rust = "rust-analyzer cargo board-engine 0.1.0 tally/count().";
    assert_eq!(key("rust-analyzer", "src/tally.rs", rust), "board_engine::tally::count");
    let nested = "scip-python python p 0 `src.graph`/build().route().";
    assert_eq!(key("scip-python", "src/graph.py", nested), "src/graph.py:build.<locals>.route");
    assert_eq!(key("scip-python", "a.py", "scip-python python p 0 `a`/Cart#total()."), "a.py:Cart.total");
    let ts = "scip-typescript npm shop 1.0.0 src/`cart.ts`/total().";
    assert_eq!(key("scip-typescript", "src/cart.ts", ts), "src/cart.ts:total");
}

#[test]
fn a_rust_method_has_the_path_type_name_gives_it() {
    // as rust-analyzer writes them: the `impl` in its module, its type then its trait in brackets
    let ra = |d: &str| format!("rust-analyzer cargo risen-learning 0.1.0 {d}");
    assert_eq!(key("rust-analyzer", "src/ideas.rs", &ra("ideas/impl#[Board]map().")), "risen_learning::ideas::Board::map");
    let generic = ra("ideas/impl#[`Idea<F>`]impact().");
    assert_eq!(key("rust-analyzer", "src/ideas.rs", &generic), "risen_learning::ideas::Idea::impact");
    // the type is defined elsewhere (at the crate's root): its path is the type's, not the `impl`'s
    let mut types = Types::new();
    types.entry("Client".into()).or_default().insert(String::new());
    types.entry("Board".into()).or_default().extend(["board".to_owned(), "ideas".to_owned()]);
    let dd = ra("dd/impl#[Client]dd_ask().");
    assert_eq!(key_among("rust-analyzer", "src/dd.rs", &dd, &types), "risen_learning::Client::dd_ask");
    let fmt = ra("dd/impl#[DdError][`From<Error>`]from().");
    assert_eq!(key_among("rust-analyzer", "src/dd.rs", &fmt, &types), "risen_learning::dd::DdError::from");
    // two types of one name: the one of the `impl`'s module
    let map = ra("ideas/impl#[Board]map().");
    assert_eq!(key_among("rust-analyzer", "src/ideas.rs", &map, &types), "risen_learning::ideas::Board::map");
}

#[test]
fn what_nothing_reaches_opens_one_choice_at_its_head() {
    let l = run("total");
    let open = l.choices(&Facts::default(), Some("r1"));
    let dead: Vec<&Choice> = open.iter().filter(|c| c.nature == "never_reached").collect();
    assert_eq!(dead.len(), 1, "a chain is one Choice");
    assert_eq!(dead[0].subject, [l.idea("shop.py:old")]);
    let code = l.facts(None).code.unwrap();
    assert!(code.unreached.contains(&l.idea("shop.py:older")), "its whole chain is known");
    assert!(!code.unreached.contains(&l.idea("shop.py:retry")), "what recovers from an error is reached by its caller");
    let known = l.committed(&Facts::default(), Some("r1")).unwrap();
    assert_eq!(Facts::from_json(&known.to_json()).unwrap().to_json(), known.to_json(), "the Map reads back");
    judged_lines(&known).unwrap();
    assert!(l.choices(&known, Some("r1")).is_empty(), "committed: silence");
}

#[test]
fn a_function_a_trial_ran_is_not_unreached() {
    let mut l = run("total");
    let id = l.enter("shop.total", &int(3), Context::default()).unwrap();
    l.observe(id, "shop.py:old").unwrap(); // reached by a way the static reading did not see
    l.leave(id, State::Done, Some(&Tree::int(30))).unwrap();
    assert!(l.facts(None).code.unwrap().unreached.is_empty(), "nor what it calls");
}

#[test]
fn a_flow_the_code_leads_to_is_told_apart_from_an_observed_one() {
    let mut l = run("total");
    l.place("shop.add", "shop.py:add");
    call(&mut l, "shop.add", 1, 1, "alone", None);
    let facts = l.facts(None);
    assert!(facts.flows.is_empty(), "nobody saw `total` call `add`");
    assert!(facts.code.unwrap().deduced.contains(&(l.idea("shop.total"), l.idea("shop.add"))), "the code says it does");
}

#[test]
fn a_renamed_idea_opens_one_choice_and_keeps_its_history() {
    let first = run("total");
    let known = first.committed(&Facts::default(), Some("r1")).unwrap();
    let second = run("sum_up");
    let open = second.choices(&known, Some("r2"));
    assert_eq!(natures(&open), ["renamed"], "nothing it did before is new under its new name");
    let (old, new) = (first.idea("shop.total"), second.idea("shop.sum_up"));
    assert_eq!(open[0].subject, [old.clone(), new.clone()]);
    let next = second.committed(&known, Some("r2")).unwrap();
    assert_eq!(next.ideas.get(&new), Some(&2), "its passages under both names");
    assert!(!next.ideas.contains_key(&old));
    assert_eq!(next.code.as_ref().unwrap().renamed.get(&old), Some(&new), "and the Map says where it comes from");
    assert!(second.choices(&next, Some("r2")).is_empty());
}

#[test]
fn a_repository_not_read_again_loses_no_function() {
    let known = run("total").committed(&Facts::default(), Some("r1")).unwrap();
    let mut l = Ledger::new(salt());
    call(&mut l, "shop.sum_up", 2, 20, "two lines", None);
    assert!(!natures(&l.choices(&known, None)).contains(&"renamed"), "no index read: nothing is known to be gone");
    let (index, source) = shop("sum_up");
    l.read_code(&index, &Source { prefix: "other/".to_owned(), ..source }).unwrap();
    assert!(!natures(&l.choices(&known, None)).contains(&"renamed"), "another repository says nothing of this one");
}

#[test]
fn two_repositories_are_one_map() {
    let mut l = Ledger::new(salt());
    for name in ["shop/", "billing/"] {
        let (index, source) = shop("total");
        l.read_code(&index, &Source { prefix: name.to_owned(), ..source }).unwrap();
    }
    let code = l.facts(None).code.unwrap();
    assert_eq!(code.repositories.len(), 2);
    assert!(["shop/shop.py:old", "billing/shop.py:old"].iter().all(|k| code.unreached.contains(&l.idea(k))));
}

#[test]
fn a_library_is_entered_by_its_public_functions() {
    let mut l = Ledger::new(salt());
    let (index, mut source) = shop("total");
    let text: String = (0..22).map(|n| if n == 16 { "def old():\n" } else { "\n" }).collect();
    source.texts.insert("shop.py".to_owned(), text);
    source.texts.insert("pyproject.toml".to_owned(), "[build-system]\n".to_owned());
    l.read_code(&index, &source).unwrap();
    let code = l.facts(None).code.unwrap();
    assert!(!code.unreached.contains(&l.idea("shop.py:old")) && !code.unreached.contains(&l.idea("shop.py:older")));
}

#[test]
fn a_graph_without_an_entry_says_nothing() {
    let mut l = Ledger::new(salt());
    let (index, _) = shop("total");
    l.read_code(&index, &Source::default()).unwrap(); // no text: no entry can be found
    assert!(l.facts(None).code.unwrap().unreached.is_empty());
}

#[test]
fn a_variant_that_gives_the_same_is_compared_with_its_reference() {
    let mut l = Ledger::new(salt());
    let outer = l.enter("shop.total", &int(2), Context { trial: Some("with legacy".to_owned()), ..Context::default() }).unwrap();
    let legacy = call(&mut l, "shop.legacy", 7, 7, "with legacy", Some(outer));
    call(&mut l, "shop.inner", 8, 8, "with legacy", Some(legacy));
    l.leave(outer, State::Done, Some(&Tree::int(20))).unwrap();
    let variant = call(&mut l, "shop.total", 2, 20, "without legacy", None);
    let open = l.choices(&Facts::default(), None);
    let pruning: Vec<&Choice> = open.iter().filter(|c| c.nature == "pruning").collect();
    assert_eq!(pruning.len(), 1);
    assert_eq!(pruning[0].subject, [l.idea("shop.legacy")], "what it calls goes with it");
    assert_eq!(pruning[0].thread, [outer, variant], "the comparison itself: the reference, then the variant");
    assert!(!natures(&l.choices(&l.committed(&Facts::default(), None).unwrap(), None)).contains(&"pruning"));
}

#[test]
fn what_recovers_from_a_failure_is_never_pruned() {
    let mut l = Ledger::new(salt());
    let context = || Context { trial: Some("the network fails once".to_owned()), ..Context::default() };
    let outer = l.enter("shop.total", &int(2), context()).unwrap();
    let failed = l.enter("shop.fetch", &int(1), Context { parent: Some(outer), ..context() }).unwrap();
    l.leave(failed, State::Failed, Some(&Tree::Opaque("Timeout".to_owned()))).unwrap();
    call(&mut l, "shop.retry", 1, 1, "the network fails once", Some(outer));
    l.leave(outer, State::Done, Some(&Tree::int(20))).unwrap();
    call(&mut l, "shop.total", 2, 20, "the network holds", None);
    assert!(!natures(&l.choices(&Facts::default(), None)).contains(&"pruning"));
}

#[test]
fn a_passage_says_what_triggered_it() {
    let mut l = Ledger::new(salt());
    let by = |kind: &str| Context::from_json(&format!(r#"{{"who": "c1", "by": "{kind}"}}"#));
    for kind in ["developer", "agent", "user"] {
        l.enter("shop.total", &int(1), by(kind).unwrap()).unwrap();
        assert!(l.to_json().contains(&format!(r#""by":"{kind}""#)), "each passage must identify its trigger");
    }
    assert_eq!(by("robot").unwrap_err().name(), "CONTEXT_MALFORMED");
}

#[test]
fn an_index_that_is_not_one_is_refused() {
    assert_eq!(files(b"not an index").unwrap_err().name(), "INDEX_MALFORMED");
    assert_eq!(files(&shop("total").0).unwrap(), ["shop.py", "pyproject.toml", "package.json"]);
    assert_eq!(Source::from_json("{}").unwrap_err().name(), "CONTEXT_MALFORMED");
}

#[test]
fn doors_named_from_the_code_draw_a_map_without_running_anything() {
    let mut l = Ledger::new(salt());
    let (index, source) = shop("total");
    l.read_code(&index, &source).unwrap();
    assert!(l.door("shop.py:main") && l.door("shop.py:add"), "the code knows both doors");
    assert!(!l.door("shop.py:gone"), "a door the code does not know is said so");
    let facts = l.facts(Some("r1"));
    assert!(facts.ideas.is_empty() && facts.flows.is_empty(), "nothing ran, nothing is observed");
    let code = facts.code.clone().unwrap();
    let (main, add) = (l.idea("shop.py:main"), l.idea("shop.py:add"));
    assert_eq!(code.doors.iter().cloned().collect::<Vec<_>>(), { let mut d = vec![main.clone(), add.clone()]; d.sort(); d });
    assert_eq!(code.modules.get(&l.idea("shop.py:total")), Some(&main), "what main reaches, until another door");
    assert_eq!(code.modules.get(&l.idea("shop.py:retry")), Some(&main));
    assert!(!code.modules.contains_key(&add), "a door is no one's module");
    assert!(code.deduced.contains(&(main, add)), "the flow between two doors, as the code is written");
    let known = l.committed(&Facts::default(), Some("r1")).unwrap();
    assert_eq!(Facts::from_json(&known.to_json()).unwrap().to_json(), known.to_json(), "the Map reads back");
    judged_lines(&known).unwrap();
}

#[test]
fn a_map_without_doors_keeps_its_former_form() {
    let l = run("total");
    let json = l.facts(None).to_json();
    assert!(!json.contains("\"doors\""), "nothing new is written");
}

#[test]
fn the_code_proposes_its_entries_and_what_another_folder_calls() {
    // shop.py: `main` (an entry) → `total` → `rate` of lib/tax.py; tests/test_shop.py → `old`; `older` is nobody's
    let s = |name: &str| format!("{P}{name}().");
    let t = |name: &str| format!("scip-python python shop 0 `lib.tax`/{name}().");
    let u = |name: &str| format!("scip-python python shop 0 `tests.test_shop`/{name}().");
    let (main, total, old, older, rate, test) = (s("main"), s("total"), s("old"), s("older"), t("rate"), u("test_old"));
    let shop = document("shop.py", &[
        (1, &main, Some(3)), (2, &total, None), (5, &total, Some(8)), (6, &rate, None), (16, &old, Some(18)),
        (17, &older, None), (20, &older, Some(21)),
    ]);
    let tax = document("lib/tax.py", &[(1, &rate, Some(2))]);
    let tests = document("tests/test_shop.py", &[(1, &test, Some(3)), (2, &old, None)]);
    let text = |head: &str| head.to_owned() + &"\n".repeat(22);
    let texts = BTreeMap::from([
        ("shop.py".to_owned(), text("@app.command")),
        ("lib/tax.py".to_owned(), text("")),
        ("tests/test_shop.py".to_owned(), text("")),
    ]);
    let source = Source { texts, ..Source::default() };
    let doors = proposed(&index("scip-python", &[shop, tax, tests]), &source).unwrap();
    assert_eq!(doors, vec![("shop.py:main".to_owned(), "entry"), ("lib/tax.py:rate".to_owned(), "frontier")]);
}

/// Defect D.7: the run kept on this machine (`last-run.json`) keeps where each Idea lies in the code, so the Map
/// read back from it says the same as the Map of the run.
#[test]
fn the_run_read_back_keeps_the_places_of_its_ideas() {
    let l = run("total");
    let mut back = Ledger::from_json(salt(), &l.to_json()).unwrap();
    // `map what-if` reads the code again; the places are the run's, which the code alone cannot give
    let (index, source) = shop("total");
    back.read_code(&index, &source).unwrap();
    assert_eq!(back.facts(None).to_json(), l.facts(None).to_json(), "the same Map, places included");
    assert!(l.to_json().contains("\"place\""), "a passage carries its Idea's place, a token");
}
