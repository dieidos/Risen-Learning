//! The salted fingerprint of a value.
//!
//! `HMAC-SHA-256(key = salt, message = "rl-probe-v1" ‖ 0x00 ‖ canonical bytes)`, cut to its first 16 bytes, in hex.
//!
//! The salt belongs to a repository and is committed with it: a whole team gets the same fingerprints, hence the same
//! Map. Whoever holds the repository already holds the values; the salt protects what leaves it, where a value of low
//! entropy (a boolean, a small number) would otherwise be found by dictionary. In a public repository the salt is
//! public: say so, do not rely on it there.

use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::tree::{Refused, Tree};

const DOMAIN: &[u8] = b"rl-probe-v1\0";

/// A repository's salt: at least 16 bytes.
#[derive(Clone)]
pub struct Salt(Vec<u8>);

impl Salt {
    pub fn from_hex(hex: &str) -> Result<Salt, Refused> {
        if hex.len() < 32 || !hex.len().is_multiple_of(2) || !hex.is_ascii() {
            return Err(Refused::SaltMalformed);
        }
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
            .collect::<Option<Vec<u8>>>()
            .map(Salt)
            .ok_or(Refused::SaltMalformed)
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &self.0
    }
}

/// The fingerprint of a value under a salt: 32 hex digits.
pub fn fingerprint(salt: &Salt, tree: &Tree) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(&salt.0).expect("HMAC takes a key of any length");
    mac.update(DOMAIN);
    mac.update(&tree.canonical());
    mac.finalize().into_bytes()[..16].iter().map(|b| format!("{b:02x}")).collect()
}
