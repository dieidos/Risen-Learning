import { BLACKBOARD_SCOPES, requestedScopes, requireGrant } from "./scopes.js";

const PREFIX = "risen-learning:oauth:";
const TTL = 10 * 60_000;

function secureUrl(value: string): URL {
  const url = new URL(value);
  if (url.username || url.password || url.hash ||
      (url.protocol !== "https:" && !(url.protocol === "http:" && ["127.0.0.1", "localhost", "[::1]"].includes(url.hostname)))) {
    throw new Error("OAuth requires an HTTPS endpoint or loopback");
  }
  return url;
}

function base64url(bytes: Uint8Array): string {
  return btoa(String.fromCharCode(...bytes)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

async function metadata(url: URL): Promise<any> {
  const response = await fetch(url, {credentials: "omit", redirect: "error", cache: "no-store"});
  if (!response.ok) throw new Error("Dieidos OAuth discovery failed");
  return response.json();
}

/** Request read and write plus optional permissions from trusted application configuration.
 * The issuer checks the registered client and consent. A request does not guarantee a grant. */
export async function beginLogin(options: {
  clientId: string; redirectUri: string; endpoint?: string; additionalScopes?: readonly string[];
}): Promise<void> {
  const scope = requestedScopes(Object.hasOwn(options, "additionalScopes") ? options.additionalScopes : undefined);
  const endpoint = secureUrl(options.endpoint ?? "https://ai.dieidos.io");
  const callback = secureUrl(options.redirectUri);
  if (!options.clientId || callback.origin !== location.origin || callback.search) throw new Error("Invalid OAuth client or callback");
  const resource = await metadata(new URL("/.well-known/oauth-protected-resource", endpoint));
  // The resulting bearer is sent to this door's /mcp only.
  const audience = secureUrl(resource.resource);
  if (audience.origin !== endpoint.origin || audience.search ||
      (audience.pathname !== "/" && audience.pathname !== "/mcp")) {
    throw new Error("The OAuth resource does not match the selected Blackboard door");
  }
  const issuer = secureUrl(resource.authorization_servers?.[0]);
  const meta = await metadata(new URL(issuer.href.replace(/\/$/, "") + "/.well-known/oauth-authorization-server"));
  if (meta.issuer !== resource.authorization_servers[0] || !resource.resource) throw new Error("Unexpected Dieidos issuer or resource");
  const authorize = secureUrl(meta.authorization_endpoint);
  const tokenEndpoint = secureUrl(meta.token_endpoint);
  const verifier = base64url(crypto.getRandomValues(new Uint8Array(48)));
  const state = base64url(crypto.getRandomValues(new Uint8Array(32)));
  const challenge = base64url(new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(verifier))));
  const pending = {scope, verifier, issued: Date.now(), callback: callback.href, clientId: options.clientId,
    tokenEndpoint: tokenEndpoint.href, resource: resource.resource, issuer: meta.issuer, endpoint: endpoint.origin};
  sessionStorage.setItem(PREFIX + state, JSON.stringify(pending));
  authorize.search = new URLSearchParams({response_type: "code", client_id: options.clientId, redirect_uri: callback.href,
    scope, resource: resource.resource, state, code_challenge: challenge, code_challenge_method: "S256"}).toString();
  location.assign(authorize.href);
}

/** Complete a single pending login. Access tokens are returned in memory only. */
export async function finishLogin(): Promise<{token: string; endpoint: string; refreshAccess?: () => Promise<string>}> {
  const url = new URL(location.href);
  const state = url.searchParams.get("state");
  const key = PREFIX + state;
  const saved = state && sessionStorage.getItem(key);
  if (!saved) throw new Error("No matching OAuth login");
  const pending = JSON.parse(saved);
  sessionStorage.removeItem(key);
  const code = url.searchParams.get("code");
  const issuer = url.searchParams.get("iss");
  const denied = url.searchParams.has("error");
  const callback = url.origin + url.pathname;
  history.replaceState(history.state, "", url.pathname);
  if (denied || !code || callback !== pending.callback || Date.now() - pending.issued > TTL || (issuer && issuer !== pending.issuer)) {
    throw new Error("OAuth consent expired or declined");
  }
  const response = await fetch(pending.tokenEndpoint, {method: "POST", credentials: "omit", redirect: "error", cache: "no-store",
    body: new URLSearchParams({grant_type: "authorization_code", code, code_verifier: pending.verifier,
      client_id: pending.clientId, redirect_uri: pending.callback, resource: pending.resource})});
  if (!response.ok) throw new Error("Dieidos refused the OAuth code");
  const token = await response.json();
  if (typeof token.access_token !== "string" || !token.access_token || token.token_type?.toLowerCase() !== "bearer") {
    throw new Error("Invalid OAuth token response");
  }
  const expected = pending.scope && pending.scope !== BLACKBOARD_SCOPES ? pending.scope : undefined;
  if (expected) requireGrant(token.scope, expected);
  let refreshToken = token.refresh_token;
  const {tokenEndpoint, clientId, resource} = pending;
  const refreshAccess = typeof refreshToken === "string" && refreshToken ? async () => {
    const response = await fetch(tokenEndpoint, {method: "POST", credentials: "omit", redirect: "error", cache: "no-store",
      body: new URLSearchParams({grant_type: "refresh_token", refresh_token: refreshToken, client_id: clientId, resource})});
    if (!response.ok) throw new Error("Sign in to Dieidos again");
    const renewed = await response.json();
    if (renewed.token_type?.toLowerCase() !== "bearer" || typeof renewed.access_token !== "string" || !renewed.access_token) {
      throw new Error("Invalid Dieidos renewal");
    }
    if (expected) requireGrant(renewed.scope, expected);
    // Rotation, tolerant (as the terminal clients): no new refresh token, the previous one is kept.
    if (typeof renewed.refresh_token === "string" && renewed.refresh_token) refreshToken = renewed.refresh_token;
    return renewed.access_token;
  } : undefined;
  return {token: token.access_token, endpoint: pending.endpoint, refreshAccess};
}
