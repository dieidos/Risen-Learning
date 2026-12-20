//! A person's own paths, held on their machine (zero retention): nothing of them stays at the relay or the engine.
//!
//! Personal paths (`Client::context("personal")`) are sealed by the engine on bytes the client hands it (`"held": true`)
//! and come back as new bytes with the engine's seal (`tag`). They are kept here, one file per path, under
//! `~/.risen-learning/lanes/` (`RISEN_LEARNING_LANES`), exactly as the Python and TypeScript SDKs keep them — same
//! secure store entry, same file names, same layout (`held-wire/1`, `held-wire-v1.json`).
//!
//! - The file holds a `held-wire/1` container (`HLAN` + `HTAG`, the bytes and their seal in ASCII hex; for a school
//!   `[SST4, SLE4 rank 1, …, SLE4 rank n]`); a file kept before it (JSON) is refused `HELD_NOT_AIMER`, a school in a
//!   retired format (`SBLK`, `DSB2`; `SST3`, `SLE3`, `DSS3`, `DSL3`) `SCHOOL_FORMAT_RETIRED`, each with its remedy.
//!   On the wire the bytes go in ONE container, the tool's argument `aimer`, and come back in the result's resource
//!   item; the request's JSON carries no byte field, the seals (`tag`) stay in it.
//! - Encrypted at rest (AES-256-GCM, `risen-learning-core`), the file's place as associated data (`REST_UNOPENED`
//!   elsewhere).
//! - The key lives in the secure store, drawn once — with the `secure-store` feature (the `keyring` crate; on Linux it
//!   needs libdbus). Without it, or without a secure store, every personal gesture is refused `SECURE_STORE_UNAVAILABLE`, never
//!   a fallback to a file. It is drawn under the held paths' lock, once per process; two processes
//!   whose `RISEN_LEARNING_LANES` differ but which share one secure store must have drawn it before they start together.
//! - The file's name is an HMAC, under that key, of the door, the session, the path's token and its Idea.
//! - Written whole or not at all: new bytes and seal replace the file in one rename, only over the file read before
//!   (`ACTS_MOVED`); a seal without its `tag` is never written (`HELD_SEAL_UNTAGGED`).
//! - At most once holds by itself (the engine keeps nothing): `expect_acts` is not sent. One machine, its own paths.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{json, Value};

use crate::{err, held_wire, Error};

pub const SERVICE: &str = "risen-learning";
pub const ACCOUNT: &str = "held-lanes-v1";
/// The lock the at-rest secret is drawn under, beside the held paths' files (their names are hex: it names none of them).
const KEY_LOCK: &str = "at-rest-key";

/// The SDK's folder on this computer, made when missing: the person's alone. On Windows, the profile's own rights.
pub(crate) fn own_folder(dir: &std::path::Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}
/// A lane with a Verb keeps its names (`seal` … `erratum`); a trail speaks the four gestures.
const HELD: [&str; 8] = ["seal", "read", "confront", "transmit", "erratum", "write", "deliberate", "decide"];

/// Does this gesture write an act, whose answer's bytes and seal are kept? A lane's `seal` or `erratum`; a trail's
/// `write`, or `decide` with an erratum (a sealed act, kept as a write is).
fn sealed(kind: &str, fields: &Value) -> bool {
    matches!(kind, "seal" | "erratum" | "write") || (kind == "decide" && fields.get("erratum").is_some())
}

/// Where the at-rest secret is kept. `Send + Sync`, so that a `Client` stays `Send` (shared behind a `Mutex`, as a team's
/// door needs it).
pub trait Keychain: Send + Sync {
    fn get(&self) -> Result<Option<String>, String>;
    fn set(&self, value: &str) -> Result<(), String>;
}

/// The secure store (feature `secure-store`); named on Windows as Python's `keyring` names it (target = the service).
pub struct SystemKeychain;

impl Keychain for SystemKeychain {
    #[cfg(feature = "secure-store")]
    fn get(&self) -> Result<Option<String>, String> {
        // on Windows the target's credential is read only if it is `held-lanes-v1`'s
        crate::kept_sign_in::read_owned(&system_entry()?, ACCOUNT, PRESENT_UNREAD)
    }
    #[cfg(feature = "secure-store")]
    fn set(&self, value: &str) -> Result<(), String> {
        if !key_form(value) {
            return Err(NEVER_WRITTEN.into());
        }
        crate::kept_sign_in::write_owned(&system_entry()?, ACCOUNT, value, PRESENT_UNREAD)
    }
    #[cfg(not(feature = "secure-store"))]
    fn get(&self) -> Result<Option<String>, String> {
        Err("this build has no secure store: build risen-learning with the `secure-store` feature".into())
    }
    #[cfg(not(feature = "secure-store"))]
    fn set(&self, _value: &str) -> Result<(), String> {
        Err("this build has no secure store".into())
    }
}

#[cfg(feature = "secure-store")]
fn system_entry() -> Result<keyring::Entry, String> {
    let entry = if cfg!(windows) { keyring::Entry::new_with_target(SERVICE, SERVICE, ACCOUNT) } else { keyring::Entry::new(SERVICE, ACCOUNT) };
    entry.map_err(|e| e.to_string())
}

/// What an at-rest secret is: 64 hex, as it was drawn. Anything else in its entry is present but unread (D2).
fn key_form(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Said when an entry holds no key of its form: nothing is drawn over it.
const PRESENT_UNREAD: &str = "an at-rest secret is present but unread: none drawn over it";
/// Said when a value that is not a drawn key would be written (D2).
const NEVER_WRITTEN: &str = "only a drawn at-rest secret (64 hex) is ever written: an empty or other value is never kept";

/// The held paths of this machine.
pub struct HeldLanes {
    pub(crate) disabled: bool,
    keychain: Box<dyn Keychain>,
    root: Option<PathBuf>,
    /// the key, once read under the lock, kept in memory — the secure store is read once.
    drawn: std::sync::Mutex<Option<String>>,
}

/// one draw at a time in this process, whatever `HeldLanes` asks.
static KEY_DRAW: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl Default for HeldLanes {
    fn default() -> Self {
        HeldLanes { disabled: false, keychain: Box::new(SystemKeychain), root: None, drawn: std::sync::Mutex::new(None) }
    }
}

/// Windows refuses a rename as access denied while another process (an indexer, an antivirus) still holds the target
/// open, for a few milliseconds: tried again within this bound, then refused as it came.
/// Many agents may want the same file at once.
const REPLACE_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
pub(crate) fn replace_file(tmp: &std::path::Path, file: &std::path::Path) -> std::io::Result<()> {
    patiently(|| fs::rename(tmp, file))
}

/// A file another process is replacing refuses to be read too.
pub(crate) fn patiently<T>(action: impl Fn() -> std::io::Result<T>) -> std::io::Result<T> {
    let until = std::time::Instant::now() + REPLACE_WAIT;
    loop {
        match action() {
            Err(e) if cfg!(windows) && e.kind() == std::io::ErrorKind::PermissionDenied && std::time::Instant::now() < until => {
                // never all at the same instant again
                let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
                std::thread::sleep(std::time::Duration::from_millis(u64::from((nanos / 100) ^ std::process::id()) % 39 + 2));
            }
            other => return other,
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).filter_map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()).collect()
}

/// What a held file keeps (`held-wire/1`, § 6): a trail's or lane's bytes and seal (`HLAN` + `HTAG`), or a school's
/// sealed state and its signed lessons in rank order (`SST4`, then `SLE4` 1 to n).
#[derive(Default)]
struct Kept {
    lane: Option<Vec<u8>>,
    tag: Option<String>,
    school: Option<Vec<u8>>,
    lessons: Vec<Vec<u8>>,
}

/// A file kept before `held-wire/1` (its JSON), or any other file that is no container: refused, with its remedy.
fn kept_before(why: &str) -> Error {
    err("HELD_NOT_AIMER", format!("this held file is no held-wire/1 container ({why}): erase the path (`erase`, \
        `forget`) and seal it again; nothing was sent"))
}

/// A school in a retired format (`school-state/1`: `SBLK`, `DSB2`; `school/3-zstd3`: `SST3`, `SLE3`, `DSS3`, `DSL3`):
/// refused by its own name, before anything is read.
fn retired() -> Error {
    err("SCHOOL_FORMAT_RETIRED", "this school is kept in a retired format: erase the trail (`forget`) and declare the \
        school again; nothing was sent")
}

impl Kept {
    /// The container at rest: `HLAN` and `HTAG` (a trail, a lane), or `SST4` then each `SLE4` (a school).
    fn to_container(&self) -> Vec<u8> {
        let mut chunks: Vec<(held_wire::Kind, &[u8])> = Vec::with_capacity(3 + self.lessons.len());
        if let Some(l) = &self.lane {
            chunks.push((held_wire::HLAN, l));
        }
        if let Some(s) = &self.school {
            chunks.push((held_wire::SST4, s));
        }
        chunks.extend(self.lessons.iter().map(|l| (held_wire::SLE4, l.as_slice())));
        if let Some(t) = &self.tag {
            chunks.push((held_wire::HTAG, t.as_bytes()));
        }
        held_wire::write(&chunks)
    }

    fn from_container(plain: &[u8]) -> Result<Kept, Error> {
        if plain.first() == Some(&b'{') {
            return Err(kept_before("a JSON file, kept before held-wire/1"));
        }
        if held_wire::retired(plain) {
            return Err(retired());
        }
        // bounded before any header is walked: a school by its counter, a trail by HLAN + HTAG
        let bounds = match held_wire::first(plain) {
            Some((held_wire::SST4, state)) if state.len() >= 13 && state.starts_with(STATE_PREFIX) =>
                held_wire::school_at_rest(u64::from_be_bytes(state[5..13].try_into().expect("eight bytes"))),
            Some((held_wire::SST4, _)) => held_wire::school_at_rest(0),
            _ => held_wire::TRAIL_AT_REST,
        };
        let chunks = held_wire::read_within(plain, bounds).map_err(|e| if e.code == "HELD_NOT_AIMER" { kept_before(&e.message) } else { e })?;
        let mut kept = Kept::default();
        for (kind, payload) in chunks {
            match kind {
                held_wire::HLAN => kept.lane = Some(payload.to_vec()),
                held_wire::SST4 => kept.school = Some(payload.to_vec()),
                held_wire::SLE4 => kept.lessons.push(lesson(payload)?.to_vec()),
                held_wire::HTAG => {
                    let tag = std::str::from_utf8(payload).ok().filter(|t| t.bytes().all(|b| b.is_ascii_hexdigit()))
                        .ok_or_else(|| kept_before("a tag that is not ASCII hex"))?;
                    kept.tag = Some(tag.to_string());
                }
                _ => return Err(kept_before("a chunk that is never kept at rest")),
            }
        }
        let school = kept.school.is_some() || !kept.lessons.is_empty();
        if school && (kept.school.is_none() || kept.lane.is_some() || kept.tag.is_some()) {
            return Err(kept_before("a school's chunks out of their place"));
        }
        Ok(kept)
    }

    /// The record as `load` gives it: `{"aimer", "tag"}` (base64), or `{"school", "lessons"}` (base64).
    fn to_record(&self) -> Value {
        use base64::Engine as _;
        let b64 = base64::engine::general_purpose::STANDARD;
        match &self.school {
            Some(s) => json!({"school": b64.encode(s), "lessons": self.lessons.iter().map(|l| b64.encode(l)).collect::<Vec<_>>()}),
            None => json!({"aimer": self.lane.as_ref().map(|l| b64.encode(l)), "tag": self.tag}),
        }
    }

    fn from_record(record: &Value) -> Result<Kept, Error> {
        use base64::Engine as _;
        let decode = |k: &str, v: &Value| -> Result<Option<Vec<u8>>, Error> {
            match v {
                Value::Null => Ok(None),
                Value::String(s) => base64::engine::general_purpose::STANDARD.decode(s).map(Some)
                    .map_err(|_| held_wire::not_aimer(&format!("`{k}` is not base64"))),
                _ => Err(held_wire::not_aimer(&format!("`{k}` is not bytes"))),
            }
        };
        let lessons = record["lessons"].as_array().into_iter().flatten()
            .map(|l| decode("lessons", l)?.ok_or_else(|| held_wire::not_aimer("an empty lesson chunk")))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Kept { lane: decode("aimer", &record["aimer"])?, tag: record["tag"].as_str().map(String::from),
                  school: decode("school", &record["school"])?, lessons })
    }
}

/// The byte fields a held request's JSON never carries (`held-wire/1`, § 2): the bytes go in the container.
const BYTE_FIELDS: [&str; 5] = ["aimer", "school", "lesson", "master_aimer", "lanes"];

/// How a held gesture reaches the door: its JSON and its container out, the answer's JSON and container back.
type Wire<'a> = dyn FnOnce(Value, Option<Vec<u8>>) -> Result<(Value, Option<Vec<u8>>), Error> + 'a;

impl HeldLanes {
    /// Held paths with another secure store or folder (the tests' stand-ins).
    pub fn with(keychain: Box<dyn Keychain>, root: Option<PathBuf>) -> Self {
        HeldLanes { disabled: false, keychain, root, drawn: std::sync::Mutex::new(None) }
    }

    pub fn root(&self) -> PathBuf {
        self.root.clone().or_else(|| std::env::var_os("RISEN_LEARNING_LANES").map(PathBuf::from)).unwrap_or_else(|| {
            let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
            PathBuf::from(home).join(".risen-learning").join("lanes")
        })
    }

    /// Load the local encryption key from the secure store and cache it in memory.
    /// Create a key only if the entry is absent. Reject empty or malformed entries without overwriting them.
    /// Hold the file lock through creation and verification. Use only the value read back from the store.
    /// Processes sharing a store but using different RISEN_LEARNING_LANES directories have separate locks.
    /// Initialise the key before starting those processes concurrently.
    pub fn key(&self) -> Result<String, Error> {
        if self.disabled {
            return Err(err("SECURE_STORE_UNAVAILABLE", "Application sessions cannot open personal logs"));
        }
        let unavailable = |why: String| err("SECURE_STORE_UNAVAILABLE", format!("no secure store for the held paths ({why}): nothing was sent"));
        let _one = KEY_DRAW.lock().unwrap_or_else(|p| p.into_inner());
        let mut drawn = self.drawn.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(k) = drawn.as_ref() {
            return Ok(k.clone());
        }
        own_folder(&self.root()).map_err(|e| unavailable(e.to_string()))?;
        // Never replace an entry that exists but cannot be read.
        let kept = self.locked(KEY_LOCK, || {
            let named = |why: String| if why == PRESENT_UNREAD { err("SECURE_STORE_UNAVAILABLE", PRESENT_UNREAD) } else { unavailable(why) };
            match self.keychain.get().map_err(named)? {
                None => {
                    let mut k = [0u8; 32];
                    SystemRandom::new().fill(&mut k).map_err(|_| unavailable("no randomness".into()))?;
                    let drawn = hex(&k);
                    if !key_form(&drawn) {
                        return Err(err("SECURE_STORE_UNAVAILABLE", NEVER_WRITTEN));
                    }
                    self.keychain.set(&drawn).map_err(unavailable)?;
                }
                Some(k) if !key_form(&k) => return Err(err("SECURE_STORE_UNAVAILABLE", PRESENT_UNREAD)),
                Some(_) => {}
            }
            self.keychain.get().map_err(unavailable)
        })?;
        let kept = kept.filter(|k| k.len() == 64).ok_or_else(|| unavailable("the secure store did not keep the secret".into()))?;
        *drawn = Some(kept.clone());
        Ok(kept)
    }

    /// The path's file name, from the shared core (an HMAC under the name's sub-key): it names no one.
    pub fn place(key: &str, url: &str, session: &str, token: &str, idea: &str) -> String {
        risen_learning_core::rest::lane_name(&unhex(key), url, session, token, idea).unwrap_or_default()
    }

    /// The path's kept bytes and seal (`{"aimer", "tag"}`, base64) or school block (`{"school"}`), with the raw file
    /// to compare before writing; `(None, None)` for a new path. The file holds a `held-wire/1` container; a file kept
    /// before it (JSON) is refused `HELD_NOT_AIMER`.
    pub fn load(&self, key: &str, name: &str) -> Result<(Option<Value>, Option<Vec<u8>>), Error> {
        let (kept, raw) = self.open(key, name)?;
        Ok((kept.map(|k| k.to_record()), raw))
    }

    fn open(&self, key: &str, name: &str) -> Result<(Option<Kept>, Option<Vec<u8>>), Error> {
        let raw = match patiently(|| fs::read(self.root().join(format!("{name}.lane")))) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((None, None)),
            Err(e) => return Err(err("REST_UNOPENED", e.to_string())),
        };
        let plain = risen_learning_core::rest::open_at_rest(&unhex(key), name, &raw).map_err(|r| err(r.name(), "this held path does not open here"))?;
        Ok((Some(Kept::from_container(&plain)?), Some(raw)))
    }

    fn locked<T>(&self, name: &str, body: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
        let lock = self.root().join(format!("{name}.lock"));
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match fs::OpenOptions::new().write(true).create_new(true).open(&lock) {
                Ok(_) => break,
                // on Windows a lock being removed refuses its creation as access
                // denied, not as present — tried again within the same bound; a folder truly forbidden ends refused by name
                Err(e) if matches!(e.kind(), std::io::ErrorKind::AlreadyExists | std::io::ErrorKind::PermissionDenied)
                    && Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
                Err(_) => return Err(err("ACTS_MOVED", "another gesture is writing this path: read it again")),
            }
        }
        let out = body();
        let _ = fs::remove_file(&lock);
        out
    }

    /// Replace the path's file, in one rename, only if it is still `expected` (None: still absent). `record` as `load`
    /// gives it; the file holds its container.
    pub fn save(&self, key: &str, name: &str, record: &Value, expected: Option<&[u8]>) -> Result<(), Error> {
        self.keep(key, name, &Kept::from_record(record)?, expected)
    }

    fn keep(&self, key: &str, name: &str, kept: &Kept, expected: Option<&[u8]>) -> Result<(), Error> {
        let dir = self.root();
        own_folder(&dir).map_err(|e| err("ACTS_MOVED", e.to_string()))?;
        let mut nonce = [0u8; 12];
        SystemRandom::new().fill(&mut nonce).map_err(|_| err("SECURE_STORE_UNAVAILABLE", "no randomness"))?;
        let sealed = risen_learning_core::rest::seal_at_rest(&unhex(key), &nonce, name, &kept.to_container()).map_err(|r| err(r.name(), "not sealed"))?;
        let file = dir.join(format!("{name}.lane"));
        self.locked(name, || {
            let current = patiently(|| fs::read(&file)).ok();
            if current.as_deref() != expected {
                return Err(err("ACTS_MOVED", "this path changed since it was read: read it again"));
            }
            let tmp = dir.join(format!("{name}.{}.tmp", hex(&nonce[..4])));
            let written = fs::write(&tmp, &sealed).map_err(|e| err("ACTS_MOVED", e.to_string())).and_then(|()| {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
                }
                replace_file(&tmp, &file).map_err(|e| err("ACTS_MOVED", e.to_string()))
            });
            let _ = fs::remove_file(&tmp); // a rename that failed leaves no sealed copy beside the path
            written
        })
    }

    /// the engine's consolidation of held paths, in transit: each path's seal in the request (`points[i].tag`, null for
    /// an empty one), its bytes in the container (`HPNT`, in the same order; empty for an empty path; no container
    /// when no point has bytes); a school is not consolidated. Nothing is written here. `send` goes through
    /// `Client::request` (or `write`), which carries the container.
    pub fn consolidate(&self, url: &str, session: &str, paths: &[(&str, &str)],
                       send: impl FnOnce(Value) -> Result<Value, Error>) -> Result<Value, Error> {
        self.consolidate_held(url, session, paths, Box::new(|req, out| held_wire::exchanged(out, || send(req))))
    }

    pub(crate) fn consolidate_held(&self, url: &str, session: &str, paths: &[(&str, &str)], send: Box<Wire<'_>>)
        -> Result<Value, Error> {
        let key = self.key()?;
        let mut points = Vec::new();
        let mut lanes = Vec::new();
        for (token, idea) in paths {
            let (kept, _) = self.open(&key, &Self::place(&key, url, session, token, idea))?;
            let kept = kept.unwrap_or_default();
            if kept.school.is_some() {
                return Err(err("INVALID_REQUEST", format!("`{token}` is a school: a school is not consolidated")));
            }
            points.push(json!({"token": token, "idea": idea, "tag": kept.tag}));
            lanes.push(kept.lane.unwrap_or_default());
        }
        let container = lanes.iter().any(|l| !l.is_empty())
            .then(|| held_wire::write(&lanes.iter().map(|l| (held_wire::HPNT, l.as_slice())).collect::<Vec<_>>()));
        let req = json!({"type": "consolidate", "held": true, "points": points});
        let (answer, _) = send(req, container)?;
        no_bytes(&answer)?;
        Ok(answer)
    }

    /// One gesture on a held path: the kept bytes go with it in one container (the tool's argument `aimer`), the seal
    /// in its JSON (`tag`); a seal's answer (its container's `HLAN`, its `tag`) replaces them. A school sends its state
    /// alone (`SST4`) and keeps the answer's new state, and a Decide's new lesson, verified, after the others. `send` goes
    /// through `Client::request` (or `write`), which carries the container.
    #[allow(clippy::too_many_arguments)]
    pub fn ask(&self, url: &str, session: &str, token: &str, idea: &str, kind: &str, fields: Value,
               send: impl FnOnce(Value) -> Result<Value, Error>) -> Result<Value, Error> {
        self.ask_held(url, session, token, idea, kind, fields, Box::new(|req, out| held_wire::exchanged(out, || send(req))))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ask_held(&self, url: &str, session: &str, token: &str, idea: &str, kind: &str, mut fields: Value,
                           send: Box<Wire<'_>>) -> Result<Value, Error> {
        let key = self.key()?;
        let name = Self::place(&key, url, session, token, idea);
        if kind == "erase" {
            let file = self.root().join(format!("{name}.lane"));
            if !self.root().exists() {
                return Ok(json!({"erased": 0}));
            }
            return self.locked(&name, || {
                let gone = fs::remove_file(&file).is_ok();
                // a sealed copy a failed rename left behind goes with the path
                for left in fs::read_dir(self.root()).into_iter().flatten().flatten() {
                    let n = left.file_name().to_string_lossy().into_owned();
                    if n.starts_with(&format!("{name}.")) && n.ends_with(".tmp") {
                        let _ = fs::remove_file(left.path());
                    }
                }
                Ok(json!({"erased": u8::from(gone)}))
            });
        }
        if kind == "table" {
            // read here from the kept bytes by the shared core: nothing sent (question 19)
            let (kept, _) = self.open(&key, &name)?;
            let Some(lane) = kept.and_then(|k| k.lane).filter(|l| !l.is_empty()) else {
                return Ok(json!([]));
            };
            let unread = |e: String| err("TABLE_UNREAD", format!("the kept bytes are not a readable trace: {e}"));
            let table = risen_learning_core::trace::table_json(&lane).map_err(unread)?;
            return serde_json::from_str(&table).map_err(|e| unread(e.to_string()));
        }
        if !HELD.contains(&kind) {
            return Err(err("NOT_HELD", format!("`{kind}` is not served on a held path")));
        }
        if let Some(f) = BYTE_FIELDS.iter().find(|f| fields.get(**f).is_some()) {
            return Err(held_wire::not_aimer(&format!("a held request carries no byte field (`{f}`): nothing was sent")));
        }
        let (record, raw) = self.open(&key, &name)?;
        let mut master = None;
        if let Some(m) = fields["master"].as_str() {
            // a « what if » folding in another path: its bytes (HMST) and seal (`master_tag`) go too
            let (mkept, _) = self.open(&key, &Self::place(&key, url, session, m, idea))?;
            master = Some(mkept.ok_or_else(|| err("MASTER_NOT_HELD", "the master path is not held on this machine: nothing was sent"))?);
        }
        let mut wire: Vec<(held_wire::Kind, &[u8])> = Vec::new();
        if let Some(map) = fields.as_object_mut() {
            map.remove("expect_acts"); // at most once holds by itself (see above)
            map.insert("held".into(), json!(true));
            match &record {
                // a school's state alone, to Deliberate as to Decide: its lessons never leave this machine
                Some(Kept { school: Some(state), .. }) => {
                    school_counter(state)?; // a kept file that is no school state, or too large, never crosses
                    wire.push((held_wire::SST4, &state[..]));
                }
                Some(Kept { lane, tag, .. }) => {
                    if let Some(l) = lane {
                        wire.push((held_wire::HLAN, &l[..]));
                    }
                    map.insert("tag".into(), json!(tag));
                }
                None => {}
            }
            if let Some(m) = &master {
                if let Some(l) = &m.lane {
                    wire.push((held_wire::HMST, &l[..]));
                }
                map.insert("master_tag".into(), json!(m.tag));
            }
        }
        let container = (!wire.is_empty()).then(|| held_wire::write(&wire));
        drop(wire);
        let writes = sealed(kind, &fields);
        let (mut answer, back) = send(fields, container)?;
        no_bytes(&answer)?;
        let (mut new_lane, mut new_state, mut new_lessons) = (None, None, Vec::new());
        if let Some(back) = &back {
            for (chunk, payload) in held_wire::read_within(back, held_wire::ANSWER)? {
                match chunk {
                    held_wire::HLAN => new_lane = Some(payload),
                    held_wire::SST4 => new_state = Some(payload),
                    held_wire::SLE4 => new_lessons.push(payload),
                    _ => return Err(held_wire::not_aimer("an answer's container holds HLAN, SST4 or SLE4 only: nothing kept")),
                }
            }
        }
        if !new_lessons.is_empty() && (kind != "decide" || new_lessons.len() > 1 || new_state.is_none()) {
            return Err(held_wire::not_aimer("a lesson chunk comes back only with a Decide's new state, one at a time: nothing kept"));
        }
        if let Some(state) = new_state {
            // a school's state (declared, taught or rotated): kept with its lessons, encrypted like a trail, opaque
            // here; its counter never goes back (§ 8.9), a Decide's lesson chunk goes after the others
            let kept = kept_school(record, state, new_lessons.first().copied())?;
            self.keep(&key, &name, &kept, raw.as_deref())?;
            if let Some(map) = answer.as_object_mut() {
                map.remove("tag");
            }
            return Ok(answer);
        }
        if writes {
            let tag = answer["tag"].as_str().unwrap_or("");
            let Some(lane) = new_lane.filter(|l| !l.is_empty() && !tag.is_empty()) else {
                return Err(err("HELD_SEAL_UNTAGGED", "the engine's answer carries no bytes or no seal: nothing kept"));
            };
            self.keep(&key, &name, &Kept { lane: Some(lane.to_vec()), tag: Some(tag.to_string()), ..Kept::default() }, raw.as_deref())?;
        }
        if let Some(map) = answer.as_object_mut() {
            map.remove("tag");
        }
        Ok(answer)
    }
}

/// A held answer's JSON carries no bytes (`held-wire/1`, § 3): one that does is refused, nothing kept.
fn no_bytes(answer: &Value) -> Result<(), Error> {
    match BYTE_FIELDS.iter().find(|f| answer.get(**f).is_some_and(|v| !v.is_null())) {
        Some(f) => Err(held_wire::not_aimer(&format!("the answer carries `{f}` in its JSON, not in its container: nothing kept"))),
        None => Ok(()),
    }
}

/// A school's sealed state (`school/4-lessons-signed`): "DSS4", a key's number, a counter of 8 bytes big-endian (as
/// `DSB2` and `DSS3` laid them out), then what only the engine opens. A lesson, signed in clear, starts "DSL4".
const STATE_PREFIX: &[u8] = b"DSS4";
const LESSON_PREFIX: &[u8] = b"DSL4";

/// the one in-process point where a test replaces the pinned lesson keys: `None`, the core's
/// [`risen_learning_core::rest::SCHOOL_LESSON_KEYS`], the only list a person's lessons are verified against. Never set from the
/// environment, a file, a setting, an argument or the door, never by a Cargo feature.
static LESSON_KEYS_FOR_TESTS: std::sync::RwLock<Option<Vec<(u8, [u8; 32])>>> = std::sync::RwLock::new(None);

/// For the tests that cross the public client: replace the pinned lesson keys in this process; `None` restores
/// them. Not for any other use.
#[doc(hidden)]
pub fn replace_lesson_keys_for_tests(keys: Option<Vec<(u8, [u8; 32])>>) {
    *LESSON_KEYS_FOR_TESTS.write().unwrap_or_else(|e| e.into_inner()) = keys;
}

fn lesson_keys() -> Vec<(u8, [u8; 32])> {
    LESSON_KEYS_FOR_TESTS.read().unwrap_or_else(|e| e.into_inner()).clone()
        .unwrap_or_else(|| risen_learning_core::rest::SCHOOL_LESSON_KEYS.to_vec())
}
const SCHOOL_MIN_BYTES: usize = 4 + 1 + 8 + 12 + 16;
/// The engine's ceiling on a school's state (6 MiB).
const SCHOOL_MAX_BYTES: usize = held_wire::STATE_MAX;

/// A school's counter, read on its state's plain header: 0 at its declaration, one more for each day lived. The state
/// stays opaque; only its counter is read, so that an older state is never kept over a newer one.
fn school_counter(state: &[u8]) -> Result<u64, Error> {
    if held_wire::retired_prefix(state) {
        return Err(retired());
    }
    if !(SCHOOL_MIN_BYTES..=SCHOOL_MAX_BYTES).contains(&state.len()) || !state.starts_with(STATE_PREFIX) {
        return Err(err("HELD_SEAL_UNTAGGED", "the engine's answer carries no school state: nothing kept"));
    }
    Ok(u64::from_be_bytes(state[5..13].try_into().expect("eight bytes")))
}

/// A kept lesson, by its prefix (`DSL4`): it was verified before it was kept; a retired format is refused by name.
fn lesson(chunk: &[u8]) -> Result<&[u8], Error> {
    if held_wire::retired_prefix(chunk) {
        return Err(retired());
    }
    if !chunk.starts_with(LESSON_PREFIX) {
        return Err(held_wire::not_aimer("a lesson chunk that is no DSL4"));
    }
    Ok(chunk)
}

/// -, C2 and P4 — a Decide's new lesson, checked before anything is kept, in this order: a retired
/// format by its name; its shape and Ed25519 signature under the pinned key, its rank equal to the counter of the state
/// of the same answer (the core, one implementation); its binding equal to the one in the header of the lessons
/// already kept for this school. Any failure: `SCHOOL_BLOCK_REFUSED` (or its own name), nothing kept.
fn verified(new: &[u8], counter: u64, kept: &[Vec<u8>]) -> Result<(), Error> {
    if held_wire::retired_prefix(new) {
        return Err(retired());
    }
    let binding = risen_learning_core::rest::verified_lesson(new, counter, &lesson_keys()).map_err(|r| match r.name() {
        "SCHOOL_FORMAT_RETIRED" => retired(),
        name => err(name, "the engine's lesson does not hold: nothing kept"),
    })?;
    if kept.first().is_some_and(|first| risen_learning_core::rest::lesson_binding(first) != Some(binding)) {
        return Err(err("SCHOOL_BLOCK_REFUSED", "the lesson belongs to another school: nothing kept"));
    }
    Ok(())
}

/// What is kept of a school after an answer: its new state, whose counter never goes back (§ 8.9), and its lessons —
/// the kept ones, then a Decide's new chunk. The file is then replaced whole, by one rename.
fn kept_school(record: Option<Kept>, state: &[u8], new_lesson: Option<&[u8]>) -> Result<Kept, Error> {
    let counter = school_counter(state)?;
    let (before, mut lessons) = match record {
        Some(Kept { school: Some(s), lessons, .. }) => (Some(school_counter(&s)?), lessons),
        _ => (None, Vec::new()),
    };
    if before.is_some_and(|b| counter < b) {
        return Err(err("SCHOOL_BLOCK_RECOILED", "the engine's state is older than the one kept: nothing kept"));
    }
    if let Some(l) = new_lesson {
        verified(l, counter, &lessons)?;
        lessons.push(l.to_vec());
    }
    // chunk i is born at counter i, so the counter counts the lessons kept (the same refusal in the three SDKs)
    if usize::try_from(counter).ok() != Some(lessons.len()) {
        return Err(held_wire::not_aimer("the school's counter and its lessons disagree: nothing kept"));
    }
    Ok(Kept { school: Some(state.to_vec()), lessons, ..Kept::default() })
}

#[cfg(test)]
mod s5 {
    //! on Windows a target whose credential holds another account is never read as
    //! the key, and nothing is drawn over it. The secure store answers as `SystemKeychain` does on Windows, from a UserName.
    use super::*;
    use crate::kept_sign_in::{may_touch, owned_value};
    use std::sync::{Arc, Mutex};

    struct Windows {
        user: Option<String>,
        value: Option<String>,
        sets: Arc<Mutex<usize>>,
    }

    impl Keychain for Windows {
        fn get(&self) -> Result<Option<String>, String> {
            owned_value(ACCOUNT, Ok(self.user.clone()), || Ok(self.value.clone()), PRESENT_UNREAD)
        }
        fn set(&self, _: &str) -> Result<(), String> {
            *self.sets.lock().unwrap() += 1;
            Ok(())
        }
    }

    fn key(user: Option<&str>, value: Option<String>) -> (Result<String, Error>, usize) {
        let mut n = [0u8; 6];
        SystemRandom::new().fill(&mut n).unwrap();
        let dir = std::env::temp_dir().join(format!("rl-s5-{}", hex(&n)));
        let sets = Arc::new(Mutex::new(0));
        let chain = Windows { user: user.map(String::from), value, sets: sets.clone() };
        let got = HeldLanes::with(Box::new(chain), Some(dir.clone())).key();
        let _ = fs::remove_dir_all(&dir);
        let n = *sets.lock().unwrap();
        (got, n)
    }

    #[test]
    fn another_account_on_the_target_is_refused_and_set_is_never_called() {
        let (got, sets) = key(Some("second"), Some("ab".repeat(32)));
        let said = got.unwrap_err();
        assert_eq!(said.code, "SECURE_STORE_UNAVAILABLE");
        assert_eq!(said.message, PRESENT_UNREAD);
        assert_eq!(sets, 0, "nothing drawn over it");
    }

    #[test]
    fn the_account_s_own_key_is_read_and_never_written_again() {
        let (got, sets) = key(Some(ACCOUNT), Some("cd".repeat(32)));
        assert_eq!(got.unwrap(), "cd".repeat(32));
        assert_eq!(sets, 0);
    }

    #[test]
    fn an_absent_target_draws_one_key() {
        let (got, sets) = key(None, None);
        assert!(got.is_err(), "the stand-in keeps nothing: the key read again is absent");
        assert_eq!(sets, 1, "drawn once");
    }

    #[test]
    fn a_kept_sign_in_of_another_account_is_not_read() {
        let a = "sign-in-v1:0123";
        assert_eq!(owned_value(a, Ok(Some("other".into())), || Ok(Some("t".into())), "refused"), Err("refused".into()));
        assert_eq!(owned_value(a, Ok(Some(a.into())), || Ok(Some("t".into())), "refused"), Ok(Some("t".into())));
        assert_eq!(owned_value(a, Ok(None), || Ok(Some("t".into())), "refused"), Ok(None));
    }

    /// S5d (add. 26): a kept sign-in is written or erased only when its target holds no credential, or its own.
    #[test]
    fn a_target_of_another_account_is_neither_written_nor_erased() {
        let a = "sign-in-v1:0123";
        assert!(!may_touch(a, Some("other")), "another account: refused, nothing erased");
        assert!(may_touch(a, Some(a)), "its own");
        assert!(may_touch(a, None), "none there");
    }
}

#[cfg(test)]
mod k6 {
    //! on Windows a lock being removed refuses its creation as access
    //! denied — now tried again within the bound; a folder truly forbidden ends refused by name.
    use super::*;

    /// No secure store is read here: the lock alone is taken.
    struct None_;

    impl Keychain for None_ {
        fn get(&self) -> Result<Option<String>, String> {
            Err("no secure store in this test".into())
        }
        fn set(&self, _: &str) -> Result<(), String> {
            Err("no secure store in this test".into())
        }
    }

    fn temp(what: &str) -> PathBuf {
        let mut n = [0u8; 6];
        SystemRandom::new().fill(&mut n).unwrap();
        let d = std::env::temp_dir().join(format!("rl-k6-{what}-{}", hex(&n)));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn eight_threads_take_the_lock_sixteen_hundred_times_without_a_refusal() {
        let dir = temp("takes");
        let refused: usize = (0..8)
            .map(|_| {
                let dir = dir.clone();
                std::thread::spawn(move || {
                    let held = HeldLanes::with(Box::new(None_), Some(dir));
                    (0..200).filter(|_| held.locked(KEY_LOCK, || Ok(())).is_err()).count()
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().unwrap())
            .sum();
        assert_eq!(refused, 0, "{refused} of 1600 refused");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_forbidden_folder_is_refused_by_name_within_six_seconds() {
        let dir = temp("forbidden");
        #[cfg(windows)]
        let who = std::env::var("USERNAME").unwrap();
        #[cfg(windows)]
        let forbid = std::process::Command::new("icacls").arg(&dir).args(["/deny", &format!("{who}:(OI)(CI)(W,AD,WD)")]).output().unwrap();
        #[cfg(unix)]
        let forbid = std::process::Command::new("chmod").arg("500").arg(&dir).output().unwrap();
        assert!(forbid.status.success());
        let held = HeldLanes::with(Box::new(None_), Some(dir.clone()));
        let start = Instant::now();
        let said = held.locked(KEY_LOCK, || Ok(()));
        let took = start.elapsed();
        #[cfg(windows)]
        std::process::Command::new("icacls").arg(&dir).args(["/remove:d", &who]).output().unwrap();
        #[cfg(unix)]
        std::process::Command::new("chmod").arg("700").arg(&dir).output().unwrap();
        let _ = fs::remove_dir_all(&dir);
        if cfg!(unix) && said.is_ok() {
            return; // root writes anywhere
        }
        assert_eq!(said.unwrap_err().code, "ACTS_MOVED");
        assert!(took < Duration::from_secs(6), "{took:?}");
    }
}

#[cfg(test)]
mod pinned_lesson_keys {
    //! the lib's own tests never replace the keys, so the pinned list is the one read here.
    use super::*;

    fn vector_lesson() -> (Vec<u8>, [u8; 32]) {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../vectors/school-lesson-v4.json");
        let v: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
        let hex = |s: &Value| -> Vec<u8> {
            let s = s.as_str().unwrap();
            (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
        };
        (hex(&v["valid"][0]["lesson_hex"]), hex(&v["test_key"]["public_hex"]).try_into().unwrap())
    }

    #[test]
    fn the_test_key_is_never_pinned_and_a_test_signed_lesson_does_not_hold() {
        let (lesson, test) = vector_lesson();
        assert!(lesson_keys().iter().all(|(_, k)| *k != test), "test keys must not be trusted");
        // kid 1 is pinned to the service's key (c683cd09): the test key's signature does not hold under it
        assert_eq!(verified(&lesson, 1, &[]).unwrap_err().code, "SCHOOL_BLOCK_REFUSED");
    }

    #[test]
    fn no_environment_adds_a_lesson_key() {
        let (lesson, test) = vector_lesson();
        let hex: String = test.iter().map(|b| format!("{b:02x}")).collect();
        for name in ["SCHOOL_LESSON_SIGNING_KEYS_FILE", "SCHOOL_LESSON_KEYS", "RISEN_LEARNING_SCHOOL_LESSON_KEYS",
                     "RISEN_LEARNING_LESSON_KEYS"] {
            std::env::set_var(name, format!("1={hex}"));
        }
        assert_eq!(lesson_keys(), risen_learning_core::rest::SCHOOL_LESSON_KEYS.to_vec(), "pinned lesson keys must match the core");
        // kid 1 is pinned to the service's key (c683cd09): the test key's signature does not hold under it
        assert_eq!(verified(&lesson, 1, &[]).unwrap_err().code, "SCHOOL_BLOCK_REFUSED");
    }
}
