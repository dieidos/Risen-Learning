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
