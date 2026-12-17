//! **Dieidos** — the language of the eight symbols.
//!
//! A machine and a person write and read it in lines, both ways. This crate is the ONE analyser shared by the
//! engine, the core, the client and the verifier: nobody rewrites the grammar.
//!
//! - [`parse`] — lines (glyph or keyboard form, even mixed) → [`Block`], or a named [`Refused`];
//! - [`write`] — [`Block`] → canonical lines, in the glyph or the keyboard form;
//! - [`judge`] — the gate a core or a post applies to lines it is handed (a LLM's, a client's).
//!
//! - [`file`] — the Dieidos file, a text held in a `.aimer`.
//!
//! The grammar is closed: whatever is not in it is refused by its name, before being read.
//!
//! - [`lex`] / [`cst`] — the lossless reading (lot 1 of SPEC-rust-interpreter): every byte in one
//!   token, every token in one node, `parse_cst(x).text() == x` for any text.

#![forbid(unsafe_code)]

pub mod accents;
pub mod syntax;
pub mod lex;
pub mod cst;
pub mod file;
pub mod form;
pub mod ast;
pub mod lower;
pub mod analyse;
pub mod coverage;
mod motif;
pub mod parse;
pub mod write;
pub mod rules;
pub mod facts;
pub mod remit;
pub mod school;
pub mod interp;
pub mod question;
pub mod undoable;
pub mod chorus;
pub mod row;
pub mod named;
pub mod palindrome;
pub mod api;
pub mod template;

/// Lines → [`Block`]: **the one reader** (C.2 -16), the analysis as judge, then
/// the lowering into `Block` ([`lower::parse_block`]). The former reader stays as [`parse::parse`], for the history
/// of the v1 and v2 vectors only (C.2 -17).
pub fn parse(text: &str) -> Result<Block, Refused> {
    // both forms are read (CDC § 15 point 3): the keyboard is given its glyphs, the analysis judges them
    lower::parse_block(&raised_hand_read(&form::to_glyph(&accents::restore_accents(text))))
}

/// 7.0.0 (« Mains levées », the alias of the v2 and v3 vectors): an old line's raised hand is READ as
/// « Peut-être, si… » with the source `refused` (`▽m:main-levée(2,4)` → `▽m:à-voir(2,4)@refused`), and never
/// written again — the former reader did it; the one reader does it before the judge.
fn raised_hand_read(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    loop {
        let hit = [":main-levée", ":raised_hand"].iter().filter_map(|k| rest.find(k).map(|i| (i, k.len()))).min();
        let Some((i, len)) = hit else { break };
        // a raised hand without its reason is not an old line: it stays, and the judge refuses it
        if !rest[i + len..].starts_with('(') {
            out.push_str(&rest[..i + len]);
            rest = &rest[i + len..];
            continue;
        }
        out.push_str(&rest[..i]);
        out.push_str(":à-voir");
        rest = &rest[i + len..];
        // its reason, then the source `refused`, first of the sources
        let reason = if rest.starts_with('(') { rest.find(')').map_or(0, |k| k + 1) } else { 0 };
        out.push_str(&rest[..reason]);
        rest = &rest[reason..];
        if let Some(r) = rest.strip_prefix('@') {
            out.push_str("@refused,");
            rest = r;
        } else {
            out.push_str("@refused");
        }
    }
    out.push_str(rest);
    out
}

pub use cst::{parse_cst, Cst};
pub use rules::{judge, Refused};
pub use syntax::*;
pub use write::{write, Form, Register};
