//! Signing in — the same OAuth as the connector of mcp.dieidos.io, for the person (the Python SDK's `oauth.py`, the
//! same steps).
//!
//! Sign-in: in a terminal, a code to type on the dieidos page (the device grant), by default; in a browser context,
//! the browser page, its answer on a local loopback (`device: Some(false)`; `--browser` on the command line).
//!
//! The door says where its authorisation server is (RFC 9728), the server says its endpoints (RFC 8414); the client
//! signs in as the SDK's fixed public client (`DEFAULT_CLIENT_ID`, no secret, registered once — never a registration
//! at each sign-in), then:
//! - **the device grant** (RFC 8628): a code to type on the dieidos page, then the poll;
//! - **the browser and the local loopback** (RFC 8252 §7.3, PKCE S256): the consent page opens, the answer comes back
//!   to `http://127.0.0.1:<port>/callback`.
//!
//! A web application registers its own public client once (RFC 7591) and signs in with it in the page; the terminal
//! SDK never registers.
//!
//! The tokens stay in the client, never in a file: kept by the post, else the secure store; the
//! access token rides as the Bearer, renewed once by its refresh token when the door says 401.
//!
//! As the browser client (`web-login.ts`): the door's `resource` must be the door itself (same scheme, host and port;
//! path empty, `/` or `/mcp`) and the server's `issuer` the one the door names, or discovery is refused (`DISCOVERY`);
//! discovery follows no redirection (a 3xx is refused, `DISCOVERY`);
//! the `resource` is sent (RFC 8707) to the authorisation, the code exchange, the device grant and the refresh.
//! Rotation, tolerant: a refresh answer with no new `refresh_token` keeps the previous one.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{json, Value};

use crate::{err, Error};

/// The device grant (RFC 8628 §3.4).
pub const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
/// Read & Write alone: Decide & Deliberate are served by the dieidos plugin, in your AI tool.
pub const SCOPES: &str = "blackboard.read blackboard.write";
/// The SDK's own public client (no secret), registered once at the authorisation server: every sign-in of the three
/// SDKs is sent under it, never a registration of the moment.
pub const DEFAULT_CLIENT_ID: &str = "risen-learning-personal";
/// The variable that names a fixed public client, in place of `DEFAULT_CLIENT_ID`.
pub const CLIENT_ID_ENV: &str = "RISEN_LEARNING_CLIENT_ID";

/// The fixed public client to sign in with: `client_id` given, else `RISEN_LEARNING_CLIENT_ID`, else
/// `DEFAULT_CLIENT_ID`.
pub fn fixed_client_id(client_id: Option<&str>) -> String {
    client_id.filter(|c| !c.is_empty()).map(str::to_string)
        .or_else(|| std::env::var(CLIENT_ID_ENV).ok().filter(|c| !c.is_empty()))
        .unwrap_or_else(|| DEFAULT_CLIENT_ID.to_string())
}

#[derive(Debug, Clone)]
pub struct Tokens {
    pub access: String,
    pub refresh: Option<String>,
    pub client_id: String,
    pub token_endpoint: String,
    /// RFC 8707: the door the tokens are for, sent again at the refresh.
    pub resource: Option<String>,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(30)).redirects(0).build()
}

/// A JSON answer, an HTTP error's body included (the token endpoint says `authorization_pending` with a 400).
fn answer(r: Result<ureq::Response, ureq::Error>, url: &str) -> Result<Value, Error> {
    answer_with_status(r, url).map(|(_, v)| v)
}

/// `answer`, with the answer's HTTP status.
fn answer_with_status(r: Result<ureq::Response, ureq::Error>, url: &str) -> Result<(u16, Value), Error> {
    let resp = match r {
        Ok(r) | Err(ureq::Error::Status(_, r)) => r,
        Err(e) => return Err(err("TRANSPORT", format!("{url}: {e}"))),
    };
    let status = resp.status();
    let raw = resp.into_string().map_err(|e| err("TRANSPORT", e.to_string()))?;
    if raw.trim().is_empty() {
        return Ok((status, json!({})));
    }
    serde_json::from_str(&raw).map(|v| (status, v)).map_err(|_| err("SERVER", format!("{url}: HTTP {status}")))
}

/// A discovery document: no redirection is followed (`redirects(0)`) — a 3xx is refused, `DISCOVERY`.
fn discovered(url: &str) -> Result<Value, Error> {
    let r = agent().get(url).timeout(crate::within_due(Duration::from_secs(30))?).set("Accept", "application/json").call();
    if let Ok(resp) | Err(ureq::Error::Status(_, resp)) = &r {
        if (300..400).contains(&resp.status()) {
            return Err(err("DISCOVERY", format!("{url}: redirection refused (HTTP {})", resp.status())));
        }
    }
    answer(r, url)
}

fn form(url: &str, fields: &[(&str, &str)]) -> Result<Value, Error> {
    answer(agent().post(url).timeout(crate::within_due(Duration::from_secs(30))?).set("Accept", "application/json").send_form(fields), url)
}

fn text(v: &Value, k: &str) -> Option<String> {
    v[k].as_str().map(str::to_string)
}

/// The door's `resource` (RFC 9728), only if it is this door: same origin; path empty, `/` or `/mcp`.
fn door_resource(door: &str, resource: &Value) -> Result<String, Error> {
    let named = resource.as_str().filter(|r| !r.is_empty()).ok_or_else(|| err("DISCOVERY", format!("{door} names no resource")))?;
    let mismatch = || err("DISCOVERY", format!("the OAuth resource {named} does not match the selected door {door}"));
    let audience = url::Url::parse(named).map_err(|_| mismatch())?;
    let door_url = url::Url::parse(door).map_err(|e| err("DISCOVERY", format!("{door}: {e}")))?;
    if audience.origin() != door_url.origin() || !audience.origin().is_tuple() || audience.query().is_some()
        || audience.fragment().is_some() || !audience.username().is_empty() || audience.password().is_some()
        || !matches!(audience.path(), "" | "/" | "/mcp")
    {
        return Err(mismatch());
    }
    Ok(named.to_string())
}

/// The authorisation server's metadata, from the door's (RFC 9728, then RFC 8414); no redirection followed.
pub fn discover(endpoint: &str) -> Result<Value, Error> {
    let base = endpoint.trim_end_matches('/');
    let resource = discovered(&format!("{base}/.well-known/oauth-protected-resource"))?;
    let audience = door_resource(base, &resource["resource"])?;
    let server = resource["authorization_servers"][0].as_str()
        .ok_or_else(|| err("DISCOVERY", format!("{base} names no authorisation server")))?;
    server_scheme(server, base)?;
    let mut meta = discovered(&format!("{}/.well-known/oauth-authorization-server", server.trim_end_matches('/')))?;
    if meta["issuer"].as_str() != Some(server) {
        return Err(err("DISCOVERY", format!("unexpected issuer {}: the door names {server}", meta["issuer"])));
    }
    if meta["token_endpoint"].as_str().is_none() {
        return Err(err("DISCOVERY", format!("{server} publishes no token endpoint")));
    }
    for name in SERVER_ENDPOINTS {
        // every address the server gives is the issuer's own
        if let Some(at) = meta.get(name).map(|v| v.as_str().unwrap_or_default().to_string()) {
            if !same_origin(&at, server) {
                return Err(err("DISCOVERY", format!("{server} names its {name} on another origin: {at}")));
            }
        }
    }
    meta["resource"] = json!(audience);
    Ok(meta)
}

/// The authorisation server named by the door: https, or http on the loopback in digits only when the door itself is
/// there — a device code never goes in clear from an https door.
fn server_scheme(server: &str, door: &str) -> Result<(), Error> {
    let loopback = |u: &str| url::Url::parse(u).is_ok_and(|u| u.scheme() == "http"
        && matches!(u.host_str(), Some("127.0.0.1") | Some("[::1]")));
    if url::Url::parse(server).is_ok_and(|u| u.scheme() == "https") || (loopback(server) && loopback(door)) {
        return Ok(());
    }
    Err(err("DISCOVERY", format!("{door} names an authorisation server not on https: {server}")))
}

/// The addresses an authorisation server publishes: each must be on the issuer's own origin.
pub const SERVER_ENDPOINTS: [&str; 5] = ["authorization_endpoint", "token_endpoint", "device_authorization_endpoint",
    "registration_endpoint", "revocation_endpoint"];

fn same_origin(a: &str, b: &str) -> bool {
    match (url::Url::parse(a), url::Url::parse(b)) {
        (Ok(a), Ok(b)) => a.origin().is_tuple() && a.origin() == b.origin(),
        _ => false,
    }
}

/// A door's normalised origin — scheme, host, port (the default port left out) — the one name under which the SDK
/// keeps anything for a door: its sign-in, its at-rest secret, its folder of held paths (`vectors/door-origin-v1.json`).
pub fn door_origin(endpoint: &str) -> String {
    match url::Url::parse(endpoint) {
        Ok(u) if u.origin().is_tuple() => u.origin().ascii_serialization(),
        _ => endpoint.trim_end_matches('/').to_string(),
    }
}

/// The SDK's one setting for another door (a local bench, a staging door), read when no endpoint is given.
pub const ENDPOINT_ENV: &str = "RISEN_LEARNING_URL";

/// http on the loopback, written in digits, alone: 127.0.0.1 or [::1], a port, nothing else (no `127.1`, no name).
fn loopback_in_digits(url: &str) -> bool {
    let Some(rest) = url.get(..7).filter(|p| p.eq_ignore_ascii_case("http://")).map(|_| &url[7..]) else { return false };
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    let port = |p: &str| p.is_empty() || (p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit()));
    for host in ["127.0.0.1", "[::1]"] {
        if let Some(after) = rest.strip_prefix(host) {
            return after.is_empty() || after.strip_prefix(':').is_some_and(|p| !p.is_empty() && port(p));
        }
    }
    false
}

/// A door named by `RISEN_LEARNING_URL`, refused by name before any call (`DOOR_REFUSED`) unless it is https, or http
/// on the loopback written in digits (127.0.0.1, [::1]); no credentials, no path, no query, an ASCII host. Its origin.
pub fn checked_door(url: &str) -> Result<String, Error> {
    checked(url, false)
}

/// An `endpoint` given in code, under the variable's rule, `/mcp` allowed as its path; returned as given (Security
/// review).
pub fn checked_endpoint(url: &str) -> Result<String, Error> {
    checked(url, true)
}

fn checked(url: &str, given: bool) -> Result<String, Error> {
    if !url.is_ascii() {
        // one name for a door in the three SDKs: a URL library would write the host in punycode, Python's would not
        return Err(err("DOOR_REFUSED", format!("{url:?}: a door is written in ASCII")));
    }
    let u = url::Url::parse(url).map_err(|_| err("DOOR_REFUSED", format!("{url:?} is not an address")))?;
    let mcp = given && u.path() == "/mcp";
    if !u.username().is_empty() || u.password().is_some() || (u.path() != "/" && !mcp) || url.contains('?') || url.contains('#')
        || u.host_str().unwrap_or_default().is_empty()
    {
        return Err(err("DOOR_REFUSED", format!("{url:?}: a door is a scheme, a host and a port, nothing else")));
    }
    let bare = if mcp { url.strip_suffix("/mcp").unwrap_or(url) } else { url };
    if u.scheme() == "https" || (u.scheme() == "http" && loopback_in_digits(bare)) {
        return Ok(if given { url.to_string() } else { door_origin(url) });
    }
    Err(err("DOOR_REFUSED", format!("{url:?}: https only (http on 127.0.0.1 or [::1] alone)")))
}

/// RFC 8707: the form, with the door's resource when there is one.
fn with_resource<'a>(fields: &[(&'a str, &'a str)], resource: Option<&'a str>) -> Vec<(&'a str, &'a str)> {
    let mut out = fields.to_vec();
    if let Some(r) = resource.filter(|r| !r.is_empty()) {
        out.push(("resource", r));
    }
    out
}

fn tokens(token_endpoint: &str, client_id: &str, a: &Value, resource: Option<&str>, previous_refresh: Option<&str>)
    -> Result<Tokens, Error> {
    let access = text(a, "access_token").ok_or_else(|| {
        err(a["error"].as_str().unwrap_or("TOKEN"), a["error_description"].as_str().map_or_else(|| a.to_string(), str::to_string))
    })?;
    // rotation, tolerant: no new refresh token, the previous one is kept
    let refresh = text(a, "refresh_token").filter(|r| !r.is_empty()).or_else(|| previous_refresh.map(str::to_string));
    Ok(Tokens { access, refresh, client_id: client_id.into(), token_endpoint: token_endpoint.into(), resource: resource.map(str::to_string) })
}

/// What a page to open never carries unencoded: a quote, a shell's or Windows' separator (and no
/// space nor control character, checked apart).
const UNSAFE: &[char] = &['"', '\'', '<', '>', '`', '\\', '^', '&', '|', '{', '}'];

/// The device page to open, re-serialised, or `None`: https, or http on the loopback (O1); no credentials,
/// no control character, space, quote or unencoded separator (O1); the origin of the device authorisation endpoint (O2).
fn openable(uri: &str, endpoint: &str) -> Option<String> {
    if uri.is_empty() || uri.chars().any(|c| UNSAFE.contains(&c) || c.is_whitespace() || c.is_control()) {
        return None;
    }
    let u = url::Url::parse(uri).ok()?;
    if !u.username().is_empty() || u.password().is_some() {
        return None;
    }
    let host = u.host_str()?.to_ascii_lowercase();
    let loopback = matches!(host.as_str(), "127.0.0.1" | "[::1]" | "localhost");
    if !(u.scheme() == "https" || (u.scheme() == "http" && loopback)) || door_origin(uri) != door_origin(endpoint) {
        return None;
    }
    let port = u.port().map(|p| format!(":{p}")).unwrap_or_default();
    let query = u.query().map(|q| format!("?{q}")).unwrap_or_default();
    Some(format!("{}://{host}{port}{}{query}", u.scheme(), u.path()))
}

/// the one in-process point where a test says whether someone is at the terminal: `None`, the process's own streams. Never set from the environment, a file, a setting or an argument.
/// The case « no terminal » is proved in a child process whose streams are pipes.
static SOMEONE_HERE_FOR_TESTS: std::sync::RwLock<Option<bool>> = std::sync::RwLock::new(None);

/// For the tests that play a person at the terminal: `None` restores the process's own streams. Not
/// for any other use.
#[doc(hidden)]
pub fn replace_someone_here_for_tests(here: Option<bool>) {
    *SOMEONE_HERE_FOR_TESTS.write().unwrap_or_else(|e| e.into_inner()) = here;
}

/// Someone who can see a code to type: a terminal on stdin or stdout. Read from the process alone.
pub(crate) fn someone_here() -> bool {
    use std::io::IsTerminal;
    SOMEONE_HERE_FOR_TESTS.read().unwrap_or_else(|e| e.into_inner())
        .unwrap_or_else(|| std::io::stdin().is_terminal() || std::io::stdout().is_terminal())
}

/// A screen to open a page on: none over SSH, nor on a Unix without DISPLAY or WAYLAND_DISPLAY.
fn has_display() -> bool {
    let set = |k: &str| std::env::var_os(k).is_some_and(|v| !v.is_empty());
    if cfg!(any(windows, target_os = "macos")) {
        !(set("SSH_CONNECTION") || set("SSH_TTY"))
    } else {
        set("DISPLAY") || set("WAYLAND_DISPLAY")
    }
}

/// The system's own browser, by its command: the page as one argument, no shell, not waited for.
pub(crate) fn system_open(url: &str) {
    if !has_display() {
        return;
    }
    let Some((opener, before)) = risen_learning_core::programs::opener() else { return };
    let mut cmd = std::process::Command::new(opener);
    use std::process::Stdio;
    let _ = cmd.args(before).arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// RFC 8628: a code to type on the dieidos page, then the poll — its interval kept, slowed when asked. `client_id`: the
/// public client to sign in as; `None`, as `fixed_client_id` says — never a registration. The page is said, then opened
/// once by the system's browser when there is a screen.
pub fn device_login(meta: &Value, say: &dyn Fn(&str), client_id: Option<&str>) -> Result<Tokens, Error> {
    device_login_opening(meta, say, &system_open, client_id)
}

/// `device_login`, the page opened once by `open_url`; an opener that does nothing opens nothing.
pub(crate) fn device_login_opening(meta: &Value, say: &dyn Fn(&str), open_url: &dyn Fn(&str), client_id: Option<&str>)
    -> Result<Tokens, Error> {
    let endpoint = meta["device_authorization_endpoint"].as_str()
        .ok_or_else(|| err("DEVICE", "this authorisation server has no device grant"))?;
    let token_endpoint = meta["token_endpoint"].as_str().unwrap_or_default();
    let resource = meta["resource"].as_str();
    let client_id = fixed_client_id(client_id);
    let d = form(endpoint, &with_resource(&[("client_id", &client_id), ("scope", SCOPES)], resource))?;
    let device_code = text(&d, "device_code")
        .ok_or_else(|| err(d["error"].as_str().unwrap_or("DEVICE"), d["error_description"].as_str().unwrap_or("no device code")))?;
    let uri = text(&d, "verification_uri_complete").or_else(|| text(&d, "verification_uri")).unwrap_or_default();
    say(&format!("Open {uri} and enter the code {}", d["user_code"].as_str().unwrap_or_default()));
    if let Some(target) = openable(&uri, endpoint) {
        open_url(&target); // once, before the wait (O4)
    }
    let mut interval = d["interval"].as_u64().unwrap_or(5);
    let deadline = Instant::now() + Duration::from_secs(d["expires_in"].as_u64().unwrap_or(600));
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_secs(interval));
        let a = form(token_endpoint, &with_resource(&[("grant_type", DEVICE_GRANT), ("device_code", &device_code), ("client_id", &client_id)],
            resource))?;
        match a["error"].as_str() {
            Some("authorization_pending") => continue,
            Some("slow_down") => interval += 5,
            _ => return tokens(token_endpoint, &client_id, &a, resource, None),
        }
    }
    Err(err("expired_token", "the code was not entered in time: sign in again"))
}

fn random(n: usize) -> Result<String, Error> {
    let mut b = vec![0u8; n];
    SystemRandom::new().fill(&mut b).map_err(|_| err("RANDOM", "no randomness"))?;
    Ok(URL_SAFE_NO_PAD.encode(b))
}

/// The system's own browser, by its command; the address is said too, in case none opens.
pub fn open_in_browser(url: &str) {
    println!("Open {url}");
    let Some((opener, before)) = risen_learning_core::programs::opener() else { return };
    let mut cmd = std::process::Command::new(opener);
    let _ = cmd.args(before).arg(url).spawn();
}

/// RFC 8252 §7.3: the consent page in the browser, its answer on the local loopback; PKCE S256. `client_id`: the
/// public client to sign in as; `None`, as `fixed_client_id` says — never a registration.
pub fn browser_login(meta: &Value, open_url: &dyn Fn(&str), timeout: Duration, client_id: Option<&str>) -> Result<Tokens, Error> {
    browser_scoped(meta, open_url, timeout, client_id, SCOPES)
}

pub(crate) fn browser_scoped(meta: &Value, open_url: &dyn Fn(&str), timeout: Duration, client_id: Option<&str>,
    scope: &str) -> Result<Tokens, Error> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| err("LOOPBACK", e.to_string()))?;
    let redirect = format!("http://127.0.0.1:{}/callback", listener.local_addr().map_err(|e| err("LOOPBACK", e.to_string()))?.port());
    let client_id = fixed_client_id(client_id);
    let verifier = random(48)?;
    let state = random(16)?;
    let challenge = URL_SAFE_NO_PAD.encode(ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes()));
    let mut url = url::Url::parse(meta["authorization_endpoint"].as_str().unwrap_or_default())
        .map_err(|e| err("DISCOVERY", e.to_string()))?;
    let resource = meta["resource"].as_str();
    url.query_pairs_mut().extend_pairs(with_resource(&[("client_id", client_id.as_str()), ("redirect_uri", &redirect),
        ("response_type", "code"), ("code_challenge", &challenge), ("code_challenge_method", "S256"), ("scope", scope),
        ("state", &state)], resource));
    listener.set_nonblocking(true).map_err(|e| err("LOOPBACK", e.to_string()))?;
    open_url(url.as_str());
    let deadline = Instant::now() + timeout;
    let line = loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let mut first = String::new();
                BufReader::new(&stream).read_line(&mut first).map_err(|e| err("LOOPBACK", e.to_string()))?;
                let page = "<p>Vous pouvez revenir à votre terminal.</p>";
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
                break first;
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => break String::new(),
        }
    };
    let path = line.split_whitespace().nth(1).unwrap_or("/");
    let got = url::Url::parse(&format!("http://127.0.0.1{path}")).map_err(|e| err("LOOPBACK", e.to_string()))?;
    let q = |k: &str| got.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.into_owned());
    let code = match (q("state"), q("code")) {
        (Some(s), Some(c)) if s == state && !c.is_empty() && q("error").is_none()
            && (scope == SCOPES || q("iss").as_deref() == meta["issuer"].as_str()) => c,
        _ => return Err(err(&q("error").unwrap_or_else(|| "access_denied".into()), "the consent did not come back")),
    };
    let token_endpoint = meta["token_endpoint"].as_str().unwrap_or_default();
    let fields = with_resource(&[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", &redirect),
        ("client_id", &client_id), ("code_verifier", &verifier)], resource);
    let response = agent().post(token_endpoint).timeout(crate::within_due(Duration::from_secs(30))?)
        .set("Accept", "application/json").send_form(&fields);
    let (status, a) = answer_with_status(response, token_endpoint)?;
    if scope != SCOPES {
        if status != 200 || a.get("error").is_some()
            || !crate::application_permissions::granted(scope, a["scope"].as_str())
            || !a["token_type"].as_str().unwrap_or_default().eq_ignore_ascii_case("bearer")
            || a["access_token"].as_str().unwrap_or_default().is_empty() {
            return Err(err("invalid_scope", "Application permissions were not granted"));
        }
    }
    tokens(token_endpoint, &client_id, &a, resource, None)
}

/// The access token renewed by its refresh token — rotated when the server gives a new one, else the previous one is
/// kept (tolerant rule, the same as the browser client's).
/// The door's refusal of a refresh token (HTTP 400, RFC 6749 § 5.2): unknown, expired, revoked, or its grant withdrawn.
/// Only `renewed` gives it, and only on that 400; the kept sign-in that met it is dead.
const REFUSED: &str = "invalid_grant";

/// True when the door refused the refresh token itself: never on a cut, a 5xx, a timeout or an unreadable answer.
pub(crate) fn refused_by_the_door(e: &Error) -> bool {
    e.code == REFUSED
}

/// The sign-in of this refresh token ended at the door (RFC 7009); false when it names no address for it, or refuses.
pub(crate) fn revoked(meta: &Value, client_id: &str, refresh: &str) -> bool {
    let Some(url) = meta["revocation_endpoint"].as_str() else { return false };
    let fields = [("token", refresh), ("token_type_hint", "refresh_token"), ("client_id", client_id)];
    agent().post(url).timeout(Duration::from_secs(10)).send_form(&fields).is_ok_and(|r| r.status() == 200)
}

pub fn renewed(t: &Tokens) -> Result<Tokens, Error> {
    let refresh = t.refresh.as_deref().ok_or_else(|| err("UNAUTHORIZED", "the sign-in cannot be renewed: sign in again"))?;
    let resource = t.resource.as_deref();
    let fields = with_resource(&[("grant_type", "refresh_token"), ("refresh_token", refresh), ("client_id", &t.client_id)], resource);
    let url = &t.token_endpoint;
    let limit = crate::within_due(Duration::from_secs(30))?; // a renewal never starts past the engine's wait
    let (status, a) = answer_with_status(agent().post(url).timeout(limit).set("Accept", "application/json").send_form(&fields), url)?;
    if a["error"].as_str() == Some(REFUSED) && status != 400 {
        // `invalid_grant` is the door's refusal only with its 400 (RFC 6749 § 5.2): any other answer is no refusal
        return Err(err("SERVER", format!("{url}: HTTP {status}")));
    }
    tokens(&t.token_endpoint, &t.client_id, &a, resource, Some(refresh))
}

/// An access token whose end falls within these seconds is renewed before the call, not after its 401: a door that
/// refuses an expired token closes the connection without reading a large body, and the client then sees a cut
/// (TRANSPORT), never the 401 that would have renewed it (the Python SDK's `RENEW_BEFORE_S`).
pub(crate) const RENEW_BEFORE_S: f64 = 10.0;

/// True when `token` is a JWT whose `exp` falls within `seconds`. Read only to choose WHEN to renew: never trusted for
/// anything else (the door verifies). A token that is no JWT, or has no `exp`, is never renewed early.
pub(crate) fn expires_within(token: &str, seconds: f64) -> bool {
    use base64::Engine as _;
    let Some(payload) = token.split('.').nth(1) else { return false };
    let Ok(bytes) = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')) else { return false };
    let Some(exp) = serde_json::from_slice::<Value>(&bytes).ok().and_then(|v| v.get("exp").and_then(Value::as_f64)) else {
        return false; // not a JWT with an `exp`: renewed on a 401, as before
    };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64();
    exp - now <= seconds
}
