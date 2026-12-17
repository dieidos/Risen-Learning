//! A person's held lane at rest, on their own machine (zero retention): the engine's bytes and its seal, kept
//! encrypted by the SDK under a key from the secure store. AES-256-GCM; the lane's local place is the associated
//! data, so a file moved to another place does not open. The nonce is drawn by the calling language (12 bytes), which
//! keeps this crate free of any source of randomness. Layout: `0x01 ‖ nonce (12) ‖ ciphertext and tag`.
//!
//! One sub-key per use of the at-rest key (review of): HKDF-SHA256 with `rl-rest-v1/seal` for the sealing and
//! `rl-rest-v1/name` for the file's name ([`lane_name`]), so that the three SDKs name and seal a path with this one code.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::Refused;

const VERSION: u8 = 1;
const DOMAIN: &[u8] = b"rl-rest-v1\0";

fn subkey(key: &[u8], info: &str) -> Result<[u8; 32], Refused> {
    if key.len() != 32 {
        return Err(Refused::RestKeyMalformed);
    }
    let mut out = [0u8; 32];
    Hkdf::<Sha256>::new(None, key).expand(info.as_bytes(), &mut out).map_err(|_| Refused::RestKeyMalformed)?;
    Ok(out)
}

fn cipher(key: &[u8]) -> Result<Aes256Gcm, Refused> {
    <Aes256Gcm as KeyInit>::new_from_slice(&subkey(key, "rl-rest-v1/seal")?).map_err(|_| Refused::RestKeyMalformed)
}

/// A held path's file name (32 hex): an HMAC, under the name's sub-key, of the door, the session, the path's token and
/// its Idea — it names no one, and the same path always finds the same file.
pub fn lane_name(key: &[u8], url: &str, session: &str, token: &str, idea: &str) -> Result<String, Refused> {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(&subkey(key, "rl-rest-v1/name")?).map_err(|_| Refused::RestKeyMalformed)?;
    mac.update(format!("rl-lane-place-v1\0{url}\0{session}\0{token}\0{idea}").as_bytes());
    Ok(mac.finalize().into_bytes()[..16].iter().map(|b| format!("{b:02x}")).collect())
}

fn aad(place: &str) -> Vec<u8> {
    [DOMAIN, place.as_bytes()].concat()
}

/// Seal `plain` for `place` under `key` (32 bytes) with `nonce` (12 bytes, drawn fresh for each sealing).
pub fn seal_at_rest(key: &[u8], nonce: &[u8], place: &str, plain: &[u8]) -> Result<Vec<u8>, Refused> {
    if nonce.len() != 12 {
        return Err(Refused::RestKeyMalformed);
    }
    let sealed = cipher(key)?
        .encrypt(Nonce::from_slice(nonce), Payload { msg: plain, aad: &aad(place) })
        .map_err(|_| Refused::RestUnopened)?;
    Ok([&[VERSION][..], nonce, &sealed].concat())
}

/// Open what [`seal_at_rest`] sealed for `place`: refused (`REST_UNOPENED`) for another key, another place, a
/// changed byte or another layout.
pub fn open_at_rest(key: &[u8], place: &str, sealed: &[u8]) -> Result<Vec<u8>, Refused> {
    if sealed.len() < 1 + 12 + 16 || sealed[0] != VERSION {
        return Err(Refused::RestUnopened);
    }
    cipher(key)?
        .decrypt(Nonce::from_slice(&sealed[1..13]), Payload { msg: &sealed[13..], aad: &aad(place) })
        .map_err(|_| Refused::RestUnopened)
}

#[cfg(test)]
mod tests {
    use super::*;

    const K: [u8; 32] = [7; 32];
    const N: [u8; 12] = [3; 12];

    #[test]
    fn a_lane_opens_where_it_was_sealed_and_nowhere_else() {
        let sealed = seal_at_rest(&K, &N, "lanes/abc", b"{\"aimer\":\"QUE=\",\"tag\":\"t\"}").unwrap();
        assert_eq!(sealed[0], 1);
        assert_eq!(open_at_rest(&K, "lanes/abc", &sealed).unwrap(), b"{\"aimer\":\"QUE=\",\"tag\":\"t\"}");
        assert_eq!(open_at_rest(&K, "lanes/other", &sealed), Err(Refused::RestUnopened), "moved: refused");
        assert_eq!(open_at_rest(&[8; 32], "lanes/abc", &sealed), Err(Refused::RestUnopened), "another key");
        let mut changed = sealed.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert_eq!(open_at_rest(&K, "lanes/abc", &changed), Err(Refused::RestUnopened), "a changed byte");
        assert_eq!(open_at_rest(&K, "lanes/abc", &sealed[..20]), Err(Refused::RestUnopened), "cut short");
    }

    #[test]
    fn the_name_and_the_seal_use_two_sub_keys() {
        let name = lane_name(&K, "u", "s", "alice", "i").unwrap();
        assert_eq!(name.len(), 32);
        assert_ne!(name, lane_name(&K, "u", "s", "bob", "i").unwrap(), "another path, another name");
        assert_ne!(name, lane_name(&[8; 32], "u", "s", "alice", "i").unwrap(), "another key, another name");
        // neither sub-key is the key itself: sealing with the raw key does not open
        let raw = <Aes256Gcm as KeyInit>::new_from_slice(&K).unwrap().encrypt(Nonce::from_slice(&N), Payload { msg: b"x", aad: &aad("p") }).unwrap();
        assert_eq!(open_at_rest(&K, "p", &[&[1u8][..], &N, &raw].concat()), Err(Refused::RestUnopened));
        assert_eq!(lane_name(&K[..31], "u", "s", "a", "i"), Err(Refused::RestKeyMalformed));
    }

    #[test]
    fn a_key_or_nonce_of_the_wrong_size_is_refused() {
        assert_eq!(seal_at_rest(&K[..31], &N, "p", b"x"), Err(Refused::RestKeyMalformed));
        assert_eq!(seal_at_rest(&K, &N[..11], "p", b"x"), Err(Refused::RestKeyMalformed));
        assert_eq!(open_at_rest(&K[..16], "p", &seal_at_rest(&K, &N, "p", b"x").unwrap()), Err(Refused::RestKeyMalformed));
    }
}

/// The contract of a school's signed lessons.
const LESSON_CONTRACT: &str = "school/4-lessons-signed";
const LESSON_SIGNED_DOMAIN: &[u8] = b"v4-school-lesson";
/// `"DSL4"` ‖ kid ‖ rank (8) ‖ binding (32) ‖ the clear's length (4).
const LESSON_HEADER: usize = 4 + 1 + 8 + 32 + 4;
const SIGNATURE: usize = 64;
const RETIRED_LESSONS: [&[u8; 4]; 2] = [b"DSL3", b"DSB2"];

/// The public keys the SDK pins for a school's lessons, by kid (-): the one list the public paths pass
/// to [`verified_lesson`]. Empty until the service's signing key is laid and its public key compared by two paths;
/// empty, it fails closed (`SCHOOL_KEY_UNKNOWN`) and the publication refuses it. Nothing adds or replaces a key here:
/// no environment variable, file, setting, argument, door's answer nor Cargo feature.
#[doc(hidden)]
pub const SCHOOL_LESSON_KEYS: &[(u8, [u8; 32])] = &[(
    1,
    [
        0x2c, 0x75, 0x16, 0x13, 0xc3, 0x94, 0xa2, 0x2f, 0x8e, 0xc2, 0x2c, 0xac, 0x4d, 0x6e, 0x0c, 0xb8,
        0xa2, 0xd2, 0x09, 0x73, 0x53, 0x24, 0x2e, 0x0b, 0x12, 0x6b, 0x6e, 0x96, 0xf2, 0x76, 0x81, 0x31,
    ],
)];

/// The first byte after a lesson's 13 bytes of prefix, kid and rank: its binding, 32 bytes, read from a lesson already
/// verified and kept (the reference the next lessons of the school must carry, Q P4; no field stored beside it).
#[doc(hidden)]
pub fn lesson_binding(lesson: &[u8]) -> Option<[u8; 32]> {
    lesson.get(13..45).and_then(|b| b.try_into().ok())
}

/// A school's signed lesson, checked before it is kept: its shape, its rank (the counter of the state that came with
/// it), and its Ed25519 signature, strict, under the public key (32 bytes) the SDK pins for its kid (`keys`). Its
/// binding (32 bytes) is given back, for the caller to compare with the lessons already kept. A former format is
/// refused by its name before anything else; an unknown kid by its own; any other failure is one refusal.
#[doc(hidden)]
pub fn verified_lesson(lesson: &[u8], rank: u64, keys: &[(u8, [u8; 32])]) -> Result<[u8; 32], Refused> {
    use ed25519_dalek::{Signature, VerifyingKey};
    if lesson.len() >= 4 && RETIRED_LESSONS.iter().any(|p| lesson.starts_with(*p)) {
        return Err(Refused::SchoolFormatRetired);
    }
    if lesson.len() < LESSON_HEADER + SIGNATURE || !lesson.starts_with(b"DSL4") {
        return Err(Refused::SchoolBlockRefused);
    }
    let kid = lesson[4];
    let key = keys.iter().find(|(k, _)| *k == kid).map(|(_, key)| key).ok_or(Refused::SchoolKeyUnknown)?;
    let at = |from: usize, to: usize| lesson[from..to].to_vec();
    let clear = u32::from_be_bytes(at(45, 49).try_into().map_err(|_| Refused::SchoolBlockRefused)?) as usize;
    let declared = u64::from_be_bytes(at(5, 13).try_into().map_err(|_| Refused::SchoolBlockRefused)?);
    if LESSON_HEADER.checked_add(clear).and_then(|n| n.checked_add(SIGNATURE)) != Some(lesson.len()) || declared != rank {
        return Err(Refused::SchoolBlockRefused);
    }
    let (body, signature) = lesson.split_at(lesson.len() - SIGNATURE);
    let mut signed = LESSON_SIGNED_DOMAIN.to_vec();
    signed.extend_from_slice(&(LESSON_CONTRACT.len() as u32).to_be_bytes());
    signed.extend_from_slice(LESSON_CONTRACT.as_bytes());
    signed.extend_from_slice(body);
    let signature = Signature::from_slice(signature).map_err(|_| Refused::SchoolBlockRefused)?;
    VerifyingKey::from_bytes(key)
        .and_then(|k| k.verify_strict(&signed, &signature))
        .map_err(|_| Refused::SchoolBlockRefused)?;
    let mut binding = [0u8; 32];
    binding.copy_from_slice(&lesson[13..45]);
    Ok(binding)
}

