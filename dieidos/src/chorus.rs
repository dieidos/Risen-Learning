//! **The choir, executed** (Rule 6.5.d of the volume I).
//!
//! A partition `[chœur …] [voix a b …]` is a run of tours, one line per voice under the same header. Its tours are
//! classed in ONE pass, never by iterating: two tours agree when they are equal on the line, the voice set apart —
//! the relation, the target, the act that fills the hole and the step (Sure, « Peut-être, si… », Silence). What faces
//! the lines (`¶t… «…»`) is a separate item, never compared: the comparison needs no language model, like the lexicon.
//!
//! As soon as there are two classes, a Friction comes up: said here, then PROPOSED to the remit as the line
//! `△f Ⓨa Ⓨb Ⓣi` (one voice per class, the Idea the tours share), which a person sets or leaves like any write. It is
//! a fact read without a matrix: no score, and its absence proves no coherence.

use crate::syntax::*;
use serde_json::Value;

/// One class of agreeing tours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Class {
    /// The voices of the class, in the order their tours were written.
    pub voices: Vec<String>,
    /// The point of the class's first tour.
    pub first: usize,
}

/// A partition, classed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chorus {
    /// The point of the partition's first tour.
    pub point: usize,
    /// The classes, in the order of their first tour.
    pub classes: Vec<Class>,
    /// The Friction that comes up from two classes or more: the body of its line, `△f Ⓨa Ⓨb Ⓣi`. `None` with one class,
    /// or when the tours share no Idea to name (the Friction is then said by `classes` alone).
    pub friction: Option<String>,
}

impl Chorus {
    /// Two classes or more: a Friction comes up.
    pub fn split(&self) -> bool {
        self.classes.len() > 1
    }
}

/// What two tours are compared on: the line, the voice set apart — the speaking end (`Ⓨ` of the voice) and the tour's
/// own identifier (`⇆t1`, `⇆t2`) are not compared; everything else on the line is (relation, target, act, step).
fn key(body: &Body) -> String {
    let mut v = serde_json::to_value(body).expect("a body serialises");
    if let Some(e) = v.get_mut("Edge").and_then(Value::as_object_mut) {
        e.remove("from");
        if let Some(edge) = e.get_mut("edge").and_then(Value::as_object_mut) {
            edge.remove("id");
        }
    }
    if let Some(p) = v.get_mut("Prediction").and_then(Value::as_object_mut) {
        p.remove("agent");
    }
    v.to_string()
}

fn idea_of(body: &Body) -> Option<String> {
    let end = match body {
        Body::Edge { to: Some(e), .. } => e,
        Body::Prediction { idea, .. } => idea,
        _ => return None,
    };
    match end {
        End::Ref(Ref { kind: Kind::Idea, id: Slot::Given(i) }) => Some(i.clone()),
        _ => None,
    }
}

fn is_choir(h: &Header) -> bool {
    matches!(&h.from, Speaker::Machine(m) if m == "chœur")
}

/// **The partitions of the choir in a block, each classed in one pass.** A partition is a run of lines that speak in a
/// voice under the same `[chœur …]` header, as `question::partitions` reads them.
pub fn chorus(block: &Block) -> Vec<Chorus> {
    crate::question::voice_runs(block)
        .into_iter()
        .filter(|run| run.first().is_some_and(|(_, h, _)| is_choir(h)))
        .map(|run| {
            // one pass: each tour goes to the class of its key, made at its first appearance
            let mut keys: Vec<String> = Vec::new();
            let mut classes: Vec<Class> = Vec::new();
            for (p, h, b) in &run {
                let k = key(b);
                let voice = h.voice.clone().unwrap_or_default();
                match keys.iter().position(|x| *x == k) {
                    Some(i) => classes[i].voices.push(voice),
                    None => {
                        keys.push(k);
                        classes.push(Class { voices: vec![voice], first: *p });
                    }
                }
            }
            let ideas: Vec<Option<String>> = run.iter().map(|(_, _, b)| idea_of(b)).collect();
            let shared = ideas.first().cloned().flatten().filter(|i| ideas.iter().all(|x| x.as_deref() == Some(i.as_str())));
            let friction = (classes.len() > 1).then_some(()).and(shared).map(|i| {
                let witnesses: Vec<String> = classes.iter().map(|c| format!("Ⓨ{}", c.voices[0])).collect();
                format!("△f {} Ⓣ{i}", witnesses.join(" "))
            });
            Chorus { point: run[0].0, classes, friction }
        })
        .collect()
}
