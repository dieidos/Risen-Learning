//! The order of the Map: upstream to downstream, without a cycle.
//!
//! The graph the probes ran is not stored in order: the order is computed when the Map is read, as the Language does
//! for `NEXT`. A cycle (a recursion, two functions calling each other) folds into one node, named by its smallest
//! token, and the Map says so. Then the nodes are laid out so that every edge goes from an earlier node to a later
//! one; among nodes free at the same time, the smallest token comes first, so the same graph gives the same order on
//! every machine.

use std::collections::{BTreeMap, BTreeSet};

/// A graph laid out upstream to downstream.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ordered {
    /// Every node, in order: a folded cycle stands at its smallest token, the others of the cycle right after it.
    pub nodes: Vec<String>,
    /// The cycles folded, each sorted, its smallest token first.
    pub cycles: Vec<Vec<String>>,
    /// Each node's place in `nodes`, and the node it folds into (itself when it is in no cycle).
    pub place: BTreeMap<String, (usize, String)>,
}

impl Ordered {
    /// An edge between two nodes of one folded cycle: the Map does not draw it as a flow.
    pub fn inside(&self, a: &str, b: &str) -> bool {
        let fold = |x: &str| self.place.get(x).map(|(_, f)| f.clone());
        a != b && fold(a).is_some() && fold(a) == fold(b)
    }

    /// The edges given, upstream first: by the place of the caller, then of the callee.
    pub fn sort<'a, I: IntoIterator<Item = &'a (String, String)>>(&self, edges: I) -> Vec<&'a (String, String)> {
        let at = |x: &String| self.place.get(x).map(|(i, _)| *i).unwrap_or(usize::MAX);
        let mut out: Vec<&(String, String)> = edges.into_iter().collect();
        out.sort_by(|(a, b), (c, d)| (at(a), at(b), a, b).cmp(&(at(c), at(d), c, d)));
        out
    }
}

/// Lays out `nodes` and `edges` (caller, callee) upstream to downstream, folding every cycle.
pub fn order<'a, N, E>(nodes: N, edges: E) -> Ordered
where
    N: IntoIterator<Item = &'a String>,
    E: IntoIterator<Item = &'a (String, String)>,
{
    let mut next: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for n in nodes {
        next.entry(n.as_str()).or_default();
    }
    for (a, b) in edges {
        next.entry(b.as_str()).or_default();
        if a != b {
            next.entry(a.as_str()).or_default().insert(b.as_str());
        }
    }
    let components = strongly_connected(&next);
    // each node's component, named by its smallest token
    let mut fold: BTreeMap<&str, &str> = BTreeMap::new();
    let mut members: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for component in &components {
        let head = *component.iter().min().expect("a component is never empty");
        for n in component {
            fold.insert(n, head);
        }
        let mut sorted = component.clone();
        sorted.sort_unstable();
        members.insert(head, sorted);
    }
    // the folded graph has no cycle: Kahn, the smallest free head first
    let mut after: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut before: BTreeMap<&str, usize> = members.keys().map(|h| (*h, 0)).collect();
    for (a, bs) in &next {
        for b in bs {
            let (fa, fb) = (fold[a], fold[b]);
            if fa != fb && after.entry(fa).or_default().insert(fb) {
                *before.get_mut(fb).expect("every head counted") += 1;
            }
        }
    }
    let mut free: BTreeSet<&str> = before.iter().filter(|(_, n)| **n == 0).map(|(h, _)| *h).collect();
    let mut out = Ordered::default();
    while let Some(head) = free.pop_first() {
        let group = &members[head];
        if group.len() > 1 {
            out.cycles.push(group.iter().map(|s| s.to_string()).collect());
        }
        for n in group {
            out.place.insert(n.to_string(), (out.nodes.len(), head.to_string()));
            out.nodes.push(n.to_string());
        }
        for b in after.get(head).into_iter().flatten() {
            let left = before.get_mut(b).expect("every head counted");
            *left -= 1;
            if *left == 0 {
                free.insert(b);
            }
        }
    }
    out
}

/// Tarjan's strongly connected components, without recursion: a deep call chain cannot overflow the stack.
fn strongly_connected<'a>(next: &BTreeMap<&'a str, BTreeSet<&'a str>>) -> Vec<Vec<&'a str>> {
    let mut index: BTreeMap<&str, usize> = BTreeMap::new();
    let mut low: BTreeMap<&str, usize> = BTreeMap::new();
    let mut on_stack: BTreeSet<&str> = BTreeSet::new();
    let mut stack: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for root in next.keys() {
        if index.contains_key(root) {
            continue;
        }
        // (node, the callees still to visit)
        let mut work: Vec<(&str, Vec<&str>)> = Vec::new();
        let visit = |n: &'a str, index: &mut BTreeMap<&'a str, usize>, low: &mut BTreeMap<&'a str, usize>,
                     stack: &mut Vec<&'a str>, on_stack: &mut BTreeSet<&'a str>| {
            let i = index.len();
            index.insert(n, i);
            low.insert(n, i);
            stack.push(n);
            on_stack.insert(n);
            (n, next[n].iter().rev().copied().collect::<Vec<_>>())
        };
        work.push(visit(root, &mut index, &mut low, &mut stack, &mut on_stack));
        while let Some((n, todo)) = work.last_mut() {
            let n = *n;
            if let Some(b) = todo.pop() {
                if !index.contains_key(b) {
                    work.push(visit(b, &mut index, &mut low, &mut stack, &mut on_stack));
                } else if on_stack.contains(b) {
                    let lb = index[b];
                    let ln = low.get_mut(n).expect("visited");
                    *ln = (*ln).min(lb);
                }
                continue;
            }
            work.pop();
            if let Some((parent, _)) = work.last() {
                let ln = low[n];
                let lp = low.get_mut(parent).expect("visited");
                *lp = (*lp).min(ln);
            }
            if low[n] == index[n] {
                let mut component = Vec::new();
                loop {
                    let m = stack.pop().expect("the root is on the stack");
                    on_stack.remove(m);
                    component.push(m);
                    if m == n {
                        break;
                    }
                }
                out.push(component);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(x: &str) -> String {
        x.to_owned()
    }

    #[test]
    fn a_chain_goes_upstream_to_downstream() {
        let edges = [(s("c"), s("d")), (s("a"), s("b")), (s("b"), s("c"))];
        let o = order(&[], &edges);
        assert_eq!(o.nodes, ["a", "b", "c", "d"]);
        assert!(o.cycles.is_empty());
    }

    #[test]
    fn a_recursion_folds_into_one_node() {
        let edges = [(s("a"), s("b")), (s("b"), s("c")), (s("c"), s("b")), (s("c"), s("d")), (s("b"), s("b"))];
        let o = order(&[], &edges);
        assert_eq!(o.cycles, vec![vec![s("b"), s("c")]]);
        assert_eq!(o.nodes, ["a", "b", "c", "d"]);
        assert!(o.inside("b", "c") && !o.inside("a", "b"));
        let sorted: Vec<_> = o.sort(&edges).into_iter().filter(|(x, y)| x != y && !o.inside(x, y)).collect();
        assert_eq!(sorted, [&(s("a"), s("b")), &(s("c"), s("d"))]);
    }

    #[test]
    fn the_same_graph_gives_the_same_order() {
        let edges = [(s("z"), s("m")), (s("a"), s("m")), (s("m"), s("q"))];
        let o = order(&[s("lone")], &edges);
        assert_eq!(o.nodes, ["a", "lone", "z", "m", "q"]);
    }

    #[test]
    fn a_long_chain_does_not_overflow() {
        let edges: Vec<(String, String)> = (0..100_000).map(|i| (format!("{i:06}"), format!("{:06}", i + 1))).collect();
        let o = order(&[], &edges);
        assert_eq!(o.nodes.len(), 100_001);
        assert_eq!(o.nodes[0], "000000");
    }
}
