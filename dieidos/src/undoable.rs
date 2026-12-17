//! **Lot 13 e · the undoable** (Rule 4.1.f bis of the volume I, [Proposed]; the word « Défaisable »). A form is undoable when
//! another form of the
//! Langage undoes it. Read from the line alone; never written in a line; no construction added.
//!
//! It is NOT the Reversibility, which is the palindrome (6.4) and founds the Sure. Being undoable is necessary, not
//! sufficient: the IA plays an undoable form alone only under a closed Hand on a reinforced Skill (8.3), on a Sure
//! path (Property E); what is not undoable always asks a person. The compiler says the property; the door chooses.
//!
//! | The form | Undoable | By what |
//! |---|---|---|
//! | a request, a listening | nothing to undo | reading changes nothing |
//! | a written line (`put`, `join`) | yes | `∅h` on its line (`retract`, `unjoin`) |
//! | a withdrawal `∅h` | yes | a new line under the same identifier (`put`, `join`) |
//! | a person's refusal `✗h` | by her alone | a new line of her hand |
//! | a line that writes nothing | nothing to undo | — |
//! | an act that leaves the cabinet (under `⇒` to the receiver) | by its compensation, if declared; else no | the frozen catalogue |
//! | the seal (`[scellé]`, `[rejoué …]`) | no | a receipt is replayed, never undone |
//!
//! The catalogue of the core's acts is read from a FROZEN copy, checked by its print (O33): `assets/catalogue-actions.json`, remade
//! by `tools/freeze_catalogue.py`, never a call to the
//! core. That a line left the cabinet is read from the line alone (O34, « Par la ligne seule »): its header speaks
//! under `⇒` to the receiver.

use crate::remit::remit;
use crate::syntax::*;
use serde_json::Value;

/// What undoes a form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoneBy {
    /// `∅h` on its line: the row is retracted, it stays in the journal and no longer counts.
    Retract,
    /// `∅h` on a branch: the branch is unjoined.
    Unjoin,
    /// A new line under the same identifier (the last one wins): a withdrawal is undone by writing again.
    NewLine,
    /// The compensation the catalogue declares for an act of the world, by its name.
    Compensation(String),
}

impl UndoneBy {
    /// The word of the wire: `retract`, `unjoin`, `new_line`, or the compensation's name.
    pub fn code(&self) -> &str {
        match self {
            UndoneBy::Retract => "retract",
            UndoneBy::Unjoin => "unjoin",
            UndoneBy::NewLine => "new_line",
            UndoneBy::Compensation(c) => c,
        }
    }
}

/// The undoable of a form (Rule 4.1.f bis).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Undoable {
    /// Reading, listening, a named refusal: nothing is written, nothing to undo.
    Nothing,
    /// Undoable, by this.
    Yes(UndoneBy),
    /// A person's refusal: only she undoes it, by a new line of her hand; a refused consent is never asked again.
    ByHerAlone,
    /// Not undoable: the seal, a replay, an act of the world without a declared compensation.
    No,
}

impl Undoable {
    /// The wire form: `{"undoable": "nothing" | "yes" | "by_that_person" | "no", "by": …}`.
    pub fn json(&self) -> Value {
        match self {
            Undoable::Nothing => serde_json::json!({"undoable": "nothing"}),
            Undoable::Yes(p) => serde_json::json!({"undoable": "yes", "by": p.code()}),
            Undoable::ByHerAlone => serde_json::json!({"undoable": "by_that_person"}),
            Undoable::No => serde_json::json!({"undoable": "no"}),
        }
    }
}

fn end_hole(e: &End) -> bool {
    match e {
        End::Hole => true,
        End::Ref(r) => r.id.is_hole(),
    }
}

/// A line with a hole asks: it is a request (4.3), it writes nothing.
fn asks(body: &Body) -> bool {
    match body {
        Body::Edge { from, edge, to, quals, .. } => {
            end_hole(from)
                || to.as_ref().is_some_and(end_hole)
                || edge.id.as_ref().is_some_and(Slot::is_hole)
                || edge.action.as_ref().is_some_and(Slot::is_hole)
                || quals.iter().any(|q| matches!(q, Qual::Hole | Qual::DegreeHole))
        }
        Body::Junction { head, branches, measure } => head.id.is_hole() || branches.iter().any(|b| b.id.is_hole()) || matches!(measure, Some(Qual::Hole)),
        Body::Prediction { ask, .. } => *ask,
        Body::Single(e) => end_hole(e),
        Body::Provenance { .. } => true,
        _ => false,
    }
}

/// O34 (« Par la ligne seule »): a line leaves the cabinet when its header speaks under `⇒` to the receiver.
fn leaves_the_cabinet(h: &Header) -> bool {
    matches!(&h.to, Some((Arrow::Auth, Speaker::Machine(m), _)) if m == "receveur")
}

/// **The undoable of one line**, read from the line alone.
pub fn undoable(header: &Header, body: &Body) -> Undoable {
    if asks(body) || matches!(&header.to, Some((Arrow::Listen, _, _))) {
        return Undoable::Nothing;
    }
    // the seal: a receipt is replayed, never undone
    if header.seal.sealed.is_some() || header.seal.replayed.is_some() {
        return Undoable::No;
    }
    if leaves_the_cabinet(header) {
        let act = match body {
            Body::Edge { edge, .. } => edge.act.clone(),
            Body::NodeAct { act, .. } => Some(act.clone()),
            _ => None,
        };
        return match act.as_deref().and_then(compensation_of) {
            Some(c) => Undoable::Yes(UndoneBy::Compensation(c)),
            None => Undoable::No,
        };
    }
    let refused = match body {
        Body::Edge { quals, .. } => quals.iter().any(|q| matches!(q, Qual::RefusedBy(_))),
        Body::Junction { measure, .. } => matches!(measure, Some(Qual::RefusedBy(_))),
        Body::Refusal => true,
        _ => false,
    };
    if refused {
        return Undoable::ByHerAlone;
    }
    // what the line writes, as the remit writes it: the same rows, nothing invented
    let block = Block { items: vec![Item::Line { header: header.clone(), body: body.clone() }], names: Default::default() };
    let rows = remit(&block).0;
    let Some(row) = rows.first() else { return Undoable::Nothing };
    Undoable::Yes(match row.op {
        "join" => UndoneBy::Unjoin,
        "retract" | "unjoin" => UndoneBy::NewLine,
        _ => UndoneBy::Retract,
    })
}

/// **The undoable of a plan** (lot 13 a): a plan reads, it changes nothing.
pub fn of_plan(_plan: &Value) -> Undoable {
    Undoable::Nothing
}

/// **The undoable of every line of a block**, with its point.
pub fn of_block(block: &Block) -> Vec<(usize, Undoable)> {
    block.lines().map(|(p, h, b)| (p, undoable(h, b))).collect()
}

// ─────────────────────────────── the frozen catalogue (O33) ───────────────────────────────

const CATALOGUE: &str = include_str!("../assets/catalogue-actions.json");

/// The frozen catalogue, its print checked: `Err` names the drift when the entries no longer give the print they
/// carry (the copy was edited by hand, or half remade).
pub fn catalogue() -> Result<serde_json::Map<String, Value>, String> {
    let doc: Value = serde_json::from_str(CATALOGUE).map_err(|e| format!("CATALOGUE_UNREADABLE: {e}"))?;
    let acts = doc["acts"].as_object().cloned().ok_or("CATALOGUE_UNREADABLE: no acts")?;
    let canon = serde_json::to_string(&Value::Object(acts.clone())).map_err(|e| e.to_string())?;
    let print = sha256_hex(canon.as_bytes());
    if doc["fingerprint"].as_str() != Some(print.as_str()) {
        return Err(format!("CATALOGUE_DRIFTED: its entries give {print}"));
    }
    Ok(acts)
}

/// The compensation the frozen catalogue declares for an act of the world, by its name; `None` when the act is not
/// in the catalogue, has nothing to undo, or carries a compensation debt.
pub fn compensation_of(act: &str) -> Option<String> {
    catalogue().ok()?.get(act)?.get("compensation")?.as_str().map(String::from)
}

/// SHA-256, written here to add no dependency (CDC § 2: the crate stands alone).
pub(crate) fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::sha256_hex;

    #[test]
    fn sha256_of_the_known_vectors() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
