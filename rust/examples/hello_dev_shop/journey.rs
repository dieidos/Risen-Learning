// The journey of `examples/hello_dev_shop.rs`, included as is by the example (the real door) and by
// `tests/hello_dev_shop.rs` (the stand-ins), so that a probe's path and the crate a Board observes stay the same.

use std::path::Path;

use dev_steps::world; // the steps the two cases share
use dev_steps::{Way, block, first_run, heard, quietly, shop, shows, temp, under, waiting, why_held, Journey, TeamDoor};
use risen_learning::ideas::Choice;
use risen_learning::{use_choice, use_idea, use_map, Board, Simulation};

// ── floor 3: a basket's total, and pay under approval ────────────────────────────────────────────────────────────────

mod basket {
    pub fn total(lines: Vec<(i64, f64)>) -> f64 {
        (lines.iter().map(|(q, p)| *q as f64 * p).sum::<f64>() * 100.0).round() / 100.0
    }

    /// What an agent writes when it does not know total() exists.
    pub fn line_sum(lines: Vec<(i64, f64)>) -> f64 {
        let mut s = 0.0;
        for (q, p) in lines {
            s += q as f64 * p;
        }
        (s * 100.0).round() / 100.0
    }
}

/// The first program: `total` wrapped, `pay` under approval (closed until a person says yes), the call graph.
fn first_file() -> String {
    let map = use_map();
    let total = use_idea(basket::total);
    let pay = use_choice(use_idea(payments::pay)); // a function under approval: closed until a person says yes
    let mut out = vec![format!("{:?}", total.impact(vec![(3, 1.5)]))];
    out.push(match quietly(|| pay.impact(("ada".to_owned(), 10))) {
        Ok(paid) => paid,
        Err(_) => "Held".to_owned(),
    });
    out.extend([map.to_string(), map.simulate().to_string(), map.anticipate(&[], &["total"]).to_string()]);
    out.join("\n")
}

// ── floor 8: a shop whose access check an agent skips, and a shop with a dead function ───────────────────────────────

/// The shop of the silo, as its index (`dev_steps::shop`) says: `total` calls `add`.
fn total(prices: Vec<i64>) -> i64 {
    add(prices)
}

fn add(prices: Vec<i64>) -> i64 {
    prices.iter().sum()
}

/// The shop, as the team wrote it: export goes through the access check, orders.
mod shop_r1 {
    pub fn rows(_: ()) -> Vec<(String, f64)> {
        vec![("ada".to_owned(), 12.5), ("bob".to_owned(), 4.0)]
    }

    /// The access check: a user reads their own orders.
    pub fn orders(user: String) -> Vec<(String, f64)> {
        rows(()).into_iter().filter(|r| r.0 == user).collect()
    }

    pub fn export(user: String) -> String {
        let mine: Vec<(String, f64)> = risen_learning::use_idea(orders).impact(user);
        mine.iter().map(|(_, amount)| format!("{amount:?}")).collect::<Vec<_>>().join(";")
    }
}

/// The agent's shortcut: export reads the store itself.
mod shop_r2 {
    pub fn export(user: String) -> String {
        let _ = user; // the shortcut: every row of the store, whoever asks
        super::shop_r1::rows(()).iter().map(|(_, amount)| format!("{amount:?}")).collect::<Vec<_>>().join(";")
    }
}

/// The shop under `root` (the team's export, or the agent's shortcut), its two functions wrapped, called once: what
/// export gave, and map.simulate().
fn shop_run(root: &Path, shortcut: bool) -> (String, Simulation, Board) {
    let board = Board::open("shop-team", root, None, None, None).unwrap().observing(&["hello_dev_shop"]);
    let _orders = use_idea(shop_r1::orders); // the access check, under probe
    let (export, bypass) = (use_idea(shop_r1::export), use_idea(shop_r2::export));
    let (exported, replayed) = board.run(|| board.trial("ada", || {
        let exported = if shortcut { bypass.impact("ada".to_owned()) } else { export.impact("ada".to_owned()) };
        (exported, use_map().simulate())
    }));
    (exported, replayed, board)
}

// ── the floor of the team: the payments ──────────────────────────────────────────────────────────────────────────────

/// The payments: pay, the sensitive path your agents call as a tool; refund, an agent's addition that calls pay from
/// inside (a version without refund simply never calls it).
mod payments {
    pub fn pay(call: (String, i64)) -> String {
        format!("paid {} to {}", call.1, call.0)
    }

    pub fn refund(call: (String, i64)) -> String {
        risen_learning::use_choice(risen_learning::use_idea(pay)).impact((call.0, -call.1))
    }
}

/// The payments under `root`: pay held, refund (if the agent wrote it) wrapped; each call's answer, map.simulate(),
/// the pending decisions, and the Board (to save its graph).
fn held_run(root: &Path, refund: bool, door: Option<&TeamDoor>, who: &str) -> (Vec<String>, Simulation, Vec<Choice>, Board) {
    let mut board = Board::open("pay-team", root, Some(who), None, None).unwrap();
    if let Some(door) = door {
        board = board.door(door.door());
    }
    let held = use_choice(use_idea(payments::pay));
    let p_refund = use_idea(payments::refund);
    let (said, replayed) = board.run(|| {
        let map = use_map();
        let mut said = vec![match quietly(|| held.impact(("ada".to_owned(), 10))) {
            Ok(paid) => format!("{who}: pay('ada', 10) → {paid}"),
            Err(why) => format!("{who}: pay('ada', 10) → Held: {}", why_held(&why)),
        }];
        if refund {
            said.push(format!("{who}: refund('ada', 2) → {}", p_refund.impact(("ada".to_owned(), 2))));
        }
        (said, map.simulate())
    });
    let open = waiting(&board);
    (said, replayed, open, board)
}

/// The journey: through the way's door (the real one by hand; the stand-in's under the tests).
pub fn journey(way: &Way) {
    let mut j = Journey::new("Hello, developer world — the shop").code(dev_steps::snippets::SHOP);
    println!("Blackboard | Shop: A records the access check. B can detect and repair a bypass using that same Map.");
    j.tell(way, "numbered call graphs, trial result shapes and verdicts with a saved sign-in. No values, names or code. One explicit graph proof.", 64);
    let (repo, said) = first_run("shop", first_file);

    j.floor("floor 3 — a first file: one wrapped function, one function under approval, the call graph");

    world::wrapped(&mut j, &said, &["4.5"], &["total([(3, 1.5)]) → 4.5"], basket::total, vec![(1, 4.0)], 4.0);
    world::closed(&mut j, &said, 1, "pay = use_choice(pay): closed by default — no approval service, no caller declared: Held", "pay('ada', 10) → Held");
    world::kept(&mut j, &repo, "shop", &["4.5", "\"ada\"", "paid"], "4.5, « ada », « paid »");

    world::simulated(&mut j, &said);
    world::anticipated(&mut j, &said, "total", None, || world::unwritten("shop", basket::total, basket::line_sum, vec![(3, 1.5)], "a basket"));

    world::duplicates(&mut j, "shop", basket::total, basket::line_sum, vec![(3, 1.5)], "a basket");
    #[cfg(feature = "observe")]
    world::contradiction(&mut j, "shop", shop_run, "export reaches rows without passing through orders", "export('ada')", ("12.5", "12.5;4.0"), "bob's order, in ada's export");
    world::silo(&mut j, way, "shop", |root| shop(root, "hello_dev_shop"), total, vec![1, 2], "shop-team", "hello_dev_shop", "two lines", "old", &[]);

    j.floor("floor + — the team");
    dev_steps::scene(); // the third scene: a new call to a sensitive function waits for a person
    heard("pay = use_choice(pay), called by who=\"agent-a\" — declared by the code, not an identity");

    j.step("A sensitive function stays closed to a new caller: Held, and a decision waits.", || {
        let (said, _, open, _) = held_run(&temp("shop-pay"), false, None, "agent-a");
        assert!(said[0].contains("Held"), "{said:?}");
        let caller = open.into_iter().find(|c| c.nature == "first_caller").unwrap();
        let mut out = said.clone();
        out.push(format!("  first_caller pending — {caller}"));
        shows(out);
    });

    heard("“Tests pass, the code drifts.” — around the function under approval");

    j.step("Only the entry call is gated; the new call shows up against the committed graph (code 2: a CI running map simulate blocks the merge until a person approves)", || {
        let root = temp("shop-refund");
        let door = None; // no approval service: pay stays held as an entry; refund calls it from inside
        let (_, _, _, board) = held_run(&root, false, door, "agent-a");
        board.save_map().unwrap(); // `risen-learning map --save`
        let (said, replayed, _, board) = held_run(&root, true, door, "agent-a");
        assert!(said[1] == "agent-a: refund('ada', 2) → paid -2 to ada" && replayed.code() == 2, "{said:?}\n{replayed}");
        assert!(replayed.to_string().contains("new call: refund → pay"), "{replayed}");
        let mut out = under("an agent adds refund(), which calls pay() from inside:", &said);
        out.push("map.simulate() against the committed graph:".to_owned());
        out.extend(block(&replayed.to_string(), "  New, to decide", None));
        out.push(format!("  code {}", replayed.code()));
        board.save_map().unwrap(); // the person's yes: `risen-learning map --save`
        let (_, replayed, _, _) = held_run(&root, true, door, "agent-a");
        assert_eq!(replayed.code(), 0, "{replayed}");
        out.push("a person approves: risen-learning map --save, committed; map.simulate():".to_owned());
        out.push(format!("  code {}", replayed.code()));
        shows(out);
    });

    #[cfg(feature = "observe")]
    j.step("Rust local check: a saved Map distinguishes clean, new caller and stale index (0, 2, 3)", || {
        let root = temp("shop-index");
        shop(&root, "hello_dev_shop");
        std::fs::create_dir_all(root.join(".risen-learning")).unwrap();
        std::fs::write(root.join(".risen-learning/doors"), "hello_dev_shop::main\n").unwrap();
        held_run(&root, false, None, "agent-a").3.save_map().unwrap();
        let reference = std::fs::read(root.join(".risen-learning/map.json")).unwrap();
        assert_eq!(held_run(&root, false, None, "agent-a").1.code(), 0);
        assert_eq!(held_run(&root, true, None, "agent-a").1.code(), 2);
        let source = root.join("src/main.rs");
        let sum = ring::digest::digest(&ring::digest::SHA256, &std::fs::read(&source).unwrap());
        let hash: String = sum.as_ref().iter().map(|b| format!("{b:02x}")).collect();
        std::fs::write(root.join("index.scip.sum"), format!("{hash}  src/main.rs\n")).unwrap();
        std::fs::write(source, "fn main() { /* changed */ }\n").unwrap();
        let stale = held_run(&root, false, None, "agent-a").1;
        assert!(stale.code() == 3 && stale.unread.iter().any(|s| s.contains("older than")), "{stale}");
        assert_eq!(std::fs::read(root.join(".risen-learning/map.json")).unwrap(), reference);
    });

    world::committed(&mut j, "shop", basket::total, vec![(3, 1.5)], "a basket");

    j.end(way, "Four lines of risen-learning.com played on the shop, each with its output above.");
}
