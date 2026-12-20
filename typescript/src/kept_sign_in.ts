// The sign-in kept in the secure store, without a post (/12: « Le SDK garde la connexion »).
//
// One sign-in, by Google or Microsoft, serves every process of this person on this machine: `Client.login()` finds it,
// the client renews it by its refresh token when the door refuses the access token, and keeps the new one here; it
// asks for a sign-in only when none is kept. `logout` erases it.
//
// - The secure store only (`@napi-rs/keyring`, optional, native: Windows Credential Manager, macOS Keychain, Secret
//   Service): never a file. Without a secure store, the sign-in stays in memory, as before, and that is said; a secure store
//   that refuses to keep it is said too.
// - The entry holds the tokens and the client, never the address the refresh token goes to: the token endpoint comes
//   from the door's own discovery, at each `Client.login`.
// - One entry per door (`endpoint`) and per public client (`clientId`): a sign-in never serves another door.
// - With a post on this computer nothing changes: the post keeps the sign-in, never the secure store.
import { createHash, randomBytes } from "node:crypto";
import { closeSync, openSync, renameSync, statSync, unlinkSync } from "node:fs";
import { createRequire } from "node:module";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { ownFolder } from "./own_folder.js";
import { doorOrigin, LoginError, refusedByTheDoor, type Meta, type Tokens } from "./oauth.js";

export const SIGN_IN_SERVICE = "risen-learning";
/** The entry's name says no door and no person: a digest of the door and the client. */
export const SIGN_IN_PREFIX = "sign-in-v1:";
/** The longest entry kept, in characters: Windows Credential Manager holds 2,560 bytes, 1,280 UTF-16 characters.
 *  Past it, the access token is left out and only the refresh token is kept: the next sign-in renews it first. */
export const SIGN_IN_LIMIT = 1200;

/** The secure store, as the sign-in uses it: one value per account. */
export interface SignInKeychain {
  get(account: string): string | null;
  set(account: string, value: string): void;
  delete(account: string): boolean;
}

/** The entry's name: a digest of the door's normalised origin (`doorOrigin`: the one name the at-rest secret and the held
 *  paths' folder also take) and the client. */
export function account(endpoint: string, clientId: string): string {
  let origin: string;
  try { origin = doorOrigin(endpoint); } catch { origin = endpoint.replace(/\/+$/, ""); }
  return SIGN_IN_PREFIX + createHash("sha256").update(`${origin}\0${clientId}`).digest("hex").slice(0, 32);
}

/** The service an entry lives under, `risen-learning:<account>`: one account per service, so that Windows' keyring in
 *  Python never moves it to another target, and the three SDKs read it at one place. */
export function signInService(account: string): string {
  return `${SIGN_IN_SERVICE}:${account}`;
}

/** Read an entry of the native secure store module, or null when there is none. On Windows the entry's one target is its
 *  service's name, as Python's `keyring` names it; there `@napi-rs/keyring` 2.1.2 reads an empty string from an entry
 *  object it did not itself write (`Entry.withTarget(…).getPassword` in a new process), so the entry is found
 *  by its service and target, and its account (`findCredentials`), as the module itself lists them. */
export function readEntry(native: any, service: string, account: string, platform: string = process.platform): string | null {
  if (platform !== "win32") return new native.Entry(service, account).getPassword() || null;
  const found = (native.findCredentials(service, service) as { account: string; password: string }[])
    .find((c) => c.account === account);
  return found?.password || null;
}

/** The last refusal of the secure store to keep the sign-in: its native message alone, at most 200 characters, without
 *  control characters, and never when it holds the value or a token. */
let refusal: string | null = null;
export function lastRefusal(): string | null { return refusal; }

/** What a refusal may say: the native message, cut and cleaned; nothing when it holds any of `secrets`. */
export function refusalSaid(error: unknown, secrets: (string | undefined)[]): string | null {
  const message = error instanceof Error ? error.message : String(error);
  if (secrets.some((s) => s && message.includes(s))) return null;
  const clean = message.replace(/[\u0000-\u001f\u007f-\u009f]/g, " ").trim().slice(0, 200);
  return clean || null;
}

/** The secure store, or null when this machine has none (`@napi-rs/keyring` absent, or no backend); `load` and
 *  `platform` are given by the suites, with a stand-in module. */
export function systemSignInKeychain(load: () => any = () => createRequire(__filename)("@napi-rs/keyring"),
  platform: string = process.platform): SignInKeychain | null {
  try {
    const native = load();
    const { Entry } = native;
    // Each entry under a service of its own (`signInService`); on Windows its one target is the service's name, the
    // target Python's `keyring` gives the only account of a service. Never build an Entry to read: on Windows
    // `withTarget` creates an empty entry, or empties the one present; built to write or erase only.
    const entry = (a: string) => platform === "win32" ? Entry.withTarget(signInService(a), signInService(a), a) : new Entry(signInService(a), a);
    return {
      get: (a) => readEntry(native, signInService(a), a, platform),
      set: (a, v) => entry(a).setPassword(v),
      delete: (a) => entry(a).deletePassword(),
    };
  } catch {
    return null;
  }
}

/** The kept sign-in for this door and client, or null (none kept, no secure store, or an entry not readable). The token
 *  endpoint and the resource are those of `meta`, the door's discovery, never the entry's. */
export function load(chain: SignInKeychain | null, endpoint: string, clientId: string, meta: Meta): Tokens | null {
  if (!chain) return null;
  try {
    const kept = chain.get(account(endpoint, clientId));
    if (!kept) return null;
    const t = JSON.parse(kept);
    const access = typeof t.access === "string" ? t.access : "";
    // an entry with no access token (too long to keep) serves by its refresh token alone
    if (t.client_id !== clientId || (!access && !t.refresh)) return null;
    return { access, clientId: t.client_id, tokenEndpoint: meta.token_endpoint,
      ...(t.refresh ? { refresh: t.refresh } : {}), ...(meta.resource ? { resource: meta.resource } : {}) };
  } catch {
    return null;
  }
}

/** The entry for these tokens, the same in the three languages (`access`, `refresh`, `client_id`): without its access
 *  token past the bound; null when even that is too long. */
function entryOf(tokens: Tokens): string | null {
  const entry = JSON.stringify({ access: tokens.access, refresh: tokens.refresh ?? null, client_id: tokens.clientId });
  if (entry.length <= SIGN_IN_LIMIT) return entry;
  const alone = JSON.stringify({ refresh: tokens.refresh ?? null, client_id: tokens.clientId });
  return tokens.refresh && alone.length <= SIGN_IN_LIMIT ? alone : null;
}

/** Do these tokens fit in one entry (at worst by the refresh token alone)? */
export function fits(tokens: Tokens): boolean {
  return entryOf(tokens) !== null;
}

/** The sign-in another process kept since `current` was read: the entry's tokens when they are not `current`'s, else
 *  null. Read before a renewal: a refresh token already turned, replayed, revokes the whole family at the door. */
export function fresher(chain: SignInKeychain | null, endpoint: string, current: Tokens): Tokens | null {
  if (!chain) return null;
  try {
    const kept = chain.get(account(endpoint, current.clientId));
    if (!kept) return null;
    const t = JSON.parse(kept);
    if (t.client_id !== current.clientId) return null;
    const access = typeof t.access === "string" ? t.access : "";
    const refresh = typeof t.refresh === "string" ? t.refresh : undefined;
    if ((refresh ?? null) === (current.refresh ?? null) && (!access || access === current.access)) return null;
    return { ...current, access, ...(refresh ? { refresh } : {}) };
  } catch {
    return null;
  }
}

/** Keep the sign-in; false when this machine has no secure store, or it refuses (it stays in memory). */
export function save(chain: SignInKeychain | null, endpoint: string, tokens: Tokens): boolean {
  if (!chain) return false;
  const entry = entryOf(tokens);
  try {
    if (entry === null) return false;
    chain.set(account(endpoint, tokens.clientId), entry);
    refusal = null;
    return true;
  } catch (e) {
    refusal = refusalSaid(e, [entry ?? undefined, tokens.access, tokens.refresh]);
    return false;
  }
}

/** Is a sign-in kept for this door and client? */
export function held(chain: SignInKeychain | null, endpoint: string, clientId: string): boolean {
  try {
    return chain !== null && !!chain.get(account(endpoint, clientId));
  } catch {
    return false;
  }
}

/** Erase the kept sign-in; true if there was one. */
export function erase(chain: SignInKeychain | null, endpoint: string, clientId: string): boolean {
  return erasedNow(chain, endpoint, clientId) === true;
}

/** `erase`, and null when the secure store refused: the sign-in may still be there. */
export function erasedNow(chain: SignInKeychain | null, endpoint: string, clientId: string): boolean | null {
  if (!chain) return false;
  try {
    const a = account(endpoint, clientId);
    if (!chain.get(a)) return false;
    return chain.delete(a) && !chain.get(a) ? true : null;
  } catch {
    return null;
  }
}

/** One renewal at a time on this machine for one kept sign-in. `waitMs`: how long a renewal waits
 *  for another process's; past it, the entry is read once more and the renewal goes on without the lock.
 *  `deadMs`: the network's bound on a renewal (300 s) and a margin; a lock older than that was left by a process that
 *  died, and is taken away. Changed by the suites alone. */
export const renewalLock = { waitMs: 10_000, deadMs: 300_000 + 60_000 };

/** The lock's place: an empty file, mode 0600, in the SDK's folder, named by the entry's digest alone. */
export function renewalLockPath(endpoint: string, clientId: string): string {
  const folder = process.env.RISEN_LEARNING_LANES ?? join(homedir(), ".risen-learning", "lanes");
  return join(folder, `sign-in-${account(endpoint, clientId).slice(SIGN_IN_PREFIX.length)}.lock`);
}

/** A lock older than `deadMs`, left by a process that died: renamed to a name of its own, then erased. One process
 *  alone succeeds the rename; the lock of another is never unlinked in place. */
function takeAwayIfDead(lock: string): void {
  let dead: string;
  try {
    if (Date.now() - statSync(lock).mtimeMs <= renewalLock.deadMs) return;
    dead = `${lock}.${randomBytes(8).toString("hex")}.dead`;
    renameSync(lock, dead);
  } catch {
    return; // gone meanwhile, or renamed by another process first
  }
  try { unlinkSync(dead); } catch { /* erased already */ }
}

/** The lock taken, or not past the wait; the function given back lets it go. */
export async function renewalLockTaken(endpoint: string, clientId: string): Promise<() => void> {
  const lock = renewalLockPath(endpoint, clientId);
  try {
    ownFolder(dirname(lock)); // a sign-in may come before any held path
  } catch {
    return () => {}; // N1: a folder that cannot be made is no lock, never a refusal
  }
  const deadline = Date.now() + renewalLock.waitMs;
  for (;;) {
    try {
      const fd = openSync(lock, "wx", 0o600), taken = Date.now();
      return () => {
        closeSync(fd);
        // held past the bound, another process may have taken it away and laid its own: that one is never removed
        if (Date.now() - taken < renewalLock.deadMs) try { unlinkSync(lock); } catch { /* gone */ }
      };
    } catch {
      takeAwayIfDead(lock);
      if (Date.now() > deadline) return () => {};
      await new Promise((r) => setTimeout(r, 20));
    }
  }
}

/** The kept sign-in renewed once on this machine, whatever the number of processes: under the
 *  lock, the entry is read again; when another process changed it, its tokens are taken, renewed only if it keeps no
 *  access token; else `renew(current)`, kept, and only then the lock is let go. The refresh token is single-use at the
 *  door, and a second use revokes the whole family. Past the wait, the same steps without the lock. Without a
 *  secure store the sign-in lives in this process alone: renewed as it is. */
/** The kept sign-in was erased on this machine (`logout`) while a Client held it: never renewed, never written again. */
export const ERASED = "ERASED";

/** The secure store answers, and holds no entry for this door and client: a `logout`. Read on its own,
 *  never by `fresher`. A secure store that fails is no answer: then as before. */
export function erased(chain: SignInKeychain, endpoint: string, clientId: string): boolean {
  try {
    return !chain.get(account(endpoint, clientId));
  } catch {
    return false;
  }
}

export async function renewedKept(chain: SignInKeychain | null, endpoint: string, current: Tokens,
  renew: (t: Tokens) => Promise<Tokens>, fromStore = false): Promise<Tokens> {
  if (!chain) return renew(current);
  const release = await renewalLockTaken(endpoint, current.clientId);
  try {
    const gone = () => new LoginError(ERASED, "the kept sign-in was erased on this machine: sign in again");
    if (fromStore && erased(chain, endpoint, current.clientId)) throw gone(); // a logout: nothing renewed
    const other = fresher(chain, endpoint, current);
    if (other?.access) return other;
    const sent = other ?? current;
    let tokens: Tokens;
    try {
      tokens = await renew(sent);
    } catch (e) {
      if (refusedByTheDoor(e)) eraseIfHolds(chain, endpoint, sent); // dead: the next start signs in anew
      throw e;
    }
    if (fromStore && erased(chain, endpoint, current.clientId)) throw gone(); // a logout during the exchange: not written back
    save(chain, endpoint, tokens);
    return tokens;
  } finally {
    release();
  }
}

/** Erase the entry the door refused, read again first: only while it still holds the refresh token that was sent.
 *  another process's fresher entry is never touched. Nothing else is erased; a failure is silent. */
function eraseIfHolds(chain: SignInKeychain, endpoint: string, sent: Tokens): void {
  if (!sent.refresh) return;
  try {
    const a = account(endpoint, sent.clientId);
    const kept = chain.get(a);
    const t = kept ? JSON.parse(kept) : null;
    if (t && t.client_id === sent.clientId && t.refresh === sent.refresh) chain.delete(a);
  } catch {
    // an erasure that fails adds no error
  }
}

