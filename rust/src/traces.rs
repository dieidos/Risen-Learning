//! A firm's Traces in codes, for the data scientist and the developer — `Client::traces` (the Python
//! client's own of).
//!
//! ```no_run
//! let client = risen_learning::Client::login(None, None)?;          // the team's door, the firm's direction
//! let before = risen_learning::traces::instant_ms("2026-11-01")?;   // UTC milliseconds
//! let traces = client.traces(Some(before), None, None)?;           // every line sealed before that instant
//! for line in traces.records() { println!("{}", line["seq"]); }
//! std::fs::write("traces.csv", traces.to_csv()).unwrap();
//! # Ok::<(), risen_learning::Error>(())
//! ```
//!
//! What comes back is what the core lets out, and nothing more: codes and numbers (`seq`, `rank`, `sealed_at`, `op`,
//! `idea_id`, `verb_id`, `action`, `threshold`, `outcome`, `timestamp`), the identifiers as opaque tokens (`tr-`,
//! `ag-`, `jr-`, `sk-`), never a text — schema `traces-codes/1`. The firm's direction alone may ask
//! (`TRACES_DIRECTION_ONLY`); a sovereign firm's lines never leave its post (`TRACES_ON_THE_POST`). The lines come by
//! pages, followed for you.

use serde_json::{json, Map, Value};

use crate::{err, Error};

pub const SCHEMA: &str = "traces-codes/1";
/// The page asked when none is given (the Python client's).
pub const PAGE: u32 = 5000;

/// An ISO 8601 instant as UTC milliseconds: a day (`2026-11-01`, its midnight), or a day and a time
/// (`2026-11-01T09:30`, `…:05`, `…:05.250`) with `Z`, an offset (`+01:00`), or none (UTC, never the machine's zone).
pub fn instant_ms(text: &str) -> Result<i64, Error> {
    let bad = || err("INSTANT", format!("not an ISO 8601 instant: {text}"));
    let t = text.trim();
    let num = |s: &str| -> Result<i64, Error> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad());
        }
        s.parse::<i64>().map_err(|_| bad())
    };
    let (day, rest) = match t.find(['T', 't', ' ']) {
        Some(i) => (&t[..i], &t[i + 1..]),
        None => (t, ""),
    };
    let d: Vec<&str> = day.split('-').collect();
    if d.len() != 3 || d[0].len() != 4 || d[1].len() != 2 || d[2].len() != 2 {
        return Err(bad());
    }
    let (y, m, dd) = (num(d[0])?, num(d[1])?, num(d[2])?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&dd) {
        return Err(bad());
    }
    // the offset, at the end of the time
    let (clock, offset_min) = if rest.is_empty() {
        ("", 0)
    } else if let Some(c) = rest.strip_suffix(['Z', 'z']) {
        (c, 0)
    } else if let Some(i) = rest.rfind(['+', '-']).filter(|&i| i >= 5) {
        let (c, o) = rest.split_at(i);
        let sign = if o.starts_with('-') { -1 } else { 1 };
        let hm = o[1..].replace(':', "");
        if hm.len() != 4 {
            return Err(bad());
        }
        (c, sign * (num(&hm[..2])? * 60 + num(&hm[2..])?))
    } else {
        (rest, 0)
    };
    let mut ms_of_day = 0i64;
    if !clock.is_empty() {
        let (hms, frac) = match clock.split_once('.') {
            Some((a, b)) => (a, b),
            None => (clock, ""),
        };
        let p: Vec<&str> = hms.split(':').collect();
        if !(2..=3).contains(&p.len()) || p.iter().any(|x| x.len() != 2) {
            return Err(bad());
        }
        let (h, mi, s) = (num(p[0])?, num(p[1])?, if p.len() == 3 { num(p[2])? } else { 0 });
        if h > 23 || mi > 59 || s > 60 {
            return Err(bad());
        }
        let millis = if frac.is_empty() { 0 } else { num(&format!("{frac:0<3}")[..3])? };
        ms_of_day = ((h * 60 + mi) * 60 + s) * 1000 + millis;
    }
    // days from the civil date (Howard Hinnant's algorithm), UTC
    let (yy, mm) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let doy = (153 * mm + 2) / 5 + dd - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Ok(days * 86_400_000 + ms_of_day - offset_min * 60_000)
}

/// The lines, in the firm's total order: as records, column by column, or as CSV.
#[derive(Debug, Clone, PartialEq)]
pub struct Traces {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
    pub schema: String,
}

impl Traces {
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    /// One record per line, keyed by the columns the core served.
    pub fn records(&self) -> Vec<Map<String, Value>> {
        self.rows
            .iter()
            .map(|r| self.columns.iter().enumerate().map(|(i, c)| (c.clone(), r.get(i).cloned().unwrap_or(Value::Null))).collect())
            .collect()
    }
    /// Column by column — what Arrow (`arrow::array`) or a dataframe (Polars) takes as it is.
    pub fn columns_of(&self) -> Map<String, Value> {
        self.columns
            .iter()
            .enumerate()
            .map(|(i, c)| (c.clone(), Value::Array(self.rows.iter().map(|r| r.get(i).cloned().unwrap_or(Value::Null)).collect())))
            .collect()
    }
    /// The same columns as the core's own export (`# traces-codes/1` first).
    pub fn to_csv(&self) -> String {
        fn cell(v: &Value) -> String {
            let s = match v {
                Value::Null => return String::new(),
                Value::String(s) => s.clone(),
                // A confidence is kept as a 32-bit float: written as the shortest decimal that reads back to that
                // float, 0.8 and not 0.800000011920929. Only the text changes; the value kept and sealed does not.
                Value::Number(n) if n.as_f64().is_some_and(|f| f.fract() != 0.0 && f64::from(f as f32) == f) => {
                    (n.as_f64().unwrap_or_default() as f32).to_string()
                }
                other => other.to_string(),
            };
            if s.contains(['"', ',', '\r', '\n']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s
            }
        }
        let mut out = format!("# {}\r\n", self.schema);
        out += &self.columns.iter().map(|c| cell(&json!(c))).collect::<Vec<_>>().join(",");
        out += "\r\n";
        for r in &self.rows {
            out += &r.iter().map(cell).collect::<Vec<_>>().join(",");
            out += "\r\n";
        }
        out
    }
}

/// Every page followed, through `ask` (a request run, `Client::request`): `after` the last `seq` served, until the
/// door says no `next`. Refused when the columns change between two pages or the pages do not move forward.
pub fn follow(mut ask: impl FnMut(Value) -> Result<Value, Error>, sealed_before: Option<i64>, page: u32) -> Result<Traces, Error> {
    if page == 0 {
        return Err(err("PAGE", "a page is a positive integer"));
    }
    let mut columns: Option<Vec<String>> = None;
    let mut rows: Vec<Vec<Value>> = Vec::new();
    let mut after: Option<i64> = None;
    loop {
        let mut req = json!({"type": "traces", "page": page});
        if let Some(b) = sealed_before {
            req["sealed_before"] = json!(b);
        }
        if let Some(a) = after {
            req["after"] = json!(a);
        }
        let got = ask(req)?;
        let cols: Vec<String> = got["columns"].as_array().into_iter().flatten().map(|c| c.as_str().map_or_else(|| c.to_string(), str::to_string)).collect();
        if columns.as_ref().is_some_and(|c| *c != cols) {
            return Err(err("ENGINE", "the columns changed between two pages: read again"));
        }
        columns = Some(cols);
        rows.extend(got["rows"].as_array().into_iter().flatten().map(|r| r.as_array().cloned().unwrap_or_default()));
        match &got["next"] {
            Value::Null => {
                let schema = got["schema"].as_str().unwrap_or(SCHEMA).to_string();
                return Ok(Traces { columns: columns.unwrap_or_default(), rows, schema });
            }
            next => {
                let n = next.as_i64().ok_or_else(|| err("ENGINE", format!("a page's next is not a seq: {next}")))?;
                if after.is_some_and(|a| n <= a) {
                    return Err(err("ENGINE", format!("the pages did not move forward ({} → {n})", after.unwrap_or_default())));
                }
                after = Some(n);
            }
        }
    }
}
