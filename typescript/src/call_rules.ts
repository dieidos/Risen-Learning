// What a call follows on this side of the wire, before and after it is sent: when an access token is renewed, and the
// texts a door never takes. Not exported by the package: the client (`browser.ts`) applies them.
import { RisenLearningError } from "./browser.js";

/** An access token whose end falls within these seconds is renewed before the call, not after its 401: a door that
 *  refuses an expired token closes the connection without reading a large body, and the client then sees a cut
 *  (TRANSPORT), never the 401 that would have renewed it (the Python SDK's `RENEW_BEFORE_S`). */
export const RENEW_BEFORE_S = 10;
/** Whatever `Retry-After` says: one wait is never longer. */
export const LONGEST_WAIT_S = 65;

/** True when `token` is a JWT whose `exp` falls within `seconds`. Read only to choose WHEN to renew: never trusted for
 *  anything else (the door verifies). A token that is no JWT, or has no `exp`, is never renewed early. */
export function expiresWithin(token: string | undefined, seconds: number): boolean {
  try {
    const part = token!.split(".")[1].replace(/-/g, "+").replace(/_/g, "/");
    const exp = Number(JSON.parse(atob(part + "=".repeat((4 - part.length % 4) % 4))).exp);
    return Number.isFinite(exp) && exp - Date.now() / 1000 <= seconds;
  } catch {
    return false; // not a JWT with an `exp`: renewed on a 401, as before
  }
}

/** On a firm's board the SDK door takes no contribution — it goes through Claude, consented by a decision.
 *  The refusal comes back in `write`'s own answer: it is thrown by its name, and nothing was written. */
/** Free text the personal door never takes (a fact, a question to a colleague, its answer): refused here, never sent. */
const FREE_TEXT = ["fact", "ask_po", "answer"];

/** In a personal context, a free text is refused on this machine, by the name the door gives it, before it leaves
 *  (zero retention review): the door would refuse it too, but only once the text had travelled. */
export function freeTextRefused(context: string | undefined, text: string): void {
  if (context !== "personal") return;
  let kind: unknown;
  try { kind = (JSON.parse(text) as { type?: unknown } | null)?.type; } catch { return; }
  if (typeof kind === "string" && FREE_TEXT.includes(kind)) {
    throw new RisenLearningError("CONTRIBUTION_THROUGH_DECIDE", "a personal door takes no free text: nothing left this machine");
  }
}

export function contributionRefused<T>(written: T): T {
  const answer = (written as { answer?: { refused?: unknown } } | null)?.answer;
  if (answer && typeof answer === "object" && answer.refused === "CONTRIBUTION_THROUGH_DECIDE") {
    throw new RisenLearningError("CONTRIBUTION_THROUGH_DECIDE", "a contribution to a firm's board is made in Claude, with the dieidos plugin: nothing was written");
  }
  return written;
}
