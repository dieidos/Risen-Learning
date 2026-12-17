//! A SCIP index, read: which symbol is where, as the standard indexers wrote it (rust-analyzer, scip-python,
//! scip-typescript). This reader resolves no name: the indexer did. It reads the few protobuf fields the graph needs
//! and skips the rest.

use crate::tree::Refused;

/// An occurrence of a symbol in a file. Lines are 0-based, as in SCIP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence {
    pub line: i32,
    pub symbol: String,
    pub definition: bool,
    /// First and last line of the function it defines, when the indexer gives it.
    pub enclosing: Option<(i32, i32)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Document {
    /// Relative to the project, with `/`.
    pub path: String,
    pub occurrences: Vec<Occurrence>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Index {
    /// The indexer: `scip-python`, `rust-analyzer`, `scip-typescript`.
    pub tool: String,
    pub documents: Vec<Document>,
}

enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

fn varint(data: &mut &[u8]) -> Result<u64, Refused> {
    let mut out = 0u64;
    for shift in (0..70).step_by(7) {
        let (&byte, rest) = data.split_first().ok_or(Refused::IndexMalformed)?;
        *data = rest;
        if shift < 64 {
            out |= u64::from(byte & 0x7f) << shift;
        }
        if byte & 0x80 == 0 {
            return Ok(out);
        }
    }
    Err(Refused::IndexMalformed)
}

fn take<'a>(data: &mut &'a [u8], n: usize) -> Result<&'a [u8], Refused> {
    if n > data.len() {
        return Err(Refused::IndexMalformed);
    }
    let (head, rest) = data.split_at(n);
    *data = rest;
    Ok(head)
}

/// Every field of a protobuf message, in order. Fixed-width fields are skipped: SCIP uses none we read.
fn each<'a>(mut data: &'a [u8], mut f: impl FnMut(u64, Field<'a>) -> Result<(), Refused>) -> Result<(), Refused> {
    while !data.is_empty() {
        let key = varint(&mut data)?;
        match key & 7 {
            0 => f(key >> 3, Field::Number(varint(&mut data)?))?,
            2 => {
                let n = usize::try_from(varint(&mut data)?).map_err(|_| Refused::IndexMalformed)?;
                f(key >> 3, Field::Bytes(take(&mut data, n)?))?;
            }
            1 => drop(take(&mut data, 8)?),
            5 => drop(take(&mut data, 4)?),
            _ => return Err(Refused::IndexMalformed),
        }
    }
    Ok(())
}

fn text(bytes: &[u8]) -> Result<String, Refused> {
    String::from_utf8(bytes.to_vec()).map_err(|_| Refused::IndexMalformed)
}

fn numbers(field: Field<'_>, out: &mut Vec<i32>) -> Result<(), Refused> {
    match field {
        Field::Number(n) => out.push(n as i32),
        Field::Bytes(mut packed) => {
            while !packed.is_empty() {
                out.push(varint(&mut packed)? as i32);
            }
        }
    }
    Ok(())
}

/// `[line, from, to]` or `[line, from, last line, to]`.
fn lines_of(range: &[i32]) -> Option<(i32, i32)> {
    match range {
        [] => None,
        [line, _, last, _] => Some((*line, *last)),
        [line, ..] => Some((*line, *line)),
    }
}

impl Index {
    pub fn read(data: &[u8]) -> Result<Index, Refused> {
        let mut index = Index::default();
        each(data, |field, value| {
            match (field, value) {
                (1, Field::Bytes(metadata)) => each(metadata, |f, v| match (f, v) {
                    (2, Field::Bytes(tool)) => each(tool, |f, v| {
                        if let (1, Field::Bytes(name)) = (f, v) {
                            index.tool = text(name)?;
                        }
                        Ok(())
                    }),
                    _ => Ok(()),
                })?,
                (2, Field::Bytes(document)) => index.documents.push(Document::read(document)?),
                _ => {}
            }
            Ok(())
        })?;
        Ok(index)
    }
}

impl Document {
    fn read(data: &[u8]) -> Result<Document, Refused> {
        let mut document = Document::default();
        each(data, |field, value| {
            match (field, value) {
                (1, Field::Bytes(path)) => document.path = text(path)?.replace('\\', "/"),
                (2, Field::Bytes(occurrence)) => {
                    let (mut range, mut enclosing, mut symbol, mut roles) = (Vec::new(), Vec::new(), String::new(), 0);
                    each(occurrence, |f, v| {
                        match (f, v) {
                            (1, v) => numbers(v, &mut range)?,
                            (2, Field::Bytes(s)) => symbol = text(s)?,
                            (3, Field::Number(n)) => roles = n,
                            (7, v) => numbers(v, &mut enclosing)?,
                            _ => {}
                        }
                        Ok(())
                    })?;
                    let (line, _) = lines_of(&range).ok_or(Refused::IndexMalformed)?;
                    document.occurrences.push(Occurrence {
                        line,
                        symbol,
                        definition: roles & 1 == 1,
                        enclosing: lines_of(&enclosing),
                    });
                }
                _ => {}
            }
            Ok(())
        })?;
        Ok(document)
    }
}
