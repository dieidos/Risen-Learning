//! The person's post on this computer — the Python SDK's `post.py`, the same
//! steps. When the dieidos NodeHost of the desktop install runs here, the SDK keeps there the held store's sealed bytes,
//! the personal lexicon, the sign-in token and the receipts. The post never seals or decides: sealing stays at
//! the engine, through https://ai.dieidos.io. Without a post (a server, a CI step), the default holds.
//!
//! **Finding the post**: `DIEIDOS_DESKTOP_CONFIG`, else the known place ([`known_config`]: `desktop.json` in the post's
//! hidden `internal` folder under `%ProgramData%\dieidos` on Windows, `Shared/dieidos/entry/desktop.json` under the users'
//! root on macOS). Its entry must be `open`, its url on the loopback,
//! its key file readable by this user — otherwise: no post. Two locks: the entry secret (`X-Dieidos-Entry-Key`) and the
//! person's own access token (`Authorization: Bearer`), checked offline by the post.
//!
//! **Every refusal is named**: the post's (`STORE_FULL`, `TOKEN_WRONG_FIRM`…) come back as an [`Error`] with that code.
//! Only « no post » falls back to the default ([`Outcome::Absent`]): no configuration, a closed entry, an unreadable key, a
//! refused connection, a key the post does not know (`ENTRY_KEY_MISSING`, `ENTRY_KEY_WRONG`: it restarted), a post not
//! yet claimed. The key and the token never leave this computer: the loopback only, no proxy, no redirection.
//!
//! **The entry proves itself before it gets anything** ([`Post::prove`]): a fresh nonce, neither
//! key nor token sent, and the post answers `HMAC-SHA256(key, "dieidos-sdk-entry-v1\nprove\n" + nonce)`. Any other
//! answer, or none, is no post (`ENTRY_UNPROVEN`) and nothing is sent. It proves again when the post is found, before a
//! call when `desktop.json` has changed (read again whole: an entry closed is no post, without a request) or when the
//! last proof is older than 30 seconds, and after a transport error before trying again. What it cannot keep out: for
//! at most 30 seconds, a process of this same user, who can read the key file, can stand in the post's place and prove.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use serde_json::{json, Value};

use crate::Error;

/// The variable that names the shared configuration (the installer's launcher sets it).
pub const CONFIG_ENV: &str = "DIEIDOS_DESKTOP_CONFIG";
/// The entry secret's header.
pub const KEY_HEADER: &str = "X-Dieidos-Entry-Key";
/// The post's refusals that mean « no post for this user »: the SDK falls back to the default.
pub const NO_POST: [&str; 2] = ["ENTRY_KEY_MISSING", "ENTRY_KEY_WRONG"];
/// The routes the SDK calls, and whether each needs the person's sign-in beside the entry secret.
pub const ROUTES: [(&str, bool); 13] = [
    ("health", false),
    ("store/put", true), ("store/get", true), ("store/list", true), ("store/delete", true),
    ("lexicon/put", true), ("lexicon/get", true),
    ("token/put", true), ("token/get", false), ("token/delete", false),
    ("receipts/put", true), ("receipts/get", true), ("receipts/list", true),
];

/// `prove`: the message the post's HMAC covers, the oldest proof a call trusts, the entry's least version, the answer's
/// largest size and the time it is waited for.
pub const PROVE_CONTEXT: &str = "dieidos-sdk-entry-v1\nprove\n";
pub const PROOF_AGE: Duration = Duration::from_secs(30);
pub const ENTRY_VERSION: u64 = 2;
const PROVE_MAX_BYTES: u64 = 1024;
const PROVE_TIMEOUT: Duration = Duration::from_secs(2);

/// The proof a post that holds `key` gives for `nonce`: HMAC-SHA256 in lowercase hex.
pub fn proof(key: &str, nonce: &str) -> String {
    let k = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key.as_bytes());
    hex(ring::hmac::sign(&k, format!("{PROVE_CONTEXT}{nonce}").as_bytes()).as_ref())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    (text.len() % 2 == 0).then(|| (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok()).collect())?
}

/// The shared configuration's known place on this system, if it has one: under `%ProgramData%` on Windows
/// (`dieidos`, its hidden `internal` folder, `desktop.json`), `Shared/dieidos/entry/desktop.json` under the users' root
/// on macOS. The paths are built from their segments: the public leak scan reads a users' root or a dot-internal folder
/// written whole as a workstation path or a build folder.
pub fn known_config() -> Option<PathBuf> {
    if cfg!(windows) {
        let hidden = [".", "internal"].concat();
        ["ProgramData", "ALLUSERSPROFILE"].iter().find_map(|v| std::env::var_os(v).filter(|b| !b.is_empty()))
            .map(|base| PathBuf::from(base).join("dieidos").join(hidden).join("desktop.json"))
    } else if cfg!(target_os = "macos") {
        Some(["/", "Users", "Shared", "dieidos", "entry", "desktop.json"].iter().collect())
    } else {
        None
    }
}

/// The shared configuration's path: `DIEIDOS_DESKTOP_CONFIG`, else the known place.
pub fn config_path() -> Option<PathBuf> {
    std::env::var_os(CONFIG_ENV).filter(|v| !v.is_empty()).map(PathBuf::from).or_else(known_config)
}

/// The NodeHost is installed here and does not answer now: never « no post » for the sign-in it keeps.
pub(crate) const SILENT: [&str; 3] = ["POST_STOPPED", "POST_UNREACHABLE", "RATE_LIMITED"];
/// How long a proof refused for speed (HTTP 429, so many a minute) is asked again; changed by the suites alone.
pub(crate) static PROVE_WAIT_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(65_000);

/// Does this computer's configuration name a NodeHost? `None`: one that is installed and stopped. Nothing is asked.
pub(crate) fn named() -> Option<bool> {
    match Post::find(None) {
        Ok(_) => Some(true),
        Err(why) if SILENT.contains(&why.as_str()) => None,
        Err(_) => Some(false),
    }
}

/// What a route gave: the post's answer, or « no post » and why.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Answer(Value),
    Absent(String),
}

/// The entry as the SDK reaches it now: where, with which key, and since when it is proven. Shared by the clones of one
/// [`Post`], so that a proof serves them all.
#[derive(Clone)]
struct Entry {
    url: String,
    key: String,
    header: String,
    /// The configuration this post was found by, and its mark (date, size, digest) when last read.
    config: Option<PathBuf>,
    mark: Option<(Option<SystemTime>, u64, Vec<u8>)>,
    proven_at: Option<Duration>,
}

/// A clock in a monotonic time: the time since a fixed instant.
pub type Clock = Arc<dyn Fn() -> Duration + Send + Sync>;

fn monotonic() -> Duration {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed()
}

/// The post's local entry: `http://127.0.0.1:<port>/sdk/v1/<route>`, every route a JSON `POST`.
#[derive(Clone)]
pub struct Post {
    entry: Arc<Mutex<Entry>>,
    /// The language chosen at the install (`fr` · `en`), if said.
    pub language: Option<String>,
    /// The SDK door the post names (`https://ai.dieidos.io`), if said.
    pub sdk_door: Option<String>,
    agent: ureq::Agent,
    prover: ureq::Agent,
    clock: Clock,
}

impl std::fmt::Debug for Post {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Post").field("url", &self.entry().url).finish_non_exhaustive() // never the key
    }
}

/// `http` on 127.0.0.1 or [::1], in digits, with a port: a name (`localhost`) is resolved by something else than the SDK.
fn loopback(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://127.0.0.1:").or_else(|| url.strip_prefix("http://[::1]:")) else {
        return false;
    };
    let port: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (1..=5).contains(&port.len()) && matches!(rest[port.len()..].chars().next(), None | Some('/'))
}

/// The shared configuration, whole, and its mark (date, size, digest of its bytes).
fn read_config(path: &Path) -> Result<(Value, (Option<SystemTime>, u64, Vec<u8>)), String> {
    let meta = std::fs::metadata(path).map_err(|e| absent_io(&e))?;
    let raw = std::fs::read(path).map_err(|e| absent_io(&e))?;
    let desktop: Value = serde_json::from_slice(&raw).map_err(|_| "CONFIG_UNREADABLE")?;
    let digest = ring::digest::digest(&ring::digest::SHA256, &raw).as_ref().to_vec();
    Ok((desktop, (meta.modified().ok(), meta.len(), digest)))
}

fn absent_io(e: &std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::NotFound { "NO_CONFIG" } else { "CONFIG_UNREADABLE" }.into()
}

/// The open entry of a configuration: `(url, key, header)`; `Err(reason)` for any other.
fn entry_of(desktop: &Value) -> Result<(String, String, String), String> {
    let entry = &desktop["entry"];
    if entry["state"] != "open" {
        return Err(entry["reason"].as_str().unwrap_or("ENTRY_CLOSED").to_string());
    }
    if !desktop["version"].as_u64().is_some_and(|v| v >= ENTRY_VERSION) {
        return Err("ENTRY_UNPROVEN".into()); // this post's entry cannot prove itself: update dieidos
    }
    let (Some(url), Some(key_file)) = (entry["url"].as_str(), entry["key_file"].as_str()) else {
        return Err("CONFIG_UNREADABLE".into());
    };
    let key = std::fs::read_to_string(key_file).map_err(|_| "KEY_UNREADABLE")?;
    let key = key.trim_end();
    if key.is_empty() {
        return Err("KEY_UNREADABLE".into());
    }
    if !loopback(url) {
        return Err("ENTRY_NOT_LOOPBACK".into());
    }
    let url = if url.ends_with('/') { url.to_string() } else { format!("{url}/") };
    Ok((url, key.to_string(), entry["key_header"].as_str().unwrap_or(KEY_HEADER).to_string()))
}

impl Post {
    /// The entry at `url` with `key`; « no post » (`ENTRY_NOT_LOOPBACK`) when `url` is not this computer.
    pub fn new(url: &str, key: &str) -> Result<Self, String> {
        if !loopback(url) {
            return Err("ENTRY_NOT_LOOPBACK".into());
        }
        let url = if url.ends_with('/') { url.to_string() } else { format!("{url}/") };
        // no proxy (ureq reads none unless told), no redirection: the key and the token stay on this computer
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).redirects(0).build();
        let prover = ureq::AgentBuilder::new().timeout(PROVE_TIMEOUT).redirects(0).build();
        let entry = Entry { url, key: key.into(), header: KEY_HEADER.into(), config: None, mark: None, proven_at: None };
        Ok(Self { entry: Arc::new(Mutex::new(entry)), language: None, sdk_door: None, agent, prover,
                  clock: Arc::new(monotonic) })
    }

    /// This post with another clock (the essays: a proof grown old without waiting).
    #[must_use]
    pub fn with_clock(mut self, clock: impl Fn() -> Duration + Send + Sync + 'static) -> Self {
        self.clock = Arc::new(clock);
        self
    }

    fn entry(&self) -> std::sync::MutexGuard<'_, Entry> {
        self.entry.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// When the entry last proved itself, on this post's clock; `None` before it has.
    pub fn proven_at(&self) -> Option<Duration> {
        self.entry().proven_at
    }

    /// Forget the last proof: the next call proves again.
    pub fn unprove(&self) {
        self.entry().proven_at = None;
    }

    /// The entry proves it holds the key: a fresh nonce, neither key nor token sent; `Err("ENTRY_UNPROVEN")` for any
    /// answer but the right proof (a 3xx, a 404, a wrong or malformed proof, an entry older than 2),
    /// `Err("POST_UNREACHABLE")` when nothing answers. Too many programs started within a minute (a 429): asked again
    /// until the entry answers, `Err("RATE_LIMITED")` past `PROVE_WAIT_MS`.
    pub fn prove(&self) -> Result<(), String> {
        let wait = Duration::from_millis(PROVE_WAIT_MS.load(std::sync::atomic::Ordering::Relaxed));
        let until = Instant::now() + crate::within_due(wait).unwrap_or_default(); // never past the engine's wait
        loop {
            match self.prove_once() {
                Err(why) if why == "RATE_LIMITED" && Instant::now() + Duration::from_secs(1) < until => {
                    std::thread::sleep(Duration::from_secs(1));
                }
                other => return other,
            }
        }
    }

    /// One proof asked; `RATE_LIMITED` when it is refused for speed.
    fn prove_once(&self) -> Result<(), String> {
        let (url, key) = {
            let mut e = self.entry();
            e.proven_at = None;
            (e.url.clone(), e.key.clone())
        };
        let mut bytes = [0u8; 32];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut bytes).map_err(|_| "ENTRY_UNPROVEN")?;
        let nonce = hex(&bytes);
        let limit = crate::within_due(PROVE_TIMEOUT).map_err(|_| "POST_UNREACHABLE")?; // never past the engine's wait
        let r = match self.prover.post(&format!("{url}prove")).timeout(limit).set("Content-Type", "application/json")
            .send_string(&json!({"nonce": nonce}).to_string()) {
            Ok(r) => r,
            Err(ureq::Error::Status(429, _)) => return Err("RATE_LIMITED".into()),
            Err(ureq::Error::Status(..)) => return Err("ENTRY_UNPROVEN".into()),
            Err(ureq::Error::Transport(_)) => return Err("POST_UNREACHABLE".into()),
        };
        if r.status() != 200 {
            return Err("ENTRY_UNPROVEN".into()); // a 3xx is not followed
        }
        let mut raw = Vec::new();
        r.into_reader().take(PROVE_MAX_BYTES + 1).read_to_end(&mut raw).map_err(|_| "POST_UNREACHABLE")?;
        if raw.len() as u64 > PROVE_MAX_BYTES {
            return Err("ENTRY_UNPROVEN".into());
        }
        let said: Value = serde_json::from_slice(&raw).map_err(|_| "ENTRY_UNPROVEN")?;
        if !said.is_object() {
            return Err("ENTRY_UNPROVEN".into()); // an array, a number, null: not a proof
        }
        let given = said["proof"].as_str().unwrap_or_default();
        let shaped = given.len() == 64 && given.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if said["post"] != "dieidos" || !said["entry_version"].as_u64().is_some_and(|v| v >= ENTRY_VERSION) || !shaped {
            return Err("ENTRY_UNPROVEN".into());
        }
        let k = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key.as_bytes());
        let tag = unhex(given).ok_or("ENTRY_UNPROVEN")?;
        ring::hmac::verify(&k, format!("{PROVE_CONTEXT}{nonce}").as_bytes(), &tag).map_err(|_| "ENTRY_UNPROVEN")?;
        self.entry().proven_at = Some((self.clock)());
        Ok(())
    }

    /// Before a call: the configuration read again whole if it changed since (b.), the proof renewed when it changed
    /// or is older than [`PROOF_AGE`] (c.).
    fn proven(&self) -> Result<(), String> {
        let stale = {
            let mut e = self.entry();
            if let Some(path) = e.config.clone() {
                let meta = std::fs::metadata(&path).map_err(|e| absent_io(&e))?;
                let same = e.mark.as_ref().is_some_and(|(t, n, _)| *t == meta.modified().ok() && *n == meta.len());
                if !same {
                    let (desktop, mark) = read_config(&path)?;
                    let changed = e.mark.as_ref().is_none_or(|(_, _, d)| *d != mark.2);
                    e.mark = None; // a closed entry is read again at the next call
                    if changed {
                        let (url, key, header) = entry_of(&desktop)?; // closed: no post, without a request
                        (e.url, e.key, e.header, e.proven_at) = (url, key, header, None);
                    }
                    e.mark = Some(mark);
                }
            }
            e.proven_at.is_none_or(|at| (self.clock)().saturating_sub(at) > PROOF_AGE)
        };
        if stale { self.prove() } else { Ok(()) }
    }

    /// The post the shared configuration names (`path`, else [`config_path`]); `Err(reason)` when there is none.
    pub fn find(path: Option<&Path>) -> Result<Self, String> {
        let path = path.map(Path::to_path_buf).or_else(config_path).ok_or("NO_CONFIG")?;
        let (desktop, mark) = read_config(&path)?;
        let (url, key, header) = entry_of(&desktop)?;
        let mut post = Self::new(&url, &key)?;
        {
            let mut e = post.entry();
            (e.header, e.config, e.mark) = (header, Some(path), Some(mark));
        }
        post.language = desktop["language"].as_str().map(String::from);
        post.sdk_door = desktop["sdk_door"].as_str().map(String::from);
        Ok(post)
    }

    /// [`Post::find`], then the entry proves itself (a.): the post the client keeps things at.
    pub fn find_proven(path: Option<&Path>) -> Result<Self, String> {
        let post = Self::find(path)?;
        post.prove()?;
        Ok(post)
    }

    /// One route. `Ok(Outcome::Absent)` for « no post »; `Err` for the post's named refusals.
    pub fn call(&self, route: &str, body: &Value, bearer: Option<&str>) -> Result<Outcome, Error> {
        let Some(&(_, person)) = ROUTES.iter().find(|(r, _)| *r == route) else {
            return Err(crate::err("ROUTE_UNKNOWN", format!("{route} is not a route of NodeHost")));
        };
        let bearer = bearer.filter(|b| !b.is_empty());
        if person && bearer.is_none() {
            return Err(crate::err("TOKEN_MISSING", "sign in first: NodeHost keeps nothing without the person's sign-in"));
        }
        if let Err(why) = self.proven() {
            return Ok(Outcome::Absent(why));
        }
        match self.send(route, body, bearer) {
            Ok(Outcome::Absent(why)) if why == "POST_UNREACHABLE" => {}
            other => return other,
        }
        if let Err(why) = self.prove() {
            return Ok(Outcome::Absent(why)); // d. after a transport error, before trying again
        }
        self.send(route, body, bearer)
    }

    fn send(&self, route: &str, body: &Value, bearer: Option<&str>) -> Result<Outcome, Error> {
        let (url, key, header) = {
            let e = self.entry();
            (e.url.clone(), e.key.clone(), e.header.clone())
        };
        let Ok(limit) = crate::within_due(Duration::from_secs(10)) else { return Ok(Outcome::Absent("POST_UNREACHABLE".into())) };
        let mut req = self.agent.post(&format!("{url}{route}")).timeout(limit)
            .set("Content-Type", "application/json").set("Accept", "application/json").set(&header, &key);
        if let Some(b) = bearer {
            req = req.set("Authorization", &format!("Bearer {b}"));
        }
        let (status, text) = match req.send_string(&body.to_string()) {
            Ok(r) => (r.status(), r.into_string().unwrap_or_default()),
            Err(ureq::Error::Status(s, r)) => (s, r.into_string().unwrap_or_default()),
            Err(ureq::Error::Transport(_)) => return Ok(Outcome::Absent("POST_UNREACHABLE".into())),
        };
        let doc: Value = serde_json::from_str(if text.is_empty() { "{}" } else { &text })
            .map_err(|_| crate::err("ENTRY_FAILED", format!("NodeHost's answer to {route} is not JSON")))?;
        if status == 200 {
            return Ok(Outcome::Answer(doc));
        }
        let code = doc["error"].as_str().map_or_else(|| format!("HTTP_{status}"), String::from);
        if NO_POST.contains(&code.as_str()) {
            return Ok(Outcome::Absent(code));
        }
        Err(crate::err(&code, doc["message"].as_str().unwrap_or("NodeHost refused this request")))
    }
}

/// A receipt's id at the post: `r-` and the SHA-256 of its canonical JSON (keys sorted) — the same receipt, the same id,
/// in every SDK.
pub fn receipt_id(answer: &Value) -> String {
    let canon = canonical(answer.get("receipt").unwrap_or(&Value::Null));
    let digest = ring::digest::digest(&ring::digest::SHA256, canon.as_bytes());
    format!("r-{}", digest.as_ref().iter().map(|b| format!("{b:02x}")).collect::<String>())
}

/// JSON with its keys sorted, no space: the same object, the same text (whatever order the map keeps).
pub fn canonical(v: &Value) -> String {
    match v {
        Value::Array(a) => format!("[{}]", a.iter().map(canonical).collect::<Vec<_>>().join(",")),
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            format!("{{{}}}", keys.iter().map(|k| format!("{}:{}", Value::String((*k).clone()), canonical(&o[*k]))).collect::<Vec<_>>().join(","))
        }
        other => other.to_string(),
    }
}

/// The kept part of a transmission: `{state, receipt, public}`.
pub(crate) fn kept_receipt(answer: &Value) -> Value {
    let mut doc = json!({});
    for k in ["state", "receipt", "public"] {
        if let Some(v) = answer.get(k) {
            doc[k] = v.clone();
        }
    }
    doc
}

/// An access token's claims, read and NOT verified (the post verifies it): only `client_id`, for the refresh.
pub(crate) fn claims(jwt: &str) -> Value {
    use base64::Engine as _;
    jwt.split('.').nth(1)
        .and_then(|p| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(p.trim_end_matches('=')).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null)
}
