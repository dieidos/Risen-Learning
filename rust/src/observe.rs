//! What a door reaches, in Rust: the calls of the functions *without* a probe, counted by LLVM's coverage counters.
//!
//! Rust has no hook on every call, as Python's `sys.monitoring` or V8's coverage give the two other languages. Its
//! counters exist only in a build instrumented for coverage, so observation is opt-in, for the trials:
//!
//! ```text
//! RUSTFLAGS="-C instrument-coverage" cargo test --features observe
//! ```
//!
//! At every probe's entry and exit the process's counters are read in memory (`__llvm_profile_write_buffer`, from
//! the profiler runtime the instrumented build links), and what ran in between is the innermost probe's. Only the
//! crates the Board names (`Board::observing`) are kept; a function is known by its path, demangled, without the
//! hashes that change from one build to another. The counters are the process's: on several threads at once, what one
//! thread ran may be counted for another's probe. Without the feature, or without the instrumented build, nothing is
//! observed and the Map says so.

use std::collections::BTreeMap;

fn name_block(data: &[u8], plain: usize, compressed: bool) -> Option<std::borrow::Cow<'_, [u8]>> {
    if !compressed {
        return Some(std::borrow::Cow::Borrowed(data));
    }
    #[cfg(feature = "observe")]
    {
        if plain > 64 * 1024 * 1024 {
            return None;
        }
        let bytes = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(data, plain).ok()?;
        (bytes.len() == plain).then_some(std::borrow::Cow::Owned(bytes))
    }
    #[cfg(not(feature = "observe"))]
    {
        let _ = plain;
        None
    }
}

/// One function's entry counter, by its name reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Count {
    pub name_ref: u64,
    pub count: u64,
}

/// What a raw profile says: each function's entry counter, and the names by their reference.
#[derive(Debug, Default)]
pub(crate) struct Profile {
    pub counts: Vec<Count>,
    pub names: BTreeMap<u64, String>,
}

fn word(buf: &[u8], at: usize) -> Option<u64> {
    buf.get(at..at + 8).map(|b| u64::from_le_bytes(b.try_into().expect("eight bytes")))
}

fn uleb(buf: &[u8], at: &mut usize) -> Option<u64> {
    let (mut value, mut shift) = (0u64, 0);
    loop {
        let byte = *buf.get(*at)?;
        *at += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
        shift += 7;
        if shift > 63 {
            return None;
        }
    }
}

/// Reads a raw profile of version 10 or 11 (the header grew three words in 11); anything else gives `None`, and the
/// Map then says that the calls were not observed.
pub(crate) fn parse(buf: &[u8], with_names: bool) -> Option<Profile> {
    const MAGIC: u64 = 0xff6c_7072_6f66_7281;
    if word(buf, 0)? != MAGIC {
        return None;
    }
    let version = word(buf, 8)? & 0xffff_ffff;
    // (header words, index of NamesSize, index of CountersDelta, size of a data record)
    let (header_words, names_at, delta_at, record) = match version {
        11 => (19, 12, 13, 72usize),
        10 => (16, 9, 10, 64usize),
        _ => return None,
    };
    let w = |i: usize| word(buf, i * 8);
    let binary_ids = w(2)? as usize;
    let num_data = w(3)? as usize;
    let pad_before = w(4)? as usize;
    let num_counters = w(5)? as usize;
    let pad_after = w(6)? as usize;
    let bitmap = w(7)? as usize;
    let pad_bitmap = w(8)? as usize;
    let names_size = w(names_at)? as usize;
    let counters_delta = w(delta_at)? as i64;

    let data_begin = header_words * 8 + binary_ids;
    let counters_begin = data_begin + num_data * record + pad_before;
    let names_begin = counters_begin + num_counters * 8 + pad_after + bitmap + pad_bitmap;
    let mut counts = Vec::with_capacity(num_data);
    for r in 0..num_data {
        let at = data_begin + r * record;
        let name_ref = word(buf, at)?;
        let counter_ptr = word(buf, at + 16)? as i64;
        // a counter is placed relative to its data record, as the runtime laid them out
        let offset = (r * record) as i64 + counter_ptr - counters_delta;
        let count = usize::try_from(offset).ok().and_then(|o| word(buf, counters_begin + o)).unwrap_or(0);
        counts.push(Count { name_ref, count });
    }
    let mut names = BTreeMap::new();
    if !with_names {
        return Some(Profile { counts, names }); // the names do not change from one read to the next
    }
    let mut at = names_begin;
    let section = buf.get(..names_begin.checked_add(names_size)?)?;
    while at < section.len() {
        let plain = usize::try_from(uleb(section, &mut at)?).ok()?;
        let packed = usize::try_from(uleb(section, &mut at)?).ok()?;
        let end = at.checked_add(if packed == 0 { plain } else { packed })?;
        let data = section.get(at..end)?;
        at = end;
        // LLVM may compress each name block independently. Never accept a partial name table.
        let chunk = name_block(data, plain, packed != 0)?;
        for name in chunk.split(|b| *b == 1) {
            if let Ok(text) = std::str::from_utf8(name) {
                names.insert(md5_low64(name), text.to_owned());
            }
        }
    }
    Some(Profile { counts, names })
}

// ---------------------------------------------------------------------------------------------------------------- MD5
// The name reference of a function is the low 64 bits of the MD5 of its name (LLVM's IndexedInstrProf::ComputeHash).

fn md5_low64(data: &[u8]) -> u64 {
    let digest = md5(data);
    u64::from_le_bytes(digest[..8].try_into().expect("eight bytes"))
}

fn md5(data: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10,
        15, 21,
    ];
    let k: [u32; 64] = std::array::from_fn(|i| ((i as f64 + 1.0).sin().abs() * 4_294_967_296.0) as u32);
    let mut message = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bits.to_le_bytes());
    let (mut a0, mut b0, mut c0, mut d0) = (0x6745_2301u32, 0xefcd_ab89u32, 0x98ba_dcfeu32, 0x1032_5476u32);
    for block in message.chunks(64) {
        let m: [u32; 16] = std::array::from_fn(|i| u32::from_le_bytes(block[i * 4..i * 4 + 4].try_into().expect("four")));
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(k[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = [0u8; 16];
    for (i, v) in [a0, b0, c0, d0].iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    out
}

// --------------------------------------------------------------------------------------------------------- demangling
// Rust's symbol names (« v0 »: `_R…`) carry hashes that change from one build to another: the crate's disambiguator,
// generic hashes. A key keeps only the path's identifiers: `_RNvNtCs…_4shop4bill5total` is `shop::bill::total`. A
// closure is `{closure}`; generic arguments and impl types are kept by their own paths where they are paths.

struct Demangler<'a> {
    s: &'a [u8],
    depth: usize,
}

impl Demangler<'_> {
    fn peek(&self, at: usize) -> Option<u8> {
        self.s.get(at).copied()
    }

    fn base62(&self, at: &mut usize) -> Option<u64> {
        if self.peek(*at)? == b'_' {
            *at += 1;
            return Some(0);
        }
        let mut value = 0u64;
        loop {
            let c = self.peek(*at)?;
            *at += 1;
            let digit = match c {
                b'0'..=b'9' => c - b'0',
                b'a'..=b'z' => c - b'a' + 10,
                b'A'..=b'Z' => c - b'A' + 36,
                b'_' => return value.checked_add(1),
                _ => return None,
            };
            value = value.checked_mul(62)?.checked_add(u64::from(digit))?;
        }
    }

    fn disambiguator(&self, at: &mut usize) -> Option<()> {
        if self.peek(*at) == Some(b's') {
            *at += 1;
            self.base62(at)?;
        }
        Some(())
    }

    fn ident(&self, at: &mut usize) -> Option<String> {
        self.disambiguator(at)?;
        let punycode = self.peek(*at) == Some(b'u');
        if punycode {
            *at += 1;
        }
        let mut len = 0usize;
        let start = *at;
        while let Some(c @ b'0'..=b'9') = self.peek(*at) {
            len = len.checked_mul(10)?.checked_add(usize::from(c - b'0'))?;
            *at += 1;
        }
        if *at == start {
            return None;
        }
        if self.peek(*at) == Some(b'_') {
            *at += 1;
        }
        let text = std::str::from_utf8(self.s.get(*at..*at + len)?).ok()?.to_owned();
        *at += len;
        Some(if punycode { format!("u{text}") } else { text })
    }

    fn backref<T>(&mut self, at: &mut usize, parse: impl FnOnce(&mut Self, &mut usize) -> Option<T>) -> Option<T> {
        *at += 1; // 'B'
        let target = self.base62(at)? as usize + 2; // positions count from after `_R`
        if target >= *at - 1 || self.depth > 64 {
            return None;
        }
        self.depth += 1;
        let mut there = target;
        let out = parse(self, &mut there);
        self.depth -= 1;
        out
    }

    fn path(&mut self, at: &mut usize) -> Option<Vec<String>> {
        match self.peek(*at)? {
            b'C' => {
                *at += 1;
                Some(vec![self.ident(at)?])
            }
            b'N' => {
                *at += 1;
                let namespace = self.peek(*at)?;
                *at += 1;
                let mut segments = self.path(at)?;
                let name = self.ident(at)?;
                segments.push(match namespace {
                    b'C' => "{closure}".to_owned(),
                    b'S' => "{shim}".to_owned(),
                    _ if name.is_empty() => format!("{{{}}}", namespace as char),
                    _ => name,
                });
                Some(segments)
            }
            b'M' => {
                *at += 1;
                self.disambiguator(at)?;
                let _impl_path = self.path(at)?;
                self.type_path(at)
            }
            b'X' => {
                *at += 1;
                self.disambiguator(at)?;
                let _impl_path = self.path(at)?;
                let mut segments = self.type_path(at)?;
                let _trait = self.path(at)?;
                segments.push("{impl}".to_owned());
                Some(segments)
            }
            b'Y' => {
                *at += 1;
                let segments = self.type_path(at)?;
                let _trait = self.path(at)?;
                Some(segments)
            }
            b'I' => {
                *at += 1;
                let segments = self.path(at)?;
                while self.peek(*at)? != b'E' {
                    self.generic_arg(at)?;
                }
                *at += 1;
                Some(segments)
            }
            b'B' => self.backref(at, |d, there| d.path(there)),
            _ => None,
        }
    }

    /// A type where a path is wanted (an impl's self type): its path when it is one, its kind otherwise.
    fn type_path(&mut self, at: &mut usize) -> Option<Vec<String>> {
        match self.peek(*at)? {
            b'C' | b'N' | b'M' | b'X' | b'Y' | b'I' => self.path(at),
            b'B' => self.backref(at, |d, there| d.type_path(there)),
            _ => {
                self.ty(at)?;
                Some(vec!["{type}".to_owned()])
            }
        }
    }

    fn generic_arg(&mut self, at: &mut usize) -> Option<()> {
        match self.peek(*at)? {
            b'L' => {
                *at += 1;
                self.base62(at).map(|_| ())
            }
            b'K' => {
                *at += 1;
                self.konst(at)
            }
            _ => self.ty(at),
        }
    }

    fn konst(&mut self, at: &mut usize) -> Option<()> {
        match self.peek(*at)? {
            b'p' => {
                *at += 1;
                Some(())
            }
            b'B' => self.backref(at, |d, there| d.konst(there)),
            _ => {
                self.ty(at)?;
                if self.peek(*at) == Some(b'n') {
                    *at += 1;
                }
                while self.peek(*at)?.is_ascii_hexdigit() {
                    *at += 1;
                }
                (self.peek(*at)? == b'_').then(|| *at += 1)
            }
        }
    }

    fn ty(&mut self, at: &mut usize) -> Option<()> {
        let c = self.peek(*at)?;
        match c {
            b'a'..=b'z' if c != b'p' || true => {
                *at += 1;
                Some(())
            }
            b'A' => {
                *at += 1;
                self.ty(at)?;
                self.konst(at)
            }
            b'S' => {
                *at += 1;
                self.ty(at)
            }
            b'T' => {
                *at += 1;
                while self.peek(*at)? != b'E' {
                    self.ty(at)?;
                }
                *at += 1;
                Some(())
            }
            b'R' | b'Q' => {
                *at += 1;
                if self.peek(*at) == Some(b'L') {
                    *at += 1;
                    self.base62(at)?;
                }
                self.ty(at)
            }
            b'P' | b'O' => {
                *at += 1;
                self.ty(at)
            }
            b'B' => self.backref(at, |d, there| d.ty(there)),
            b'C' | b'N' | b'M' | b'X' | b'Y' | b'I' => self.path(at).map(|_| ()),
            _ => None, // fn pointers, dyn bounds: the key then falls back to the name without its hashes
        }
    }
}

/// The key of a Rust function from its symbol name: its path, demangled, without hashes. A name that is not a v0
/// symbol, or that this reader cannot follow, keeps its text with the crates' disambiguators taken out.
pub(crate) fn key_of(symbol: &str) -> String {
    let path = symbol.strip_prefix("_R").and_then(|rest| {
        let mut d = Demangler { s: symbol.as_bytes(), depth: 0 };
        let mut at = symbol.len() - rest.len();
        d.path(&mut at)
    });
    match path {
        Some(segments) => segments.join("::"),
        None => {
            let mut out = String::with_capacity(symbol.len());
            let mut rest = symbol;
            while let Some(i) = rest.find("Cs") {
                out.push_str(&rest[..i + 1]);
                let after = &rest[i + 2..];
                match after.find('_') {
                    Some(j) if after[..j].bytes().all(|b| b.is_ascii_alphanumeric()) => rest = &after[j + 1..],
                    _ => rest = &rest[i + 1..],
                }
            }
            out.push_str(rest);
            out
        }
    }
}

// ------------------------------------------------------------------------------------------------------ the observer

#[cfg(feature = "observe")]
mod runtime {
    extern "C" {
        fn __llvm_profile_get_size_for_buffer() -> u64;
        fn __llvm_profile_write_buffer(buf: *mut std::os::raw::c_char) -> std::os::raw::c_int;
    }

    /// The process's raw profile, now. Linked only in a build instrumented for coverage.
    pub(crate) fn snapshot() -> Option<Vec<u8>> {
        // SAFETY: the profiler runtime's documented in-memory writer: it fills exactly the size it announces.
        unsafe {
            let size = usize::try_from(__llvm_profile_get_size_for_buffer()).ok()?;
            let mut buf = vec![0u8; size];
            (__llvm_profile_write_buffer(buf.as_mut_ptr().cast()) == 0).then_some(buf)
        }
    }
}

#[cfg(not(feature = "observe"))]
mod runtime {
    pub(crate) fn snapshot() -> Option<Vec<u8>> {
        None
    }
}

/// The process-wide reader: the last counts read, by name reference, and the keys of the names.
#[derive(Default)]
pub(crate) struct Reader {
    last: BTreeMap<u64, u64>,
    keys: BTreeMap<u64, String>,
}

impl Reader {
    /// The functions that ran since the last read, by key; none when nothing can be read.
    pub(crate) fn ran(&mut self) -> Option<Vec<String>> {
        let profile = parse(&runtime::snapshot()?, self.keys.is_empty())?;
        for (name_ref, name) in &profile.names {
            self.keys.entry(*name_ref).or_insert_with(|| key_of(name));
        }
        let mut out = Vec::new();
        for c in profile.counts {
            let before = self.last.insert(c.name_ref, c.count).unwrap_or(0);
            if c.count > before {
                if let Some(key) = self.keys.get(&c.name_ref) {
                    out.push(key.clone());
                }
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "observe")]
    #[test]
    fn both_llvm_name_encodings_resolve_to_the_same_functions() {
        let names = b"one\x01two";
        let packed = miniz_oxide::deflate::compress_to_vec_zlib(names, 6);
        let profile = |compressed: bool| {
            let bytes = if compressed { &packed[..] } else { &names[..] };
            let mut header = [0u64; 19];
            header[0] = 0xff6c_7072_6f66_7281;
            header[1] = 11;
            header[12] = (2 + bytes.len()) as u64;
            let mut raw: Vec<u8> = header.into_iter().flat_map(u64::to_le_bytes).collect();
            raw.extend([names.len() as u8, if compressed { bytes.len() as u8 } else { 0 }]);
            raw.extend(bytes);
            raw
        };
        let raw = profile(true);
        let table = parse(&raw, true).unwrap().names;
        assert_eq!(table, parse(&profile(false), true).unwrap().names);
        assert_eq!(table[&md5_low64(b"two")], "two");
        assert!(parse(&raw[..raw.len()-1], true).is_none());
        assert!(name_block(&packed, names.len() - 1, true).is_none());
        assert!(name_block(&packed, names.len() + 1, true).is_none());
        assert!(name_block(&packed, usize::MAX, true).is_none());
        assert!(name_block(b"bad", names.len(), true).is_none());
    }

    #[test]
    fn md5_is_md5() {
        let hex = |d: [u8; 16]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(hex(md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(md5(b"The quick brown fox jumps over the lazy dog")), "9e107d9d372bb6826bd81d3542a419d6");
    }

    #[test]
    fn keys_drop_the_hashes() {
        assert_eq!(key_of("_RNvNtCsih0c9PEU0zn_6covexp4shop5total"), "covexp::shop::total");
        assert_eq!(key_of("_RNvCsih0c9PEU0zn_6covexp4main"), "covexp::main");
        assert_eq!(key_of("_RNCNvCsih0c9PEU0zn_6covexp4main0B3_"), "covexp::main::{closure}");
        assert_eq!(key_of("_RNvNtCs1234_6covexp4shop5total"), key_of("_RNvNtCsih0c9PEU0zn_6covexp4shop5total"));
    }
}
