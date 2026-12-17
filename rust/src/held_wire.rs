//! The held wire, `held-wire/1`: ONE public `.aimer` container (`AIMR`, version 3, plain chunks, zero padding to
//! 16) carries a held request's bytes, base64 once where MCP imposes text. Private plumbing: nothing here is exported.
//!
//! Chunk kinds: `HLAN` (the held lane's / trail's own bytes), `SST4` (a school's sealed state, plain prefix `DSS4`),
//! `SLE4` (one lesson signed in clear, prefix `DSL4`: in a Decide's answer and at rest, never in a request), `HMST`
//! (a « what if »'s master lane), `HPNT` (one point of a consolidation; empty: none), `HLNS` (`token` 0x00 bytes),
//! `HACR` (one lane of a reading across; empty: none) and, at rest only, `HTAG` (the engine's tag of `HLAN`, ASCII
//! hex). Readers refuse, `HELD_NOT_AIMER`: no magic, another version, a count over the size, a truncated header or
//! payload, an unknown kind (`SBLK`, `SST3` and `SLE3` included: retired), a back-reference, a repeated `HLAN` / `SST4` /
//! `HMST` / `HTAG`, a malformed `HLNS`.
//!
//! On the wire the container goes as the argument `aimer` of `blackboard.write`, beside a `content` without any byte
//! field, and comes back as the result's resource item (`application/vnd.dieidos.aimer`, `blob`). The crate's own
//! gestures hand it to the client as a private parameter (`Client::request_held`); [`exchanged`] is only the bridge
//! for the public `HeldLanes::ask` / `consolidate`, whose `send` takes the request's JSON alone.

use std::cell::RefCell;

use base64::Engine as _;

use crate::{err, Error};

pub(crate) type Kind = [u8; 4];

pub(crate) const HLAN: Kind = *b"HLAN";
pub(crate) const SST4: Kind = *b"SST4";
pub(crate) const SLE4: Kind = *b"SLE4";
/// Retired: `SBLK` with `DSB2`, `SST3` and `SLE3` with `school/3-zstd3` (-) — unknown kinds on the
/// wire, `SCHOOL_FORMAT_RETIRED` in a kept file.
const RETIRED_KINDS: [Kind; 3] = [*b"SBLK", *b"SST3", *b"SLE3"];
pub(crate) const HMST: Kind = *b"HMST";
pub(crate) const HPNT: Kind = *b"HPNT";
#[allow(dead_code)] // the practice on the Idea: no Rust gesture sends it yet
pub(crate) const HLNS: Kind = *b"HLNS";
#[allow(dead_code)] // the reading across: no Rust gesture sends it yet
pub(crate) const HACR: Kind = *b"HACR";
pub(crate) const HTAG: Kind = *b"HTAG";

const MAGIC: &[u8; 4] = b"AIMR";
const VERSION: u32 = 3;
const KINDS: [Kind; 8] = [*b"HLAN", *b"SST4", *b"SLE4", *b"HMST", *b"HPNT", *b"HLNS", *b"HACR", *b"HTAG"];
const SINGLE: [Kind; 4] = [*b"HLAN", *b"SST4", *b"HMST", *b"HTAG"];
/// The plain prefix of the retired school block (`school-state/1`).
/// The retired school formats' plain prefixes: `DSB2` (`school-state/1`), `DSS3` and `DSL3` (`school/3-zstd3`).
pub(crate) const RETIRED_PREFIXES: [&[u8]; 3] = [b"DSB2", b"DSS3", b"DSL3"];

/// Does a school chunk's payload start with a retired format's prefix?
pub(crate) fn retired_prefix(payload: &[u8]) -> bool {
    RETIRED_PREFIXES.iter().any(|p| payload.starts_with(p))
}

/// The result item's media type (MCP's `BlobResourceContents`).
pub(crate) const MIME: &str = "application/vnd.dieidos.aimer";

pub(crate) fn not_aimer(why: &str) -> Error {
    err("HELD_NOT_AIMER", format!("not a held .aimer container: {why}"))
}

/// The container of these chunks, in the order given (HLAN, SST4, SLE4 by rank, HMST, then HPNT / HLNS / HACR, then
/// HTAG).
pub(crate) fn write(chunks: &[(Kind, &[u8])]) -> Vec<u8> {
    let size = 16 + chunks.iter().map(|(_, p)| 16 + p.len().div_ceil(16) * 16).sum::<usize>();
    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(chunks.len() as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for (kind, payload) in chunks {
        debug_assert!(KINDS.contains(kind));
        out.extend_from_slice(kind);
        out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(payload);
        out.resize(out.len() + (16 - payload.len() % 16) % 16, 0);
    }
    out
}

/// The chunks of a container, in order, or `HELD_NOT_AIMER`.
pub(crate) fn read(data: &[u8]) -> Result<Vec<(Kind, &[u8])>, Error> {
    let u32_at = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().expect("four bytes"));
    if data.len() < 16 || &data[..4] != MAGIC {
        return Err(not_aimer("no .aimer container"));
    }
    if u32_at(4) != VERSION {
        return Err(not_aimer("container version"));
    }
    let n = u32_at(8) as usize;
    if n > (data.len() - 16) / 16 {
        return Err(not_aimer("chunk count over size"));
    }
    let (mut at, mut seen, mut out) = (16usize, Vec::<Kind>::new(), Vec::with_capacity(n));
    for _ in 0..n {
        if at + 16 > data.len() {
            return Err(not_aimer("truncated chunk header"));
        }
        let kind: Kind = data[at..at + 4].try_into().expect("four bytes");
        let size = u64::from_le_bytes(data[at + 4..at + 12].try_into().expect("eight bytes"));
        if !KINDS.contains(&kind) || u32_at(at + 12) != 0 {
            return Err(not_aimer("unknown chunk or back-reference"));
        }
        if SINGLE.contains(&kind) && seen.contains(&kind) {
            return Err(not_aimer("repeated chunk"));
        }
        seen.push(kind);
        if size > ceiling(kind) as u64 {
            return Err(err("HELD_WIRE_TOO_LARGE", format!("a {} chunk over its ceiling ({} bytes): nothing kept",
                                                           String::from_utf8_lossy(&kind), ceiling(kind))));
        }
        let start = at + 16;
        let end = usize::try_from(size).ok().and_then(|s| start.checked_add(s)).filter(|&e| e <= data.len())
            .ok_or_else(|| not_aimer("truncated chunk payload"))?;
        out.push((kind, &data[start..end]));
        at = end + (16 - (end - start) % 16) % 16;
    }
    if at != data.len() {
        return Err(not_aimer("bytes after the last chunk"));
    }
    Ok(out)
}

/// What a container may hold, checked before any header is walked: its chunks and its bytes.
#[derive(Clone, Copy)]
pub(crate) struct Bounds {
    pub chunks: usize,
    pub bytes: usize,
}

/// The ceilings of one chunk's payload: a school's state and a lesson chunk 6 MiB (sealed); a lane, a
/// trail, a master, a point, a practice's or a reading's lane 3 000 000 (the former 4 000 000 base64 characters); a
/// tag 128. Over: `HELD_WIRE_TOO_LARGE`.
pub(crate) const STATE_MAX: usize = 6 * 1024 * 1024;
const LESSON_MAX: usize = 6 * 1024 * 1024;
pub(crate) const LANE_MAX: usize = 3_000_000;
const TAG_MAX: usize = 128;

pub(crate) const fn ceiling(kind: Kind) -> usize {
    match &kind {
        b"SST4" => STATE_MAX,
        b"SLE4" => LESSON_MAX,
        b"HTAG" => TAG_MAX,
        _ => LANE_MAX,
    }
}

/// The total a count allows: 16 + Σ (16 + ceiling) over those chunks — no other constant.
const fn total(ceilings: &[usize]) -> usize {
    let (mut sum, mut i) = (16, 0);
    while i < ceilings.len() {
        sum += 16 + ceilings[i];
        i += 1;
    }
    sum
}

/// An answer: at most one `HLAN`, one `SST4`, one `SLE4`.
pub(crate) const ANSWER: Bounds = Bounds { chunks: 3, bytes: total(&[LANE_MAX, STATE_MAX, LESSON_MAX]) };
/// A store's sealed bytes, each way: one `HLAN`.
pub(crate) const STORE: Bounds = Bounds { chunks: 1, bytes: total(&[LANE_MAX]) };
/// A trail or a lane at rest: `HLAN` and `HTAG`.
pub(crate) const TRAIL_AT_REST: Bounds = Bounds { chunks: 2, bytes: total(&[LANE_MAX, TAG_MAX]) };

/// A school at rest: its state and as many lesson chunks as its counter says: 1 + n chunks.
pub(crate) fn school_at_rest(counter: u64) -> Bounds {
    let n = usize::try_from(counter).unwrap_or(usize::MAX);
    Bounds { chunks: n.saturating_add(1), bytes: total(&[STATE_MAX]).saturating_add(n.saturating_mul(16 + LESSON_MAX)) }
}

/// `read`, within these bounds: the size first, then the declared count, before any chunk header is walked.
pub(crate) fn read_within(data: &[u8], bounds: Bounds) -> Result<Vec<(Kind, &[u8])>, Error> {
    if data.len() > bounds.bytes {
        return Err(err("HELD_WIRE_TOO_LARGE", format!("a held container over its ceiling ({} bytes): nothing kept", bounds.bytes)));
    }
    if data.len() >= 12 && u32::from_le_bytes(data[8..12].try_into().expect("four bytes")) as usize > bounds.chunks {
        return Err(err("HELD_WIRE_TOO_MANY_CHUNKS", format!("a held container over {} chunks: nothing kept", bounds.chunks)));
    }
    read(data)
}

/// The first chunk of a container, its kind and the first bytes of its payload, read from its header alone.
pub(crate) fn first(data: &[u8]) -> Option<(Kind, &[u8])> {
    let header = data.get(16..32)?;
    let size = usize::try_from(u64::from_le_bytes(header[4..12].try_into().expect("eight bytes"))).ok()?;
    Some((header[..4].try_into().expect("four bytes"), data.get(32..)?.get(..size.min(data.len() - 32))?))
}

/// Does this container hold a retired school format — an `SBLK`, `SST3` or `SLE3` chunk, or a school chunk whose
/// payload starts `DSB2`, `DSS3` or `DSL3`? Read from the chunk headers and the 4-byte plain prefixes only, before
/// anything else is read.
pub(crate) fn retired(data: &[u8]) -> bool {
    if data.len() < 16 || &data[..4] != MAGIC {
        return false;
    }
    let n = u32::from_le_bytes(data[8..12].try_into().expect("four bytes")) as usize;
    let mut at = 16usize;
    for _ in 0..n {
        let Some(header) = data.get(at..at + 16) else { return false };
        let kind: Kind = header[..4].try_into().expect("four bytes");
        let size = u64::from_le_bytes(header[4..12].try_into().expect("eight bytes"));
        if RETIRED_KINDS.contains(&kind) || ([SST4, SLE4].contains(&kind) && data.get(at + 16..).is_some_and(retired_prefix)) {
            return true;
        }
        let Some(next) = usize::try_from(size).ok().and_then(|s| (at + 16).checked_add(s)).map(|e| e + (16 - (e - at - 16) % 16) % 16) else {
            return false;
        };
        at = next;
    }
    false
}

/// An `HLNS` payload: the token, 0x00, the lane's bytes.
#[allow(dead_code)]
pub(crate) fn named(token: &str, lane: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(token.len() + 1 + lane.len());
    out.extend_from_slice(token.as_bytes());
    out.push(0);
    out.extend_from_slice(lane);
    out
}

/// An `HLNS` payload read back: its token and its lane's bytes.
#[allow(dead_code)]
pub(crate) fn unnamed(payload: &[u8]) -> Result<(&str, &[u8]), Error> {
    let sep = payload.iter().position(|&b| b == 0).filter(|&i| i > 0).ok_or_else(|| not_aimer("malformed lane of the practice"))?;
    let token = std::str::from_utf8(&payload[..sep]).map_err(|_| not_aimer("malformed lane of the practice"))?;
    Ok((token, &payload[sep + 1..]))
}

/// base64 once (standard, padded), as MCP carries text.
pub(crate) fn to_text(container: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(container)
}

/// A blob's container, base64 once; one that would decode over `max` bytes is refused before it is decoded.
pub(crate) fn from_text(blob: &str, max: usize) -> Result<Vec<u8>, Error> {
    if blob.len() > max.div_ceil(3).saturating_mul(4) {
        return Err(err("HELD_WIRE_TOO_LARGE", format!("a held container over its ceiling ({max} bytes): nothing kept")));
    }
    base64::engine::general_purpose::STANDARD.decode(blob).map_err(|_| not_aimer("the blob is not base64"))
}

// ── the exchange: a held gesture's container, to the tool call and back ───────────────────────────────────────
// The held paths keep their public signatures (`send: FnOnce(Value) -> Result<Value, Error>`): the container rides
// beside the request on this thread, `Client::write` takes it as the argument `aimer`, and the tool's result leaves
// its resource blob here. Outside a held gesture nothing is taken and nothing is kept.

struct Exchange {
    out: Option<String>,
    back: Option<String>,
}

thread_local! {
    static EXCHANGE: RefCell<Option<Exchange>> = const { RefCell::new(None) };
}

/// Restores the exchange that was there before (none, but for a gesture inside a gesture), even on a panic.
struct Restore(Option<Option<Exchange>>);

impl Drop for Restore {
    fn drop(&mut self) {
        let before = self.0.take().unwrap_or(None);
        EXCHANGE.with(|e| *e.borrow_mut() = before);
    }
}

/// Runs `send` with `out` (a container, or nothing) ready for the next `blackboard.write`; its answer, and the
/// answer's container when one came back.
pub(crate) fn exchanged<T>(out: Option<Vec<u8>>, send: impl FnOnce() -> Result<T, Error>) -> Result<(T, Option<Vec<u8>>), Error> {
    let ours = Exchange { out: out.as_deref().map(to_text), back: None };
    let before = EXCHANGE.with(|e| e.borrow_mut().replace(ours));
    let restore = Restore(Some(before));
    let answer = send();
    let back = EXCHANGE.with(|e| e.borrow_mut().as_mut().and_then(|x| x.back.take()));
    drop(restore);
    let answer = answer?;
    Ok((answer, back.as_deref().map(|b| from_text(b, ANSWER.bytes)).transpose()?))
}

/// The container to send as `aimer`, taken once, inside a held gesture.
pub(crate) fn outgoing() -> Option<String> {
    EXCHANGE.with(|e| e.borrow_mut().as_mut().and_then(|x| x.out.take()))
}

/// A tool result's resource blob, kept for the held gesture that awaits it.
pub(crate) fn incoming(blob: String) {
    EXCHANGE.with(|e| {
        if let Some(x) = e.borrow_mut().as_mut() {
            x.back = Some(blob);
        }
    });
}

#[cfg(test)]
fn awaited() -> bool {
    EXCHANGE.with(|e| e.borrow().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const VECTORS: &str = include_str!("../tests/fixtures/held-wire-v1.json");

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
    }

    fn vectors() -> Value {
        serde_json::from_str(VECTORS).unwrap()
    }

    #[test]
    fn every_vector_reads_to_its_chunks_and_writes_back_to_its_bytes() {
        let v = vectors();
        assert_eq!(v["version"], "held-wire/1");
        let read_ = v["read"].as_object().unwrap();
        assert_eq!(read_.len(), 10);
        for (name, case) in read_ {
            let bytes = from_text(case["aimer"].as_str().unwrap(), usize::MAX).unwrap();
            let chunks: Vec<(Kind, Vec<u8>)> = case["chunks"].as_array().unwrap().iter()
                .map(|c| (c[0].as_str().unwrap().as_bytes().try_into().unwrap(), unhex(c[1].as_str().unwrap())))
                .collect();
            let got: Vec<(Kind, Vec<u8>)> = read(&bytes).unwrap().into_iter().map(|(k, p)| (k, p.to_vec())).collect();
            assert_eq!(got, chunks, "{name}: read");
            let borrowed: Vec<(Kind, &[u8])> = chunks.iter().map(|(k, p)| (*k, p.as_slice())).collect();
            assert_eq!(to_text(&write(&borrowed)), case["aimer"].as_str().unwrap(), "{name}: written byte for byte");
        }
    }

    #[test]
    fn every_refused_vector_is_held_not_aimer() {
        let v = vectors();
        let refused = v["refused"].as_object().unwrap();
        assert_eq!(refused.len(), 6);
        assert!(refused.contains_key("trailing_bytes"), "bytes after the last chunk");
        assert!(refused.contains_key("sblk_retired"), "SBLK: an unknown kind on the wire");
        for (name, blob) in refused {
            let bytes = from_text(blob.as_str().unwrap(), usize::MAX).unwrap();
            assert_eq!(read(&bytes).unwrap_err().code, "HELD_NOT_AIMER", "{name}");
        }
    }

    #[test]
    fn truncations_counts_and_back_references_are_refused() {
        let c = write(&[(HLAN, b"abc"), (HTAG, b"ff")]);
        for cut in [0, 3, 15, 16, 20, 31, 34] {
            assert_eq!(read(&c[..cut]).unwrap_err().code, "HELD_NOT_AIMER", "cut at {cut}");
        }
        let mut over = c.clone();
        over[8] = 200; // a count over the size
        assert_eq!(read(&over).unwrap_err().code, "HELD_NOT_AIMER");
        let mut link = c.clone();
        link[16 + 12] = 1; // a back-reference
        assert_eq!(read(&link).unwrap_err().code, "HELD_NOT_AIMER");
        let mut huge = c;
        huge[16 + 4..16 + 12].copy_from_slice(&u64::MAX.to_le_bytes()); // a size past any address
        assert_eq!(read(&huge).unwrap_err().code, "HELD_WIRE_TOO_LARGE", "over its ceiling, before any payload is read");
        huge[16 + 4..16 + 12].copy_from_slice(&64u64.to_le_bytes()); // under its ceiling, past the end
        assert_eq!(read(&huge).unwrap_err().code, "HELD_NOT_AIMER");
        assert_eq!(from_text("not base64!", usize::MAX).unwrap_err().code, "HELD_NOT_AIMER");
    }

    #[test]
    fn the_retired_school_format_is_seen_by_its_headers_alone() {
        let mut sblk = write(&[(HLAN, b"anything")]);
        sblk[16..20].copy_from_slice(b"SBLK"); // no writer writes it any more
        assert!(retired(&sblk));
        assert_eq!(read(&sblk).unwrap_err().code, "HELD_NOT_AIMER", "on the wire, an unknown kind");
        assert!(retired(&write(&[(SST4, b"DSB2rest")])));
        assert!(retired(&write(&[(SST4, b"DSS4state"), (SLE4, b"DSB2old")])));
        assert!(!retired(&write(&[(SST4, b"DSS4state"), (SLE4, b"DSL4lesson")])));
        assert!(retired(&write(&[(SST4, b"DSS3rest")])), "the retired state");
        assert!(retired(&write(&[(SST4, b"DSS4state"), (SLE4, b"DSL3old")])), "the retired lesson");
        for kind in RETIRED_KINDS {
            let mut old = write(&[(HLAN, b"x")]);
            old[16..20].copy_from_slice(&kind);
            assert!(retired(&old), "{}", String::from_utf8_lossy(&kind));
        }
        assert!(!retired(&write(&[(HLAN, b"DSB2 in a lane is a lane")])));
        assert!(!retired(b"{\"school\": \"RFNCMg==\"}"));
    }

    #[test]
    fn bytes_after_the_last_chunk_are_held_not_aimer() {
        let mut c = write(&[(HLAN, b"abc")]);
        assert!(read(&c).is_ok());
        c.extend([0u8; 16]);
        assert_eq!(read(&c).unwrap_err().code, "HELD_NOT_AIMER");
        let mut empty = write(&[]);
        empty.push(0);
        assert_eq!(read(&empty).unwrap_err().code, "HELD_NOT_AIMER");
    }

    #[test]
    fn the_size_and_the_count_are_bounded_before_any_header_is_walked() {
        let small = Bounds { chunks: 2, bytes: 64 };
        let three = write(&[(HLAN, b"a"), (SST4, b"b"), (SLE4, b"c")]);
        assert_eq!(read_within(&three, small).unwrap_err().code, "HELD_WIRE_TOO_LARGE", "80 bytes over 64");
        let mut lying = write(&[(HLAN, b"a")]);
        lying[8..12].copy_from_slice(&1_500_000u32.to_le_bytes()); // a count declared far over what is listed
        assert_eq!(read_within(&lying, small).unwrap_err().code, "HELD_WIRE_TOO_MANY_CHUNKS");
        assert_eq!(read_within(&three, Bounds { chunks: 2, bytes: 1 << 20 }).unwrap_err().code, "HELD_WIRE_TOO_MANY_CHUNKS");
        assert!(read_within(&three, ANSWER).is_ok());
        assert_eq!(from_text(&"A".repeat(4 * 30), 64).unwrap_err().code, "HELD_WIRE_TOO_LARGE", "refused before decoding");
        assert_eq!(school_at_rest(2).chunks, 3);
        assert_eq!(school_at_rest(2).bytes, 16 + 3 * (16 + 6 * 1024 * 1024));
        assert_eq!(ANSWER.bytes, 16 + (16 + 3_000_000) + 2 * (16 + 6 * 1024 * 1024));
        assert_eq!(TRAIL_AT_REST.bytes, 16 + (16 + 3_000_000) + (16 + 128));
        // each chunk under its own ceiling, whatever the total
        let tag = write(&[(HTAG, &[b'a'; 129])]);
        assert_eq!(read(&tag).unwrap_err().code, "HELD_WIRE_TOO_LARGE", "a tag over 128");
        assert!(read(&write(&[(HTAG, &[b'a'; 128])])).is_ok());
        assert_eq!(TRAIL_AT_REST.chunks, 2);
    }

    #[test]
    fn a_practice_lane_names_its_token() {
        let p = named("tok-a", b"AIMR");
        assert_eq!(unnamed(&p).unwrap(), ("tok-a", &b"AIMR"[..]));
        assert_eq!(unnamed(b"\0AIMR").unwrap_err().code, "HELD_NOT_AIMER");
        assert_eq!(unnamed(b"no-separator").unwrap_err().code, "HELD_NOT_AIMER");
    }

    #[test]
    fn the_exchange_holds_only_inside_a_gesture() {
        assert!(!awaited() && outgoing().is_none());
        incoming("QUlNUg==".into()); // outside a gesture: dropped
        let ((), back) = exchanged(Some(write(&[(HLAN, b"x")])), || {
            assert!(awaited());
            let out = outgoing().unwrap();
            assert_eq!(read(&from_text(&out, usize::MAX).unwrap()).unwrap(), vec![(HLAN, &b"x"[..])]);
            assert!(outgoing().is_none(), "taken once");
            incoming(to_text(&write(&[(SST4, b"y")])));
            Ok(())
        }).unwrap();
        assert_eq!(read(&back.unwrap()).unwrap(), vec![(SST4, &b"y"[..])]);
        assert!(!awaited(), "restored after the gesture");
        let refused = exchanged(None, || -> Result<(), Error> { Err(err("X", "y")) }).unwrap_err();
        assert_eq!(refused.code, "X");
        assert!(!awaited(), "restored after a refusal too");
    }
}
