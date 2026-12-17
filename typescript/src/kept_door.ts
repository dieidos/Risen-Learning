// The door of `useMap()`'s Board: the sign-in kept on this machine, or none.
import { RisenLearningError } from "./browser.js";
import { door, keptClient } from "./client.js";
import { held as keptHere, systemSignInKeychain, type SignInKeychain } from "./kept_sign_in.js";
import { fixedClientId } from "./oauth.js";

/** Where `useMap()`'s door looks for the kept sign-in; the suites stand in for both, never the real secure store.
 *  Not in the SDK's words: `index.ts` does not export it. */
export const keptDoorFrom = { keychain: systemSignInKeychain, client: keptClient };

/** The door of `useMap`'s Board: the kept sign-in's, or none. Looked for on this machine alone; the
 *  Client is made at the first request, so a run that asks nothing of the door sends nothing. */
export function keptDoor(): ((req: any) => Promise<any>) | undefined {
  let chain: SignInKeychain | null;
  try {
    chain = keptDoorFrom.keychain();
    if (!keptHere(chain, door(), fixedClientId())) return undefined;
  } catch {
    return undefined; // a door that names none, a secure store that does not answer: no door
  }
  let client: Promise<{ request(req: any): Promise<any>; token?: string } | null> | undefined;
  return async (req) => {
    client ??= keptDoorFrom.client(chain);
    const made = await client;
    if (!made) throw new RisenLearningError("NO_KEPT_SIGN_IN", "no sign-in kept on this machine: risen-learning login");
    try {
      return await made.request(req);
    } catch (e) {
      if ("token" in made && made.token === undefined) client = Promise.resolve(null); // a logout: not tried again
      throw e;
    }
  };
}
