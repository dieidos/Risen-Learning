// The journey of `examples/hello_dev_accounts.rs`, included as is by the example (the real door) and by
// `tests/hello_dev_accounts.rs` (the stand-ins), so that a probe's path and the crate a Board observes stay the same.

use std::path::Path;

use dev_steps::world; // the steps the two cases share
#[cfg(feature = "observe")]
use dev_steps::block;
use dev_steps::{Way, first_run, heard, index, quietly, shows, temp, waiting, Journey, TeamDoor};
use risen_learning::ideas::Choice;
use risen_learning::{use_choice, use_idea, use_map, Board, ChoiceRefused, Simulation};

// ── floor 3: an email check, and a decision point where an agent would guess ────────────────────────────────────────

fn valid_email(s: String) -> bool {
    s.contains('@') && s.rsplit('@').next().is_some_and(|domain| domain.contains('.'))
}

/// What an agent writes when it does not know valid_email() exists.
fn email_ok(s: String) -> bool {
    let (user, domain) = s.split_once('@').unwrap_or((&s, ""));
    !user.is_empty() && domain.contains('.')
}

fn to_close(inactive_days: Option<i64>) -> Result<bool, ChoiceRefused> {
    let Some(days) = inactive_days else {
        use_choice("no activity date: close the account or keep it?")?; // where an agent would guess
        return Ok(false);
    };
    Ok(days > 365)
}

/// The first program: two functions wrapped, a decision point, the call graph.
fn first_file() -> String {
    let map = use_map();
    let (p_valid, p_close) = (use_idea(valid_email), use_idea(to_close));
    let mut out = vec![
        format!("{} {}", p_valid.impact("ada@x.io".to_owned()), p_valid.impact("ada@x".to_owned())),
        format!("{} {}", p_close.impact(Some(400)).unwrap(), p_close.impact(None).unwrap()),
    ];
    out.extend([map.to_string(), map.simulate().to_string(), map.anticipate(&[], &["to_close"]).to_string()]);
    out.extend(use_choice(()).iter().map(|choice| format!("waits: {choice}")));
    out.join("\n")
}

// ── floor 8: an account service whose access check an agent skips, and account jobs with a dead migration ───────────

/// The account service, as the team wrote it: contact goes through the access check, find.
mod accounts_r1 {
    pub fn users(_: ()) -> Vec<(String, String)> {
        vec![("ada".to_owned(), "ada@x.io".to_owned()), ("bob".to_owned(), "bob@x.io".to_owned())]
    }

    /// The access check: one reads one's own account, or support does.
    pub fn find(call: (String, String)) -> Vec<(String, String)> {
        let (who, name) = call;
        users(()).into_iter().filter(|u| u.0 == name && (who == name || who == "support")).collect()
    }

    pub fn contact(call: (String, String)) -> String {
        let found: Vec<(String, String)> = risen_learning::use_idea(find).impact(call);
        found.iter().map(|(_, email)| email.as_str()).collect::<Vec<_>>().join(";")
    }
}

/// The agent's shortcut: contact reads the store itself — every user of the store, whoever asks.
mod accounts_r2 {
    // agent: begin
    pub fn contact(_call: (String, String)) -> String {
        super::accounts_r1::users(()).iter().map(|(_, email)| email.as_str()).collect::<Vec<_>>().join(";")
    }
    // agent: end
}

/// The account service under `root` (the team's contact, or the agent's shortcut), its two functions wrapped, called
/// once: what contact gave, and map.simulate().
fn accounts_run(root: &Path, shortcut: bool) -> (String, Simulation, Board) {
    let board = Board::open("accounts-team", root, None, None, None).unwrap().observing(&["hello_dev_accounts"]);
    let _find = use_idea(accounts_r1::find); // the access check, under probe
    let (contact, bypass) = (use_idea(accounts_r1::contact), use_idea(accounts_r2::contact));
    let ada = || ("ada".to_owned(), "ada".to_owned());
    let (said, replayed) = board.run(|| board.trial("ada", || {
        let said = if shortcut { bypass.impact(ada()) } else { contact.impact(ada()) };
        (said, use_map().simulate())
    }));
    (said, replayed, board)
}

/// The account jobs of the silo, as their index (`indexed`) says: `main` calls `close_inactive`, which calls `count`;
/// `migrate_v1` calls `old_schema`, and nothing calls `migrate_v1`.
fn close_inactive(days: Vec<i64>) -> i64 {
    count(days)
}

fn count(days: Vec<i64>) -> i64 {
    days.iter().filter(|d| **d > 365).count() as i64
}

fn migrate_v1(_: ()) -> i64 {
    old_schema(())
}

fn old_schema(_: ()) -> i64 {
    1
}

/// The account jobs' `index.scip` under `root`, as `rust-analyzer scip` writes it.
fn indexed(root: &Path) {
    let defined = [(0, "main"), (3, "close_inactive"), (6, "count"), (9, "migrate_v1"), (12, "old_schema")];
    index(root, "hello_dev_accounts", &defined, &[(1, "close_inactive"), (4, "count"), (10, "old_schema")]);
}

// ── the floor of the team: a decision taken once, and deletion under approval ────────────────────────────────────────

/// The deletion: delete_account, the sensitive path your agents call as a tool; purge_inactive, an agent's addition
/// that calls delete_account from inside (a version without it simply never calls it).
mod deletion {
    pub fn delete_account(name: String) -> String {
        format!("deleted {name}")
    }

    // agent: begin
    pub fn purge_inactive(_: ()) -> Vec<String> {
        let delete = risen_learning::use_choice(risen_learning::use_idea(delete_account));
        ["bob"].iter().map(|name| delete.impact((*name).to_owned())).collect()
    }
    // agent: end
}

/// Accounts and deletion in one program: its functions wrapped, delete_account held, called as agents call them.
fn layer_run(root: &Path, shortcut: bool, purge: bool, door: Option<&TeamDoor>) -> (Vec<String>, Simulation, Vec<Choice>, Board) {
    let mut board = Board::open("accounts-team", root, Some("agent-a"), None, None).unwrap();
    if let Some(door) = door {
        board = board.door(door.door());
    }
    let board = board.observing(&["hello_dev_accounts"]);
    let _find = use_idea(accounts_r1::find); // the access check, under probe
    let (contact, bypass) = (use_idea(accounts_r1::contact), use_idea(accounts_r2::contact));
    let delete = use_choice(use_idea(deletion::delete_account));
    let p_purge = use_idea(deletion::purge_inactive);
    let ada = || ("ada".to_owned(), "ada".to_owned());
    let (said, replayed) = board.run(|| board.trial("ada", || {
        let mut said = vec![if shortcut { bypass.impact(ada()) } else { contact.impact(ada()) }];
        said.push(quietly(|| delete.impact("bob".to_owned())).unwrap_or_else(|_| "held".to_owned())); // no caller approved
        if purge {
            said.extend(p_purge.impact(()));
        }
        (said, use_map().simulate())
    }));
    let open = waiting(&board);
    (said, replayed, open, board)
}

/// The journey: through the way's door (the real one by hand; the stand-in's under the tests).
pub fn journey(way: &Way) {
    let mut j = Journey::new("Hello, developer world — the account service").code(dev_steps::snippets::ACCOUNTS);
    println!("Blackboard | Accounts: run --handoff agent-a, then --handoff agent-b. B checks the same question without asking twice.");
    j.tell(way, "numbered call graphs, trial result shapes and verdicts with a saved sign-in. No values, names or code. One explicit graph proof.", 64);
    let (repo, said) = first_run("accounts", first_file);

    j.floor("floor 3 — a first file: one wrapped function, one decision point, the call graph");

    j.step("Rust local check: the Map records valid_email but not the unused email_ok", || {
        let root = temp("accounts-trial");
        let board = Board::open("accounts", &root, None, None, None).unwrap();
        let valid = use_idea(valid_email);
        let unused = use_idea(email_ok);
        let calls = board.run(|| board.trial("signup", || {
            assert!(valid.impact("ada@x.io".to_owned()));
            use_map().to_string()
        }));
        assert!(board.trials_of(&valid).contains("signup"));
        assert!(board.trials_of(&unused).is_empty());
        assert!(calls.contains("valid_email") && !calls.contains("email_ok"), "{calls}");
    });
    world::wrapped(&mut j, &said, &["true false", "true false"],
        &["valid_email('ada@x.io'), valid_email('ada@x') → true false", "to_close(400 days inactive), to_close(no date) → true false"],
        valid_email, "bob@x.io".to_owned(), true);

    heard("“The agent guesses instead of asking.”");

    j.step("Not sure? It asks, you decide.  (use_choice(words): the code went on; the decision waits)", || {
        assert!(said.contains("waits: raised hand: to_close: no activity date: close the account or keep it?"), "{said}");
        shows(said.lines().filter(|l| l.starts_with("waits:")));
    });

    world::kept(&mut j, &repo, "accounts", &["ada@x.io", "activity date"], "ada@x.io, « activity date »");

    world::simulated(&mut j, &said);
    world::anticipated(&mut j, &said, "to_close", Some("waits:"), || ());

    world::duplicates(&mut j, "accounts", valid_email, email_ok, "ada@x.io".to_owned(), "sign-up");
    #[cfg(feature = "observe")]
    world::contradiction(&mut j, "accounts", accounts_run, "contact reaches users without passing through find", "contact('ada')", ("ada@x.io", "ada@x.io;bob@x.io"), "bob's email, given to ada");
    world::silo(&mut j, way, "accounts", indexed, close_inactive, vec![400, 30], "accounts-team", "hello_dev_accounts", "two accounts", "migrate",
        &["migrate_v1() → old_schema(): the old migration, called by nothing since the move"]);

    j.floor("floor + — the team");
    #[cfg(feature = "observe")]
    dev_steps::scene(); // the third scene: a new call to a sensitive function waits for a person
    #[cfg(feature = "observe")]
    heard("An agent changes the code; map.simulate() shows it against the committed graph; a person approves");

    #[cfg(feature = "observe")]
    j.step("Nothing else to read: the agent fixes code 1 from the message; a person approves code 2, not the code", || {
        let root = temp("accounts-layer");
        let door = None; // no approval service: delete_account stays held as an entry; purge_inactive calls it from inside
        let (_, _, _, board) = layer_run(&root, false, false, door);
        board.save_map().unwrap(); // the call graph, committed
        let (_, accepted, _, _) = layer_run(&root, false, false, door);
        assert_eq!(accepted.code(), 0, "{accepted}");

        // the agent's change: a shortcut in contact, a purge into delete_account
        let (_, replayed, _, _) = layer_run(&root, true, true, door);
        assert!(replayed.code() == 1 && replayed.to_string().contains("bypassed check"), "{replayed}");
        let mut out = vec![format!("an agent changes {} lines; nobody reads them. map.simulate():", dev_steps::agent_lines(include_str!("journey.rs")))];
        out.extend(block(&replayed.to_string(), "  contradiction:", Some("  silo:")));
        out.push(format!("  code {} → back to the agent, alone", replayed.code()));
        shows(out);

        // the agent takes its shortcut back; the purge stays
        let (_, replayed, _, board) = layer_run(&root, false, true, door);
        assert!(replayed.code() == 2 && replayed.to_string().contains("new call: purge_inactive → delete_account"), "{replayed}");
        let mut out = vec!["the agent fixes it from the message; map.simulate():".to_owned()];
        out.extend(block(&replayed.to_string(), "  New, to decide", None));
        out.push(format!("  code {} → a person reads these lines, not the code", replayed.code()));
        shows(out);

        board.save_map().unwrap(); // the person's yes: `risen-learning map --save`
        let (_, replayed, open, _) = layer_run(&root, false, true, door);
        assert!(replayed.code() == 0 && open.is_empty(), "{replayed}");
        shows([
            "a person approves: risen-learning map --save, committed as the new baseline; map.simulate():".to_owned(),
            format!("  code {} — lines of the agent's code a person had to read, among what the tests walk: 0", replayed.code()),
        ]);
    });

    j.step("the readings: use_map(focus=…), use_map(level=\"module\"|\"function\")", || {
        let (a, b) = (use_idea(valid_email), use_idea(email_ok));
        let board = Board::open("team", temp("accounts-readings"), None, None, None).unwrap();
        board.run(|| board.trial("sign-up", || (a.impact("ada@x.io".to_owned()), b.impact("ada@x.io".to_owned()))));
        assert!(board.map_around(&b).to_string().contains("email_ok"));
        shows(["in Rust: board.map_around(&email_ok), the call graph around one function; no level= reading"]);
    });

    j.end(way, "Four lines of risen-learning.com played on the account service, each with its output above.");
}
