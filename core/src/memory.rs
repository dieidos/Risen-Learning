use crate::map::Facts;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

// Rank only the existing suggestions. The verdict belongs to the last step, never an intermediate step.
// A single failed game must not erase a suggestion or turn it into an automatic action.
pub(crate) fn prioritize(answer: &mut Value, request: &Value) {
    let mut failed = BTreeSet::new();
    let mut passed = BTreeSet::new();
    for game in request["games"].as_array().into_iter().flatten() {
        let Some(steps) = game["steps"].as_array() else {
            continue;
        };
        let moves = match steps.last().and_then(|step| step["won"].as_bool()) {
            Some(false) => &mut failed,
            Some(true) => &mut passed,
            None => continue,
        };
        for step in steps {
            moves.extend(step["moves"].as_array().into_iter().flatten().filter_map(Value::as_u64));
        }
    }
    // Shared setup alone is not evidence that a proposal revisits a failure.
    failed.retain(|m| !passed.contains(m));
    if let Some(items) = answer
        .get_mut("simulation")
        .and_then(|s| s.get_mut("proposals"))
        .and_then(Value::as_array_mut)
    {
        items.sort_by_key(|item| {
            !item["moves"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_u64)
                .any(|n| failed.contains(&n))
        });
    }
}

fn add<K: Ord + Clone>(out: &mut BTreeMap<K, u64>, base: &BTreeMap<K, u64>, branch: &BTreeMap<K, u64>) -> Option<()> {
    for k in base.keys() {
        branch.get(k)?;
    }
    for (k, n) in branch {
        let delta = n.checked_sub(*base.get(k).unwrap_or(&0))?;
        let next = out.entry(k.clone()).or_default();
        *next = next.checked_add(delta)?;
    }
    Some(())
}

fn extend<K: Ord + Clone, V: Eq + Clone>(
    out: &mut BTreeMap<K, V>,
    base: &BTreeMap<K, V>,
    branch: &BTreeMap<K, V>,
) -> Option<()> {
    if base.iter().any(|(k, v)| branch.get(k) != Some(v)) {
        return None;
    }
    for (k, v) in branch {
        if out.entry(k.clone()).or_insert_with(|| v.clone()) != v {
            return None;
        }
    }
    Some(())
}

// Require a lossless trip through the decoder. Never silently discard an unknown field.
fn checked(v: &Value) -> Option<Facts> {
    let facts = Facts::from_json(&v.to_string()).ok()?;
    let canonical: Value = serde_json::from_str(&facts.to_json()).ok()?;
    (canonical == *v).then_some(facts)
}

// Additions relative to one exact base. The caller supplies stable contribution IDs.
// Refuse a reused ID with different content. A Git conflict uses its two index stages.
pub(crate) fn batch(data: &str) -> Option<String> {
    let (before, items): (Value, Vec<(String, Value)>) = serde_json::from_str(data).ok()?;
    let base = checked(&before)?;
    base.salt_mark.as_ref()?;
    let mut out = base.clone();
    let mut seen = BTreeMap::new();
    for (id, value) in &items {
        if id.is_empty() {
            return None;
        }
        if let Some(previous) = seen.insert(id, value) {
            if previous != value {
                return None;
            }
            continue;
        }
        let b = checked(value)?;
        if b.salt_mark != base.salt_mark || b.revision != base.revision || b.code != base.code {
            return None;
        }
        add(&mut out.ideas, &base.ideas, &b.ideas)?;
        add(&mut out.flows, &base.flows, &b.flows)?;
        add(&mut out.graph, &base.graph, &b.graph)?;
        extend(&mut out.results, &base.results, &b.results)?;
        extend(&mut out.modules, &base.modules, &b.modules)?;
        macro_rules! union {
            ($field:ident) => {
                if !base.$field.is_subset(&b.$field) {
                    return None;
                }
                out.$field.extend(b.$field.iter().cloned());
            };
        }
        union!(callers);
        union!(bypasses);
        union!(repeated);
        union!(marks);
        union!(prunings);
    }
    // Recompute derived facts once over the complete union, retaining the base's recorded duplicates.
    Some(out.merged(&Facts::default()).to_json())
}

// The two sides of a merge in conflict on one Map, `[base, left, right]` (`{}` when git holds no base): the joined Map,
// as text, and how many results each side changed in its own way. Neither of those is taken: the base's stays, so that
// the next run says « changed result ».
pub(crate) fn join(data: &str) -> Option<String> {
    type Results = BTreeMap<(String, String), Value>;
    let (base, mut left, mut right): (Value, Value, Value) = serde_json::from_str(data).ok()?;
    let contributions = serde_json::json!([base, [["2", left], ["3", right]]]);
    if let Some(whole) = batch(&contributions.to_string()) {
        return Some(serde_json::json!([whole, 0]).to_string());
    }
    let results = |side: &Value| -> Option<Results> {
        let rows = side["results"].as_array().into_iter().flatten();
        rows.map(|r| Some(((r[0].as_str()?.to_owned(), r[1].as_str()?.to_owned()), r[2].clone()))).collect()
    };
    let (start, mut mine, mut theirs) = (results(&base)?, results(&left)?, results(&right)?);
    let both: Vec<_> = mine.keys().filter(|k| theirs.contains_key(*k)).cloned().collect();
    let mut apart = 0u64;
    for k in both {
        if mine[&k] == theirs[&k] {
            continue;
        }
        let before = start.get(&k);
        if before == Some(&mine[&k]) {
            mine.insert(k.clone(), theirs[&k].clone()); // the side that changed it
        } else if before == Some(&theirs[&k]) {
            theirs.insert(k.clone(), mine[&k].clone());
        } else {
            apart += 1;
            for side in [&mut mine, &mut theirs] {
                match before {
                    Some(out) => drop(side.insert(k.clone(), out.clone())),
                    None => drop(side.remove(&k)),
                }
            }
        }
    }
    for (side, kept) in [(&mut left, mine), (&mut right, theirs)] {
        side.as_object_mut()?.insert("results".into(), kept.into_iter().map(|((i, g), o)| serde_json::json!([i, g, o])).collect());
    }
    let facts = |side: &Value| Facts::from_json(&side.to_string()).ok();
    let mut joined: Value = serde_json::from_str(&facts(&left)?.merged(&facts(&right)?).to_json()).ok()?;
    // what the base counted is in each of the two sides: counted once
    let once = |n: &Value, before: u64| -> Option<Value> { Some(n.as_u64()?.saturating_sub(before).max(1).into()) };
    for (idea, n) in joined["ideas"].as_object_mut()? {
        *n = once(n, base["ideas"][idea.as_str()].as_u64().unwrap_or(0))?;
    }
    for calls in ["flows", "graph"] {
        let count = |row: &Value| -> u64 {
            let known = base[calls].as_array().into_iter().flatten().find(|b| b[0] == row[0] && b[1] == row[1]);
            known.and_then(|b| b[2].as_u64()).unwrap_or(0)
        };
        for row in joined.get_mut(calls).and_then(Value::as_array_mut).into_iter().flatten() {
            row[2] = once(&row[2], count(row))?;
        }
    }
    Some(serde_json::json!([joined.to_string(), apart]).to_string())
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    /// A Map where `price` gives `out`, and `idea` ran `passages` times.
    fn side(out: &str, idea: &str, passages: u64) -> Value {
        let mut facts: Value = serde_json::from_str(&crate::map::Facts::default().to_json()).unwrap();
        facts["ideas"] = json!({"price": passages, idea: 1});
        facts["results"] = json!([["price", "in", out]]);
        facts
    }

    fn joined(base: Value, left: Value, right: Value) -> (Value, u64) {
        let said: (String, u64) = serde_json::from_str(&super::join(&json!([base, left, right]).to_string()).unwrap()).unwrap();
        (serde_json::from_str(&said.0).unwrap(), said.1)
    }

    #[test]
    fn a_result_one_side_changed_is_that_side_s() {
        let (map, apart) = joined(side("a", "start", 1), side("b", "one", 2), side("a", "two", 2));
        assert_eq!((map["results"][0][2].as_str(), apart), (Some("b"), 0));
        let (other, _) = joined(side("a", "start", 1), side("a", "one", 2), side("b", "two", 2));
        assert_eq!(other["results"][0][2], "b", "whichever side it is");
        assert_eq!(map["ideas"]["price"], 3, "what the base counted is counted once");
    }

    #[test]
    fn a_result_each_side_changed_in_its_own_way_stays_the_base_s() {
        let (map, apart) = joined(side("a", "start", 1), side("b", "one", 2), side("c", "two", 2));
        assert_eq!((map["results"][0][2].as_str(), apart), (Some("a"), 1));
        assert!(super::join("[1, 2]").is_none());
    }
}
