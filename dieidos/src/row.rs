//! **Lot 11 d · a row's body encoded from the grammar's closed list of fields** (volume II § 10; volume III, F.3, 6).
//!
//! Today the keeper writes a row's body as JSON, `{"id", "derived_from", "fields", "receipts"}`, then encrypts and
//! chains it. Every row repeats every key's name. This codec writes the same body from the CLOSED list of each table's
//! fields (the keeper's own table, `rig-core` `zdr::RECORD_FIELDS`, frozen in `assets/record-fields.json` and checked by
//! its print): a field is named by its RANK in its table, its value by a one-byte tag. The round trip is exact to the
//! byte: decoding gives back a body whose JSON is the JSON the keeper writes today (`serde_json::to_vec`, keys sorted),
//! so nothing downstream changes — the parity the lot asks.
//!
//! ```text
//! body   := 0xD1 version · str id · list derived_from · fields · receipts
//! fields := varint n · (varint rank+1 · value | 0 · str name · value)*   — 0 escapes a field the list does not hold
//! value  := 0 null | 1 false | 2 true | 3 varint u64 | 4 varint zigzag i64 | 5 f64 le | 6 str | 7 str JSON (arrays, objects)
//! str    := varint len · utf-8 ;  list := varint n · str*
//! receipts := 0 (none) | 1 · str JSON
//! ```
//!
//! A field the list does not hold is escaped by its name rather than refused: the codec never judges a row (the keeper
//! does, `ZDR_FIELD_REFUSED`); it only writes what it is given, shorter. The compiler encodes; the keeper chains.

use serde_json::{Map, Number, Value};

const MAGIC: u8 = 0xD1;
/// The version of the encoding: bumped only with a change of the frozen list that is not an addition at the end.
pub const VERSION: u8 = 1;

const FIELDS: &str = include_str!("../assets/record-fields.json");

/// A body as the keeper holds it (`rig-core` `record::Body`), its four parts.
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    pub id: String,
    pub derived_from: Vec<String>,
    pub fields: Map<String, Value>,
    pub receipts: Map<String, Value>,
}

impl Body {
    /// The JSON the keeper writes today, to the byte (`serde_json::to_vec` of `{id, derived_from, fields, receipts}`).
    pub fn json(&self) -> Vec<u8> {
        let mut m = Map::new();
        m.insert("id".into(), Value::String(self.id.clone()));
        m.insert("derived_from".into(), Value::Array(self.derived_from.iter().cloned().map(Value::String).collect()));
        m.insert("fields".into(), Value::Object(self.fields.clone()));
        m.insert("receipts".into(), Value::Object(self.receipts.clone()));
        serde_json::to_vec(&Value::Object(m)).expect("a JSON body serialises")
    }
    /// The body read from the keeper's JSON.
    pub fn from_json(bytes: &[u8]) -> Result<Body, String> {
        let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("BODY_NOT_JSON: {e}"))?;
        let ids = |k: &str| -> Vec<String> { v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default() };
        Ok(Body {
            id: v["id"].as_str().unwrap_or_default().to_string(),
            derived_from: ids("derived_from"),
            fields: v["fields"].as_object().cloned().unwrap_or_default(),
            receipts: v["receipts"].as_object().cloned().unwrap_or_default(),
        })
    }
}

type Tables = std::collections::BTreeMap<String, Vec<String>>;

/// The frozen tables, read and their print checked ONCE per process (a row is encoded thousands of times a second).
fn tables() -> Result<&'static Tables, String> {
    static TABLES: std::sync::OnceLock<Result<Tables, String>> = std::sync::OnceLock::new();
    TABLES
        .get_or_init(|| {
            let doc: Value = serde_json::from_str(FIELDS).map_err(|e| format!("FIELDS_UNREADABLE: {e}"))?;
            let tables = doc["tables"].as_object().ok_or("FIELDS_UNREADABLE: no tables")?;
            let canon = serde_json::to_string(&Value::Object(tables.clone())).map_err(|e| e.to_string())?;
            if doc["fingerprint"].as_str() != Some(crate::undoable::sha256_hex(canon.as_bytes()).as_str()) {
                return Err("FIELDS_DRIFTED: the frozen list no longer gives the print it carries".into());
            }
            Ok(tables
                .iter()
                .map(|(t, fs)| (t.clone(), fs.as_array().map(|a| a.iter().filter_map(|f| f[0].as_str().map(String::from)).collect()).unwrap_or_default()))
                .collect())
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// The frozen list of a table's fields, by rank, its print checked: `Err` names the drift. A table the list does not
/// hold has no field of its own: each of its fields is escaped by its name.
pub fn fields(table: &str) -> Result<Vec<String>, String> {
    Ok(tables()?.get(table).cloned().unwrap_or_default())
}

fn list_of(table: &str) -> Result<&'static [String], String> {
    Ok(tables()?.get(table).map(Vec::as_slice).unwrap_or(&[]))
}

fn varint(out: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        out.push((n as u8) | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

fn string(out: &mut Vec<u8>, s: &str) {
    varint(out, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

fn value(out: &mut Vec<u8>, v: &Value) {
    match v {
        Value::Null => out.push(0),
        Value::Bool(false) => out.push(1),
        Value::Bool(true) => out.push(2),
        Value::Number(n) if n.is_u64() => {
            out.push(3);
            varint(out, n.as_u64().unwrap_or_default());
        }
        Value::Number(n) if n.is_i64() => {
            out.push(4);
            let i = n.as_i64().unwrap_or_default();
            varint(out, ((i << 1) ^ (i >> 63)) as u64);
        }
        Value::Number(n) => {
            out.push(5);
            out.extend_from_slice(&n.as_f64().unwrap_or_default().to_le_bytes());
        }
        Value::String(s) => {
            out.push(6);
            string(out, s);
        }
        Value::Array(_) | Value::Object(_) => {
            out.push(7);
            string(out, &serde_json::to_string(v).expect("a JSON value serialises"));
        }
    }
}

/// **A body, encoded from its table's closed list of fields.**
pub fn encode(table: &str, body: &Body) -> Result<Vec<u8>, String> {
    let list = list_of(table)?;
    let mut out = vec![MAGIC, VERSION];
    string(&mut out, &body.id);
    varint(&mut out, body.derived_from.len() as u64);
    for d in &body.derived_from {
        string(&mut out, d);
    }
    varint(&mut out, body.fields.len() as u64);
    for (k, v) in &body.fields {
        match list.iter().position(|f| f == k) {
            Some(r) => varint(&mut out, r as u64 + 1),
            None => {
                out.push(0);
                string(&mut out, k);
            }
        }
        value(&mut out, v);
    }
    if body.receipts.is_empty() {
        out.push(0);
    } else {
        out.push(1);
        string(&mut out, &serde_json::to_string(&body.receipts).expect("receipts serialise"));
    }
    Ok(out)
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8, String> {
        let x = *self.b.get(self.at).ok_or("ROW_TRUNCATED")?;
        self.at += 1;
        Ok(x)
    }
    fn varint(&mut self) -> Result<u64, String> {
        let (mut n, mut shift) = (0u64, 0u32);
        loop {
            let x = self.byte()?;
            if shift > 63 {
                return Err("ROW_MALFORMED: a varint too long".into());
            }
            n |= u64::from(x & 0x7f) << shift;
            if x < 0x80 {
                return Ok(n);
            }
            shift += 7;
        }
    }
    fn string(&mut self) -> Result<String, String> {
        let n = self.varint()? as usize;
        let s = self.b.get(self.at..self.at + n).ok_or("ROW_TRUNCATED")?;
        self.at += n;
        String::from_utf8(s.to_vec()).map_err(|_| "ROW_MALFORMED: not utf-8".to_string())
    }
    fn value(&mut self) -> Result<Value, String> {
        Ok(match self.byte()? {
            0 => Value::Null,
            1 => Value::Bool(false),
            2 => Value::Bool(true),
            3 => Value::Number(self.varint()?.into()),
            4 => {
                let z = self.varint()?;
                Value::Number(((z >> 1) as i64 ^ -((z & 1) as i64)).into())
            }
            5 => {
                let s = self.b.get(self.at..self.at + 8).ok_or("ROW_TRUNCATED")?;
                self.at += 8;
                let f = f64::from_le_bytes(s.try_into().expect("8 bytes"));
                Value::Number(Number::from_f64(f).ok_or("ROW_MALFORMED: a number that is not finite")?)
            }
            6 => Value::String(self.string()?),
            7 => serde_json::from_str(&self.string()?).map_err(|e| format!("ROW_MALFORMED: {e}"))?,
            t => return Err(format!("ROW_MALFORMED: tag {t}")),
        })
    }
}

/// **A body, decoded**: the inverse of [`encode`], to the byte of its JSON.
pub fn decode(table: &str, bytes: &[u8]) -> Result<Body, String> {
    let list = list_of(table)?;
    let mut r = Reader { b: bytes, at: 0 };
    if r.byte()? != MAGIC {
        return Err("ROW_MALFORMED: not an encoded row".into());
    }
    let v = r.byte()?;
    if v != VERSION {
        return Err(format!("ROW_VERSION_UNKNOWN: {v}"));
    }
    let id = r.string()?;
    let n = r.varint()? as usize;
    let mut derived_from = Vec::with_capacity(n.min(1024));
    for _ in 0..n {
        derived_from.push(r.string()?);
    }
    let n = r.varint()? as usize;
    let mut fields = Map::new();
    for _ in 0..n {
        let k = match r.varint()? {
            0 => r.string()?,
            rank => list.get(rank as usize - 1).cloned().ok_or_else(|| format!("ROW_MALFORMED: rank {rank} outside {table}"))?,
        };
        let v = r.value()?;
        fields.insert(k, v);
    }
    let receipts = match r.byte()? {
        0 => Map::new(),
        1 => serde_json::from_str(&r.string()?).map_err(|e| format!("ROW_MALFORMED: {e}"))?,
        t => return Err(format!("ROW_MALFORMED: receipts tag {t}")),
    };
    if r.at != bytes.len() {
        return Err("ROW_MALFORMED: bytes after the body".into());
    }
    Ok(Body { id, derived_from, fields, receipts })
}
