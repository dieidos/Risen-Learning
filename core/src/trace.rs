//! A trail's table, read on this machine from its held `.aimer` bytes (question 19): one line per act,
//! its rank, its outcome, its confidence (1.0 when none was given) and the act a rectification rectifies. The container is read the way the
//! public verifier reads it (its header, then its chunks); nothing is sent anywhere.
//!
//! The verifier (`verifier/*`) reads the same rows by its own copy of § 2; it is public and standalone, so the two
//! are held equal by the public vectors (`vectors/vectors-v1.json`, `trace_rows`).

const MAGIC: &[u8; 4] = b"AIMR";
const CONTAINER_VERSION: u32 = 3;
const HEADER_LEN: usize = 16;
const CHUNK_HEADER_LEN: usize = 16;

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

/// The resolved payloads of one kind, in file order (§ 2, § 4.2: a back-reference resolves to its target).
pub fn payloads<'a>(data: &'a [u8], kind: &[u8; 4]) -> Result<Vec<&'a [u8]>, String> {
    if data.len() < HEADER_LEN {
        return Err(".aimer file too short".into());
    }
    if &data[0..4] != MAGIC {
        return Err("invalid magic number (expected AIMR)".into());
    }
    if u32_at(data, 4) != CONTAINER_VERSION {
        return Err("unsupported .aimer container version".into());
    }
    let n = u32_at(data, 8) as usize;
    if n > (data.len() - HEADER_LEN) / CHUNK_HEADER_LEN {
        return Err("declared chunk count exceeds file size".into());
    }
    let mut chunks: Vec<([u8; 4], usize, usize, bool)> = Vec::with_capacity(n);
    let mut offset = HEADER_LEN;
    for i in 0..n {
        if offset.checked_add(CHUNK_HEADER_LEN).is_none_or(|e| e > data.len()) {
            return Err("truncated chunk header".into());
        }
        let k: [u8; 4] = data[offset..offset + 4].try_into().unwrap();
        let len = u64::from_le_bytes(data[offset + 4..offset + 12].try_into().unwrap());
        let link = u32_at(data, offset + 12);
        let at = offset + CHUNK_HEADER_LEN;
        if link == 0 {
            let len = usize::try_from(len).map_err(|_| "truncated chunk payload")?;
            if at.checked_add(len).is_none_or(|e| e > data.len()) {
                return Err("truncated chunk payload".into());
            }
            chunks.push((k, at, len, false));
            offset = at + len.div_ceil(16) * 16;
            continue;
        }
        if link >> 24 != 0xDD {
            return Err("unknown chunk link tag".into());
        }
        if len != 0 {
            return Err("a chunk back-reference declares no payload".into());
        }
        let back = (link & 0x00FF_FFFF) as usize;
        if back == 0 || back > i {
            return Err("chunk back-reference out of range".into());
        }
        let (tk, to, tl, tb) = chunks[i - back];
        if tk != k {
            return Err("chunk back-reference points to another kind".into());
        }
        if tb {
            return Err("chained chunk back-reference".into());
        }
        chunks.push((k, to, tl, true));
        offset = at;
    }
    Ok(chunks.into_iter().filter(|c| &c.0 == kind).map(|c| &data[c.1..c.1 + c.2]).collect())
}

/// One packed row of the first TRCE chunk (§ 5.1): `(key, world, action, reward)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub key: Vec<f32>,
    pub world: Vec<f32>,
    pub action: u32,
    pub reward: f32,
}

/// The rows of the first TRCE chunk; an empty list when the file holds no trace yet.
pub fn rows(data: &[u8]) -> Result<Vec<Row>, String> {
    let Some(p) = payloads(data, b"TRCE")?.into_iter().next() else { return Ok(vec![]) };
    if p.len() < 16 {
        return Err("truncated trace header".into());
    }
    let (n, key, world) = (u32_at(p, 0) as usize, u32_at(p, 4) as usize, u32_at(p, 8) as usize);
    let row_len = key
        .checked_add(world)
        .and_then(|d| d.checked_mul(4))
        .and_then(|d| d.checked_add(8))
        .ok_or("trace row too wide")?;
    let end = n.checked_mul(row_len).and_then(|e| e.checked_add(16)).ok_or("trace too long")?;
    if p.len() < end {
        return Err("truncated trace rows".into());
    }
    Ok((0..n)
        .map(|i| {
            let at = 16 + i * row_len;
            let w = at + key * 4;
            let a = w + world * 4;
            Row {
                key: (0..key).map(|j| f32_at(p, at + j * 4)).collect(),
                world: (0..world).map(|j| f32_at(p, w + j * 4)).collect(),
                action: u32_at(p, a),
                reward: f32_at(p, a + 4),
            }
        })
        .collect())
}

/// One line of a trail's table: the act's rank, its outcome (the row's reward), its confidence (the row's first world
/// value; a trail's row always carries one, 1.0 when none was said) and, for a rectification, the rank of the act it
/// rectifies. A trail's row has an empty key, and its action is the mark: 0 an act, `r + 1` the rectification of the act
/// at rank `r` (the engine's trail row). A row with a key is a lane's with an ontology: it rectifies nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub rank: usize,
    pub outcome: i8,
    pub confidence: Option<f32>,
    pub rectifies: Option<usize>,
}

pub fn table(data: &[u8]) -> Result<Vec<Line>, String> {
    rows(data)?
        .into_iter()
        .enumerate()
        .map(|(rank, r)| {
            let outcome = [-1i8, 0, 1]
                .into_iter()
                .find(|o| f32::from(*o) == r.reward)
                .ok_or_else(|| format!("an act's outcome is -1, 0 or 1, not {} (rank {rank})", r.reward))?;
            let rectifies = (r.key.is_empty() && r.action > 0).then(|| r.action as usize - 1);
            Ok(Line { rank, outcome, confidence: r.world.first().copied(), rectifies })
        })
        .collect()
}

/// The table as JSON text (`[{"rank", "outcome", "confidence", "rectifies"}]`, `confidence` 1.0 when none was given; null only for a row that carries no world value, never a trail's): the door the
/// bindings use.
pub fn table_json(data: &[u8]) -> Result<String, String> {
    let lines: Vec<serde_json::Value> = table(data)?
        .into_iter()
        .map(|l| serde_json::json!({"rank": l.rank, "outcome": l.outcome, "confidence": l.confidence, "rectifies": l.rectifies}))
        .collect();
    Ok(serde_json::Value::Array(lines).to_string())
}
