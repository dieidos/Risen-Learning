// The door of `useMap()`'s Board: the sign-in kept on this machine, or none.
import { RisenLearningError } from "./browser.js";
import { door, keptClient } from "./client.js";
import { held as keptHere, systemSignInKeychain, type SignInKeychain } from "./kept_sign_in.js";
import { fixedClientId } from "./oauth.js";
import { postNamed } from "./post.js";

/** Where `useMap()`'s door looks for the kept sign-in; the suites stand in for both, never the real secure store.
 *  Not in the SDK's words: `index.ts` does not export it. */
export const keptDoorFrom = { keychain: systemSignInKeychain, client: keptClient };

/** Whether a sign-in may be kept on this machine: read here alone, nothing asked. Where a NodeHost is installed, only the
 *  Client it makes can tell: it keeps the sign-in, never the secure store. */
export function signInHere(chain: SignInKeychain | null): boolean {
  const named = postNamed();
  return named === "silent" ? false : named || keptHere(chain, door(), fixedClientId());
}

/** The door of `useMap`'s Board: the kept sign-in's, or none. Looked for on this machine alone; the
 *  Client is made at the first request, so a run that asks nothing of the door sends nothing. */
export function keptDoor(): ((req: any) => Promise<any>) | undefined {
  let chain: SignInKeychain | null;
  try {
    chain = keptDoorFrom.keychain();
    if (!signInHere(chain)) return undefined;
  } catch {
    return undefined; // a door that names none, a secure store that does not answer: no door
  }
  let client: Promise<{ request(req: any): Promise<any>; token?: string } | null> | undefined;
  let failedAt: number | undefined; // no answer: not tried again at each point, only once 30 seconds have passed
  return async (req) => {
    if (failedAt !== undefined && performance.now() - failedAt >= 30_000) client = failedAt = undefined;
    client ??= keptDoorFrom.client(chain);
    let made: Awaited<typeof client>;
    try { made = await client; } catch (e) {
      failedAt ??= performance.now();
      throw e;
    }
    if (!made) throw new RisenLearningError("NO_KEPT_SIGN_IN", "no sign-in kept on this machine: risen-learning login");
    try {
      return await made.request(req);
    } catch (e) {
      if ("token" in made && made.token === undefined) client = Promise.resolve(null); // a logout: not tried again
      throw e;
    }
  };
}
