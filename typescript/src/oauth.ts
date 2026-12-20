// Signing in — the same OAuth as the connector of mcp.dieidos.io, for the person (the Python SDK's `oauth.py`, the
// same steps). `fetch` and `node:http` only.
//
// Sign-in: in a terminal, a code to type on the dieidos page (the device grant), by default; in a browser context,
// the browser page, its answer on a local loopback (`{ device: false }`; `--browser` on the command line).
//
// The door says where its authorisation server is (RFC 9728), the server says its endpoints (RFC 8414); the client
// signs in as the SDK's fixed public client (`DEFAULT_CLIENT_ID`, no secret, registered once — never a registration
// at each sign-in), then:
// - the device grant (RFC 8628): a code to type on the dieidos page, then the poll;
// - the browser and the local loopback (RFC 8252 §7.3, PKCE S256): the consent page opens, the answer comes back to
//   `http://127.0.0.1:<port>/callback`.
// A web application registers its own public client once (RFC 7591) and signs in with it in the page
// (`web-login.ts`, `beginLogin`); the terminal SDK never registers.
// The tokens stay in the client, never in a file: kept by the post, else the secure store; the
// access token rides as the Bearer, renewed once by its refresh token when the door says 401.
//
// As the browser client (`web-login.ts`): the door's `resource` must be the door itself (same scheme, host and port;
// path empty, `/` or `/mcp`) and the server's `issuer` the one the door names, or discovery is refused (`DISCOVERY`);
// discovery follows no redirection (a 3xx is refused, `DISCOVERY`);
// the `resource` is sent (RFC 8707) to the authorisation, the code exchange, the device grant and the refresh.
// Rotation, tolerant: a refresh answer with no new `refresh_token` keeps the previous one.
import { createHash, randomBytes } from "node:crypto";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";

/** The device grant (RFC 8628 §3.4). */
export const DEVICE_GRANT = "urn:ietf:params:oauth:grant-type:device_code";
import { open } from "./programs.js";
import { BLACKBOARD_SCOPES as SCOPES, requireGrant } from "./scopes.js";
import { dueSignal } from "./engine_due.js";
/** The SDK's own public client (no secret), registered once at the authorisation server: every sign-in of the three
 *  SDKs is sent under it, never a registration of the moment. */
export const DEFAULT_CLIENT_ID = "risen-learning-personal";
/** The variable that names a fixed public client, in place of `DEFAULT_CLIENT_ID`. */
export const CLIENT_ID_ENV = "RISEN_LEARNING_CLIENT_ID";

/** The fixed public client to sign in with: `clientId` given, else `RISEN_LEARNING_CLIENT_ID`, else
 *  `DEFAULT_CLIENT_ID`. */
export function fixedClientId(clientId?: string): string {
  return clientId || process.env[CLIENT_ID_ENV] || DEFAULT_CLIENT_ID;
}

export class LoginError extends Error {
  constructor(readonly code: string, message: string) { super(`${code}: ${message}`); }
}

export interface Tokens { access: string; refresh?: string; clientId: string; tokenEndpoint: string; resource?: string }
export type Meta = Record<string, string>;

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const b64url = (b: Buffer) => b.toString("base64url");

async function json(url: string, form?: Record<string, string>): Promise<Record<string, any>> {
  return (await answered(url, form)).body;
}

/** `json`, with the answer's HTTP status. */
async function answered(url: string, form?: Record<string, string>, waitMs?: number, strict = false): Promise<{ status: number; body: Record<string, any> }> {
  const init: RequestInit = { headers: { Accept: "application/json" }, signal: waitMs === undefined ? dueSignal() : AbortSignal.timeout(waitMs) };
  if (form) Object.assign(init, { method: "POST", body: new URLSearchParams(form),
    headers: { Accept: "application/json", "Content-Type": "application/x-www-form-urlencoded" } });
  if (strict) init.redirect = "error";
  const res = await fetch(url, init);
  const raw = await res.text();
  try { return { status: res.status, body: raw ? JSON.parse(raw) : {} }; } catch { throw new LoginError("SERVER", `${url}: HTTP ${res.status}`); }
}

/** The door's refusal of a refresh token (HTTP 400, RFC 6749 § 5.2): unknown, expired, revoked, or its grant withdrawn.
 *  Only `renewed` throws it, and only on that 400; the kept sign-in that met it is dead. */
const REFUSED = "invalid_grant";

/** True when the door refused the refresh token itself: never on a cut, a 5xx, a timeout or an unreadable answer. */
export function refusedByTheDoor(e: unknown): boolean {
  return e instanceof LoginError && e.code === REFUSED;
}

/** A discovery document: no redirection is followed — a 3xx (or an opaque redirect) is refused, `DISCOVERY`. */
async function discovered(url: string): Promise<Record<string, any>> {
  const res = await fetch(url, { headers: { Accept: "application/json" }, redirect: "manual", signal: dueSignal() });
  if (res.type === "opaqueredirect" || (res.status >= 300 && res.status < 400)) {
    await res.body?.cancel();
    throw new LoginError("DISCOVERY", `${url}: redirection refused (HTTP ${res.status})`);
  }
  const raw = await res.text();
  try { return raw ? JSON.parse(raw) : {}; } catch { throw new LoginError("SERVER", `${url}: HTTP ${res.status}`); }
}

/** The door's `resource` (RFC 9728), only if it is this door: same origin; path empty, `/` or `/mcp`. */
function doorResource(door: string, resource: unknown): string {
  if (typeof resource !== "string" || !resource) throw new LoginError("DISCOVERY", `${door} names no resource`);
  let audience: URL;
  try { audience = new URL(resource); } catch { throw new LoginError("DISCOVERY", `${resource} is not a URL`); }
  if (audience.origin !== new URL(door).origin || audience.search || audience.hash || audience.username || audience.password ||
      (audience.pathname !== "/" && audience.pathname !== "/mcp")) {
    throw new LoginError("DISCOVERY", `the OAuth resource ${resource} does not match the selected door ${door}`);
  }
  return resource;
}

/** The authorisation server's metadata, from the door's (RFC 9728, then RFC 8414); no redirection followed. */
export async function discover(endpoint: string): Promise<Meta> {
  const base = endpoint.replace(/\/$/, "");
  const resource = await discovered(`${base}/.well-known/oauth-protected-resource`);
  const audience = doorResource(base, resource.resource);
  const servers: string[] = resource.authorization_servers ?? [];
  if (!servers.length) throw new LoginError("DISCOVERY", `${base} names no authorisation server`);
  serverScheme(servers[0], base); // before any call to it
  const meta = await discovered(`${servers[0].replace(/\/$/, "")}/.well-known/oauth-authorization-server`);
  if (meta.issuer !== servers[0]) throw new LoginError("DISCOVERY", `unexpected issuer ${meta.issuer}: the door names ${servers[0]}`);
  if (!meta.token_endpoint) throw new LoginError("DISCOVERY", `${servers[0]} publishes no token endpoint`);
  for (const name of SERVER_ENDPOINTS) { // every address the server gives is the issuer's own
    if (name in meta && !sameOrigin(String(meta[name]), servers[0])) {
      throw new LoginError("DISCOVERY", `${servers[0]} names its ${name} on another origin: ${meta[name]}`);
    }
  }
  return {...meta, resource: audience};
}

/** The authorisation server named by the door: https, or http on the loopback in digits only when the door itself is
 *  there — a device code never goes in clear from an https door. */
function serverScheme(server: string, door: string): void {
  const loopback = (url: string) => { try { const u = new URL(url); return u.protocol === "http:" && ["127.0.0.1", "[::1]"].includes(u.hostname); } catch { return false; } };
  let https = false;
  try { https = new URL(server).protocol === "https:"; } catch { /* refused below */ }
  if (https || (loopback(server) && loopback(door))) return;
  throw new LoginError("DISCOVERY", `${door} names an authorisation server not on https: ${server}`);
}

/** The addresses an authorisation server publishes: each must be on the issuer's own origin. */
export const SERVER_ENDPOINTS = ["authorization_endpoint", "token_endpoint", "device_authorization_endpoint",
  "registration_endpoint", "revocation_endpoint"] as const;

function sameOrigin(a: string, b: string): boolean {
  try { return doorOrigin(a) === doorOrigin(b); } catch { return false; }
}

/** A door's normalised origin — scheme, host, port (the default port left out) — the one name under which the SDK
 *  keeps anything for a door: its sign-in, its at-rest secret, its folder of held paths (`vectors/door-origin-v1.json`). */
export function doorOrigin(endpoint: string): string {
  const u = new URL(endpoint);
  return `${u.protocol}//${u.host}`;
}

/** The SDK's one setting for another door (a local bench, a staging door), read when no endpoint is given. */
export const ENDPOINT_ENV = "RISEN_LEARNING_URL";
/** http on the loopback, written in digits, alone: 127.0.0.1 or [::1], a port, nothing else (no `127.1`, no name). */
const LOOPBACK_DOOR = /^http:\/\/(127\.0\.0\.1|\[::1\])(:\d{1,5})?(\/|\/mcp)?$/i;

/** A door named by `RISEN_LEARNING_URL`, refused by name before any call (`DOOR_REFUSED`) unless it is https, or http
 *  on the loopback written in digits (127.0.0.1, [::1]); no credentials, no path, no query, an ASCII host. Its origin.
 *  `given`: an `endpoint` given in code, under the same rule, `/mcp` allowed as its path; returned as given. */
export function checkedDoor(url: string, given = false): string {
  // one name for a door in the three SDKs: Node's URL would write a host in punycode, Python's would not
  if (!/^[\x00-\x7f]*$/.test(url)) throw new LoginError("DOOR_REFUSED", `${JSON.stringify(url)}: a door is written in ASCII`);
  let u: URL;
  try { u = new URL(url); } catch { throw new LoginError("DOOR_REFUSED", `${JSON.stringify(url)} is not an address`); }
  if (u.username || u.password || !(u.pathname === "/" || (given && u.pathname === "/mcp")) || u.search || u.hash || url.includes("?") || url.includes("#") || !u.hostname) {
    throw new LoginError("DOOR_REFUSED", `${JSON.stringify(url)}: a door is a scheme, a host and a port, nothing else`);
  }
  if (u.protocol === "https:" || (u.protocol === "http:" && LOOPBACK_DOOR.test(url))) return given ? url : doorOrigin(url);
  throw new LoginError("DOOR_REFUSED", `${JSON.stringify(url)}: https only (http on 127.0.0.1 or [::1] alone)`);
}

/** RFC 8707: the form, with the door's resource when there is one. */
const withResource = (form: Record<string, string>, resource?: string): Record<string, string> =>
  resource ? { ...form, resource } : form;

function tokens(meta: Meta, clientId: string, a: Record<string, any>, previousRefresh?: string): Tokens {
  if (!a.access_token) throw new LoginError(String(a.error ?? "TOKEN"), String(a.error_description ?? JSON.stringify(a)));
  // rotation, tolerant: no new refresh token, the previous one is kept
  const refresh = typeof a.refresh_token === "string" && a.refresh_token ? a.refresh_token : previousRefresh;
  return { access: a.access_token, refresh, clientId, tokenEndpoint: meta.token_endpoint, resource: meta.resource };
}

/** What a page to open never carries unencoded: a quote, a space, a shell's or Windows' separator. */
const UNSAFE = /["'<>`\\^&|{}\s\u0000-\u001f\u007f]/;
const LOOPBACK_NAMES = new Set(["127.0.0.1", "[::1]", "localhost"]);

/** The device page to open, re-serialised, or null: https, or http on the loopback (O1); no credentials,
 *  no control character, space, quote or unencoded separator (O1); the origin of the device authorisation endpoint (O2). */
export function openable(uri: unknown, endpoint: string): string | null {
  if (typeof uri !== "string" || !uri || UNSAFE.test(uri)) return null;
  let u: URL;
  try { u = new URL(uri); } catch { return null; }
  if (u.username || u.password || !u.hostname) return null;
  if (!(u.protocol === "https:" || (u.protocol === "http:" && LOOPBACK_NAMES.has(u.hostname)))) return null;
  try { if (doorOrigin(uri) !== doorOrigin(endpoint)) return null; } catch { return null; }
  return `${u.protocol}//${u.host}${u.pathname}${u.search}`;
}

/** Someone who can see a code to type: a terminal on stdin or stdout. Read from the process alone:
 *  nothing outside commands it. @internal */
export function someoneHere(): boolean {
  try { return Boolean(process.stdin?.isTTY || process.stdout?.isTTY); } catch { return false; } // a closed or invalid descriptor
}

/** A screen to open a page on: none over SSH, nor on a Unix without DISPLAY or WAYLAND_DISPLAY. */
export function hasDisplay(): boolean {
  if (process.platform === "win32" || process.platform === "darwin") return !(process.env.SSH_CONNECTION || process.env.SSH_TTY);
  return Boolean(process.env.DISPLAY || process.env.WAYLAND_DISPLAY);
}

/** The system's own browser, by its command: one argument, no shell, not waited for. */
function systemOpen(url: string): void {
  if (hasDisplay()) open(url);
}

/** RFC 8628: a code to type on the dieidos page, then the poll — its interval kept, slowed when asked. The page is said,
 *  then opened once: by `openUrl` if given, else by the system's browser when there is a screen; an opener
 *  that does nothing opens nothing. */
export async function deviceLogin(meta: Meta, say: (line: string) => void = console.log, fixedClient?: string,
  openUrl?: (url: string) => unknown): Promise<Tokens> {
  if (!meta.device_authorization_endpoint) throw new LoginError("DEVICE", "this authorisation server has no device grant");
  const clientId = fixedClientId(fixedClient);
  const d = await json(meta.device_authorization_endpoint, withResource({ client_id: clientId, scope: SCOPES }, meta.resource));
  if (!d.device_code) throw new LoginError(String(d.error ?? "DEVICE"), String(d.error_description ?? JSON.stringify(d)));
  const page = d.verification_uri_complete ?? d.verification_uri;
  say(`Open ${page} and enter the code ${d.user_code}`);
  const target = openable(page, meta.device_authorization_endpoint);
  if (target !== null) (openUrl ?? systemOpen)(target); // once, before the wait (O4)
  let interval = Number(d.interval ?? 5);
  const deadline = Date.now() + Number(d.expires_in ?? 600) * 1000;
  while (Date.now() < deadline) {
    await sleep(interval * 1000);
    const a = await json(meta.token_endpoint, withResource({ grant_type: DEVICE_GRANT, device_code: d.device_code, client_id: clientId },
      meta.resource));
    if (a.error === "authorization_pending") continue;
    if (a.error === "slow_down") { interval += 5; continue; }
    return tokens(meta, clientId, a);
  }
  throw new LoginError("expired_token", "the code was not entered in time: sign in again");
}

/** The system's own browser, by its command; the address is said too, in case none opens. */
function openInBrowser(url: string): void {
  console.log(`Open ${url}`);
  open(url);
}

/** RFC 8252 §7.3: the consent page in the browser, its answer on the local loopback; PKCE S256. */
export async function browserLogin(meta: Meta, openUrl: (url: string) => unknown = openInBrowser, timeoutMs = 300_000,
  fixedClient?: string, scope = SCOPES): Promise<Tokens> {
  let complete!: (q: URLSearchParams) => void;
  const got = new Promise<URLSearchParams>((ok) => (complete = ok));
  const srv = createServer((req, res) => {
    res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" });
    res.end("<p>Vous pouvez revenir à votre terminal.</p>");
    complete(new URL(req.url ?? "/", "http://127.0.0.1").searchParams);
  });
  await new Promise<void>((ok) => srv.listen(0, "127.0.0.1", ok));
  try {
    const redirect = `http://127.0.0.1:${(srv.address() as AddressInfo).port}/callback`;
    const clientId = fixedClientId(fixedClient);
    const verifier = b64url(randomBytes(48));
    const state = b64url(randomBytes(16));
    const challenge = b64url(createHash("sha256").update(verifier).digest());
    openUrl(`${meta.authorization_endpoint}?${new URLSearchParams(withResource({ client_id: clientId, redirect_uri: redirect,
      response_type: "code", code_challenge: challenge, code_challenge_method: "S256", scope, state }, meta.resource))}`);
    let timer: NodeJS.Timeout | undefined;
    const q = await Promise.race([got, new Promise<null>((ok) => (timer = setTimeout(() => ok(null), timeoutMs)))]);
    clearTimeout(timer);
    if (!q || (scope !== SCOPES && q.get("iss") !== meta.issuer) || q.has("error") || q.get("state") !== state || !q.get("code")) throw new LoginError(q?.get("error") ?? "access_denied", "the consent did not come back");
    const form = withResource({ grant_type: "authorization_code", code: q.get("code")!,
      redirect_uri: redirect, client_id: clientId, code_verifier: verifier }, meta.resource);
    const {status, body: a} = await answered(meta.token_endpoint, form, undefined, scope !== SCOPES);
    if (scope !== SCOPES) {
      if (status !== 200 || "error" in a) throw new LoginError("access_denied", "Application sign-in refused");
      requireGrant(a.scope, scope);
      if (a.token_type?.toLowerCase() !== "bearer" || typeof a.access_token !== "string" || !a.access_token) {
        throw new LoginError("TOKEN", "Invalid application token");
      }
    }
    return tokens(meta, clientId, a);
  } finally {
    srv.close();
  }
}

/** The sign-in of this refresh token ended at the door (RFC 7009); false when it names no address for it, or refuses. */
export async function revoked(meta: Meta, clientId: string, refresh: string): Promise<boolean> {
  if (!meta.revocation_endpoint) return false;
  const { status } = await answered(meta.revocation_endpoint, { token: refresh, token_type_hint: "refresh_token", client_id: clientId }, 10_000);
  return status === 200;
}

/** The access token renewed by its refresh token — rotated when the server gives a new one, else the previous one
 *  is kept (tolerant rule, the same as the browser client's). */
export async function renewed(t: Tokens): Promise<Tokens> {
  if (!t.refresh) throw new LoginError("UNAUTHORIZED", "the sign-in cannot be renewed: sign in again");
  const { status, body: a } = await answered(t.tokenEndpoint, withResource({ grant_type: "refresh_token", refresh_token: t.refresh,
    client_id: t.clientId }, t.resource));
  // `invalid_grant` is the door's refusal only with its 400 (RFC 6749 § 5.2): any other answer is no refusal
  if (a.error === REFUSED && status !== 400) throw new LoginError("SERVER", `${t.tokenEndpoint}: HTTP ${status}`);
  const meta: Meta = { token_endpoint: t.tokenEndpoint };
  if (t.resource) meta.resource = t.resource;
  return tokens(meta, t.clientId, a, t.refresh);
}
