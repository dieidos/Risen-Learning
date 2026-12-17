//! Named requests (Langage § 2.3): a line with holes, written once on the
//! core's side, frozen and versioned, of which only the identifiers change at the call.
//!
//! A template is that line with parameters `$name` where an identifier stands (`Ⓣ$idea`, `⇆$trace`)
//! or where a named act stands (`!$action`). The analyser judges it when the registry loads, and
//! judges each call again once its arguments are set: a parameter's value is an identifier (or a
//! named act's code), never text.

use crate::rules::Refused;
use crate::syntax::{act_known, Block, NAMED_ACTS};
use std::collections::{BTreeMap, BTreeSet};

/// The header a named request is judged under: trinity asks the core.
pub const REQUEST_HEADER: &str = "[trinity → cœur]";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    /// The request's own header, when it has one (C.2 -9):
    /// `[trinity → cœur ≤$lignes]`, its landmarks of rule 4.3.f; else [`REQUEST_HEADER`].
    pub header: Option<String>,
    /// The request's lines (bodies only), one per line.
    pub lines: Vec<String>,
    /// Its parameters, in order of first appearance.
    pub params: Vec<String>,
    /// Which parameters stand for a named act (`!$x`).
    pub acts: BTreeSet<String>,
    /// Which parameters stand for a count in the header (`≤$lignes`): the parameter names its unit,
    /// its value is a whole number (`500` → `≤500lignes`).
    pub counts: BTreeSet<String>,
}

fn params_of(line: &str, n: usize) -> Result<Vec<(String, bool)>, Refused> {
    let mut out = Vec::new();
    let mut it = line.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if c != '$' {
            continue;
        }
        let rest = &line[i + 1..];
        let end = rest.find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit())).unwrap_or(rest.len());
        let name = &rest[..end];
        if name.is_empty() || !name.starts_with(|c: char| c.is_ascii_lowercase()) {
            return Err(Refused::new("LINE_REFUSED", n, i + 1, "a parameter is `$` and a lower-case name"));
        }
        out.push((name.to_string(), line[..i].ends_with('!')));
    }
    Ok(out)
}

fn substitute(line: &str, values: &BTreeMap<String, String>) -> String {
    let mut out = line.to_string();
    // the longest names first, so `$idea` does not eat `$ideas`
    let mut keys: Vec<&String> = values.keys().collect();
    keys.sort_by_key(|k| std::cmp::Reverse(k.len()));
    for k in keys {
        out = out.replace(&format!("${k}"), &values[k]);
    }
    out
}

fn judge(header: Option<&str>, lines: &[String]) -> Result<Block, Refused> {
    let h = header.unwrap_or(REQUEST_HEADER);
    let text: String = lines.iter().map(|l| format!("{h}   {l}\n")).collect();
    crate::parse::parse_requests(&text)
}

/// A header's count parameters set: `≤$lignes` with `500` → `≤500lignes` (the parameter is the unit).
fn substitute_header(header: &str, counts: &BTreeSet<String>, values: &BTreeMap<String, String>) -> String {
    let mut out = header.to_string();
    let mut keys: Vec<&String> = counts.iter().collect();
    keys.sort_by_key(|k| std::cmp::Reverse(k.len()));
    for k in keys {
        if let Some(v) = values.get(k) {
            out = out.replace(&format!("${k}"), &format!("{v}{k}"));
        }
    }
    out
}

/// Read a template and judge it, its parameters set to sample values. Every line must be a
/// request: it carries at least one hole, or one parameter.
pub fn template(text: &str) -> Result<Template, Refused> {
    template_with(None, text)
}

/// [`template`], under the request's own header (C.2 -9): a header's parameter stands for a
/// count after `≤` (`[trinity → cœur ≤$lignes]`), and only there.
pub fn template_with(header: Option<&str>, text: &str) -> Result<Template, Refused> {
    let mut lines = Vec::new();
    let mut params: Vec<String> = Vec::new();
    let mut acts = BTreeSet::new();
    let mut counts = BTreeSet::new();
    if let Some(h) = header {
        for (p, act) in params_of(h, 0)? {
            if act || !h.contains(&format!("≤${p}")) {
                return Err(Refused::new("LINE_REFUSED", 0, 1, "a header's parameter is a count after `≤`: `≤$lignes`"));
            }
            counts.insert(p.clone());
            if !params.contains(&p) {
                params.push(p);
            }
        }
    }
    for (i, l) in text.lines().enumerate() {
        let l = l.trim();
        if l.is_empty() {
            continue;
        }
        let ps = params_of(l, i + 1)?;
        if ps.is_empty() && !l.split_whitespace().any(|w| w.contains('?')) {
            return Err(Refused::new("LINE_REFUSED", i + 1, 1, "a named request is a line with holes or parameters"));
        }
        for (p, act) in ps {
            if act {
                acts.insert(p.clone());
            }
            if !params.contains(&p) {
                params.push(p);
            }
        }
        lines.push(l.to_string());
    }
    if lines.is_empty() {
        return Err(Refused::new("LINE_REFUSED", 0, 0, "an empty request"));
    }
    let sample: BTreeMap<String, String> = params
        .iter()
        .map(|p| (p.clone(), if acts.contains(p) { NAMED_ACTS[0].0.to_string() } else if counts.contains(p) { "500".to_string() } else { p.clone() }))
        .collect();
    let h = header.map(|h| substitute_header(h, &counts, &sample));
    judge(h.as_deref(), &lines.iter().map(|l| substitute(l, &sample)).collect::<Vec<_>>())?;
    Ok(Template { header: header.map(str::to_string), lines, params, acts, counts })
}

/// A call: every parameter set, none unknown, each value an identifier or a named act's code —
/// then the request, judged.
pub fn instantiate(t: &Template, args: &BTreeMap<String, String>) -> Result<Block, Refused> {
    for k in args.keys() {
        if !t.params.contains(k) {
            return Err(Refused::new("QUERY_ARGUMENT_REFUSED", 0, 0, format!("`{k}` is not a parameter")));
        }
    }
    for p in &t.params {
        let Some(v) = args.get(p) else {
            return Err(Refused::new("QUERY_ARGUMENT_REFUSED", 0, 0, format!("`{p}` is missing")));
        };
        let ok = if t.acts.contains(p) {
            act_known(v)
        } else if t.counts.contains(p) {
            !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit())
        } else {
            crate::parse::ident(v, 0, 0).is_ok_and(|s| &s == v)
        };
        if !ok {
            return Err(Refused::new("QUERY_ARGUMENT_REFUSED", 0, 0, format!("`{p}` = `{v}` is not an identifier")));
        }
    }
    let h = t.header.as_deref().map(|h| substitute_header(h, &t.counts, args));
    judge(h.as_deref(), &t.lines.iter().map(|l| substitute(l, args)).collect::<Vec<_>>())
}
