//! Dieidos — the language a receipt comes out in, as lines (the short API, in Rust).
//!
//! The analyser is the one the service runs (`dieidos`): a line outside the grammar is refused by
//! its name HERE, before anything is sent. What needs the service goes through `write`/`read` as a
//! named request (`{"type": "dieidos", "op": …}`) — no fifth tool. Reading a receipt in lines is
//! here.
//!
//! ```no_run
//! use risen_learning::dd;
//! let b = dd::parse("[service]   (Y)a <>t1:3 (T)i -]s =2")?;     // pure, no network
//! let text = dd::lines(&b);
//! # Ok::<(), dd::Refused>(())
//! ```

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

pub use dieidos::{parse, write, Block, Form, Refused};

use crate::{Client, Error};

/// A refusal of the grammar, or of the wire.
#[derive(Debug)]
pub enum DdError {
    Refused(Refused),
    Wire(Error),
}

impl std::fmt::Display for DdError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DdError::Refused(r) => r.fmt(f),
            DdError::Wire(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for DdError {}

impl From<Refused> for DdError {
    fn from(r: Refused) -> Self {
        DdError::Refused(r)
    }
}

impl From<Error> for DdError {
    fn from(e: Error) -> Self {
        DdError::Wire(e)
    }
}

/// The lines (glyph form) of a block.
pub fn lines(b: &Block) -> String {
    write(b, Form::Glyph)
}

/// The proposed lines of a block: edges without identifier, waiting for a named validation.
pub fn proposals(b: &Block) -> Vec<Block> {
    b.items
        .iter()
        .filter(|it| {
            matches!(it, dieidos::Item::Line { body: dieidos::Body::Edge { edge, word: None, .. }, .. } if edge.id.is_none())
        })
        .map(|it| Block { items: vec![it.clone()], names: b.names.clone() })
        .collect()
}

/// A transmitted receipt, in lines: from its facts when the service sends them (`facts`), else the
/// lines it sends (`dieidos`), in the public register; else its seal alone. Returns the block and
/// the ranks whose engine seal holds (every rank of the lines sent, none for a seal alone).
pub fn receipt(transmitted: &Value) -> Result<(Block, BTreeSet<usize>), Refused> {
    if let Some(facts) = transmitted.get("facts").filter(|f| f.is_object()) {
        let d = dieidos::facts::from_json(facts, &dieidos::facts::Context { keeper: "service".into(), cabinet: None })?;
        return Ok((d.block, d.verified));
    }
    if let Some(lines) = transmitted.get("dieidos").and_then(Value::as_str) {
        let b = dieidos::rules::to_public(&parse(lines)?);
        let all = b.lines().map(|(n, ..)| n).collect();
        return Ok((b, all));
    }
    let r = &transmitted["receipt"];
    let mut head = String::from("[service]");
    if let Some(rank) = transmitted.get("rank").and_then(Value::as_u64) {
        head.push_str(&format!(" [rang {rank}]"));
    }
    if let Some(s) = r["seal"].as_str().filter(|s| !s.is_empty()) {
        head.push_str(&format!(" [empreinte {}]", s.to_lowercase()));
    }
    // the receipt's signer, by its version's own name: `signer_id` from v6, `kid` up to v5
    let signer = if r["version"].as_u64().is_some_and(|v| v >= 6) { "signer_id" } else { "kid" };
    if let Some(k) = r[signer].as_str().filter(|s| !s.is_empty()) {
        head.push_str(&format!(" [cle {k}]"));
    }
    Ok((parse(&format!("{head}\n"))?, BTreeSet::new()))
}

/// The door's answer: its facts (`{"facts", "rank"}`, as transmit), read as [`receipt`] reads them; else its
/// lines (`dieidos`). A refusal comes back by its name (`{"refused"}`).
pub fn answer(a: &Value) -> Result<Block, Refused> {
    if let Some(code) = a.get("refused").and_then(Value::as_str) {
        return Err(Refused::new(code, 0, 0, "the door refuses".to_string()));
    }
    if a.get("facts").is_some_and(Value::is_object) {
        return Ok(receipt(a)?.0);
    }
    parse(a["dieidos"].as_str().unwrap_or(""))
}

/// The lane (`token`) and the Idea (`idea`) a request names, when it names them.
fn lane(token: Option<&str>, idea: Option<&str>) -> Value {
    let mut v = json!({});
    for (k, x) in [("token", token), ("idea", idea)] {
        if let Some(x) = x {
            v[k] = json!(x);
        }
    }
    v
}

fn with_header(query: &str, header: &str) -> String {
    let q = query.trim();
    if q.starts_with('[') && !q.starts_with("[-") {
        q.to_string()
    } else {
        format!("{header}   {q}")
    }
}

impl Client {
    fn dd_request(&self, op: &str, lines: Option<&str>, extra: Value) -> Result<Value, DdError> {
        let mut req = json!({"type": "dieidos", "op": op});
        if let Some(l) = lines {
            parse(l)?; // the grammar judges before anything is sent
            req["lines"] = json!(l);
        }
        if let (Some(o), Some(e)) = (req.as_object_mut(), extra.as_object()) {
            for (k, v) in e {
                o.insert(k.clone(), v.clone());
            }
        }
        Ok(self.request(req, None)?)
    }

    fn dd_block(a: &Value) -> Result<Block, DdError> {
        Ok(answer(a)?)
    }

    /// A line with holes (`? <>? (T)i`); the answer is the same line, holes filled. `token`: your
    /// lane, when the line does not name it.
    pub fn dd_ask(&self, query: &str, token: Option<&str>) -> Result<Block, DdError> {
        let a = self.dd_request("ask", Some(&with_header(query, "[vous -> service]")), lane(token, None))?;
        Self::dd_block(&a)
    }

    /// Listen: the same request, left open — at most `bound` lines a step, for `within`
    /// (`"10min"`, `"30s"`, `"1h"`). The callback receives each answer; return `false` to close.
    pub fn dd_listen(
        &self,
        query: &str,
        bound: u32,
        within: &str,
        token: Option<&str>,
        mut each: impl FnMut(Block) -> bool,
    ) -> Result<u64, DdError> {
        let digits = within.find(|c: char| !c.is_ascii_digit()).unwrap_or(within.len());
        let n: u64 = within[..digits].parse().unwrap_or(0);
        let secs = match &within[digits..] {
            "s" => n,
            "min" => n * 60,
            "h" => n * 3600,
            _ => return Err(Refused::new("LINE_REFUSED", 0, 0, format!("the duration `{within}`: a number and s, min or h")).into()),
        };
        let q = with_header(query, &format!("[vous ~> service <={bound}/{within}]"));
        let until = Instant::now() + Duration::from_secs(secs);
        let mut rank = 0u64;
        while Instant::now() < until {
            let mut extra = lane(token, None);
            extra["after"] = json!(rank);
            let a = self.dd_request("listen", Some(&q), extra)?;
            rank = a["rank"].as_u64().unwrap_or(rank);
            if a.get("facts").is_some() || a.get("refused").is_some() || a["dieidos"].as_str().is_some_and(|s| !s.is_empty()) {
                if !each(Self::dd_block(&a)?) {
                    break;
                }
            } else {
                std::thread::sleep(Duration::from_secs(1));
            }
        }
        Ok(rank)
    }

    /// The lines, in rank order — of your lane (`token`) on an Idea (`idea`) when you name them.
    pub fn dd_journal(&self, token: Option<&str>, idea: Option<&str>) -> Result<Block, DdError> {
        let a = self.dd_request("journal", None, lane(token, idea))?;
        Self::dd_block(&a)
    }

    /// The journal of a team's BOARD (its session) on the team's door — the keeper's facts, with the team's words.
    pub fn dd_journal_board(&self, board: &str) -> Result<Block, DdError> {
        let a = self.dd_request("journal", None, json!({"board": board}))?;
        Self::dd_block(&a)
    }

    /// Validate a proposed line by name (`by`, default this client's author) and ask the service
    /// to write it; the answer is the line as written, with its identifier.
    pub fn dd_validate(&self, proposal: &Block, by: Option<&str>) -> Result<Block, DdError> {
        let mut b = proposal.clone();
        let who = by.map(str::to_string).unwrap_or_else(|| self.author.clone());
        for it in b.items.iter_mut() {
            if let dieidos::Item::Line { body: dieidos::Body::Edge { quals, .. }, .. } = it {
                quals.push(dieidos::Qual::ValidatedBy(who.clone()));
            }
        }
        let a = self.dd_request("write", Some(&write(&b, Form::Keyboard)), json!({}))?;
        Self::dd_block(&a)
    }
}
