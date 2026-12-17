//! **One JSON face for the bindings** (Python, wasm): text in, JSON text out, for the
//! modules of lots 3 to 6 — the analysis, the 144 constructions, the remit to the guardian, the
//! question to the guardian, the request answered offline, and the double key. The bindings
//! (`python/src/binding.rs`, `wasm/src/binding.rs`) only wrap these, so that the two faces never
//! diverge.

use crate::rules::Refused;
use crate::syntax::*;
use serde_json::{json, Value};

/// `check_text` → `[{"line", "level", "codes", "kind"}]`.
pub fn check(text: &str) -> Value {
    Value::Array(
        crate::analyse::check_text(text)
            .into_iter()
            .map(|v| json!({"line": v.line, "level": v.level.to_string(), "codes": v.codes, "kind": v.kind}))
            .collect(),
    )
}

/// The numbers of D.6 a text employs, and the names of those it does not.
pub fn coverage(text: &str) -> Value {
    let used = crate::coverage::employed(text);
    let never: Vec<Value> = crate::coverage::constructions().into_iter().filter(|c| !used.contains(&c.n)).map(|c| json!({"n": c.n, "name": c.name})).collect();
    json!({"employed": used, "never": never})
}

/// The block (JSON) → the rows' fields remitted to the guardian, and the instance names.
pub fn remit(block: &Block) -> Value {
    let (rows, names) = crate::remit::remit(block);
    json!({
        "rows": rows.into_iter().map(|r| json!({"collection": r.collection, "op": r.op, "fields": r.fields})).collect::<Vec<_>>(),
        "names": names,
    })
}

/// The first line of a request → the guardian's question (`relation()`, `"v": 1`) and its class.
pub fn question(text: &str) -> Result<Value, Refused> {
    let b = crate::parse(text)?;
    let Some((_, h, body)) = b.lines().next() else { return Err(Refused::new("LINE_REFUSED", 0, 0, "a request has one line")) };
    let q = crate::question::question(h, body)?;
    let phase = match q.phase {
        crate::question::Phase::P => "P",
        crate::question::Phase::C => "C",
        crate::question::Phase::E => "E",
    };
    Ok(json!({"question": q.json, "phase": phase, "side": q.side}))
}

/// A request (its first line) answered offline on a journal's lines, at point `at` (all when
/// absent): the matching lines, as a block.
pub fn ask(journal: &str, request: &str, at: Option<usize>) -> Result<Block, Refused> {
    let j = crate::parse(journal)?;
    let r = crate::parse(request)?;
    let Some((_, h, body)) = r.lines().next() else { return Err(Refused::new("LINE_REFUSED", 0, 0, "a request has one line")) };
    let state = crate::interp::at(&j, at.unwrap_or(usize::MAX));
    let header = Header::of(h.from.clone(), None, h.places.clone(), Seal::default(), Marks::default());
    let items = crate::interp::ask(&state, body).into_iter().map(|b| Item::Line { header: header.clone(), body: b }).collect();
    Ok(Block { items, names: j.names.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_json_face() {
        let c = check("[cœur]\n          Ⓨa ⇆t1:3 Ⓣi\n");
        assert_eq!(c[1]["level"], "D");
        assert!(coverage("\n[cœur]\n          Ⓨa ⇆t1:3 Ⓣi\n")["employed"].as_array().unwrap().len() > 3);
        assert_eq!(question("[trinity → cœur]\n          ? ⇆? Ⓣi\n").unwrap()["question"]["q"], "idea_traces");
        let a = ask("[cœur]\n          Ⓨa ⇆t1:3 Ⓣi\n          Ⓨb ⇆t2:3 Ⓣj\n", "[trinity → cœur]\n          ? ⇆? Ⓣi\n", None).unwrap();
        assert_eq!(a.lines().count(), 1);
    }
}
