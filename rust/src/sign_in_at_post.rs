//! The sign-in the dieidos NodeHost of this computer keeps: found, renewed once on this machine, erased. One
//! place per computer, the same in the three languages: the NodeHost when it is installed, else the secure store
//! (`kept_sign_in`), never both. The refresh token is single-use at the door and a second use revokes the whole family:
//! every program renews under the same file lock as the secure store's, after it has read again what the NodeHost keeps
//!. Nothing of a token is ever said.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::oauth::{self, Tokens};
use crate::post::{claims, Outcome, SILENT};
use crate::{err, kept_sign_in, Client, Error};

/// How long a NodeHost that restarts is waited for while a sign-in is renewed, kept or erased; changed by the suites alone.
pub(crate) static RESTART_WAIT_MS: AtomicU64 = AtomicU64::new(10_000);
pub(crate) const NOT_ANSWERING: &str = "dieidos NodeHost is installed on this computer and does not answer. Start it to keep the \
    sign-in: until then, it stays in this process's memory.";
/// The refresh token was spent, and the NodeHost could not be told of the new one: said on stderr.
const NOT_KEPT: &str = "dieidos NodeHost did not answer: the renewed sign-in stays in this process's memory. Sign in again in \
    your next program.";
const NOT_REVOKED: &str = "The service could not be reached to end the sign-in there: it is erased on this computer, and ends by \
    itself at its term.";

/// What a NodeHost that restarts answers: its entry is closed, or opens with a new secret.
fn restarts(why: &str) -> bool {
    SILENT.contains(&why) || matches!(why, "ENTRY_KEY_WRONG" | "ENTRY_KEY_MISSING")
}

/// Why a route gave nothing: the NodeHost is absent or silent, or it refused by name.
enum No {
    Absent(String),
    Refused(Error),
}

impl From<No> for Error {
    fn from(no: No) -> Self {
        match no {
            No::Absent(why) => err("POST_ABSENT", format!(
                "dieidos NodeHost keeps this sign-in and does not answer ({why}): start it, then try again")),
            No::Refused(e) => e,
        }
    }
}

/// One route, tried again while the NodeHost restarts; `No::Absent` when it stays silent.
fn patiently(client: &Client, route: &str, body: &Value, bearer: Option<&str>) -> Result<Value, No> {
    let wait = Duration::from_millis(RESTART_WAIT_MS.load(Ordering::Relaxed));
    let deadline = Instant::now() + crate::within_due(wait).unwrap_or_default(); // never past the engine's wait
    loop {
        let why = match client.post_now() {
            Ok(post) => match post.call(route, body, bearer).map_err(No::Refused)? {
                Outcome::Answer(v) => return Ok(v),
                Outcome::Absent(why) => why,
            },
            Err(why) => why,
        };
        if !restarts(&why) || Instant::now() > deadline {
            return Err(No::Absent(why));
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// The sign-in kept there, and whether its access token has ended; `None` when there is none (a `logout`, or never one).
fn read(client: &Client, meta: &Value) -> Result<Option<(Tokens, bool)>, No> {
    let got = match patiently(client, "token/get", &json!({}), None) {
        Err(No::Refused(e)) if e.code == "TOKEN_ABSENT" => return Ok(None),
        got => got?,
    };
    let text = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(String::from);
    let access = text(&got["access_token"]).unwrap_or_default();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64();
    let ended = got["expires_at"].as_f64().unwrap_or(0.0) <= now + 30.0;
    Ok(Some((Tokens {
        client_id: text(&claims(&access)["client_id"]).unwrap_or_default(),
        refresh: text(&got["refresh_token"]),
        token_endpoint: text(&meta["token_endpoint"]).unwrap_or_default(),
        resource: text(&meta["resource"]),
        access,
    }, ended)))
}

/// The sign-in of the SDK's own public client kept there; `None` for any other.
pub(crate) fn found(client: &Client, client_id: &str, meta: &Value) -> Result<Option<(Tokens, bool)>, Error> {
    Ok(read(client, meta)?.filter(|(t, _)| t.client_id == client_id && !t.access.is_empty()))
}

fn put(client: &Client, t: &Tokens) -> Result<Value, No> {
    let mut body = json!({"access_token": t.access});
    if let Some(r) = &t.refresh {
        body["refresh_token"] = json!(r);
    }
    patiently(client, "token/put", &body, Some(&t.access))
}

/// The kept sign-in renewed once on this machine, whatever the number of programs: under the lock, it is read again at the
/// NodeHost; another program's is taken; none there any more (a `logout`), nothing is renewed nor written back (`None`).
pub(crate) fn renewed(client: &Client, current: &Tokens) -> Result<Option<Tokens>, Error> {
    let meta = json!({"token_endpoint": current.token_endpoint, "resource": current.resource});
    kept_sign_in::locked(&client.endpoint(), &current.client_id, || {
        let Some((here, ended)) = read(client, &meta)? else { return Ok(None) };
        if here.client_id != current.client_id {
            return oauth::renewed(current).map(Some); // another client's sign-in took its place: never read, never written over
        }
        let mut sent = current;
        // the refresh tokens this client used and the NodeHost may still show are never taken back
        let spent = here.refresh.as_ref().is_some_and(|r| client.spent.borrow().contains(r));
        if here.refresh != current.refresh && !spent {
            if !ended {
                return Ok(Some(here));
            }
            sent = &here;
        }
        let tokens = oauth::renewed(sent).inspect_err(|e| {
            if oauth::refused_by_the_door(e) {
                forget_if_holds(client, &meta, sent); // dead: the next start signs in anew
            }
        })?;
        client.spent.borrow_mut().extend(sent.refresh.clone());
        let written = match read(client, &meta) {
            Ok(None) => return Ok(None), // a logout during the exchange: not written back
            Ok(Some(_)) => put(client, &tokens).map(|_| ()),
            Err(no) => Err(no),
        };
        match written {
            Err(No::Absent(_)) => eprintln!("{NOT_KEPT}"),
            Err(No::Refused(e)) => return Err(e),
            Ok(()) => {}
        }
        Ok(Some(tokens))
    })
}

/// Erase what the door refused, read again first: another program's fresher sign-in is never touched.
fn forget_if_holds(client: &Client, meta: &Value, sent: &Tokens) {
    if matches!(read(client, meta), Ok(Some((here, _))) if here.refresh == sent.refresh) {
        let _ = patiently(client, "token/delete", &json!({}), None); // an erasure that fails adds no error
    }
}

/// A new sign-in, kept there; the one the secure store may still hold from before goes: one place per computer.
pub(crate) fn keep(client: &Client, tokens: &Tokens) -> Result<(), Error> {
    match put(client, tokens) {
        Err(No::Refused(e)) if e.code == "TOKEN_WRONG_FIRM" => return Err(err(&e.code,
            "this computer's dieidos NodeHost belongs to another account: sign in with the account that opens your Wall")),
        kept => kept?,
    };
    if let Some(chain) = client.kept.borrow().as_ref() {
        kept_sign_in::erase(chain.as_ref(), &client.endpoint(), &tokens.client_id);
    }
    Ok(())
}

/// `logout`: the NodeHost and the secure store, each tried whatever the other gave, then the sign-in ended at the door.
/// True if one of them held it; `LOGOUT_INCOMPLETE`, naming it, when one of them may still keep it.
pub(crate) fn forget(client: &Client, mine: Option<Tokens>) -> Result<bool, Error> {
    let endpoint = client.endpoint();
    let client_id = mine.as_ref().map_or_else(|| oauth::fixed_client_id(None), |t| t.client_id.clone());
    let nowhere = json!({"token_endpoint": ""});
    let (mut ending, mut left) = (Vec::from_iter(mine), Vec::new());
    // a renewal in progress ends first: nothing is written back after
    let held = kept_sign_in::locked(&endpoint, &client_id, || {
        let mut held = false;
        let there = match client.post_now() {
            Err(why) if !restarts(&why) => Ok(None), // no NodeHost
            _ => read(client, &nowhere),
        };
        let erased = there.and_then(|here| match here {
            None => Ok(false),
            Some((t, _)) => {
                ending.push(t);
                Ok(patiently(client, "token/delete", &json!({}), None)?["deleted"] == true)
            }
        });
        match erased {
            Ok(erased) => held |= erased,
            Err(No::Absent(why)) if !restarts(&why) => {}
            Err(_) => left.push("dieidos NodeHost"),
        }
        if let Some(chain) = client.kept.borrow().as_ref() {
            ending.extend(kept_sign_in::load(chain.as_ref(), &endpoint, &client_id, &nowhere));
            match kept_sign_in::erased_now(chain.as_ref(), &endpoint, &client_id) {
                Some(erased) => held |= erased,
                None => left.push("the secure store"),
            }
        }
        held
    });
    if !ended_at_the_door(&endpoint, ending) {
        eprintln!("{NOT_REVOKED}");
    }
    if !left.is_empty() {
        return Err(err("LOGOUT_INCOMPLETE", format!(
            "{} may still keep the sign-in: it did not answer. Start it, then sign out again", left.join(" and "))));
    }
    Ok(held)
}

/// Every refresh token held here, revoked at the door (RFC 7009), each once; false when one could not be.
fn ended_at_the_door(endpoint: &str, ending: Vec<Tokens>) -> bool {
    let refreshes: BTreeMap<String, String> = ending.into_iter().filter_map(|t| Some((t.refresh?, t.client_id))).collect();
    if refreshes.is_empty() {
        return true;
    }
    let Ok(meta) = oauth::discover(endpoint) else { return false };
    refreshes.iter().fold(true, |all, (refresh, client_id)| oauth::revoked(&meta, client_id, refresh) && all)
}

#[cfg(test)]
#[path = "sign_in_at_post_tests.rs"]
mod tests;
