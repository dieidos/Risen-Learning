// The journey of `examples/hello_dev_world.rs`, included as is by the example (the real door) and by
// `tests/hello_dev_world.rs` (the stand-ins), so that a probe's path and the crate a Board observes stay the same.

use std::path::Path;

use dev_steps::world; // the steps the two cases share
use dev_steps::{Way, first_run, heard, quietly, shop, shows, temp, waiting, why_held, Journey, TeamDoor};
use risen_learning::ideas::Choice;
use risen_learning::{use_choice, use_idea, use_map, Board, Simulation};

// ── floor 3: the minimal file ────────────────────────────────────────────────────────────────────────────────────────

mod minimal {
    pub fn price(call: (i64, i64)) -> i64 {
        let (qty, unit) = call;
        qty * unit
    }

    /// What an agent writes when it does not know price() exists.
    pub fn times(call: (i64, i64)) -> i64 {
        let (qty, unit) = call;
        unit * qty
    }

    pub fn send(amount: i64) -> String {
        format!("sent {amount}")
    }
}

/// The first program: `price` wrapped, `send` under approval (closed until a person says yes), the call graph.
fn first_file() -> String {
    let map = use_map();
    let price = use_idea(minimal::price);
    let send = use_choice(use_idea(minimal::send)); // a function under approval: closed until a person says yes
    let mut out = vec![price.impact((2, 3)).to_string()];
    out.push(match quietly(|| send.impact(6)) {
        Ok(sent) => sent,
        Err(_) => "Held".to_owned(),
    });
    out.extend([map.to_string(), map.simulate().to_string(), map.anticipate(&[], &["price"]).to_string()]);
    out.join("\n")
}

// ── floor 8: notes whose access check an agent skips, and the shop's index for the silo ──────────────────────────────

/// The notes, as the team wrote them: read goes through the access check, mine.
mod notes_r1 {
    pub fn store(_: ()) -> Vec<(String, String)> {
        vec![("ada".to_owned(), "a".to_owned()), ("bob".to_owned(), "b".to_owned())]
    }

    /// The access check: one reads one's own notes.
    pub fn mine(user: String) -> Vec<(String, String)> {
        store(()).into_iter().filter(|r| r.0 == user).collect()
    }

    pub fn read(user: String) -> String {
        let own: Vec<(String, String)> = risen_learning::use_idea(mine).impact(user);
        own.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join(";")
    }
}

/// The agent's shortcut: read goes to the store itself.
mod notes_r2 {
    pub fn read(user: String) -> String {
        let _ = user; // the shortcut: every note of the store, whoever asks
        super::notes_r1::store(()).iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join(";")
    }
}

/// One revision of the notes (the team's, or the agent's shortcut): the access check under probe, read called once;
/// what it gave, map.simulate(), and the Board.
fn notes_run(root: &Path, shortcut: bool) -> (String, Simulation, Board) {
    let board = Board::open("notes-team", root, None, None, None).unwrap().observing(&["hello_dev_world"]);
    let _mine = use_idea(notes_r1::mine); // the access check, under probe
    let (read, bypass) = (use_idea(notes_r1::read), use_idea(notes_r2::read));
    let (said, replayed) = board.run(|| board.trial("ada", || {
        let said = if shortcut { bypass.impact("ada".to_owned()) } else { read.impact("ada".to_owned()) };
        (said, use_map().simulate())
    }));
    (said, replayed, board)
}

/// The shop of the silo, as its index (`dev_steps::shop`) says: `total` calls `add`.
fn total(prices: Vec<i64>) -> i64 {
    add(prices)
}

fn add(prices: Vec<i64>) -> i64 {
    prices.iter().sum()
}

// ── the floor of the team: send under approval ───────────────────────────────────────────────────────────────────────

/// send held, called once by `who`: its answer, and the Choices still waiting.
fn send_run(root: &Path, door: Option<&TeamDoor>, who: &str) -> (String, Vec<Choice>) {
    let mut board = Board::open("send-team", root, Some(who), None, None).unwrap();
    if let Some(door) = door {
        board = board.door(door.door());
    }
    let held = use_choice(use_idea(minimal::send));
    let said = board.run(|| match quietly(|| held.impact(6)) {
        Ok(sent) => format!("{who}: send(6) → {sent}"),
        Err(why) => format!("{who}: send(6) → Held: {}", why_held(&why)),
    });
    (said, waiting(&board))
}

/// The journey: through the way's door (the real one by hand; the stand-in's under the tests).
pub fn journey(way: &Way) {
    let mut j = Journey::new("Hello, developer world — the eight words on a minimal file").code(dev_steps::snippets::WORLD);
    j.tell(way, "numbered call graphs, trial result shapes and verdicts with a saved sign-in. No values, names or code. One explicit graph proof.", 64);
    let (repo, said) = first_run("minimal", first_file);

    j.floor("floor 3 — a first file: one wrapped function, one function under approval, the call graph");
    world::wrapped(&mut j, &said, &["6"], &["price(2, 3) → 6"], minimal::price, (4, 5), 20);
    world::closed(&mut j, &said, 1, "send = use_choice(send): closed by default — no approval service, no caller declared: Held", "send(6) → Held");
    world::kept(&mut j, &repo, "minimal", &["sent 6", "qty * unit"], "« sent 6 », « qty * unit »");

    world::simulated(&mut j, &said);
    world::anticipated(&mut j, &said, "price", None, || world::unwritten("world", minimal::price, minimal::times, (2, 3), "an order"));

    world::duplicates(&mut j, "world", minimal::price, minimal::times, (2, 3), "an order");
    #[cfg(feature = "observe")]
    world::contradiction(&mut j, "world", notes_run, "read reaches store without passing through mine", "read('ada')", ("a", "a;b"), "bob's note, read by ada");
    world::silo(&mut j, way, "world", |root| shop(root, "hello_dev_world"), total, vec![1, 2], "shop-team", "hello_dev_world", "two lines", "old", &[]);

    j.floor("floor + — the team");
    dev_steps::scene(); // the third scene: a new call to a sensitive function waits for a person
    heard("send = use_choice(send), called by who=\"agent-a\" — declared by the code, not an identity");

    j.step("A sensitive function stays closed to a new caller: Held, and a decision waits.", || {
        let (said, waiting) = send_run(&temp("world-send"), None, "agent-a");
        assert!(said.contains("Held"), "{said}");
        let caller = waiting.into_iter().find(|c| c.nature == "first_caller").unwrap();
        shows([said, format!("  a decision waits — {caller}")]);
    });

    world::committed(&mut j, "world", minimal::price, (2, 3), "an order");

    j.end(way, "The eight words on a minimal file; the two cases play them on a shop and on an account service.");
}
