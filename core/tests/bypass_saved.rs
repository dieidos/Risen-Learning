//! A bypass never enters the Map: the save refuses it by name, whatever the order of the calls, and
//! the bypass stays shown until the code is fixed. The three orders of `proof_order.py`, one test each.

use risen_learning_core::map::Facts;
use risen_learning_core::{Context, Ledger, Refused, Salt, State, Tree};

fn salt() -> Salt {
    Salt::from_hex(&"5a".repeat(32)).unwrap()
}

/// One probed call, in a trial, that reaches `rows` (a function without a probe) when `reads` says so.
fn call(l: &mut Ledger, idea: &str, parent: Option<u64>, reads: bool) -> u64 {
    let context = Context { trial: Some("export".to_owned()), parent, ..Context::default() };
    let id = l.enter(idea, &Tree::List(vec![Tree::int(1)]), context).unwrap();
    if reads {
        l.observe(id, "shop.py:rows").unwrap();
    }
    id
}

fn done(l: &mut Ledger, id: u64) {
    l.leave(id, State::Done, Some(&Tree::int(1))).unwrap();
}

/// The shop: export reads rows through orders, the access check.
fn shop() -> Ledger {
    let mut l = Ledger::new(salt());
    let export = call(&mut l, "shop.export", None, false);
    let orders = call(&mut l, "shop.orders", Some(export), true);
    done(&mut l, orders);
    done(&mut l, export);
    l
}

/// The agent's shortcut: export reads rows itself; `orders_first` calls the access check alone before it.
fn shortcut(orders_first: bool) -> Ledger {
    let mut l = Ledger::new(salt());
    if orders_first {
        let orders = call(&mut l, "shop.orders", None, true);
        done(&mut l, orders);
    }
    let export = call(&mut l, "shop.export", None, true);
    done(&mut l, export);
    l
}

fn bypasses(l: &Ledger, known: &Facts) -> usize {
    l.choices(known, None).iter().filter(|c| c.nature == "bypassed_door").count()
}

/// What `risen-learning map --save` writes, read back as the next run reads it.
fn saved(l: &Ledger, known: &Facts) -> Facts {
    Facts::from_json(&l.committed(known, None).unwrap().to_json()).unwrap()
}

fn refused_then_shown_again(known: Facts, orders_first: bool) {
    let run = shortcut(orders_first);
    assert_eq!(bypasses(&run, &known), 1, "shown at exit 1 before the save");
    assert_eq!(run.committed(&known, None).map(|_| ()), Err(Refused::BypassNotSaved), "the save refuses it, by name");
    assert_eq!(bypasses(&shortcut(orders_first), &known), 1, "nothing was saved: the next run shows it again");
}

#[test]
fn a_bypass_in_the_first_map_orders_first_is_refused() {
    refused_then_shown_again(Facts::default(), true);
}

#[test]
fn a_bypass_after_a_committed_map_export_first_is_refused() {
    let first = saved(&shop(), &Facts::default());
    assert!(first.bypasses.is_empty(), "the shop goes through its door");
    refused_then_shown_again(first, false);
}

#[test]
fn a_bypass_after_a_committed_map_orders_first_is_refused() {
    refused_then_shown_again(saved(&shop(), &Facts::default()), true);
}

#[test]
fn a_map_committed_before_with_a_bypass_shows_it_again_and_the_next_save_drops_it() {
    // a Map saved before this rule, which let the bypass in: the bypass is shown again (code 1)
    let mut before = saved(&shop(), &Facts::default());
    let export_first = shortcut(false);
    before.bypasses.insert(("t-export".into(), "t-rows".into(), "t-orders".into()));
    for (a, f, d) in Facts::from_json(&export_first.facts(None).to_json()).unwrap().bypasses {
        before.bypasses.insert((a, f, d));
    }
    assert_eq!(bypasses(&export_first, &before), 1, "a bypass in a Map committed before is shown again");
    // once the code is fixed, the save goes through, and the Map it writes holds no bypass
    let fixed = saved(&shop(), &before);
    assert!(fixed.bypasses.is_empty(), "the next save drops what the old Map held");
}
