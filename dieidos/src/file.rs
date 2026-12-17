//! The Dieidos file: its text, held in a `.aimer`.
//!
//! The container is the engine's (its open `.aimer` format): one plain `LABL` chunk of three labels — the mark
//! `dieidos-text:1`, `sha256:<digest of the text>`, the text in UTF-8 with LF line ends. No key, no act, no row: it is
//! not a file of the store, where the keeper alone writes. The digest tells an accident, not a forgery.
//!
//! [`write`] is deterministic, and [`read`] accepts nothing but what it writes: one byte of difference is refused.

use crate::rules::Refused;

/// The extension of a Dieidos file. Any other is refused: `FILE_EXTENSION_REFUSED`.
pub const EXTENSION: &str = "aimer";
const MARK: &str = "dieidos-text:1";
/// Where the text's length lies: after the two headers (32), the count (16), the mark and the digest with their lengths.
const TEXT_AT: usize = 48 + 4 + MARK.len() + 4 + "sha256:".len() + 64;

/// The text → the bytes of its file.
pub fn write(text: &str) -> Vec<u8> {
    let text = text.replace("\r\n", "\n");
    let digest = format!("sha256:{}", crate::undoable::sha256_hex(text.as_bytes()));
    let mut payload = vec![3, 0, 0, 0];
    payload.resize(16, 0);
    for label in [MARK, &digest, &text] {
        payload.extend_from_slice(&(label.len() as u32).to_le_bytes());
        payload.extend_from_slice(label.as_bytes());
    }
    let mut out = Vec::with_capacity(48 + payload.len());
    out.extend_from_slice(b"AIMR\x03\0\0\0\x01\0\0\0\0\0\0\0LABL");
    out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&payload);
    out.resize(out.len().next_multiple_of(16), 0);
    out
}

/// The bytes of a file → its text, or `FILE_REFUSED`: not a Dieidos text, or altered.
pub fn read(bytes: &[u8]) -> Result<String, Refused> {
    let refused = |why: &str| Refused::new("FILE_REFUSED", 0, 0, why);
    if !bytes.starts_with(b"AIMR") || bytes.get(52..52 + MARK.len()) != Some(MARK.as_bytes()) {
        return Err(refused("not a Dieidos text in a .aimer"));
    }
    let altered = || refused("altered: the digest or the container differs");
    let len = bytes.get(TEXT_AT..TEXT_AT + 4).ok_or_else(altered)?;
    let len = u32::from_le_bytes([len[0], len[1], len[2], len[3]]) as usize;
    let text = bytes.get(TEXT_AT + 4..).and_then(|rest| rest.get(..len)).ok_or_else(altered)?;
    let text = std::str::from_utf8(text).map_err(|_| altered())?;
    if write(text) != bytes {
        return Err(altered());
    }
    Ok(text.to_string())
}

/// A Dieidos file on the disk → its text; another extension is refused by its name.
pub fn read_path(path: impl AsRef<std::path::Path>) -> Result<String, Refused> {
    let path = path.as_ref();
    if path.extension().is_none_or(|e| e != EXTENSION) {
        return Err(Refused::new("FILE_EXTENSION_REFUSED", 0, 0, path.display().to_string()));
    }
    let bytes = std::fs::read(path).map_err(|e| Refused::new("FILE_UNREADABLE", 0, 0, format!("{}: {e}", path.display())))?;
    read(&bytes).map_err(|r| Refused { message: format!("{}: {}", path.display(), r.message), ..r })
}
