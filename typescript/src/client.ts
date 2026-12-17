export * from "./browser.js";
import { Client as BrowserClient, DEFAULT_ENDPOINT, RisenLearningError, type ClientOptions } from "./browser.js";
import { forgetHere } from "./forget_here.js";
import { browserLogin, checkedDoor, deviceLogin, discover, doorOrigin, ENDPOINT_ENV, fixedClientId, LoginError, refusedByTheDoor, renewed, someoneHere,
  type Tokens } from "./oauth.js";
import { NodeHeldLanes } from "./held_lanes.js";
import { LocalPost, PostAbsent, readDesktop, configPath } from "./post.js";
import * as kept from "./kept_sign_in.js";
import type { SignInKeychain } from "./kept_sign_in.js";

export interface LoginOptions extends ClientOptions {
  /** Sign-in: in a terminal, a code to type on the dieidos page (the device grant), by default; in a browser
   *  context, the browser page, its answer on a local loopback (`device: false`; `--browser` on the command line). */
  device?: boolean;
  /** The public client to sign in as — else `RISEN_LEARNING_CLIENT_ID`, else `DEFAULT_CLIENT_ID`
   *  (`risen-learning-personal`); never a registration. */
  clientId?: string;
  /** Where the device code is said (`console.log`). */
  say?: (line: string) => void;
  /** How the consent page is opened (the system's browser). */
  openUrl?: (url: string) => unknown;
  /** Where the sign-in is kept without a post: the secure store by default; `null`, none (memory
   *  only). */
  keychain?: SignInKeychain | null;
}

/** The door a client speaks to: `endpoint` given, else `RISEN_LEARNING_URL` (checked, `DOOR_REFUSED`), else
 *  `DEFAULT_ENDPOINT`. */
export function door(endpoint?: string): string {
  if (endpoint) return checkedDoor(endpoint, true); // the same rule as the variable
  const named = process.env[ENDPOINT_ENV];
  return named ? checkedDoor(named) : DEFAULT_ENDPOINT;
}

/** Is there a post on this computer for this client? (A post refused at `health` is no post here.) */
async function postHere(client: BrowserClient): Promise<boolean> {
  const post = client.post as LocalPost | null | undefined;
  if (!post) return false;
  try { return (await post.present()) && post.absent === null; } catch { return false; }
}

/** The access token's claims, read and NOT verified (the post verifies it): only `client_id`, for the refresh. */
function claims(jwt: string): Record<string, unknown> {
  try { return JSON.parse(Buffer.from(jwt.split(".")[1] ?? "", "base64url").toString("utf8")); } catch { return {}; }
}

let keptOf: (chain: SignInKeychain | null, endpoint?: string) => Promise<Client | null>;

/** The Client of the sign-in kept in `chain` for the door, when it keeps an access token; null otherwise, never renewed
 *  here. Never a code to type, never a page opened: this is no sign-in, only the one
 *  kept. For `useMap()`'s door alone: not in the SDK's words (`index.ts`). */
export function keptClient(chain: SignInKeychain | null, endpoint?: string): Promise<Client | null> {
  return keptOf(chain, endpoint);
}


/** Said once, by the sign-in that is kept on this machine: what leaves with it, always the
 *  same line, in the three languages. Not one of the SDK's words: `index.ts` does not export it. */
export const ENGINE_SENDS = "Kept on this machine: map.simulate() and map.anticipate() now present the Map's call graph, and "
  + "your trials' result shapes and verdicts, to the engine, in transit; never a value, a name or the code.";
export class Client extends BrowserClient {
  #kept: { chain: SignInKeychain | null; endpoint: string; clientId: string } | null = null;
  /** As the browser client; `opts.post`: the person's post — by default the one of this computer, found on first use
   *  (`DIEIDOS_DESKTOP_CONFIG`, else its known place); `null`: none. */
  constructor(token?: string, endpoint?: string, opts: ClientOptions = {}) {
    super(token, door(endpoint), { ...opts, post: opts.post === undefined ? new LocalPost() : opts.post,
      heldLanes: opts.heldLanes === undefined ? new NodeHeldLanes() : opts.heldLanes });
  }

  /** Signed in by the same OAuth as the connector of mcp.dieidos.io — for the person, on the lanes its agents
   *  write; a code to type by default (`LoginOptions.device`). With a post here, the token is kept there.
   *  Without one, in the secure store: one sign-in serves every process, found here, renewed by its
   *  refresh token when the door refuses it, asked again only when none is kept, erased by `logout`. Without a
   *  secure store it stays in memory, and that is said. */
  static async login(endpoint?: string | LoginOptions, opts: LoginOptions = {}): Promise<Client> {
    if (typeof endpoint === "object") [endpoint, opts] = [undefined, endpoint]; // `Client.login({ context: "personal" })`
    endpoint = door(endpoint);
    const { device, clientId, say, openUrl, keychain, ...options } = opts;
    const fixed = fixedClientId(clientId);
    const probe = new Client(undefined, endpoint, options);
    const chain = (await postHere(probe)) ? null : keychain === undefined ? kept.systemSignInKeychain() : keychain;
    const meta = await discover(endpoint); // the renewal goes where the door says, never where an entry says
    let found = kept.load(chain, endpoint, fixed, meta);
    if (found && !found.access) { // kept by its refresh token alone: renewed now, and kept again
      // once on this machine: another process may renew the same entry at the same moment
      try { found = await kept.renewedKept(chain, endpoint, found, renewed); } catch (e) {
        // said before the code to type
        if (refusedByTheDoor(e)) (say ?? ((l: string) => console.log(l)))("The kept sign-in was refused by the door: sign in again.");
        if (!someoneHere()) throw e; // nobody to see a code: the error, no new sign-in asked
        found = null;
      }
    }
    if (found) return Client.#signedIn(found, endpoint, { ...options, post: probe.post }, false, chain);
    if (doorOrigin(endpoint) !== doorOrigin(DEFAULT_ENDPOINT)) { // where the person signs in, said with the code to type
      (say ?? ((l: string) => console.log(l)))(`service: ${doorOrigin(endpoint)}`);
    }
    const tokens = (device ?? true) ? await deviceLogin(meta, say, fixed, openUrl) : await browserLogin(meta, openUrl, undefined, fixed);
    const client = await Client.#signedIn(tokens, endpoint, { ...options, post: probe.post }, true, chain);
    const tell = say ?? ((l: string) => console.log(l));
    if (!(await postHere(client)) && !chain) tell("No secure store on this machine: the sign-in stays in this process's memory.");
    else if (chain && !kept.held(chain, endpoint, fixed)) {
      const why = kept.lastRefusal();
      tell(kept.fits(tokens) ? `The secure store refused to keep the sign-in${why ? ` (${why})` : ""}: it stays in this process's memory.`
        : "The sign-in is too long for the secure store: it stays in this process's memory.");
    }
    if (chain && kept.held(chain, endpoint, fixed)) tell(ENGINE_SENDS); // said once, by the gesture
    return client;
  }

  static {
    keptOf = async (chain, endpoint) => {
      endpoint = door(endpoint);
      if (await postHere(new Client(undefined, endpoint))) return null; // a post keeps the sign-in
      const fixed = fixedClientId();
      // The precedents are read ahead as the run starts, so only with an access token
      // kept; an entry kept by its refresh token alone is Silence for this run — never a renewal with nobody there at
      // each start (a process that ends mid-exchange would lose the new refresh token); renewing stays `Client.login`'s
      if (!kept.load(chain, endpoint, fixed, { token_endpoint: "" })?.access) return null;
      const found = kept.load(chain, endpoint, fixed, await discover(endpoint));
      return found?.access ? Client.#signedIn(found, endpoint, { post: null }, false, chain) : null;
  };
  }

  /** Forget the sign-in: the token leaves memory and, with a post, the post (`token/delete`); without one, the system
   *  secure store. True if the post or the secure store held one. */
  override async logout(): Promise<boolean> {
    const held = await super.logout();
    const k = this.#kept;
    this.#kept = null;
    return (k !== null && kept.erase(k.chain, k.endpoint, k.clientId)) || held;
  }

  /** The sign-in the post keeps (`token/get`, the entry secret alone), renewed by its refresh token when the access token
   *  has expired; `context` is `"personal"` unless given. POST_ABSENT without a post; TOKEN_ABSENT when it keeps none. */
  static async resume(endpoint?: string, opts: ClientOptions = {}): Promise<Client> {
    endpoint = door(endpoint);
    const post = opts.post === undefined ? new LocalPost() : opts.post;
    const kept = post ? await post.call("token/get", {}) : null;
    if (!kept) throw new RisenLearningError("POST_ABSENT", `no post on this computer (${post?.absent ?? "NOT_USED"}): sign in (Client.login)`);
    const options = { context: "personal", ...opts, post };
    const expired = Number(kept.expires_at ?? 0) <= Date.now() / 1000 + 30;
    let meta: Record<string, string> | null = null;
    if (kept.refresh_token) {
      try { meta = await discover(endpoint); }
      catch (e) {
        if (!(e instanceof LoginError)) throw e;
        if (expired) throw new RisenLearningError("UNAUTHORIZED", "the kept sign-in has expired and the door cannot renew it: sign in again");
      }
    }
    if (!meta) {
      if (expired) throw new RisenLearningError("UNAUTHORIZED", "the kept sign-in has expired: sign in again");
      return new Client(kept.access_token, endpoint, options);
    }
    let tokens: Tokens = { access: kept.access_token, refresh: kept.refresh_token, clientId: String(claims(kept.access_token).client_id ?? ""),
      tokenEndpoint: meta.token_endpoint, ...(meta.resource ? { resource: meta.resource } : {}) };
    if (expired) {
      try { tokens = await renewed(tokens); }
      catch (e) { if (e instanceof LoginError) throw new RisenLearningError("UNAUTHORIZED", "the kept sign-in has ended: sign in again"); throw e; }
    }
    return Client.#signedIn(tokens, endpoint, options, expired);
  }

  static async #signedIn(tokens: Tokens, endpoint: string, options: ClientOptions, keep = true,
    chain: SignInKeychain | null = null): Promise<Client> {
    const client = new Client(tokens.access, endpoint, options);
    let current = tokens;
    if (chain) client.#kept = { chain, endpoint, clientId: tokens.clientId };
    // read from the secure store, or kept there below: an entry gone then means a `logout`
    let fromStore = chain !== null && !keep;
    // `token/put` at the post, the access token as the bearer of its own put; without a post, the secure store; memory only when neither keeps it
    const keepToken = async () => {
      if (chain) return kept.save(chain, endpoint, current) ? { kept: "keychain" } : null;
      return client.post?.call("token/put", { access_token: current.access, ...(current.refresh ? { refresh_token: current.refresh } : {}) },
        current.access) ?? null;
    };
    client.refreshAccess = async () => {
      // another process may have renewed already: its tokens, not a second renewal (the door would revoke the family);
      // else renewed once on this machine, under the kept sign-in's lock
      try {
        current = chain ? await kept.renewedKept(chain, endpoint, current, renewed, fromStore) : await renewed(current);
      } catch (error) {
        // a logout on this machine: the tokens leave this process's memory, and nothing else is touched — no route of the
        // post, no entry
        if (error instanceof LoginError && error.code === kept.ERASED) forgetHere.inMemory(client);
        // why, in the text alone — the door refused the refresh token, or no answer could be read
        const cause = refusedByTheDoor(error) ? " (invalid_grant)" : error instanceof LoginError && error.code === "UNAUTHORIZED" ? "" : " (transport)";
        if (error instanceof LoginError) throw new RisenLearningError("UNAUTHORIZED", `the session ended${cause}: AsyncClient.login() again`);
        throw error;
      }
      if (!chain) await keepToken();
      return current.access;
    };
    if (keep) {
      const keptHere = await keepToken(); // always kept: at the post, else in the secure store
      fromStore = chain !== null && keptHere?.kept === "keychain";
    }
    return client;
  }
}

export { configPath, LocalPost, PostAbsent, readDesktop };
