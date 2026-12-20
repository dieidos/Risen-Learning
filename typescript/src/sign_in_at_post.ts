// The sign-in the dieidos NodeHost of this computer keeps: found, renewed once on this machine, erased. One place
// per computer, the same in the three languages: the NodeHost when it is installed, else the secure store
// (`kept_sign_in.ts`), never both. The refresh token is single-use at the door and a second use revokes the whole family:
// every program renews under the same file lock as the secure store's, after it has read again what the NodeHost keeps
//. Nothing of a token is ever said. Internal: no entry point exports this module.
import { RisenLearningError } from "./browser.js";
import * as kept from "./kept_sign_in.js";
import type { SignInKeychain } from "./kept_sign_in.js";
import { discover, LoginError, refusedByTheDoor, renewed as atTheDoor, revoked, type Meta, type Tokens } from "./oauth.js";
import { lookAgain, PostAbsent, PostRefused, SILENT, type LocalPost } from "./post.js";

/** How long a NodeHost that restarts is waited for while a sign-in is renewed, kept or erased; changed by the suites alone. */
export const restart = { waitMs: 10_000 };
/** What a NodeHost that restarts answers: its entry is closed, or opens with a new secret. */
const RESTARTS = new Set([...SILENT, "ENTRY_KEY_WRONG", "ENTRY_KEY_MISSING"]);
export const NOT_ANSWERING = "dieidos NodeHost is installed on this computer and does not answer. Start it to keep the sign-in: "
  + "until then, it stays in this process's memory.";
/** The refresh token was spent, and the NodeHost could not be told of the new one: said on stderr. */
export const NOT_KEPT = "dieidos NodeHost did not answer: the renewed sign-in stays in this process's memory. Sign in again in "
  + "your next program.";
export const NOT_REVOKED = "The service could not be reached to end the sign-in there: it is erased on this computer, and ends by "
  + "itself at its term.";
/** Where this module speaks; the suites listen. */
export const told = { err: (line: string): void => { process.stderr.write(line + "\n"); } };

/** The NodeHost is installed here and does not answer now: never « no post » for the sign-in it keeps. */
export function silent(post: LocalPost | null | undefined): boolean {
  return !!post && typeof post.absent === "string" && SILENT.has(post.absent);
}

/** One route, tried again while the NodeHost restarts; `PostAbsent` when it stays silent. */
async function patiently(post: LocalPost, route: string, body: Record<string, unknown> = {}, bearer?: string): Promise<any> {
  const deadline = Date.now() + restart.waitMs;
  for (;;) {
    lookAgain(post);
    const got = await post.call(route, body, bearer);
    if (got !== null) return got;
    const why = post.absent ?? "POST_UNREACHABLE";
    if (!RESTARTS.has(why) || Date.now() > deadline) throw new PostAbsent(why);
    await new Promise((ok) => setTimeout(ok, 250));
  }
}

/** The access token's claims, read and NOT verified (the post verifies it): only `client_id`, for the refresh. */
export function claims(jwt: string): Record<string, unknown> {
  try { return JSON.parse(Buffer.from(jwt.split(".")[1] ?? "", "base64url").toString("utf8")); } catch { return {}; }
}

interface Kept { tokens: Tokens; ended: boolean }

/** The sign-in kept there, and whether its access token has ended; null when there is none (a `logout`, or never one). */
async function read(post: LocalPost, meta: Meta): Promise<Kept | null> {
  let got: any;
  try { got = await patiently(post, "token/get"); } catch (e) {
    if (e instanceof PostRefused && e.code === "TOKEN_ABSENT") return null;
    throw e;
  }
  const access = String(got.access_token ?? "");
  return { tokens: { access, clientId: String(claims(access).client_id ?? ""), tokenEndpoint: meta.token_endpoint,
    ...(got.refresh_token ? { refresh: String(got.refresh_token) } : {}), ...(meta.resource ? { resource: meta.resource } : {}) },
    ended: Number(got.expires_at ?? 0) <= Date.now() / 1000 + 30 };
}

/** The sign-in of the SDK's own public client kept there; null for any other. */
export async function found(post: LocalPost, clientId: string, meta: Meta): Promise<Kept | null> {
  const got = await read(post, meta);
  return got && got.tokens.clientId === clientId && got.tokens.access ? got : null;
}

const put = (post: LocalPost, t: Tokens): Promise<any> =>
  patiently(post, "token/put", { access_token: t.access, ...(t.refresh ? { refresh_token: t.refresh } : {}) }, t.access);

const erased = (): LoginError => new LoginError(kept.ERASED, "the kept sign-in was erased on this machine: sign in again");

/** The kept sign-in renewed once on this machine, whatever the number of programs: under the lock, it is read again at the
 *  NodeHost; another program's is taken; none there any more (a `logout`), nothing is renewed nor written back (`ERASED`).
 *  `spent`: the refresh tokens this client used and the NodeHost may still show, never taken back. */
export async function renewed(post: LocalPost, endpoint: string, current: Tokens, spent: Set<string>): Promise<Tokens> {
  const meta: Meta = { token_endpoint: current.tokenEndpoint, ...(current.resource ? { resource: current.resource } : {}) };
  const release = await kept.renewalLockTaken(endpoint, current.clientId);
  try {
    let here: Kept | null;
    try { here = await read(post, meta); } catch (e) {
      if (!(e instanceof PostAbsent)) throw e;
      throw new RisenLearningError("POST_ABSENT", `dieidos NodeHost keeps this sign-in and does not answer (${e.reason}): start it, then try again`);
    }
    if (!here) throw erased();
    // another client's sign-in took its place: never read, never written over
    if (here.tokens.clientId !== current.clientId) return await atTheDoor(current);
    let sent = current;
    if (here.tokens.refresh !== current.refresh && !spent.has(here.tokens.refresh ?? "")) {
      if (!here.ended) return here.tokens;
      sent = here.tokens;
    }
    let tokens: Tokens;
    try { tokens = await atTheDoor(sent); } catch (e) {
      if (refusedByTheDoor(e)) await forgetIfHolds(post, meta, sent); // dead: the next start signs in anew
      throw e;
    }
    if (sent.refresh) spent.add(sent.refresh);
    try {
      if (!(await read(post, meta))) throw erased(); // a logout during the exchange: not written back
      await put(post, tokens);
    } catch (e) {
      if (!(e instanceof PostAbsent)) throw e;
      told.err(NOT_KEPT);
    }
    return tokens;
  } finally { release(); }
}

/** Erase what the door refused, read again first: another program's fresher sign-in is never touched. */
async function forgetIfHolds(post: LocalPost, meta: Meta, sent: Tokens): Promise<void> {
  try {
    if ((await read(post, meta))?.tokens.refresh === sent.refresh) await patiently(post, "token/delete");
  } catch (e) {
    if (!(e instanceof PostAbsent || e instanceof PostRefused)) throw e; // an erasure that fails adds no error
  }
}

/** A new sign-in, kept there; the one the secure store may still hold from before goes: one place per computer. */
export async function keep(post: LocalPost, chain: SignInKeychain | null, endpoint: string, tokens: Tokens): Promise<void> {
  try { await put(post, tokens); } catch (e) {
    if (e instanceof PostRefused && e.code === "TOKEN_WRONG_FIRM") {
      throw new PostRefused(e.code, "this computer's dieidos NodeHost belongs to another account: sign in with the account that opens your Wall", e.status);
    }
    throw e;
  }
  kept.erase(chain, endpoint, tokens.clientId);
}

/** `logout`: the NodeHost and the secure store, each tried whatever the other gave, then the sign-in ended at the door.
 *  Which of them held it; `LOGOUT_INCOMPLETE`, naming it, when one of them may still keep it. */
export async function forget(post: LocalPost | null, chain: SignInKeychain | null, endpoint: string, clientId: string,
  mine: Tokens | null): Promise<{ post: boolean; store: boolean }> {
  const ending: Tokens[] = mine ? [mine] : [], left: string[] = [];
  let atPost = false, inStore: boolean | null = false;
  const release = await kept.renewalLockTaken(endpoint, clientId); // a renewal in progress ends first: nothing is written back after
  try {
    if (post && ((await post.present()) || RESTARTS.has(post.absent ?? ""))) {
      try {
        const here = await read(post, { token_endpoint: "" });
        if (here) {
          ending.push(here.tokens);
          atPost = Boolean((await patiently(post, "token/delete")).deleted);
        }
      } catch (e) {
        if (!(e instanceof PostAbsent || e instanceof PostRefused)) throw e;
        if (e instanceof PostRefused || RESTARTS.has(e.reason)) left.push("dieidos NodeHost");
      }
    }
    const stored = kept.load(chain, endpoint, clientId, { token_endpoint: "" });
    if (stored) ending.push(stored);
    inStore = kept.erasedNow(chain, endpoint, clientId);
    if (inStore === null) left.push("the secure store");
  } finally { release(); }
  if (!(await endedAtTheDoor(endpoint, ending))) told.err(NOT_REVOKED);
  if (left.length) {
    throw new RisenLearningError("LOGOUT_INCOMPLETE", `${left.join(" and ")} may still keep the sign-in: it did not answer. Start it, then sign out again`);
  }
  return { post: atPost, store: inStore === true };
}

/** Every refresh token held here, revoked at the door (RFC 7009), each once; false when one could not be. */
async function endedAtTheDoor(endpoint: string, ending: Tokens[]): Promise<boolean> {
  const refreshes = new Map(ending.filter((t) => t.refresh).map((t) => [t.refresh!, t.clientId]));
  if (!refreshes.size) return true;
  try {
    const meta = await discover(endpoint);
    let all = true;
    for (const [refresh, clientId] of refreshes) all = (await revoked(meta, clientId, refresh)) && all;
    return all;
  } catch { return false; } // no network, a door that names no such address: said by the caller
}
