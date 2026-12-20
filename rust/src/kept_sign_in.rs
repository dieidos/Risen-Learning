//! The sign-in kept in the secure store, without a post (/12: « Le SDK garde la connexion »).
//!
//! One sign-in, by Google or Microsoft, serves every process of this person on this machine: `Client::login` finds
//! it, the client renews it by its refresh token when the door refuses the access token, and keeps the new one here;
//! it asks for a sign-in only when none is kept. `logout` erases it.
//!
//! - The secure store only (feature `secure-store`, native backends alone: Windows Credential Manager, macOS Keychain,
//!   Secret Service): never a file. Without the feature or a secure store, the sign-in stays in memory, as before, and
//!   that is said; a secure store that refuses to keep it is said too.
//! - The entry holds the tokens and the client, never the address the refresh token goes to: the token endpoint comes
//!   from the door's own discovery, at each `Client::login`.
//! - One entry per door (`endpoint`) and per public client (`client_id`): a sign-in never serves another door.
//! - With a post on this computer, the post keeps the sign-in (`sign_in_at_post`), never the secure store.

use std::fmt::Write as _;

use ring::digest::{digest, SHA256};
use serde_json::{json, Value};

use crate::oauth::Tokens;

pub const SERVICE: &str = "risen-learning";
/// The entry's name says no door and no person: a digest of the door and the client.
pub const PREFIX: &str = "sign-in-v1:";
/// The longest entry kept, in characters: Windows Credential Manager holds 2,560 bytes, 1,280 UTF-16 characters. Past
/// it, the access token is left out and only the refresh token is kept: the next sign-in renews it first.
pub const LIMIT: usize = 1200;

/// The secure store, as the sign-in uses it: one value per account.
pub trait SignInKeychain {
    fn get(&self, account: &str) -> Result<Option<String>, String>;
    fn set(&self, account: &str, value: &str) -> Result<(), String>;
    fn delete(&self, account: &str) -> Result<bool, String>;
}

/// The entry's name: a digest of the door's normalised origin (`oauth::door_origin`: the one name the at-rest secret and
/// the held paths' folder also take) and the client.
pub fn account(endpoint: &str, client_id: &str) -> String {
    let d = digest(&SHA256, format!("{}\0{client_id}", crate::oauth::door_origin(endpoint)).as_bytes());
    let mut name = String::from(PREFIX);
    for b in &d.as_ref()[..16] {
        let _ = write!(name, "{b:02x}");
    }
    name
}

/// The service an entry lives under, `risen-learning:<account>`: one account per service, so that Windows' keyring in
/// Python never moves it to another target, and the three SDKs read it at one place.
pub fn service(account: &str) -> String {
    format!("{SERVICE}:{account}")
}

/// The secure store (feature `secure-store`); on Windows the one target is the service's name, the target Python's
/// `keyring` gives the only account of a service.
pub struct SystemSignInKeychain;

/// Said when a kept sign-in's target holds another account (S5): it is not read, and nothing is written over it.
#[cfg(feature = "secure-store")]
const OTHER_ACCOUNT: &str = "the kept sign-in's entry holds another account: not read, nothing written over it";

/// on Windows a target holds one credential, whatever account an
/// entry names, and Python's `keyring` moves the account it found there to `<account>@<target>` when another writes:
/// the value read is the account's only when the credential's UserName is that account; otherwise `refused`.
#[cfg_attr(not(any(feature = "secure-store", test)), allow(dead_code))]
pub(crate) fn owned_value(account: &str, user: Result<Option<String>, String>,
                          value: impl FnOnce() -> Result<Option<String>, String>, refused: &str) -> Result<Option<String>, String> {
    match user? {
        None => Ok(None),
        Some(u) if u == account => value(),
        Some(_) => Err(refused.to_string()),
    }
}

/// May this account write or erase the credential its target holds? Only when there is none, or it is the account's
/// own (S5, S5d).
#[cfg_attr(not(any(feature = "secure-store", test)), allow(dead_code))]
pub(crate) fn may_touch(account: &str, user: Option<&str>) -> bool {
    !matches!(user, Some(u) if u != account)
}

/// The UserName of the credential an entry reaches, or None when there is none (S5).
#[cfg(feature = "secure-store")]
pub(crate) fn user_of(e: &keyring::Entry) -> Result<Option<String>, String> {
    match e.get_attributes() {
        Ok(a) => Ok(Some(a.get("username").cloned().unwrap_or_default())),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// The value an entry reaches, the account's alone on Windows (S5).
#[cfg(feature = "secure-store")]
pub(crate) fn read_owned(e: &keyring::Entry, account: &str, refused: &str) -> Result<Option<String>, String> {
    let password = || match e.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.to_string()),
    };
    if cfg!(windows) { owned_value(account, user_of(e), password, refused) } else { password() }
}

/// On Windows, an entry whose target holds another account is never written over (S5).
#[cfg(feature = "secure-store")]
pub(crate) fn write_owned(e: &keyring::Entry, account: &str, value: &str, refused: &str) -> Result<(), String> {
    if cfg!(windows) && !may_touch(account, user_of(e)?.as_deref()) {
        return Err(refused.to_string());
    }
    e.set_password(value).map_err(|e| e.to_string())
}

#[cfg(feature = "secure-store")]
fn entry(account: &str) -> Result<keyring::Entry, String> {
    let service = service(account);
    let e = if cfg!(windows) {
        keyring::Entry::new_with_target(&service, &service, account)
    } else {
        keyring::Entry::new(&service, account)
    };
    e.map_err(|e| e.to_string())
}

impl SignInKeychain for SystemSignInKeychain {
    #[cfg(feature = "secure-store")]
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        read_owned(&entry(account)?, account, OTHER_ACCOUNT)
    }
    #[cfg(feature = "secure-store")]
    fn set(&self, account: &str, value: &str) -> Result<(), String> {
        write_owned(&entry(account)?, account, value, OTHER_ACCOUNT)
    }
    #[cfg(feature = "secure-store")]
    fn delete(&self, account: &str) -> Result<bool, String> {
        let e = entry(account)?;
        // S5d: a target that holds another account is never erased
        if cfg!(windows) && !may_touch(account, user_of(&e)?.as_deref()) {
            return Err(OTHER_ACCOUNT.to_string());
        }
        match e.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(e) => Err(e.to_string()),
        }
    }
    #[cfg(not(feature = "secure-store"))]
    fn get(&self, _account: &str) -> Result<Option<String>, String> {
        Err("this build has no secure store: build risen-learning with the `secure-store` feature".into())
    }
    #[cfg(not(feature = "secure-store"))]
    fn set(&self, _account: &str, _value: &str) -> Result<(), String> {
        Err("this build has no secure store".into())
    }
    #[cfg(not(feature = "secure-store"))]
    fn delete(&self, _account: &str) -> Result<bool, String> {
        Err("this build has no secure store".into())
    }
}

/// Is this secure store there? (A build without the feature, or a machine without a secure store, has none.)
pub fn available(chain: &dyn SignInKeychain) -> bool {
    chain.get(&account("", "probe")).is_ok()
}

/// The kept sign-in for this door and client, or `None` (none kept, no secure store, or an entry not readable). The token
/// endpoint and the resource are those of `meta`, the door's discovery, never the entry's.
pub fn load(chain: &dyn SignInKeychain, endpoint: &str, client_id: &str, meta: &Value) -> Option<Tokens> {
    let kept = chain.get(&account(endpoint, client_id)).ok()??;
    let t: Value = serde_json::from_str(&kept).ok()?;
    let text = |k: &str| t[k].as_str().map(String::from);
    let tokens = Tokens {
        access: text("access").unwrap_or_default(),
        refresh: text("refresh"),
        client_id: text("client_id")?,
        token_endpoint: meta["token_endpoint"].as_str()?.to_string(),
        resource: meta["resource"].as_str().map(String::from),
    };
    // an entry with no access token (too long to keep) serves by its refresh token alone
    (tokens.client_id == client_id && (!tokens.access.is_empty() || tokens.refresh.is_some())).then_some(tokens)
}

/// The entry for these tokens, the same in the three languages (`access`, `refresh`, `client_id`, compact JSON):
/// without its access token past the bound; `None` when even that is too long.
fn entry_text(tokens: &Tokens) -> Option<String> {
    let full = json!({"access": tokens.access, "refresh": tokens.refresh, "client_id": tokens.client_id}).to_string();
    if full.chars().count() <= LIMIT {
        return Some(full);
    }
    let alone = json!({"refresh": tokens.refresh, "client_id": tokens.client_id}).to_string();
    (tokens.refresh.is_some() && alone.chars().count() <= LIMIT).then_some(alone)
}

/// Do these tokens fit in one entry (at worst by the refresh token alone)?
pub fn fits(tokens: &Tokens) -> bool {
    entry_text(tokens).is_some()
}

/// The sign-in another process kept since `current` was read: the entry's tokens when they are not `current`'s, else
/// `None`. Read before a renewal: a refresh token already turned, replayed, revokes the whole family at the door.
pub fn fresher(chain: &dyn SignInKeychain, endpoint: &str, current: &Tokens) -> Option<Tokens> {
    let kept = chain.get(&account(endpoint, &current.client_id)).ok()??;
    let t: Value = serde_json::from_str(&kept).ok()?;
    if t["client_id"].as_str() != Some(current.client_id.as_str()) {
        return None;
    }
    let access = t["access"].as_str().unwrap_or_default().to_string();
    let refresh = t["refresh"].as_str().map(String::from);
    if refresh == current.refresh && (access.is_empty() || access == current.access) {
        return None;
    }
    Some(Tokens { access, refresh: refresh.or_else(|| current.refresh.clone()), ..current.clone() })
}

/// Keep the sign-in; false when there is no secure store, or it refuses (it stays in memory).
pub fn save(chain: &dyn SignInKeychain, endpoint: &str, tokens: &Tokens) -> bool {
    entry_text(tokens).is_some_and(|e| chain.set(&account(endpoint, &tokens.client_id), &e).is_ok())
}

/// Is a sign-in kept for this door and client?
pub fn held(chain: &dyn SignInKeychain, endpoint: &str, client_id: &str) -> bool {
    matches!(chain.get(&account(endpoint, client_id)), Ok(Some(_)))
}

/// Erase the kept sign-in; true if there was one.
pub fn erase(chain: &dyn SignInKeychain, endpoint: &str, client_id: &str) -> bool {
    chain.delete(&account(endpoint, client_id)).unwrap_or(false)
}

/// `erase`, and `None` when the secure store refused: the sign-in may still be there. No secure store here: false.
pub(crate) fn erased_now(chain: &dyn SignInKeychain, endpoint: &str, client_id: &str) -> Option<bool> {
    if !available(chain) {
        return Some(false);
    }
    let name = account(endpoint, client_id);
    if chain.get(&name).ok()?.is_none() {
        return Some(false);
    }
    (chain.delete(&name).ok()? && chain.get(&name).ok()?.is_none()).then_some(true)
}

/// `work` under the kept sign-in's lock of this machine, let go at its end; past the wait, without it.
pub(crate) fn locked<T>(endpoint: &str, client_id: &str, work: impl FnOnce() -> T) -> T {
    locked_within(endpoint, client_id, LOCK_WAIT, LOCK_DEAD, work)
}

fn locked_within<T>(endpoint: &str, client_id: &str, wait: std::time::Duration, dead: std::time::Duration,
    work: impl FnOnce() -> T) -> T {
    let lock = renewal_lock_path(endpoint, client_id);
    let taken = renewal_lock_taken(&lock, wait, dead);
    let out = work();
    // held past the bound, another process may have taken it away and laid its own: that one is never removed
    if taken.is_some_and(|at| at.elapsed() < dead) {
        let _ = std::fs::remove_file(&lock);
    }
    out
}

/// How long a renewal waits for another process's: past it, the entry is read once more and the
/// renewal goes on without the lock, as before the lock existed.
#[doc(hidden)]
pub const LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
/// The network's bound on a renewal (300 s), then a margin: a lock older than this was left by a process that died, and
/// is taken away. A younger one is never touched.
#[doc(hidden)]
pub const LOCK_DEAD: std::time::Duration = std::time::Duration::from_secs(300 + 60);

/// The lock's place: an empty file in the SDK's folder (`RISEN_LEARNING_LANES`, else `~/.risen-learning/lanes`), named by
/// the entry's digest alone.
#[doc(hidden)]
pub fn renewal_lock_path(endpoint: &str, client_id: &str) -> std::path::PathBuf {
    let folder = std::env::var_os("RISEN_LEARNING_LANES").map(std::path::PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
        std::path::PathBuf::from(home).join(".risen-learning").join("lanes")
    });
    folder.join(format!("sign-in-{}.lock", &account(endpoint, client_id)[PREFIX.len()..]))
}

/// A lock older than `dead`, left by a process that died: renamed to a name of its own, then erased. One process alone
/// succeeds the rename; the lock of another is never removed in place.
fn take_away_if_dead(lock: &std::path::Path, dead: std::time::Duration) {
    let old = std::fs::metadata(lock).and_then(|m| m.modified()).ok()
        .and_then(|t| t.elapsed().ok()).is_some_and(|age| age > dead);
    if !old {
        return;
    }
    let mut drawn = [0u8; 8];
    if ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut drawn).is_err() {
        return;
    }
    let mut name = lock.as_os_str().to_owned();
    name.push(format!(".{}.dead", drawn.iter().fold(String::new(), |mut s, b| { let _ = write!(s, "{b:02x}"); s })));
    let renamed = std::path::PathBuf::from(name);
    if std::fs::rename(lock, &renamed).is_ok() {
        let _ = std::fs::remove_file(&renamed);
    }
}

/// The lock, taken within `wait`, or `None` past it: an empty file, mode 0600, its folder made if missing.
fn renewal_lock_taken(lock: &std::path::Path, wait: std::time::Duration, dead: std::time::Duration) -> Option<std::time::Instant> {
    if let Some(folder) = lock.parent() {
        let _ = crate::held_lanes::own_folder(folder);
    }
    let deadline = std::time::Instant::now() + wait;
    loop {
        let mut open = std::fs::OpenOptions::new();
        open.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
        if open.open(lock).is_ok() {
            return Some(std::time::Instant::now());
        }
        take_away_if_dead(lock, dead);
        if std::time::Instant::now() > deadline {
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// The kept sign-in renewed once on this machine, whatever the number of processes: under the
/// lock, the entry is read again; when another process changed it, its tokens are taken, renewed only if it keeps no
/// access token; else `renew(current)`, kept, and only then the lock is let go. The refresh token is single-use at the
/// door, and a second use revokes the whole family. Past the wait, the same steps without the lock.
#[doc(hidden)]
pub fn renewed_kept<E: 'static>(chain: &dyn SignInKeychain, endpoint: &str, current: &Tokens,
    renew: impl FnOnce(&Tokens) -> Result<Tokens, E>) -> Result<Tokens, E> {
    renewed_kept_within(chain, endpoint, current, renew, LOCK_WAIT, LOCK_DEAD)
}

/// `renewed_kept`, with the wait and the dead lock's age given (the suites alone).
#[doc(hidden)]
pub fn renewed_kept_within<E: 'static>(chain: &dyn SignInKeychain, endpoint: &str, current: &Tokens,
    renew: impl FnOnce(&Tokens) -> Result<Tokens, E>, wait: std::time::Duration, dead: std::time::Duration) -> Result<Tokens, E> {
    Ok(renewed(chain, endpoint, current, renew, wait, dead, false)?.expect("never erased unless read from the store"))
}

/// `renewed_kept` for a sign-in read from this secure store or kept there: `Ok(None)` when its entry is gone (a
/// `logout`) before the renewal or during it — nothing renewed, nothing written back.
pub(crate) fn renewed_kept_from_store<E: 'static>(chain: &dyn SignInKeychain, endpoint: &str, current: &Tokens,
    renew: impl FnOnce(&Tokens) -> Result<Tokens, E>) -> Result<Option<Tokens>, E> {
    renewed(chain, endpoint, current, renew, LOCK_WAIT, LOCK_DEAD, true)
}

/// The secure store answers, and holds no entry for this door and client: a `logout`. Read on its own,
/// never by `fresher`. A secure store that fails is no answer: then as before.
fn erased(chain: &dyn SignInKeychain, endpoint: &str, client_id: &str) -> bool {
    matches!(chain.get(&account(endpoint, client_id)).as_ref().map(|e| e.as_deref()), Ok(None | Some("")))
}

fn renewed<E: 'static>(chain: &dyn SignInKeychain, endpoint: &str, current: &Tokens,
    renew: impl FnOnce(&Tokens) -> Result<Tokens, E>, wait: std::time::Duration, dead: std::time::Duration,
    from_store: bool) -> Result<Option<Tokens>, E> {
    locked_within(endpoint, &current.client_id, wait, dead, || {
        if from_store && erased(chain, endpoint, &current.client_id) {
            return Ok(None); // a logout: nothing renewed
        }
        let other = fresher(chain, endpoint, current);
        if let Some(t) = other.as_ref().filter(|t| !t.access.is_empty()) {
            return Ok(Some(t.clone()));
        }
        let sent = other.as_ref().unwrap_or(current);
        let tokens = renew(sent).inspect_err(|e| {
            let refused = (e as &dyn std::any::Any).downcast_ref::<crate::Error>().is_some_and(crate::oauth::refused_by_the_door);
            if refused {
                erase_if_holds(chain, endpoint, sent); // dead: the next start signs in anew
            }
        })?;
        if from_store && erased(chain, endpoint, &current.client_id) {
            return Ok(None); // a logout during the exchange: nothing written back
        }
        save(chain, endpoint, &tokens);
        Ok(Some(tokens))
    })
}

/// Erase the entry the door refused, read again first: only while it still holds the refresh token that was sent; another process's fresher entry is never touched. Nothing else is erased; a failure is silent.
fn erase_if_holds(chain: &dyn SignInKeychain, endpoint: &str, sent: &Tokens) {
    let Some(refresh) = sent.refresh.as_deref() else { return };
    let name = account(endpoint, &sent.client_id);
    let Ok(Some(kept)) = chain.get(&name) else { return };
    let Ok(t) = serde_json::from_str::<Value>(&kept) else { return };
    if t["client_id"].as_str() == Some(sent.client_id.as_str()) && t["refresh"].as_str() == Some(refresh) {
        let _ = chain.delete(&name); // an erasure that fails adds no error
    }
}

#[cfg(test)]
mod erased {
    //! a `logout` is never undone by a renewal. No network, a stand-in secure store.
    use std::cell::RefCell;
    use std::collections::HashMap;

    use super::{account, renewed_kept, renewed_kept_from_store, SignInKeychain, Tokens};

    #[derive(Default)]
    struct StandIn(RefCell<HashMap<String, String>>, bool);
    impl SignInKeychain for StandIn {
        fn get(&self, a: &str) -> Result<Option<String>, String> {
            if self.1 {
                return Err("busy".into());
            }
            Ok(self.0.borrow().get(a).cloned())
        }
        fn set(&self, a: &str, v: &str) -> Result<(), String> {
            self.0.borrow_mut().insert(a.into(), v.into());
            Ok(())
        }
        fn delete(&self, a: &str) -> Result<bool, String> {
            Ok(self.0.borrow_mut().remove(a).is_some())
        }
    }

    const DOOR: &str = "https://door.example";
    fn tokens(access: &str, refresh: &str) -> Tokens {
        Tokens { access: access.into(), refresh: Some(refresh.into()), client_id: "risen-learning-personal".into(),
            token_endpoint: format!("{DOOR}/token"), resource: None }
    }
    fn name() -> String {
        // the lock's folder under the temporary one, the same for every test here: never the person's own
        std::env::set_var("RISEN_LEARNING_LANES", std::env::temp_dir().join(format!("rl-c4-{}", std::process::id())));
        account(DOOR, "risen-learning-personal")
    }

    #[test]
    fn an_entry_erased_before_the_renewal_is_not_renewed_nor_written() {
        let _ = name();
        let chain = StandIn::default();
        let mut renewed = 0;
        let got = renewed_kept_from_store(&chain, DOOR, &tokens("a0", "r0"), |_| -> Result<Tokens, ()> {
            renewed += 1;
            Ok(tokens("a1", "r1"))
        });
        assert!(matches!(got, Ok(None)));
        assert_eq!(renewed, 0);
        assert!(chain.0.borrow().is_empty());
    }

    #[test]
    fn an_entry_erased_during_the_exchange_is_not_written_back() {
        let chain = StandIn::default();
        chain.set(&name(), r#"{"access":"a0","refresh":"r0","client_id":"risen-learning-personal"}"#).unwrap();
        let got = renewed_kept_from_store(&chain, DOOR, &tokens("a0", "r0"), |_| -> Result<Tokens, ()> {
            chain.delete(&name()).unwrap(); // `logout` in another terminal, while the door answers
            Ok(tokens("a1", "r1"))
        });
        assert!(matches!(got, Ok(None)));
        assert!(chain.0.borrow().is_empty());
    }

    #[test]
    fn a_sign_in_the_store_never_kept_is_renewed_as_before() {
        let _ = name();
        let chain = StandIn::default(); // a secure store that refused to keep it: no entry, and that is no logout
        let got = renewed_kept(&chain, DOOR, &tokens("a0", "r0"), |_| -> Result<Tokens, ()> { Ok(tokens("a1", "r1")) });
        assert_eq!(got.map(|t| t.access), Ok("a1".to_owned()));
        assert!(chain.0.borrow().get(&name()).is_some_and(|e| e.contains("r1")));
    }

    #[test]
    fn a_failing_store_is_no_logout() {
        let _ = name();
        let chain = StandIn(RefCell::default(), true);
        let got = renewed_kept_from_store(&chain, DOOR, &tokens("a0", "r0"), |_| -> Result<Tokens, ()> { Ok(tokens("a1", "r1")) });
        assert_eq!(got.map(|t| t.map(|t| t.access)), Ok(Some("a1".to_owned())), "no answer: renewed as before");
    }
}
