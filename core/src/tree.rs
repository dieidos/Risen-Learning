//! The value tree: what a language hands to the core in place of a value.
//!
//! As JSON, a tree is a small tagged array:
//!
//! | Tree                         | Meaning                                                          |
//! |------------------------------|------------------------------------------------------------------|
//! | `["n"]`                      | nothing (None, null, undefined, unit)                            |
//! | `["b", true]`                | a boolean                                                        |
//! | `["i", "-12"]`               | an integer, in decimal text (any size)                           |
//! | `["f", "400921fb54442d18"]`  | a float, as the 16 hex digits of its IEEE 754 binary64 bits      |
//! | `["s", "text"]`              | a string                                                         |
//! | `["y", "00ff"]`              | bytes, in hex                                                    |
//! | `["l", [tree, …]]`           | a sequence, in order                                             |
//! | `["m", [[tree, tree], …]]`   | a mapping; the order given does not matter                       |
//! | `["o", "kind"]`              | an opaque object: only its kind is kept, never its content       |
//!
//! Two rules make the three languages agree:
//! - a float whose value is a whole number within ±2^53 is the integer of that value (JavaScript cannot tell `3` from
//!   `3.0`, so nobody does); every NaN is one NaN;
//! - a mapping is sorted by the canonical bytes of its keys.

use serde_json::Value;

/// Deeper trees are refused by name rather than followed.
pub const MAX_DEPTH: usize = 32; // two JSON levels per tree level: well inside the JSON reader's own limit

/// A refusal, by its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// The text is not a value tree.
    ValueMalformed,
    /// The tree is nested deeper than [`MAX_DEPTH`].
    ValueTooDeep,
    /// The salt is not hex, or shorter than 16 bytes.
    SaltMalformed,
    /// No passage has that id.
    PassageUnknown,
    /// A passage ends once, and never back to pending.
    PassageState,
    /// The context is not an object of the known facts.
    ContextMalformed,
    /// The committed Map is not a Map this core reads.
    MapMalformed,
    /// The bytes are not a SCIP index.
    IndexMalformed,
    /// An at-rest key is not 32 bytes, or a nonce not 12.
    RestKeyMalformed,
    /// A held lane at rest does not open: another key, another place, a changed byte or another layout.
    RestUnopened,
    /// A save that would let a bypassed check into the committed Map.
    BypassNotSaved,
    /// A school's signed lesson does not hold: its shape, its rank or its signature (one name for all).
    #[doc(hidden)]
    SchoolBlockRefused,
    /// A school's lesson signed under a key this SDK does not pin.
    #[doc(hidden)]
    SchoolKeyUnknown,
    /// A school's lesson of a former format (`DSL3`, `DSB2`): erased and declared again, never read.
    #[doc(hidden)]
    SchoolFormatRetired,
}

impl Refused {
    pub fn name(self) -> &'static str {
        match self {
            Refused::ValueMalformed => "VALUE_MALFORMED",
            Refused::ValueTooDeep => "VALUE_TOO_DEEP",
            Refused::SaltMalformed => "SALT_MALFORMED",
            Refused::PassageUnknown => "PASSAGE_UNKNOWN",
            Refused::PassageState => "PASSAGE_STATE",
            Refused::ContextMalformed => "CONTEXT_MALFORMED",
            Refused::MapMalformed => "MAP_MALFORMED",
            Refused::IndexMalformed => "INDEX_MALFORMED",
            Refused::RestKeyMalformed => "REST_KEY_MALFORMED",
            Refused::RestUnopened => "REST_UNOPENED",
            Refused::BypassNotSaved => "BYPASS_NOT_SAVED",
            Refused::SchoolBlockRefused => "SCHOOL_BLOCK_REFUSED",
            Refused::SchoolKeyUnknown => "SCHOOL_KEY_UNKNOWN",
            Refused::SchoolFormatRetired => "SCHOOL_FORMAT_RETIRED",
        }
    }
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl std::error::Error for Refused {}

#[derive(Debug, Clone, PartialEq)]
pub enum Tree {
    Nothing,
    Bool(bool),
    /// Canonical decimal text: no `+`, no leading zero, never `-0`.
    Int(String),
    /// Never a whole number within ±2^53 (that is an `Int`); NaN is the one quiet NaN.
    Float(u64),
    Str(String),
    Bytes(Vec<u8>),
    List(Vec<Tree>),
    Map(Vec<(Tree, Tree)>),
    Opaque(String),
}

const QUIET_NAN: u64 = 0x7ff8_0000_0000_0000;
const WHOLE_LIMIT: f64 = 9_007_199_254_740_992.0; // 2^53

impl Tree {
    /// An integer of any machine size.
    pub fn int(value: i128) -> Tree {
        Tree::Int(value.to_string())
    }

    /// A float, under the two rules: a whole number within ±2^53 is that integer; every NaN is one NaN.
    pub fn float(value: f64) -> Tree {
        from_bits(value.to_bits())
    }

    /// The tree as JSON text: what `from_json` reads back.
    pub fn to_json(&self) -> String {
        self.to_value().to_string()
    }

    fn to_value(&self) -> Value {
        use serde_json::json;
        match self {
            Tree::Nothing => json!(["n"]),
            Tree::Bool(b) => json!(["b", b]),
            Tree::Int(digits) => json!(["i", digits]),
            Tree::Float(bits) => json!(["f", format!("{bits:016x}")]),
            Tree::Str(s) => json!(["s", s]),
            Tree::Bytes(b) => json!(["y", b.iter().map(|x| format!("{x:02x}")).collect::<String>()]),
            Tree::Opaque(kind) => json!(["o", kind]),
            Tree::List(items) => json!(["l", items.iter().map(Tree::to_value).collect::<Vec<_>>()]),
            Tree::Map(entries) => {
                json!(["m", entries.iter().map(|(k, v)| json!([k.to_value(), v.to_value()])).collect::<Vec<_>>()])
            }
        }
    }

    pub fn from_json(text: &str) -> Result<Tree, Refused> {
        let value: Value = serde_json::from_str(text).map_err(|_| Refused::ValueMalformed)?;
        Tree::from_value(&value, 0)
    }

    fn from_value(value: &Value, depth: usize) -> Result<Tree, Refused> {
        if depth > MAX_DEPTH {
            return Err(Refused::ValueTooDeep);
        }
        let parts = value.as_array().ok_or(Refused::ValueMalformed)?;
        let tag = parts.first().and_then(Value::as_str).ok_or(Refused::ValueMalformed)?;
        let arg = parts.get(1);
        let arity = if tag == "n" { 1 } else { 2 };
        if parts.len() != arity {
            return Err(Refused::ValueMalformed);
        }
        let text = || arg.and_then(Value::as_str).ok_or(Refused::ValueMalformed);
        Ok(match tag {
            "n" => Tree::Nothing,
            "b" => Tree::Bool(arg.and_then(Value::as_bool).ok_or(Refused::ValueMalformed)?),
            "i" => Tree::Int(canonical_int(text()?)?),
            "f" => float(text()?)?,
            "s" => Tree::Str(text()?.to_owned()),
            "y" => Tree::Bytes(unhex(text()?).ok_or(Refused::ValueMalformed)?),
            "o" => Tree::Opaque(text()?.to_owned()),
            "l" => {
                let items = arg.and_then(Value::as_array).ok_or(Refused::ValueMalformed)?;
                Tree::List(items.iter().map(|v| Tree::from_value(v, depth + 1)).collect::<Result<_, _>>()?)
            }
            "m" => {
                let entries = arg.and_then(Value::as_array).ok_or(Refused::ValueMalformed)?;
                let mut out = Vec::with_capacity(entries.len());
                for entry in entries {
                    let pair = entry.as_array().filter(|p| p.len() == 2).ok_or(Refused::ValueMalformed)?;
                    out.push((Tree::from_value(&pair[0], depth + 1)?, Tree::from_value(&pair[1], depth + 1)?));
                }
                Tree::Map(out)
            }
            _ => return Err(Refused::ValueMalformed),
        })
    }

    /// The canonical bytes: what the fingerprint is taken of.
    pub fn canonical(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.write(&mut out);
        out
    }

    fn write(&self, out: &mut Vec<u8>) {
        match self {
            Tree::Nothing => out.push(0x00),
            Tree::Bool(b) => out.extend([0x01, u8::from(*b)]),
            Tree::Int(digits) => {
                out.push(0x02);
                framed(out, digits.as_bytes());
            }
            Tree::Float(bits) => {
                out.push(0x03);
                out.extend(bits.to_be_bytes());
            }
            Tree::Str(s) => {
                out.push(0x04);
                framed(out, s.as_bytes());
            }
            Tree::Bytes(b) => {
                out.push(0x05);
                framed(out, b);
            }
            Tree::List(items) => {
                out.push(0x06);
                out.extend((items.len() as u64).to_be_bytes());
                items.iter().for_each(|item| item.write(out));
            }
            Tree::Map(entries) => {
                let mut pairs: Vec<(Vec<u8>, Vec<u8>)> =
                    entries.iter().map(|(k, v)| (k.canonical(), v.canonical())).collect();
                pairs.sort();
                out.push(0x07);
                out.extend((pairs.len() as u64).to_be_bytes());
                for (k, v) in pairs {
                    out.extend(k);
                    out.extend(v);
                }
            }
            Tree::Opaque(kind) => {
                out.push(0x08);
                framed(out, kind.as_bytes());
            }
        }
    }
}

fn framed(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend((bytes.len() as u64).to_be_bytes());
    out.extend(bytes);
}

fn canonical_int(text: &str) -> Result<String, Refused> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Refused::ValueMalformed);
    }
    let digits = digits.trim_start_matches('0');
    Ok(match (digits.is_empty(), negative) {
        (true, _) => "0".to_owned(),
        (false, true) => format!("-{digits}"),
        (false, false) => digits.to_owned(),
    })
}

fn float(hex: &str) -> Result<Tree, Refused> {
    if hex.len() != 16 {
        return Err(Refused::ValueMalformed);
    }
    u64::from_str_radix(hex, 16).map(from_bits).map_err(|_| Refused::ValueMalformed)
}

fn from_bits(bits: u64) -> Tree {
    let value = f64::from_bits(bits);
    if value.is_nan() {
        Tree::Float(QUIET_NAN)
    } else if value.fract() == 0.0 && value.abs() <= WHOLE_LIMIT {
        Tree::Int(format!("{}", value as i64)) // -0.0 is the whole number 0
    } else {
        Tree::Float(bits)
    }
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok()).collect()
}

/// The shape of a value: its kinds, without any content. A mapping's keys are kept by kind only, never by text.
///
/// `i`, `f`, `s`, `y`, `b`, `n`, `o`; `l[…]` holds the distinct shapes of its items, sorted, joined by `|`; `m{…}`
/// holds its distinct `key:value` shapes. Below four levels the shape is `…`.
pub fn shape(tree: &Tree) -> String {
    shape_at(tree, 0)
}

fn shape_at(tree: &Tree, depth: usize) -> String {
    if depth >= 4 {
        return "…".to_owned();
    }
    let distinct = |mut parts: Vec<String>| {
        parts.sort();
        parts.dedup();
        parts.join("|")
    };
    match tree {
        Tree::Nothing => "n".to_owned(),
        Tree::Bool(_) => "b".to_owned(),
        Tree::Int(_) => "i".to_owned(),
        Tree::Float(_) => "f".to_owned(),
        Tree::Str(_) => "s".to_owned(),
        Tree::Bytes(_) => "y".to_owned(),
        Tree::Opaque(_) => "o".to_owned(),
        Tree::List(items) => format!("l[{}]", distinct(items.iter().map(|t| shape_at(t, depth + 1)).collect())),
        Tree::Map(entries) => format!(
            "m{{{}}}",
            distinct(entries.iter().map(|(k, v)| format!("{}:{}", shape_at(k, depth + 1), shape_at(v, depth + 1))).collect())
        ),
    }
}

/// A shape as numbers, always ten: what a learner can read of a passage, with nothing of its value. For each
/// kind, in the order `n b i f s y o l m`: 0 for none, 1 for one, 2 for several; then how deep it nests.
pub fn shape_vector(shape: &str) -> [u8; 10] {
    let mut out = [0u8; 10];
    let mut depth = 0u8;
    for c in shape.chars() {
        match c {
            '[' | '{' => {
                depth += 1;
                out[9] = out[9].max(depth);
            }
            ']' | '}' => depth = depth.saturating_sub(1),
            _ => {
                if let Some(kind) = "nbifsyolm".find(c) {
                    out[kind] = (out[kind] + 1).min(2);
                }
            }
        }
    }
    out
}
