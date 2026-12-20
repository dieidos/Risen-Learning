export * from "./browser.js";
import { Client as BrowserClient, DEFAULT_ENDPOINT, RisenLearningError, type ClientOptions } from "./browser.js";
import { forgetHere, signedIn } from "./forget_here.js";
import { browserLogin, checkedDoor, deviceLogin, discover, doorOrigin, ENDPOINT_ENV, fixedClientId, LoginError, refusedByTheDoor, renewed, someoneHere,
  type Tokens } from "./oauth.js";
import { requestedScopes } from "./scopes.js";
import { NodeHeldLanes } from "./held_lanes.js";
import * as atPost from "./sign_in_at_post.js";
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
  /** The sign-in this client holds, as last renewed; null before one, and after `logout`. */
  #tokens: Tokens | null = null;
  #applicationSession = false;

  /** A separate browser sign-in for a registered application. Access stays in memory. */
  static async loginApplication(clientId: string, additionalScopes: readonly string[], endpoint?: string,
    openUrl?: (url: string) => unknown): Promise<Client> {
    const scope = requestedScopes(additionalScopes);
    const extra = [...new Set(additionalScopes)];
    if (typeof clientId !== "string" || !/^sdk-[a-zA-Z0-9_-]+$/.test(clientId) || !extra.length ||
        extra.some(s => !/^app\.[a-zA-Z0-9][a-zA-Z0-9._:-]{0,122}$/.test(s))) {
      throw new LoginError("invalid_scope", "Invalid application client or permissions");
    }
    const target = door(endpoint);
    const tokens = await browserLogin(await discover(target), openUrl, 300_000, clientId, scope);
    const client = new Client(tokens.access, target, {context: "personal", post: null, heldLanes: null});
    client.#applicationSession = true;
    signedIn.changes++;
    return client;
  }
  /** The secure store of this client: `undefined`, the system's; `null`, none. */
  #keychain: SignInKeychain | null | undefined = undefined;
  /** As the browser client; `opts.post`: the person's post — by default the one of this computer, found on first use
   *  (`DIEIDOS_DESKTOP_CONFIG`, else its known place); `null`: none. */
  constructor(token?: string, endpoint?: string, opts: ClientOptions = {}) {
    super(token, door(endpoint), { ...opts, post: opts.post === undefined ? new LocalPost() : opts.post,
      heldLanes: opts.heldLanes === undefined ? new NodeHeldLanes() : opts.heldLanes });
  }

  /** Signed in by the same OAuth as the connector of mcp.dieidos.io — for the person, on the lanes its agents
   *  write; a code to type by default (`LoginOptions.device`). One sign-in serves every process:
   *  found where this computer keeps it, renewed by its refresh token when the door refuses it, asked again only when
   *  none is kept, erased by `logout`. The dieidos NodeHost keeps it when it is installed here, else the secure
   *  store; without either it stays in memory, and that is said. */
  static async login(endpoint?: string | LoginOptions, opts: LoginOptions = {}): Promise<Client> {
    if (typeof endpoint === "object") [endpoint, opts] = [undefined, endpoint]; // `Client.login({ context: "personal" })`
    endpoint = door(endpoint);
    const { device, clientId, say, openUrl, keychain, ...options } = opts;
    const fixed = fixedClientId(clientId);
    const probe = new Client(undefined, endpoint, options);
    const tell = say ?? ((l: string) => console.log(l));
    const system = keychain === undefined ? kept.systemSignInKeychain() : keychain;
    const post = (await postHere(probe)) && probe.post instanceof LocalPost ? probe.post : null;
    const silent = atPost.silent(probe.post as LocalPost | null); // the post's to keep: never in the secure store in its place
    const chain = post || silent ? null : system;
    const meta = await discover(endpoint); // the renewal goes where the door says, never where an entry says
    const here = post && await atPost.found(post, fixed, meta);
    let found = post ? here?.tokens ?? null : kept.load(chain, endpoint, fixed, meta);
    const spent = new Set<string>();
    if (found && (post ? here!.ended : !found.access)) { // ended, or kept by its refresh token alone: renewed now, and kept again
      // once on this machine: another process may renew the same entry at the same moment
      try { found = post ? await atPost.renewed(post, endpoint, found, spent) : await kept.renewedKept(chain, endpoint, found, renewed); } catch (e) {
        // said before the code to type
        if (refusedByTheDoor(e)) tell("The kept sign-in was refused by the door: sign in again.");
        if (!someoneHere()) throw e; // nobody to see a code: the error, no new sign-in asked
        found = null;
      }
    }
    if (found) {
      if (post) tell(ENGINE_SENDS); // found without a code to type: what leaves with it is said all the same
      return Client.#signedIn(found, endpoint, { ...options, post: probe.post }, false, chain, system, spent);
    }
    if (doorOrigin(endpoint) !== doorOrigin(DEFAULT_ENDPOINT)) { // where the person signs in, said with the code to type
      tell(`service: ${doorOrigin(endpoint)}`);
    }
    const tokens = (device ?? true) ? await deviceLogin(meta, say, fixed, openUrl) : await browserLogin(meta, openUrl, undefined, fixed);
    signedIn.changes++; // no yes read for who was signed in before
    const client = await Client.#signedIn(tokens, endpoint, { ...options, post: probe.post }, true, chain, system);
    if (silent) tell(atPost.NOT_ANSWERING);
    else if (!(await postHere(client)) && !chain) tell("No secure store on this machine: the sign-in stays in this process's memory.");
    else if (chain && !kept.held(chain, endpoint, fixed)) {
      const why = kept.lastRefusal();
      tell(kept.fits(tokens) ? `The secure store refused to keep the sign-in${why ? ` (${why})` : ""}: it stays in this process's memory.`
        : "The sign-in is too long for the secure store: it stays in this process's memory.");
    }
    if (post || (chain && kept.held(chain, endpoint, fixed))) tell(ENGINE_SENDS); // said once, by the gesture
    return client;
  }

  static {
    keptOf = async (chain, endpoint) => {
      endpoint = door(endpoint);
      const fixed = fixedClientId(), probe = new Client(undefined, endpoint), post = probe.post as LocalPost;
      if (await postHere(probe)) { // the post keeps the sign-in, never the store; ended, its first call renews it
        const here = await atPost.found(post, fixed, await discover(endpoint));
        return here && Client.#signedIn(here.tokens, endpoint, { post }, false, null, chain);
      }
      if (atPost.silent(post)) return null;
      // The precedents are read ahead as the run starts, so only with an access token
      // kept; an entry kept by its refresh token alone is Silence for this run — never a renewal with nobody there at
      // each start (a process that ends mid-exchange would lose the new refresh token); renewing stays `Client.login`'s
      if (!kept.load(chain, endpoint, fixed, { token_endpoint: "" })?.access) return null;
      const found = kept.load(chain, endpoint, fixed, await discover(endpoint));
      return found?.access ? Client.#signedIn(found, endpoint, { post: null }, false, chain, chain) : null;
  };
  }

  /** Forget the sign-in: it leaves memory, the post and the secure store, and ends at the door. True if the post or the
   *  secure store held one; `LOGOUT_INCOMPLETE` when one of them may still keep it. */
  override async logout(): Promise<boolean> {
    const mine = this.#tokens;
    this.#tokens = null;
    forgetHere.inMemory(this);
    signedIn.changes++;
    if (this.#applicationSession) return false;
    const chain = this.#keychain === undefined ? kept.systemSignInKeychain() : this.#keychain;
    if (this.post && !(this.post instanceof LocalPost)) return Boolean((await this.post.call("token/delete", {}))?.deleted);
    const held = await atPost.forget(this.post as LocalPost | null, chain, this.endpoint, mine?.clientId ?? fixedClientId(), mine);
    signedIn.changes++; // an answer read meanwhile does not serve either
    return held.post || held.store;
  }

  /** The sign-in the post keeps (`token/get`, the entry secret alone), renewed by its refresh token when the access token
   *  has expired; `context` is `"personal"` unless given. POST_ABSENT without a post; TOKEN_ABSENT when it keeps none. */
  static async resume(endpoint?: string, opts: ClientOptions = {}): Promise<Client> {
    endpoint = door(endpoint);
    const post = opts.post === undefined ? new LocalPost() : opts.post;
    const kept = post ? await post.call("token/get", {}) : null;
    if (!kept) throw new RisenLearningError("POST_ABSENT", atPost.silent(post as LocalPost | null)
      ? `dieidos NodeHost does not answer (${post!.absent}): start it, then try again`
      : `no dieidos NodeHost on this computer (${post?.absent ?? "NOT_USED"}): sign in (Client.login)`);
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
    let tokens: Tokens = { access: kept.access_token, refresh: kept.refresh_token, clientId: String(atPost.claims(kept.access_token).client_id ?? ""),
      tokenEndpoint: meta.token_endpoint, ...(meta.resource ? { resource: meta.resource } : {}) };
    const spent = new Set<string>();
    if (expired) {
      try { tokens = post instanceof LocalPost ? await atPost.renewed(post, endpoint, tokens, spent) : await renewed(tokens); }
      catch (e) { if (e instanceof LoginError) throw new RisenLearningError("UNAUTHORIZED", "the kept sign-in has ended: sign in again"); throw e; }
    }
    return Client.#signedIn(tokens, endpoint, options, expired && !(post instanceof LocalPost), null, undefined, spent);
  }

  static async #signedIn(tokens: Tokens, endpoint: string, options: ClientOptions, keep = true,
    chain: SignInKeychain | null = null, system: SignInKeychain | null | undefined = undefined, spent = new Set<string>()): Promise<Client> {
    const client = new Client(tokens.access, endpoint, options);
    let current = tokens;
    client.#tokens = tokens;
    client.#keychain = system;
    const post = !chain && options.post instanceof LocalPost && options.post.absent === null ? options.post : null;
    // read from the secure store, or kept there below: an entry gone then means a `logout`
    let fromStore = chain !== null && !keep;
    // `token/put` at the post, the access token as the bearer of its own put; without a post, the secure store; memory only when neither keeps it
    const keepToken = async () => {
      if (chain) return kept.save(chain, endpoint, current) ? { kept: "keychain" } : null;
      if (post) { await atPost.keep(post, system ?? null, endpoint, current); return { kept: "post" }; }
      if (client.post instanceof LocalPost) return null;
      return client.post?.call("token/put", { access_token: current.access, ...(current.refresh ? { refresh_token: current.refresh } : {}) },
        current.access) ?? null;
    };
    client.refreshAccess = async () => {
      // another process may have renewed already: its tokens, not a second renewal (the door would revoke the family);
      // else renewed once on this machine, under the kept sign-in's lock
      try {
        current = post ? await atPost.renewed(post, endpoint, current, spent) : chain ? await kept.renewedKept(chain, endpoint, current, renewed, fromStore) : await renewed(current);
      } catch (error) {
        // a logout on this machine: the tokens leave this process's memory, and nothing else is touched — no route of the
        // post, no entry
        if (error instanceof LoginError && error.code === kept.ERASED) { forgetHere.inMemory(client); client.#tokens = null; signedIn.changes++; }
        // why, in the text alone — the door refused the refresh token, or no answer could be read
        const cause = refusedByTheDoor(error) ? " (invalid_grant)" : error instanceof LoginError && error.code === "UNAUTHORIZED" ? "" : " (transport)";
        if (error instanceof LoginError) throw new RisenLearningError("UNAUTHORIZED", `the session ended${cause}: AsyncClient.login() again`);
        throw error;
      }
      if (atPost.claims(client.#tokens?.access ?? "").sub !== atPost.claims(current.access).sub) signedIn.changes++; // another person's
      client.#tokens = current;
      if (!chain && !post) await keepToken();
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
