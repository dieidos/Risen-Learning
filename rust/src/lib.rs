//! `risen-learning` — the open client of Risen Learning (Apache-2.0).
//!
//! The SDK carries trail operations over `blackboard.write` and `blackboard.read` at https://ai.dieidos.io.
//! Team decisions use the plugin separately.
//!
//! ```no_run
//! let client = risen_learning::Client::login(None, None)?;
//! let trail = client.trail("my-evaluation")?;
//! trail.write(1, Some(1.0))?;
//! let response = trail.decide()?;
//! trail.decide_receipt(&response["receipt"])?;
//! # Ok::<(), risen_learning::Error>(())
//! ```
//!
//! Sign-in: in a terminal, a code to type on the dieidos page (the device grant), by default; in a browser context,
//! the browser page, its answer on a local loopback (`--browser` on the command line). The door is
//! https://ai.dieidos.io (`DEFAULT_ENDPOINT`).

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

/// Dieidos: the receipt in lines, and the short API (`dd::parse`, `Client::dd_ask`, …).
pub mod dd;
/// The probes: a value's salted fingerprint and its shape, by the core every language shares (`core`).
pub mod probe;
/// `use_idea`: a probe on a function, and the session its passages are written in.
mod approvals;
mod code;
pub mod ideas;
/// `use_choice`: the passage to cooperation — the raised hand, the held function, the Choices that wait.
pub mod choice;
/// `use_map`: the Map of the code, its replay and its « what if ».
pub mod mapping;
/// The eight words, at the crate's root: `use_idea`, `use_choice`, `use_map`, and `Board`, the second level.
pub use choice::{use_choice, ChoiceRefused};
pub use ideas::{use_idea, Board, Held};
pub use mapping::{use_map, Simulation};
/// What a door reaches, in a build instrumented for coverage (feature `observe`).
mod observe;
mod code_roots;
mod map_lines;
#[doc(hidden)] // the command's own (`src/bin/risen-learning.rs`), not a word of the SDK
pub mod project;
/// Signing in to a cabinet: the same OAuth as the connector of mcp.dieidos.io (`Client::login`).
pub mod oauth;
mod application_permissions;
/// A firm's Traces in codes — `Client::traces`, the lines as records, columns or CSV.
pub mod traces;
/// The person's post on this computer: the store's bytes, the token, the lexicon and the receipts kept there.
pub mod post;
/// a person's own paths, held on this machine.
pub mod held_lanes;
/// `held-wire/1`: the one `.aimer` container a held request's bytes travel in (private plumbing).
mod held_wire;
// without a post, the sign-in kept in the secure store
pub mod kept_sign_in;
mod sign_in_at_post;
/// The data scientists' door: a trail, twelve parameters, no Verb and no Idea.
mod async_client;
pub use async_client::{AsyncClient, AsyncTrail};
pub mod trail;
pub use trail::{Ask, Moment, School, Trail, TrailReading, PARAMETERS};

/// The door's address (`endpoint`) when none is given.
pub const DEFAULT_ENDPOINT: &str = "https://ai.dieidos.io";
const PROTOCOL_VERSION: &str = "2025-06-18";

/// The two tools, as the door declares them.
pub const TOOLS: [&str; 2] = ["blackboard.write", "blackboard.read"];

/// A refusal: the door's code (`UNAUTHORIZED`, `OFFER_REFUSED`, `TOKENS_EXHAUSTED`, `TOO_FAST`,
/// `LEDGER_UNAVAILABLE`, `BUSY`, `ENGINE`, `CONTRIBUTION_THROUGH_DECIDE`), or this side's (`SESSION`, `TRANSPORT`,
/// `PROTOCOL`, `UNKNOWN_TOOL`, `NO_ANSWER`, `POST_ABSENT`), or the post's (`STORE_FULL`, `TOKEN_WRONG_FIRM`…).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub code: String,
    pub message: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for Error {}

/// The message of a TOO_FAST from an HTTP 429; the seconds the door asks to wait follow it, when it says so.
const TOO_MANY_CALLS: &str = "429: too many calls";
/// Whatever `Retry-After` says: one wait is never longer.
const LONGEST_WAIT: Duration = Duration::from_secs(65);

impl Error {
    /// For TOO_FAST from an HTTP 429: the wait the door asks for (`Retry-After`), when it says so.
    pub fn retry_after(&self) -> Option<Duration> {
        let rest = self.message.strip_prefix(TOO_MANY_CALLS)?.strip_prefix(", retry after ")?;
        rest.strip_suffix(" s")?.parse::<f64>().ok().filter(|s| s.is_finite()).map(|s| Duration::from_secs_f64(s.max(0.0)))
    }
}

/// A refusal the door names in its text: wholly a name (`ACCESS_REFUSED`) or a name and `:` (« SESSION_NOT_ATTACHED: … »).
fn named_refusal(said: &str) -> Option<&str> {
    let said = said.trim();
    let n = said.split_once(':').map_or(said, |(n, _)| n);
    (n.len() >= 3 && n.starts_with(|c: char| c.is_ascii_uppercase())
        && n.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')).then_some(n)
}

/// Said once, by the sign-in that is kept on this machine: what leaves with it, always the
/// same line, in the three languages. Not one of the SDK's words: crate-private.
pub(crate) const ENGINE_SENDS: &str = "Kept on this machine: map.simulate() and map.anticipate() now present the Map's call \
graph, and your trials' result shapes and verdicts, to the engine, in transit; never a value, a name or the code.";

thread_local! {
    /// the deadline of every request this thread makes — set by the engine's own thread alone
    /// (`map.simulate()`, `map.anticipate()`); unset anywhere else, where nothing changes.
    pub(crate) static DUE: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// `limit`, or what is left before this thread's deadline if less; past it, no request starts.
pub(crate) fn within_due(limit: Duration) -> Result<Duration, Error> {
    match DUE.with(Cell::get) {
        None => Ok(limit),
        Some(at) => at.checked_duration_since(Instant::now()).filter(|left| !left.is_zero()).map(|left| left.min(limit))
            .ok_or_else(|| err("TRANSPORT", "past the engine's wait: not sent")),
    }
}

fn err(code: &str, message: impl Into<String>) -> Error {
    Error { code: code.into(), message: message.into() }
}

/// An answer as the client gives it: without `type` and `reply_to`; an error alone is returned by its text, a refusal
/// alone by its name (`LANE_NOT_YOURS`) — `named = false` leaves it to the Dieidos module.
fn replied(mut a: Value, named: bool) -> Result<Value, Error> {
    if let Some(o) = a.as_object_mut() {
        o.remove("type");
        o.remove("reply_to");
        if o.len() == 1 {
            if let Some(m) = o.get("error") {
                return Err(err("ENGINE", m.as_str().unwrap_or_default()));
            }
        }
        // a refusal alone, or with its HTTP status (a school's `SCHOOL_RATE` 429, `SCHOOL_BUSY` 409): raised by its
        // name, never read as an answer — a school's declaration or day refused that way kept no block, silently, and
        // the next gesture went without it (/12; the Python SDK's `_answer` since)
        if named && o.keys().all(|k| k == "refused" || k == "status") {
            if let Some(r) = o.get("refused") {
                let why = match o.get("status") {
                    Some(s) => format!("the door refuses it ({s})"),
                    None => "the door refuses this lane".to_string(),
                };
                return Err(err(r.as_str().unwrap_or("REFUSED"), why));
            }
        }
    }
    Ok(a)
}

pub struct Client {
    door_refused: Option<Error>, // a RISEN_LEARNING_URL that names no door: said at the first call, nothing sent
    url: String,
    access_token: RefCell<Option<String>>,
    tokens: RefCell<Option<oauth::Tokens>>, // the OAuth tokens of `login`, renewed once on a 401
    agent: ureq::Agent,
    mcp_session: RefCell<Option<String>>,
    initialized: Cell<bool>,
    id: Cell<u64>,
    session: String,
    author: String,
    context: Option<String>,
    held: held_lanes::HeldLanes,
    max_waits: u32,
    wait: Box<dyn Fn(Duration) + Send>,
    pub answer_for: Duration,
    pub tokens_remaining: Cell<Option<u64>>,
    pub last_price: Cell<Option<u64>>,
    /// What the last call used (a path's request): `{text_in, text_out, engine_calls,
    /// engine_units}`; `last_price` is its metered price (an erasure is free).
    pub last_usage: RefCell<Option<Value>>,
    held_at: RefCell<PostSlot>, // the person's post on this computer
    kept: RefCell<Option<Box<dyn kept_sign_in::SignInKeychain + Send>>>, // without a post, the secure store
    place: Cell<Place>,
    post_from: RefCell<PostSlot>, // where the post is looked for again, once it was absent (a restart)
    spent: RefCell<std::collections::HashSet<String>>, // the refresh tokens this client used: never taken back from the post
}

/// Where this client's sign-in is kept.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Application,
    /// In this process's memory alone.
    Memory,
    /// In memory, the secure store having refused it: tried again at each renewal.
    Refused,
    /// Read from the secure store or kept there: its entry gone, a `logout`.
    Store,
    /// At the dieidos NodeHost of this computer.
    Post,
}

/// Whether a sign-in may be kept on this machine: read here alone, nothing asked. Where a NodeHost is installed, only the
/// Client it makes can tell: it keeps the sign-in, never the secure store.
pub(crate) fn sign_in_here(endpoint: &str) -> bool {
    match post::named() {
        None => false,
        Some(true) => true,
        Some(false) => kept_sign_in::held(&kept_sign_in::SystemSignInKeychain, endpoint, &oauth::fixed_client_id(None)),
    }
}

/// Where a client stands with the post of this computer.
#[derive(Clone)]
enum PostSlot {
    /// Not looked for yet: the shared configuration at this path, else `post::config_path()`.
    Look(Option<std::path::PathBuf>),
    /// This post, not checked yet.
    Given(post::Post),
    Found(post::Post),
    /// No post, and why (`NO_CONFIG`, `POST_UNCLAIMED`, `ENTRY_KEY_WRONG`, `NOT_USED`…).
    Absent(String),
}

/// Free text the personal door never takes (a fact, a question to a colleague, its answer): refused here, never sent.
const FREE_TEXT: [&str; 3] = ["fact", "ask_po", "answer"];

/// In a personal context, a free text is refused on this machine, by the name the door gives it, before it leaves
/// (zero retention review): the door would refuse it too, but only once the text had travelled.
fn free_text_refused(context: Option<&str>, content: &str) -> Result<(), Error> {
    if context != Some("personal") {
        return Ok(());
    }
    let kind = serde_json::from_str::<Value>(content).ok().and_then(|v| v["type"].as_str().map(str::to_owned));
    if kind.is_some_and(|k| FREE_TEXT.contains(&k.as_str())) {
        return Err(err("CONTRIBUTION_THROUGH_DECIDE", "a personal door takes no free text: nothing left this machine"));
    }
    Ok(())
}

/// On a firm's board the SDK door takes no contribution — it goes through Claude, consented by a decision.
/// The refusal comes back in `write`'s own answer: it is returned by its name, and nothing was written.
fn contribution_refused(written: Value) -> Result<Value, Error> {
    if written["answer"]["refused"] == "CONTRIBUTION_THROUGH_DECIDE" {
        return Err(err("CONTRIBUTION_THROUGH_DECIDE",
            "a contribution to a firm's board is made in Claude, with the dieidos plugin: nothing was written"));
    }
    Ok(written)
}

/// The door a client speaks to: `endpoint` given, else `RISEN_LEARNING_URL` (checked, `DOOR_REFUSED`), else
/// `DEFAULT_ENDPOINT`.
pub fn door(endpoint: Option<&str>) -> Result<String, Error> {
    if let Some(e) = endpoint.filter(|e| !e.is_empty()) {
        return oauth::checked_endpoint(e); // the same rule as the variable
    }
    match std::env::var(oauth::ENDPOINT_ENV) {
        Ok(named) if !named.is_empty() => oauth::checked_door(&named),
        _ => Ok(DEFAULT_ENDPOINT.to_string()),
    }
}

impl Client {
    /// Fresh browser sign-in for a registered application. Access stays in memory.
    pub fn login_application(client_id: &str, additional_scopes: &[&str], endpoint: Option<&str>) -> Result<Self, Error> {
        let scope = application_permissions::requested(oauth::SCOPES, client_id, additional_scopes)
            .ok_or_else(|| err("invalid_scope", "Invalid application client or permissions"))?;
        let target = door(endpoint)?;
        let meta = oauth::discover(&target)?;
        let tokens = oauth::browser_scoped(&meta, &oauth::open_in_browser, Duration::from_secs(300), Some(client_id), &scope)?;
        let mut client = Self::new(Some(tokens.access), Some(&target)).context("personal").no_post();
        client.place.set(Place::Application);
        client.held.disabled = true;
        approvals::person_changed();
        Ok(client)
    }

    /// `token`: the access token of your sign-in, the one `Client::login` holds; `endpoint`: the door's address
    /// (`RISEN_LEARNING_URL`, else `DEFAULT_ENDPOINT`, when `None`). A `RISEN_LEARNING_URL` that names no door is
    /// refused by name (`DOOR_REFUSED`) at the first call, before anything is sent.
    pub fn new(token: Option<String>, endpoint: Option<&str>) -> Self {
        let (endpoint, door_refused) = match door(endpoint) {
            Ok(e) => (e, None),
            Err(e) => (DEFAULT_ENDPOINT.to_string(), Some(e)),
        };
        Self {
            door_refused,
            url: format!("{}/mcp", endpoint.trim_end_matches('/')),
            access_token: RefCell::new(token),
            tokens: RefCell::new(None),
            agent: ureq::AgentBuilder::new().timeout(Duration::from_secs(120)).build(),
            mcp_session: RefCell::new(None),
            initialized: Cell::new(false),
            id: Cell::new(0),
            session: "default".into(),
            author: "sdk".into(),
            context: None,
            held: held_lanes::HeldLanes::default(),
            max_waits: 8,
            wait: Box::new(std::thread::sleep),
            answer_for: Duration::from_secs(5),
            tokens_remaining: Cell::new(None),
            last_price: Cell::new(None),
            last_usage: RefCell::new(None),
            held_at: RefCell::new(PostSlot::Look(None)),
            kept: RefCell::new(None),
            place: Cell::new(Place::Memory),
            post_from: RefCell::new(PostSlot::Look(None)),
            spent: RefCell::default(),
        }
    }

    /// Signed in to a cabinet by the same OAuth as the connector of mcp.dieidos.io — for the person, in their cabinet,
    /// on the lanes its agents write. `endpoint`: `DEFAULT_ENDPOINT` (https://ai.dieidos.io) when `None`. Sign-in: in a terminal, a code to type on the
    /// dieidos page (the device grant), by default — the page opens by itself when there is a screen; in a browser
    /// context, the browser page, its answer on a local loopback (`device: Some(false)`; `--browser` on the command line).
    pub fn login(endpoint: Option<&str>, device: Option<bool>) -> Result<Self, Error> {
        // the device page is said with its code first: the system's browser opens it without saying it again
        let open: &dyn Fn(&str) = if device.unwrap_or(true) { &oauth::system_open } else { &oauth::open_in_browser };
        Self::login_with(endpoint, device, &|line| println!("{line}"), open)
    }
    /// `login`, saying the device code with `say` and opening the page (the device page, or the consent page) with
    /// `open_url`; an opener that does nothing opens nothing.
    pub fn login_with(endpoint: Option<&str>, device: Option<bool>, say: &dyn Fn(&str), open_url: &dyn Fn(&str)) -> Result<Self, Error> {
        Self::login_as(endpoint, device, None, say, open_url)
    }
    /// `login_with`, as the public client `client_id`, else `RISEN_LEARNING_CLIENT_ID`, else `oauth::DEFAULT_CLIENT_ID`
    /// (`risen-learning-personal`); never a registration. The sign-in kept on this computer — by the
    /// dieidos NodeHost when it is installed here, else in the secure store (feature `secure-store`) — is found first and
    /// a sign-in is asked only when none is kept.
    pub fn login_as(endpoint: Option<&str>, device: Option<bool>, client_id: Option<&str>, say: &dyn Fn(&str), open_url: &dyn Fn(&str))
        -> Result<Self, Error> {
        Self::login_kept(endpoint, device, client_id, say, open_url, Some(Box::new(kept_sign_in::SystemSignInKeychain)))
    }
    /// The Client of the sign-in kept on this machine for the door, renewed by its
    /// refresh token if it must be; `Ok(None)` when none is kept or the door refuses it. Never a code to type, never a
    /// page opened: this is no sign-in, only the one kept. For `use_map()`'s door alone: not in the SDK's words.
    pub(crate) fn kept(endpoint: Option<&str>) -> Result<Option<Self>, Error> {
        let endpoint = door(endpoint)?;
        Self::kept_in(Box::new(kept_sign_in::SystemSignInKeychain), Self::new(None, Some(&endpoint)), &endpoint)
    }
    /// `kept`, with this secure store and this Client to look for a post with (the suites stand in for both).
    fn kept_in(chain: Box<dyn kept_sign_in::SignInKeychain + Send>, here: Self, endpoint: &str) -> Result<Option<Self>, Error> {
        let client_id = oauth::fixed_client_id(None);
        if here.local_post().is_some() {
            // the post keeps the sign-in, never the store; ended, its first call renews it
            let Some((t, _)) = sign_in_at_post::found(&here, &client_id, &oauth::discover(endpoint)?)? else { return Ok(None) };
            *here.kept.borrow_mut() = Some(chain);
            here.signed(t, Place::Post);
            return Ok(Some(here));
        }
        if here.post_silent() || !kept_sign_in::held(chain.as_ref(), endpoint, &client_id) {
            return Ok(None);
        }
        let meta = oauth::discover(endpoint)?;
        let mut found = kept_sign_in::load(chain.as_ref(), endpoint, &client_id, &meta);
        if let Some(t) = found.as_ref().filter(|t| t.access.is_empty()) {
            // a refused renewal: no door, and nothing asked (a sign-in is the person's gesture)
            found = kept_sign_in::renewed_kept_from_store(chain.as_ref(), endpoint, t, oauth::renewed).ok().flatten();
        }
        let Some(t) = found else { return Ok(None) };
        let client = Self::new(None, Some(endpoint));
        *client.kept.borrow_mut() = Some(chain);
        client.signed(t, Place::Store);
        Ok(Some(client))
    }
    /// These tokens serve this client from now on, kept at `place`.
    fn signed(&self, tokens: oauth::Tokens, place: Place) {
        *self.access_token.borrow_mut() = Some(tokens.access.clone());
        *self.tokens.borrow_mut() = Some(tokens);
        self.place.set(place);
    }
    /// Signed in: tokens held (a renewal that met a `logout` leaves none, C4).
    pub(crate) fn signed_in(&self) -> bool {
        self.tokens.borrow().is_some()
    }
    /// `login_as` with this secure store for the kept sign-in (`None`: memory only). With a post here, the post keeps the
    /// sign-in and the secure store is not used.
    pub fn login_kept(endpoint: Option<&str>, device: Option<bool>, client_id: Option<&str>, say: &dyn Fn(&str),
        open_url: &dyn Fn(&str), keychain: Option<Box<dyn kept_sign_in::SignInKeychain + Send>>) -> Result<Self, Error> {
        let endpoint = door(endpoint)?;
        let endpoint = endpoint.as_str();
        Self::new(None, Some(endpoint)).login_here(device, &oauth::fixed_client_id(client_id), say, open_url, keychain)
    }
    /// `login_kept`, with this Client to look for a post with (the suites stand in for it).
    fn login_here(self, device: Option<bool>, client_id: &str, say: &dyn Fn(&str), open_url: &dyn Fn(&str),
        keychain: Option<Box<dyn kept_sign_in::SignInKeychain + Send>>) -> Result<Self, Error> {
        let client = self;
        let endpoint = client.endpoint();
        let endpoint = endpoint.as_str();
        let post = client.local_post().is_some();
        let silent = client.post_silent(); // the post's to keep: never in the secure store in its place
        *client.kept.borrow_mut() = keychain.filter(|c| kept_sign_in::available(c.as_ref()));
        let has_chain = !post && !silent && client.kept.borrow().is_some();
        let meta = oauth::discover(endpoint)?; // the renewal goes where the door says, never where an entry says
        let (mut found, ended) = if post {
            sign_in_at_post::found(&client, client_id, &meta)?.map_or((None, false), |(t, ended)| (Some(t), ended))
        } else if has_chain {
            let t = client.kept.borrow().as_ref().and_then(|c| kept_sign_in::load(c.as_ref(), endpoint, client_id, &meta));
            let ended = t.as_ref().is_some_and(|t| t.access.is_empty()); // kept by its refresh token alone
            (t, ended)
        } else {
            (None, false)
        };
        if let Some(t) = found.as_ref().filter(|_| ended) {
            // renewed now, and kept again — once on this machine: another process may renew the same entry at the same moment
            let renewed = if post {
                sign_in_at_post::renewed(&client, t)
            } else {
                let kept = client.kept.borrow();
                kept_sign_in::renewed_kept_from_store(kept.as_ref().expect("a secure store").as_ref(), endpoint, t, oauth::renewed)
            };
            found = match renewed {
                Ok(t) => t, // `None`: erased meanwhile (a `logout`), asked anew below
                Err(e) => {
                    if oauth::refused_by_the_door(&e) {
                        say("The kept sign-in was refused by the door: sign in again."); // said before the code to type
                    }
                    if !oauth::someone_here() {
                        return Err(e); // nobody to see a code: the error, no new sign-in asked
                    }
                    None
                }
            };
        }
        if let Some(t) = found {
            client.signed(t, if post { Place::Post } else { Place::Store });
            if post {
                say(ENGINE_SENDS); // found without a code to type: what leaves with it is said all the same
            }
            return Ok(client); // the kept sign-in: renewed by its refresh token at the first refusal
        }
        if oauth::door_origin(endpoint) != oauth::door_origin(DEFAULT_ENDPOINT) {
            say(&format!("service: {}", oauth::door_origin(endpoint))); // where the person signs in, said with the code
        }
        let tokens = if device.unwrap_or(true) {
            oauth::device_login_opening(&meta, say, open_url, Some(client_id))?
        } else {
            oauth::browser_login(&meta, open_url, Duration::from_secs(300), Some(client_id))?
        };
        approvals::person_changed(); // no yes read for who was signed in before
        client.signed(tokens, if post { Place::Post } else if has_chain { Place::Refused } else { Place::Memory });
        // with a post here, the token is kept there; without one, in the secure store; without either, in memory
        client.keep_token()?;
        if matches!(client.place.get(), Place::Post | Place::Store) {
            say(ENGINE_SENDS); // the gesture says, once, what will leave with it
        } else if silent {
            say(sign_in_at_post::NOT_ANSWERING);
        } else {
            let fits = client.tokens.borrow().as_ref().is_some_and(kept_sign_in::fits);
            say(if has_chain && !fits {
                "The sign-in is too long for the secure store: it stays in this process's memory."
            } else if has_chain {
                "The secure store refused to keep the sign-in: it stays in this process's memory."
            } else {
                "No secure store on this machine: the sign-in stays in this process's memory."
            });
        }
        Ok(client)
    }

    /// The session this client writes in (`session_id`).
    pub fn session_id(&self) -> &str {
        &self.session
    }
    /// Who this client writes as (`author`).
    pub fn author_id(&self) -> &str {
        &self.author
    }

    /// The session your paths use (`session_id`).
    pub fn session(mut self, session: &str) -> Self {
        self.session = session.into();
        self
    }
    /// Who writes (`author`).
    pub fn author(mut self, author: &str) -> Self {
        self.author = author.into();
        self
    }
    /// `"personal"`: your paths are your own, on your account's space (a personal sign-in on ai.dieidos.io,
    /// `Client::login(None, None)?.context("personal")`). Each path's request then carries it.
    pub fn context(mut self, context: &str) -> Self {
        self.context = Some(context.to_string()).filter(|c| !c.is_empty());
        self
    }
    /// where this client's personal paths are held (the secure store and `~/.risen-learning/lanes` by
    /// default; stand-ins in tests).
    pub fn held_lanes(mut self, held: held_lanes::HeldLanes) -> Self {
        if self.place.get() != Place::Application { self.held = held; }
        self
    }
    /// The context each path's request carries, if any.
    pub fn context_id(&self) -> Option<&str> {
        self.context.as_deref()
    }
    /// How many times a call refused for speed (TOO_FAST, HTTP 429) waits and is sent again — a refused call did
    /// nothing (8 by default).
    pub fn max_waits(mut self, max_waits: u32) -> Self {
        self.max_waits = max_waits;
        self
    }
    /// How a call refused for speed waits before it is sent again (`std::thread::sleep` by default).
    #[doc(hidden)]
    pub fn waiting_with(mut self, wait: impl Fn(Duration) + Send + 'static) -> Self {
        self.wait = Box::new(wait);
        self
    }

    // ── the two tools, as declared ─────────────────────────────────────────────────────
    /// `blackboard.write(session_id, author, content, space)`: a request (a non-string `content` is sent
    /// as its JSON text); the acknowledgement `{ok, ack: {seq}}`.
    pub fn write(&self, content: Value, session: Option<&str>) -> Result<Value, Error> {
        let held = |v: &Value| v["held"] == true;
        let (content, is_held) = match content {
            Value::String(s) => {
                let h = serde_json::from_str::<Value>(&s).is_ok_and(|v| held(&v));
                (s, h)
            }
            v => (v.to_string(), held(&v)),
        };
        // held-wire/1: the bridge of the public `HeldLanes::ask` / `consolidate` (their `send` takes the JSON alone);
        // the container goes with a held request only, never with another write made first
        let aimer = if is_held { held_wire::outgoing() } else { None };
        let (written, blob) = self.write_held(content, session, aimer)?;
        if let Some(b) = blob {
            held_wire::incoming(b);
        }
        Ok(written)
    }
    /// `write`, with a held gesture's container (`aimer`, base64 once: no JSON escape in its alphabet) and the result's
    /// container back (its resource blob).
    fn write_held(&self, content: String, session: Option<&str>, aimer: Option<String>) -> Result<(Value, Option<String>), Error> {
        free_text_refused(self.context.as_deref(), &content)?;
        let mut args = json!({"session_id": session.unwrap_or(&self.session), "author": self.author,
            "content": content, "space": "public"});
        if let Some(aimer) = aimer {
            args["aimer"] = Value::String(aimer);
        }
        let (written, blob) = self.call_blob(TOOLS[0], args)?;
        Ok((contribution_refused(written)?, blob))
    }
    /// A held gesture (`held-wire/1`): its JSON written with its container; its answer, always in `write`'s own result
    /// (§ 3), and the answer's container.
    pub(crate) fn request_held(&self, req: Value, container: Option<Vec<u8>>) -> Result<(Value, Option<Vec<u8>>), Error> {
        self.request_held_in(req, None, container)
    }
    /// `request_held`, in another session (a store is named by its session).
    fn request_held_in(&self, req: Value, session: Option<&str>, container: Option<Vec<u8>>) -> Result<(Value, Option<Vec<u8>>), Error> {
        let (written, blob) = self.write_held(req.to_string(), session, container.as_deref().map(held_wire::to_text))?;
        if !written["answer"].is_object() {
            return Err(err("NO_ANSWER", "a held gesture is answered in the result of `write`: none came back"));
        }
        Ok((replied(written["answer"].clone(), true)?, blob.as_deref().map(|b| held_wire::from_text(b, held_wire::ANSWER.bytes)).transpose()?))
    }
    /// Code → Harness (act III): a signal of the code — a CI run, a production error — written on the board as a FACT,
    /// tied to its PR and its agent (`about`). A fact is NOT a verdict: it alerts, and never moves a lane's word. On a
    /// firm's board, a contribution, written in Claude with the plugin: the SDK door refuses it there
    /// (`CONTRIBUTION_THROUGH_DECIDE`), a trial door too.
    pub fn fact(&self, source: &str, signal: &str, about: Map<String, Value>) -> Result<Value, Error> {
        let mut content = json!({"type": "fact", "source": source, "signal": signal});
        for (k, v) in about {
            content[k] = v;
        }
        self.write(content, None)
    }
    /// `blackboard.read(session_id)`: the session's entries — each request written and its answer. A firm's board
    /// not yet attached is refused by name (`SESSION_NOT_ATTACHED`): it is attached in Claude, with the plugin.
    pub fn read(&self, session: Option<&str>) -> Result<Value, Error> {
        self.call(TOOLS[1], json!({"session_id": session.unwrap_or(&self.session)}))
    }

    /// A request, run: written, then its answer read back by `reply_to` (without `type` and `reply_to`).
    pub fn request(&self, req: Value, session: Option<&str>) -> Result<Value, Error> {
        let named = req["type"] != "dieidos"; // a Dieidos refusal stays dd's
        let written = self.write(req, session)?;
        // a door that answers in `write`'s own result (ai.dieidos.io: a person's lanes, a firm's board) is read there
        if written["answer"].is_object() {
            return replied(written["answer"].clone(), named);
        }
        let seq = written["ack"]["seq"].clone();
        let deadline = Instant::now() + within_due(self.answer_for)?; // never past the engine's wait
        loop {
            let entries = self.read(session)?;
            for e in entries["entries"].as_array().into_iter().flatten() {
                if e["author"] == "trust" && e["content"]["reply_to"] == seq {
                    return replied(e["content"].clone(), named);
                }
            }
            if Instant::now() >= deadline {
                return Err(err("NO_ANSWER", format!("no answer to request {seq}")));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The firm's Traces in codes, every page followed (the request `traces` of the team's door).
    /// `sealed_before`: only the lines sealed before this instant, UTC milliseconds ([`traces::instant_ms`] reads an
    /// ISO string) — the « as of » of a retro-test; `page`: lines per page (5000 when `None`). The firm's direction
    /// alone may ask (`TRACES_DIRECTION_ONLY`); codes only ever come back, never a text.
    pub fn traces(&self, sealed_before: Option<i64>, page: Option<u32>, session: Option<&str>) -> Result<traces::Traces, Error> {
        traces::follow(|req| self.request(req, session), sealed_before, page.unwrap_or(traces::PAGE))
    }

    /// A path: one person (`token`) on one task (`idea`).
    pub fn lane<'a>(&'a self, token: &str, idea: &str) -> Lane<'a> {
        Lane { client: self, token: token.into(), idea: idea.into() }
    }
    /// the engine's consolidation of your own held paths (`(token, idea)`, 1 to 32), in transit: the engine rebuilds the
    /// memories from their bytes, gives the forms and keeps nothing. Personal paths only.
    pub fn consolidate(&self, paths: &[(&str, &str)]) -> Result<Value, Error> {
        if self.context.as_deref() != Some("personal") {
            return Err(err("NOT_HELD", "only a person's own paths are consolidated in transit"));
        }
        self.held.consolidate_held(&self.url, &self.session, paths, Box::new(|mut req, out| {
            req["context"] = json!("personal");
            self.request_held(req, out)
        }))
    }
    /// Stores, each named by its session.
    pub fn store(&self) -> Store<'_> {
        Store { client: self }
    }

    // ── the post on this computer (NODEHOST-PERSONNEL § 11.5) ─────────────────────────────────
    /// Keep things at this post (`post::Post::find`), not at the one this computer names.
    pub fn with_post(self, post: post::Post) -> Self {
        self.looking_at(PostSlot::Given(post))
    }
    /// Look for the post in the shared configuration at `path` (in place of `DIEIDOS_DESKTOP_CONFIG`).
    pub fn post_config(self, path: impl Into<std::path::PathBuf>) -> Self {
        self.looking_at(PostSlot::Look(Some(path.into())))
    }
    /// Never keep anything at a post: the default (the sealed bytes come back, the token stays in memory).
    pub fn no_post(self) -> Self {
        self.looking_at(PostSlot::Absent("NOT_USED".into()))
    }
    fn looking_at(self, slot: PostSlot) -> Self {
        if self.place.get() == Place::Application { return self; }
        *self.post_from.borrow_mut() = slot.clone();
        *self.held_at.borrow_mut() = slot;
        self
    }
    /// The post, looked for again if it was absent (a restart); why, when it is still.
    pub(crate) fn post_now(&self) -> Result<post::Post, String> {
        if matches!(&*self.held_at.borrow(), PostSlot::Absent(_)) {
            *self.held_at.borrow_mut() = self.post_from.borrow().clone();
        }
        self.local_post().ok_or_else(|| self.post_absent().unwrap_or_default())
    }
    /// A NodeHost is installed here and does not answer now.
    fn post_silent(&self) -> bool {
        self.post_absent().is_some_and(|why| post::SILENT.contains(&why.as_str()))
    }
    /// The post of this computer, found on first use (its `health`), or `None`. A post not yet claimed is said once on
    /// stderr (sign in from the dieidos icon), then it is as no post.
    fn local_post(&self) -> Option<post::Post> {
        let slot = std::mem::replace(&mut *self.held_at.borrow_mut(), PostSlot::Absent(String::new()));
        let next = match slot {
            PostSlot::Look(path) => match post::Post::find_proven(path.as_deref()) {
                Ok(p) => Self::checked(p),
                Err(why) => PostSlot::Absent(why),
            },
            PostSlot::Given(p) => Self::checked(p),
            other => other,
        };
        let found = if let PostSlot::Found(p) = &next { Some(p.clone()) } else { None };
        *self.held_at.borrow_mut() = next;
        found
    }
    fn checked(p: post::Post) -> PostSlot {
        match p.call("health", &json!({}), None) {
            Ok(post::Outcome::Answer(h)) if h["firm"].is_null() => {
                eprintln!("dieidos : ce poste n'est pas encore à vous — connectez-vous depuis l'icône dieidos ; en attendant, rien n'est gardé sur cet ordinateur.");
                PostSlot::Absent("POST_UNCLAIMED".into())
            }
            Ok(post::Outcome::Answer(_)) => PostSlot::Found(p),
            Ok(post::Outcome::Absent(why)) => PostSlot::Absent(why),
            Err(e) => PostSlot::Absent(e.code), // a refusal at `health`: no post to keep things in
        }
    }
    /// Why there is no post (`NO_CONFIG`, `ENTRY_CLOSED`, `POST_UNCLAIMED`, `ENTRY_KEY_WRONG`…), or `None` when there is
    /// one. Looks for it if it was not looked for yet.
    pub fn post_absent(&self) -> Option<String> {
        self.local_post();
        match &*self.held_at.borrow() {
            PostSlot::Absent(why) => Some(why.clone()),
            _ => None,
        }
    }
    /// One route of the post with this person's token; `Ok(None)` without a post. The post's refusals are
    /// returned by their name; an expired access token is renewed once, by its refresh token.
    pub fn held(&self, route: &str, body: Value) -> Result<Option<Value>, Error> {
        let Some(p) = self.local_post() else { return Ok(None) };
        for attempt in 0..2 {
            let bearer = self.access_token.borrow().clone();
            match p.call(route, &body, bearer.as_deref()) {
                Ok(post::Outcome::Answer(v)) => return Ok(Some(v)),
                Ok(post::Outcome::Absent(why)) => {
                    *self.held_at.borrow_mut() = PostSlot::Absent(why); // gone, or restarted: no post from now on
                    return Ok(None);
                }
                Err(e) if e.code == "TOKEN_REFUSED" && attempt == 0 && route != "token/put"
                    && self.tokens.borrow().as_ref().is_some_and(|t| t.refresh.is_some()) => {
                    self.renew().map_err(|_| e)?; // under the lock when the post keeps the sign-in
                }
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }
    /// A route that lives at a post alone: `POST_ABSENT` without one.
    fn at_post(&self, route: &str, body: Value) -> Result<Value, Error> {
        self.held(route, body)?.ok_or_else(|| err("POST_ABSENT", format!(
            "dieidos NodeHost keeps this, and there is none here ({})", self.post_absent().unwrap_or_default())))
    }
    /// The signed-in tokens kept at the post; without a post, in the secure store; in memory alone
    /// when neither keeps them.
    fn keep_token(&self) -> Result<(), Error> {
        let Some(t) = self.tokens.borrow().clone() else { return Ok(()) };
        if self.place.get() == Place::Post {
            return sign_in_at_post::keep(self, &t);
        }
        if self.place.get() == Place::Refused {
            let endpoint = self.endpoint();
            if self.kept.borrow().as_ref().is_some_and(|c| kept_sign_in::save(c.as_ref(), &endpoint, &t)) {
                self.place.set(Place::Store);
            }
        }
        Ok(())
    }
    /// The door's address, as given to `new` (without its `/mcp`).
    pub(crate) fn endpoint(&self) -> String {
        self.url.trim_end_matches("/mcp").to_string()
    }
    /// Forget the sign-in: it leaves memory, the post and the secure store, and ends at the door. True if the post or the
    /// secure store held one; `LOGOUT_INCOMPLETE` when one of them may still keep it.
    pub fn logout(&self) -> Result<bool, Error> {
        let mine = self.tokens.borrow_mut().take();
        self.forget_in_memory();
        if self.place.get() == Place::Application { return Ok(false); }
        let held = sign_in_at_post::forget(self, mine);
        approvals::person_changed(); // an answer read meanwhile does not serve either
        held
    }
    /// `logout` of the sign-in kept on this computer for the door, without signing in first (the command line's).
    pub(crate) fn sign_out(endpoint: Option<&str>) -> Result<bool, Error> {
        let client = Self::new(None, Some(&door(endpoint)?));
        *client.kept.borrow_mut() = Some(Box::new(kept_sign_in::SystemSignInKeychain));
        client.logout()
    }
    fn forget_in_memory(&self) {
        *self.tokens.borrow_mut() = None;
        *self.access_token.borrow_mut() = None;
        *self.mcp_session.borrow_mut() = None;
        self.initialized.set(false);
        approvals::person_changed();
    }
    /// The sign-in the post keeps (`token/get`, the entry key alone), renewed by its refresh token when the access token
    /// has expired; the context is `personal`. `endpoint`: `DEFAULT_ENDPOINT` when `None`; `post`: the one this computer names when
    /// `None`. `POST_ABSENT` without a post; `TOKEN_ABSENT` when it keeps none — then sign in (`Client::login`).
    pub fn resume(endpoint: Option<&str>, post: Option<post::Post>) -> Result<Self, Error> {
        Self::resume_in(Box::new(kept_sign_in::SystemSignInKeychain), endpoint, post)
    }
    /// `resume`, with this secure store for `logout` to empty too (the suites stand in for it).
    fn resume_in(chain: Box<dyn kept_sign_in::SignInKeychain + Send>, endpoint: Option<&str>, post: Option<post::Post>) -> Result<Self, Error> {
        let endpoint = door(endpoint)?;
        let endpoint = endpoint.as_str();
        let absent = |why: String| err("POST_ABSENT", if post::SILENT.contains(&why.as_str()) {
            format!("dieidos NodeHost does not answer ({why}): start it, then try again")
        } else {
            format!("no dieidos NodeHost on this computer ({why}): sign in (Client::login)")
        });
        let p = match post {
            Some(p) => p,
            None => post::Post::find(None).map_err(absent)?,
        };
        let kept = match p.call("token/get", &json!({}), None)? {
            post::Outcome::Answer(v) => v,
            post::Outcome::Absent(why) => return Err(absent(why)),
        };
        let access = kept["access_token"].as_str().unwrap_or_default().to_string();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64();
        let expired = kept["expires_at"].as_f64().unwrap_or(0.0) <= now + 30.0;
        let client = Self::new(Some(access.clone()), Some(endpoint)).context("personal").with_post(p);
        client.place.set(Place::Post);
        *client.kept.borrow_mut() = Some(chain);
        if let Some(refresh) = kept["refresh_token"].as_str() {
            match oauth::discover(endpoint) {
                Ok(meta) => {
                    *client.tokens.borrow_mut() = Some(oauth::Tokens {
                        access: access.clone(), refresh: Some(refresh.into()),
                        client_id: post::claims(&access)["client_id"].as_str().unwrap_or_default().into(),
                        token_endpoint: meta["token_endpoint"].as_str().unwrap_or_default().into(),
                        resource: meta["resource"].as_str().map(String::from),
                    });
                }
                Err(_) if expired => return Err(err("UNAUTHORIZED", "the kept sign-in has expired and the door cannot renew it: sign in again")),
                Err(_) => {} // still valid: it serves until it expires, then a new sign-in
            }
        }
        if expired {
            let t = client.tokens.borrow().clone().ok_or_else(|| err("UNAUTHORIZED", "the kept sign-in has expired: sign in again"))?;
            let ended = || err("UNAUTHORIZED", "the kept sign-in has ended: sign in again");
            let t = sign_in_at_post::renewed(&client, &t).map_err(|e| if e.code == "POST_ABSENT" { e } else { ended() })?;
            client.signed(t.ok_or_else(ended)?, Place::Post);
        }
        Ok(client)
    }
    /// The personal lexicon (A3 bis) kept at the post; `None` without a post, or when it keeps none yet.
    pub fn lexicon(&self) -> Result<Option<Value>, Error> {
        match self.held("lexicon/get", json!({})) {
            Ok(v) => Ok(v.map(|v| v["lexicon"].clone())),
            Err(e) if e.code == "LEXICON_ABSENT" => Ok(None),
            Err(e) => Err(e),
        }
    }
    /// Keep the personal lexicon at the post (one JSON object, replaced whole): `{size, digest}`, or `None` without a post.
    pub fn keep_lexicon(&self, lexicon: Value) -> Result<Option<Value>, Error> {
        self.held("lexicon/put", json!({"lexicon": lexicon}))
    }
    /// Keep a transmitted receipt at the post (`Lane::transmit` does): its id ([`post::receipt_id`]), or `None` without
    /// a post. Kept twice, it is the same one: `RECEIPT_EXISTS` is no error.
    pub fn keep_receipt(&self, answer: &Value) -> Result<Option<String>, Error> {
        if self.local_post().is_none() {
            return Ok(None);
        }
        let id = post::receipt_id(answer);
        match self.held("receipts/put", json!({"id": id, "receipt": post::kept_receipt(answer)})) {
            Ok(v) => Ok(v.map(|_| id)),
            Err(e) if e.code == "RECEIPT_EXISTS" => Ok(Some(id)),
            Err(e) => Err(e),
        }
    }
    /// The receipts kept at the post: `[{id, size, stored_at}]` (`POST_ABSENT` without a post).
    pub fn receipts(&self) -> Result<Value, Error> {
        Ok(self.at_post("receipts/list", json!({}))?["receipts"].clone())
    }
    /// The kept receipt `id`: `{state, receipt, public}` (`RECEIPT_UNKNOWN` when the post has none).
    pub fn receipt(&self, id: &str) -> Result<Value, Error> {
        Ok(self.at_post("receipts/get", json!({"id": id}))?["receipt"].clone())
    }

    /// One of the two tools, by name; any other name (`blackboard.decide`, `blackboard.deliberate` among them) is
    /// refused here, before the wire (`UNKNOWN_TOOL`).
    /// `TOO_FAST` is waited out and sent again, up to `max_waits` times: at the start of the next second when the door
    /// counts per clock second, after `Retry-After` (or 1, 2, 4… s, at most 30) when it answers HTTP 429. A call
    /// refused for speed did nothing and costs no token.
    pub fn call(&self, tool: &str, args: Value) -> Result<Value, Error> {
        self.call_blob(tool, args).map(|(v, _)| v)
    }
    /// A signed-in client (a refresh token) whose access token is a JWT near its end.
    fn near_its_end(&self) -> bool {
        self.tokens.borrow().as_ref().is_some_and(|t| t.refresh.is_some())
            && self.access_token.borrow().as_deref().is_some_and(|a| oauth::expires_within(a, oauth::RENEW_BEFORE_S))
    }

    /// Renews the access token, once, by its refresh token. Another process may have renewed already: its tokens, not
    /// a second renewal (the door would revoke the family); else renewed once on this machine, under the kept
    /// sign-in's lock.
    fn renew(&self) -> Result<(), Error> {
        let current = self.tokens.borrow().clone().unwrap();
        // why, in the text alone — the door refused the refresh token (`invalid_grant`), or no answer could be
        // read (`transport`: a cut, a 5xx, a timeout); no refresh token, nothing
        let ended = |e: Error| {
            if e.code == "POST_ABSENT" {
                return e; // the NodeHost does not answer: nothing was spent, the sign-in has not ended
            }
            // one rule for the erasure and for the text: the door's refusal as `refused_by_the_door` reads it
            let cause = if oauth::refused_by_the_door(&e) {
                " (invalid_grant)"
            } else if e.code == "UNAUTHORIZED" {
                ""
            } else {
                " (transport)"
            };
            err("UNAUTHORIZED", format!("the session ended{cause}: Client::login again"))
        };
        let t = match (self.place.get(), self.kept.borrow().as_ref()) {
            (Place::Post, _) => sign_in_at_post::renewed(self, &current),
            (Place::Store, Some(c)) => kept_sign_in::renewed_kept_from_store(c.as_ref(), &self.endpoint(), &current, oauth::renewed),
            (Place::Refused, Some(c)) => kept_sign_in::renewed_kept(c.as_ref(), &self.endpoint(), &current, oauth::renewed).map(Some),
            _ => oauth::renewed(&current).map(Some),
        }.map_err(ended)?;
        let Some(t) = t else {
            // a logout on this machine: the tokens are forgotten here too, nothing else is touched
            self.forget_in_memory();
            self.place.set(Place::Memory);
            return Err(err("UNAUTHORIZED", "the session ended (erased on this machine): Client::login again"));
        };
        approvals::renewed_for(&current.access, &t.access);
        *self.access_token.borrow_mut() = Some(t.access.clone());
        *self.tokens.borrow_mut() = Some(t);
        self.initialized.set(false);
        *self.mcp_session.borrow_mut() = None;
        Ok(()) // kept already, under the lock
    }

    /// `call`, with the result's `.aimer` resource blob when one came back (`held-wire/1`).
    fn call_blob(&self, tool: &str, args: Value) -> Result<(Value, Option<String>), Error> {
        if !TOOLS.contains(&tool) {
            return Err(err("UNKNOWN_TOOL", format!("{tool} is not one of the two tools")));
        }
        let mut waits = 0u32;
        // one renewal per call, whether the expired token is met at the first send or after a wait (a 429 waited out
        // past the token's end); and, once per call, a token near its end renewed before it is sent
        let mut renewed = false;
        let mut early = false;
        loop {
            if !early && self.near_its_end() {
                early = true;
                self.renew()?;
            }
            match self.call_once(tool, &args) {
                Err(e) if e.code == "UNAUTHORIZED" && !renewed && self.tokens.borrow().is_some() => {
                    renewed = true;
                    self.renew()?;
                }
                Err(e) if e.code == "TOO_FAST" && waits < self.max_waits => {
                    let pause = if let Some(after) = e.retry_after() {
                        after.min(LONGEST_WAIT)
                    } else if e.message.starts_with(TOO_MANY_CALLS) {
                        Duration::from_secs(2u64.pow(waits.min(5)).min(30))
                    } else {
                        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
                        Duration::from_millis(1020 - u64::from(now.subsec_millis()))
                    };
                    (self.wait)(pause);
                    waits += 1;
                }
                other => return other,
            }
        }
    }

    // ── the wire ───────────────────────────────────────────────────────────────────────
    fn next_id(&self) -> u64 {
        self.id.set(self.id.get() + 1);
        self.id.get()
    }

    fn post(&self, body: Value) -> Result<(Option<Value>, Option<String>), Error> {
        if let Some(e) = &self.door_refused {
            return Err(err(&e.code, e.message.clone()));
        }
        let limit = within_due(Duration::from_secs(120))?;
        let mut req = self.agent.post(&self.url)
            .timeout(limit)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json, text/event-stream");
        if let Some(k) = self.access_token.borrow().as_deref() {
            req = req.set("Authorization", &format!("Bearer {k}"));
        }
        if let Some(s) = self.mcp_session.borrow().as_deref() {
            req = req.set("mcp-session-id", s);
        }
        let resp = match req.send_string(&body.to_string()) {
            Ok(r) => r,
            Err(ureq::Error::Status(401, _)) => return Err(err("UNAUTHORIZED", "the sign-in was refused")),
            Err(ureq::Error::Status(429, r)) => {
                // the door counts calls per window: the seconds it asks to wait, when it says so
                let after = r.header("Retry-After").and_then(|v| v.trim().parse::<f64>().ok()).filter(|s| s.is_finite());
                return Err(err("TOO_FAST", match after {
                    Some(s) => format!("{TOO_MANY_CALLS}, retry after {} s", s.max(0.0)),
                    None => TOO_MANY_CALLS.to_string(),
                }));
            }
            Err(ureq::Error::Status(code, _)) => return Err(err("TRANSPORT", format!("HTTP {code}"))),
            Err(e) => return Err(err("TRANSPORT", e.to_string())),
        };
        let session = resp.header("mcp-session-id").map(str::to_string);
        let sse = resp.content_type() == "text/event-stream";
        let raw = resp.into_string().map_err(|e| err("TRANSPORT", e.to_string()))?;
        if raw.trim().is_empty() {
            return Ok((None, session));
        }
        let text = if sse {
            raw.lines().filter_map(|l| l.strip_prefix("data:")).map(str::trim).rfind(|d| !d.is_empty())
                .unwrap_or("").to_string()
        } else {
            raw
        };
        if text.is_empty() {
            return Ok((None, session));
        }
        serde_json::from_str(&text).map(|v| (Some(v), session)).map_err(|e| err("TRANSPORT", e.to_string()))
    }

    fn open(&self) -> Result<(), Error> {
        self.initialized.set(false);
        *self.mcp_session.borrow_mut() = None;
        let (msg, session) = self.post(json!({"jsonrpc": "2.0", "id": self.next_id(), "method": "initialize",
            "params": {"protocolVersion": PROTOCOL_VERSION, "capabilities": {},
                       "clientInfo": {"name": "risen-learning-rust", "version": env!("CARGO_PKG_VERSION")}}}))?;
        if msg.is_none_or(|m| m.get("error").is_some()) {
            return Err(err("SESSION", "the server refused the session"));
        }
        *self.mcp_session.borrow_mut() = session;
        self.post(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        self.initialized.set(true);
        Ok(())
    }

    fn call_once(&self, tool: &str, args: &Value) -> Result<(Value, Option<String>), Error> {
        if !self.initialized.get() {
            self.open()?;
        }
        let (msg, _) = self.post(json!({"jsonrpc": "2.0", "id": self.next_id(), "method": "tools/call",
            "params": {"name": tool, "arguments": args}}))?;
        let mut msg = msg.ok_or_else(|| err("TRANSPORT", "an empty answer to a tool call"))?;
        if let Some(e) = msg.get("error") {
            return Err(err("PROTOCOL", e.to_string()));
        }
        let mut blob = None;
        if tool == TOOLS[0] {
            // held-wire/1: the answer's bytes, the result's resource item (MCP's BlobResourceContents)
            let items = msg.get_mut("result").and_then(|r| r.get_mut("content")).and_then(Value::as_array_mut);
            for item in items.into_iter().flatten().filter(|x| x["type"] == "resource") {
                if let Some(r) = item.get_mut("resource").filter(|r| r["mimeType"] == held_wire::MIME) {
                    if let Some(Value::String(b)) = r.get_mut("blob").map(Value::take) {
                        blob = Some(b);
                    }
                }
            }
        }
        let result = &msg["result"];
        if let Some(p) = result["_meta"]["risen-learning/price"].as_u64() {
            self.last_price.set(Some(p));
        }
        if let Some(u) = result["_meta"].get("risen-learning/usage") {
            *self.last_usage.borrow_mut() = Some(u.clone());
        }
        if let Some(t) = result["_meta"]["risen-learning/tokens_remaining"].as_u64() {
            self.tokens_remaining.set(Some(t));
        }
        let text: String = result["content"].as_array().map(|c| {
            c.iter().filter(|x| x["type"] == "text").filter_map(|x| x["text"].as_str()).collect()
        }).unwrap_or_default();
        let body: Value = serde_json::from_str(&text).unwrap_or(json!({"text": text}));
        if result["isError"] == true {
            let said = body["error"].as_str().unwrap_or(&text);
            // a refusal the door names in its text (« SESSION_NOT_ATTACHED: … », « ACCESS_REFUSED ») is raised by that name
            return Err(err(body["code"].as_str().or(named_refusal(said)).unwrap_or("REFUSED"), said));
        }
        Ok((body, blob))
    }
}

/// One person on one task: each gesture is a request, written then read back.
pub struct Lane<'a> {
    client: &'a Client,
    pub token: String,
    pub idea: String,
}

/// `because` as the client gives it (§ 10 D4): per modality, each `source` an ORDERED list — an alert's (`refused_p`,
/// `ceiling`…) or a silence's (`nothing_elected`, D5). During the 7.0.0 sas, one string reads as a one-element list.
pub fn normalise_because(answer: &mut Value) {
    for key in ["because", "because_after"] {
        let Some(map) = answer.get_mut(key).and_then(Value::as_object_mut) else { continue };
        for r in map.values_mut().filter_map(Value::as_object_mut) {
            let s = match r.remove("source") {
                Some(Value::String(s)) => json!([s]),
                Some(v @ Value::Array(_)) => v,
                _ => json!([]),
            };
            r.insert("source".into(), s);
        }
    }
}

/// The ordered sources of a modality's word in a reading: the first is the one the screen says.
pub fn sources(reading: &Value, modality: &str) -> Vec<String> {
    reading["because"][modality]["source"].as_array().map_or_else(Vec::new, |a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
}

impl Lane<'_> {
    fn ask(&self, kind: &str, fields: Value) -> Result<Value, Error> {
        if self.client.context.as_deref() == Some("personal") {
            // a personal path is held on this machine; the bytes and seal go with the request
            let c = self.client;
            return c.held.ask_held(&c.url, &c.session, &self.token, &self.idea, kind, fields,
                                   Box::new(|f, out| self.send_held(kind, f, out)));
        }
        let mut answer = self.client.request(self.fields(kind, fields), None)?;
        normalise_because(&mut answer);
        Ok(answer)
    }
    fn fields(&self, kind: &str, mut fields: Value) -> Value {
        fields["type"] = json!(kind);
        fields["token"] = json!(self.token);
        fields["idea"] = json!(self.idea);
        if let Some(c) = &self.client.context {
            fields["context"] = json!(c);
        }
        fields
    }
    /// A held gesture: its JSON and its container to the door, the answer and its container back (`held-wire/1`).
    fn send_held(&self, kind: &str, fields: Value, out: Option<Vec<u8>>) -> Result<(Value, Option<Vec<u8>>), Error> {
        let (mut answer, back) = self.client.request_held(self.fields(kind, fields), out)?;
        normalise_because(&mut answer);
        Ok((answer, back))
    }
    /// One act on this path; the answer is the new words.
    pub fn seal(&self, verb_id: u8, outcome: i8, confidence: Option<f32>) -> Result<Value, Error> {
        let mut f = json!({"verb_id": verb_id, "outcome": outcome});
        if let Some(c) = confidence {
            f["confidence"] = json!(c);
        }
        self.ask("seal", f)
    }
    /// One act, sealed at most once: `expect_acts` is the number of acts the path holds now. Sent again after a lost
    /// answer, the act that already landed comes back with `"already": true`; a path that moved otherwise is refused
    /// (`ACTS_MOVED`). Personal paths on ai.dieidos.io; the door keeps nothing, the path is the memory.
    pub fn seal_expecting(&self, verb_id: u8, outcome: i8, confidence: Option<f32>, expect_acts: u64) -> Result<Value, Error> {
        let mut f = json!({"verb_id": verb_id, "outcome": outcome, "expect_acts": expect_acts});
        if let Some(c) = confidence {
            f["confidence"] = json!(c);
        }
        self.ask("seal", f)
    }
    /// This path's words.
    pub fn read(&self) -> Result<Value, Error> {
        self.ask("read", json!({}))
    }
    /// A « what if »: `drop` indices, supposed `add` acts `(verb_id, outcome)`, a `master`. Nothing is written.
    pub fn what_if(&self, drop: &[usize], add: &[(u8, i8)], master: Option<&str>) -> Result<Value, Error> {
        let mut f = json!({"drop": drop});
        if !add.is_empty() {
            f["add"] = json!(add.iter().map(|(v, o)| json!({"verb_id": v, "outcome": o})).collect::<Vec<_>>());
        }
        if let Some(m) = master {
            f["master"] = json!(m);
        }
        self.ask("read", f)
    }
    /// The path's receipt and the public key that verifies it (`receipt`, `public`).
    pub fn transmit(&self) -> Result<Value, Error> {
        let a = self.ask("transmit", json!({}))?;
        if a["state"] != "served" {
            return Err(err("ENGINE", format!("the path was not transmitted: {}", a["state"])));
        }
        self.client.keep_receipt(&a)?; // kept at the post under `post::receipt_id(&a)`, when there is one
        Ok(a)
    }
    /// Erase this path (costs no token): the number of paths erased.
    pub fn erase(&self) -> Result<u64, Error> {
        Ok(self.ask("erase", json!({}))?["erased"].as_u64().unwrap_or(0))
    }
}

/// Stores, each named by its session: sealed and recalled. The door keeps nothing: `seal` hands the sealed
/// bytes back (`aimer`, base64), you keep them, and `recall_held` presents them again. No path.
pub struct Store<'a> {
    client: &'a Client,
}

impl Store<'_> {
    /// A store's request: its kind, its fields, then the client's `context` when it has one (as a path's). The sealed
    /// bytes travel as `held-wire/1`: never in the JSON, one container of one `HLAN` each way.
    fn ask(&self, name: &str, kind: &str, mut fields: Value, sealed: Option<Vec<u8>>) -> Result<(Value, Option<Vec<u8>>), Error> {
        fields["type"] = json!(kind);
        if let Some(c) = &self.client.context {
            fields["context"] = json!(c);
        }
        let container = sealed.map(|s| held_wire::write(&[(held_wire::HLAN, &s)]));
        let (answer, back) = self.client.request_held_in(fields, Some(name), container)?;
        if answer.get("aimer").is_some_and(|v| !v.is_null()) {
            return Err(held_wire::not_aimer("the answer carries `aimer` in its JSON, not in its container"));
        }
        let lane = match back {
            None => None,
            Some(c) => match held_wire::read_within(&c, held_wire::STORE)?.as_slice() {
                [(held_wire::HLAN, l)] => Some(l.to_vec()),
                _ => return Err(held_wire::not_aimer("a store's container holds one HLAN")),
            },
        };
        Ok((answer, lane))
    }
    /// Seal a store; the answer carries its bytes (`aimer`, base64), yours to keep. `porrection_rate` is required: the
    /// engine has no default and the SDK chooses none (the door refuses a store without it, `OFFER_REFUSED`).
    pub fn seal(&self, name: &str, data: Value, idea: Value, porrection_rate: f32) -> Result<Value, Error> {
        use base64::Engine as _;
        let (mut a, lane) = self.ask(name, "store", json!({"data": data, "idea": idea, "porrection_rate": porrection_rate}), None)?;
        if let Some(l) = lane {
            a["aimer"] = json!(base64::engine::general_purpose::STANDARD.encode(l)); // handed to you as before
        }
        if let Some(sealed) = a["aimer"].as_str().filter(|s| !s.is_empty()).map(String::from) {
            // The sealed bytes kept at the post — `{name, size, digest, replaced}` in `post`
            if let Some(kept) = self.client.held("store/put", json!({"name": name, "sealed": sealed}))? {
                a["post"] = kept;
            }
        }
        Ok(a)
    }
    /// Recall a store from the bytes `seal` handed back (`aimer`, base64): the door keeps none, so they are presented.
    /// Bytes that are not standard base64 of an `.aimer` (`AIMR`) are refused `HELD_NOT_AIMER`, nothing sent.
    pub fn recall_held(&self, name: &str, aimer: &str) -> Result<Value, Error> {
        use base64::Engine as _;
        let max = held_wire::STORE.bytes;
        if aimer.len() > max.div_ceil(3) * 4 {
            return Err(err("HELD_WIRE_TOO_LARGE", "a store's bytes over their ceiling: nothing was sent"));
        }
        let sealed = base64::engine::general_purpose::STANDARD.decode(aimer)
            .map_err(|_| held_wire::not_aimer("a store's bytes are standard base64: nothing was sent"))?;
        if !sealed.starts_with(b"AIMR") {
            return Err(held_wire::not_aimer("a store's bytes are an .aimer (AIMR): nothing was sent"));
        }
        if sealed.len() > held_wire::LANE_MAX {
            return Err(err("HELD_WIRE_TOO_LARGE", "a store's bytes over their ceiling: nothing was sent"));
        }
        Ok(self.ask(name, "recall", json!({}), Some(sealed))?.0)
    }
    /// Recall a store from the bytes the post keeps (`store/get`; `STORE_UNKNOWN` when it has none). The door keeps none:
    /// with no post either, `AIMER_REQUIRED` — present the bytes with `recall_held`.
    pub fn recall(&self, name: &str) -> Result<Value, Error> {
        match self.client.held("store/get", json!({"name": name}))? {
            Some(got) => self.recall_held(name, got["sealed"].as_str().unwrap_or_default()),
            None => Err(err("AIMER_REQUIRED", "the door keeps no store and there is no NodeHost here: present the bytes `seal` handed back (recall_held)")),
        }
    }
    /// The stores kept at the post: `[{name, size, stored_at}]` (`POST_ABSENT` without a post).
    pub fn list(&self) -> Result<Value, Error> {
        Ok(self.client.at_post("store/list", json!({}))?["stores"].clone())
    }
    /// A store kept at the post: `{name, sealed, size, digest, stored_at}` (`sealed`: the bytes, base64).
    pub fn get(&self, name: &str) -> Result<Value, Error> {
        self.client.at_post("store/get", json!({"name": name}))
    }
    /// Delete a store kept at the post; true if there was one.
    pub fn delete(&self, name: &str) -> Result<bool, Error> {
        Ok(self.client.at_post("store/delete", json!({"name": name}))?["deleted"] == true)
    }
}

#[cfg(test)]
mod kept_client {
    //! the real `Client::kept`, with a stand-in secure store, a stand-in post and the door's
    //! discovery alone on the loopback. Never the real secure store, never the network.
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::sync::Mutex;

    use super::{kept_sign_in, oauth, Client, Place, PostSlot};

    #[derive(Default)]
    struct StandIn(Mutex<HashMap<String, String>>);
    impl kept_sign_in::SignInKeychain for StandIn {
        fn get(&self, a: &str) -> Result<Option<String>, String> {
            Ok(self.0.lock().unwrap().get(a).cloned())
        }
        fn set(&self, a: &str, v: &str) -> Result<(), String> {
            self.0.lock().unwrap().insert(a.into(), v.into());
            Ok(())
        }
        fn delete(&self, a: &str) -> Result<bool, String> {
            Ok(self.0.lock().unwrap().remove(a).is_some())
        }
    }

    fn holding(endpoint: &str, access: &str) -> Box<StandIn> {
        let chain = StandIn::default();
        let id = oauth::fixed_client_id(None);
        let entry = serde_json::json!({"access": access, "refresh": "r0", "client_id": id}).to_string();
        chain.0.lock().unwrap().insert(kept_sign_in::account(endpoint, &id), entry);
        Box::new(chain)
    }

    /// The door's discovery alone (RFC 9728, RFC 8414), `n` requests, then gone; the paths asked come back.
    fn discovery(n: usize) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let at = base.clone();
        let served = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for stream in listener.incoming().take(n) {
                let mut stream = stream.unwrap();
                let mut buf = [0u8; 4096];
                let read = stream.read(&mut buf).unwrap();
                let path = String::from_utf8_lossy(&buf[..read]).split_whitespace().nth(1).unwrap_or("").to_owned();
                let body = match path.as_str() {
                    "/.well-known/oauth-protected-resource" => serde_json::json!({"resource": format!("{at}/mcp"), "authorization_servers": [at]}),
                    _ => serde_json::json!({"issuer": at, "token_endpoint": format!("{at}/oauth/token")}),
                }
                .to_string();
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                asked.push(path);
            }
            asked
        });
        (base, served)
    }

    fn no_post(endpoint: &str) -> Client {
        let client = Client::new(None, Some(endpoint));
        *client.held_at.borrow_mut() = PostSlot::Absent("NO_CONFIG".into());
        client
    }

    #[test]
    fn an_access_token_kept_is_its_client_and_nothing_is_asked() {
        let (endpoint, served) = discovery(2);
        let got = Client::kept_in(holding(&endpoint, "a0"), no_post(&endpoint), &endpoint).unwrap().expect("its Client");
        assert_eq!(got.access_token.borrow().as_deref(), Some("a0"));
        assert!(got.place.get() == Place::Store && got.signed_in());
        assert_eq!(served.join().unwrap(), ["/.well-known/oauth-protected-resource", "/.well-known/oauth-authorization-server"],
            "the discovery alone: no renewal, no sign-in asked");
    }

    #[test]
    fn nothing_kept_is_no_client_and_nothing_sent() {
        let endpoint = "http://127.0.0.1:9";
        assert!(Client::kept_in(Box::new(StandIn::default()), no_post(endpoint), endpoint).unwrap().is_none());
    }
}
