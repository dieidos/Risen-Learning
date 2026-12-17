//! Which passages a Map is made of, and the thread of one passage. Split from `map.rs` (the file-length rule).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Value};

use crate::ledger::{Passage, State};
use crate::tree::Refused;

/// Which trials a Map is made of: those in `with` (when it is given), and none of those in `without`. A passage of no
/// trial belongs to a Map only when `with` is not given. The counterfactual: two Maps of the same run, compared,
/// without anything written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub with: Option<BTreeSet<String>>,
    pub without: BTreeSet<String>,
}

impl Selection {
    /// Every trial: the whole run.
    pub fn all() -> Selection {
        Selection::default()
    }

    pub fn keeps(&self, p: &Passage) -> bool {
        match &p.context.trial {
            Some(t) => self.with.as_ref().is_none_or(|w| w.contains(t)) && !self.without.contains(t),
            None => self.with.is_none(),
        }
    }

    /// A selection from JSON: `{"with": [labels] or null, "without": [labels]}`; anything else is refused by name.
    pub fn from_json(text: &str) -> Result<Selection, Refused> {
        let v: Value = serde_json::from_str(text).map_err(|_| Refused::ContextMalformed)?;
        let object = v.as_object().ok_or(Refused::ContextMalformed)?;
        let labels = |x: &Value| -> Result<BTreeSet<String>, Refused> {
            x.as_array()
                .ok_or(Refused::ContextMalformed)?
                .iter()
                .map(|l| l.as_str().map(str::to_owned).ok_or(Refused::ContextMalformed))
                .collect()
        };
        let mut s = Selection::default();
        for (key, value) in object {
            match key.as_str() {
                "with" if value.is_null() => {}
                "with" => s.with = Some(labels(value)?),
                "without" => s.without = labels(value)?,
                _ => return Err(Refused::ContextMalformed),
            }
        }
        Ok(s)
    }

    /// The passages it keeps, numbered again from 1 (their callers and second runs too), and, for each new number,
    /// the passage's own number in the run.
    pub fn select(&self, passages: &[Passage]) -> (Vec<Passage>, Vec<u64>) {
        let mut renumbered: BTreeMap<u64, u64> = BTreeMap::new();
        let (mut kept, mut back) = (Vec::new(), Vec::new());
        for p in passages.iter().filter(|p| self.keeps(p)) {
            let id = kept.len() as u64 + 1;
            renumbered.insert(p.id, id);
            let mut q = p.clone();
            q.id = id;
            q.context.parent = p.context.parent.and_then(|x| renumbered.get(&x).copied());
            q.context.again = p.context.again.and_then(|x| renumbered.get(&x).copied());
            kept.push(q);
            back.push(p.id);
        }
        (kept, back)
    }
}

/// The thread of a passage, by the fingerprints alone: for each of its arguments (and for its whole input, which is
/// the argument itself where a language passes one value), the latest earlier passage whose output it is, and that
/// passage's own thread. Returned as nested JSON: `{id, from: [ … ]}`.
pub fn thread(passages: &[Passage], id: u64) -> Result<Value, Refused> {
    fn walk(passages: &[Passage], id: u64, depth: usize) -> Value {
        let p = &passages[id as usize - 1];
        let mut from = Vec::new();
        if depth < 16 {
            let mut sources: Vec<u64> = Vec::new();
            for arg in p.args.iter().chain(std::iter::once(&p.input)) {
                let source = passages[..id as usize - 1]
                    .iter()
                    .rev()
                    .find(|q| q.state == State::Done && q.context.again.is_none() && q.output.as_ref() == Some(arg));
                if let Some(q) = source.filter(|q| !sources.contains(&q.id)) {
                    sources.push(q.id);
                    from.push(walk(passages, q.id, depth + 1));
                }
            }
        }
        json!({"id": p.id, "idea": p.idea, "rank": p.rank, "from": from})
    }
    if id == 0 || id > passages.len() as u64 {
        return Err(Refused::PassageUnknown);
    }
    Ok(walk(passages, id, 0))
}
