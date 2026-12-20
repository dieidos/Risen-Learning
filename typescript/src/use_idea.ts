// `useIdea` and the Idea a function is probed as (moved out of ideas.ts on, at its 400-line limit; ideas.ts
// re-exports both).
import { fingerprint } from "./probe.js";
import { observer } from "./observer.js";
import { currentFrame, frames, Held, isThenable, probedKeys, type Frame, type Idea, type Run, type Session } from "./ideas.js";

const PROBED = Symbol("risen-learning.idea");
const LOCAL_SALT = "00".repeat(16); // only to tell two anonymous functions apart, on this machine

function keyOf(fn: Function): string {
  return fn.name || `anonymous:${fingerprint(fn.toString(), LOCAL_SALT).slice(0, 16)}`;
}

/** The Idea a function is probed as: the same function gives the same Idea, probed or not. */
/** @internal */
export function ideaOf(fn: Function): Idea<any> {
  return (fn as any)[PROBED] ? (fn as Idea<any>) : useIdea(fn as (...args: any[]) => any);
}

/** What a function raised, as the output of a failed passage: the name of its kind, never its message. */
function raisedTree(raised: unknown): unknown {
  return raised instanceof Error ? raised : { kind: typeof raised };
}

/** Put a probe on a function. Give the function, nothing else: no name, no verb, no key. The same function gives the
 *  same Idea. */
export function useIdea<F extends (...args: any[]) => any>(fn: F): Idea<F> {
  if ((fn as any)[PROBED]) return fn as Idea<F>;
  const key = keyOf(fn);
  probedKeys.add(key);
  let lastArgs: unknown[] | undefined;
  let last: { session: Session; passage: number } | undefined;
  // one run of the goal: its passage ends as the goal ends
  const once = (self: unknown, args: unknown[], frame: Frame, run: Run): unknown => {
    const { session } = frame;
    last = { session, passage: run.passage };
    let returned: unknown;
    observer.enter(session, run.passage, fn.name);
    try {
      returned = frames.run({ ...frame, parent: run.passage, run }, () => fn.apply(self, args));
    } catch (raised) {
      observer.leave();
      session.leave(run.passage, "failed", raisedTree(raised));
      throw raised;
    }
    observer.leave(); // only the synchronous part of a call is observed: what runs after an await is nobody's here
    if (isThenable(returned)) {
      return returned.then(
        (value) => { session.leave(run.passage, "done", value); return value; },
        (raised) => {
          if (raised instanceof Error && raised.name === "AbortError") session.leave(run.passage, "cancelled");
          else session.leave(run.passage, "failed", raisedTree(raised));
          throw raised;
        },
      );
    }
    session.leave(run.passage, "done", returned);
    return returned;
  };
  const probed = function (this: unknown, ...args: unknown[]): unknown {
    lastArgs = args;
    const frame = currentFrame();
    if (!frame) {
      if ((probed as any).held) throw new Held(`held: ${fn.name || key} does not run: no Map is open (useMap())`);
      return fn.apply(this, args);
    }
    const { session } = frame;
    // a held function, called from the outside, runs only for a caller the team has let in
    if (frame.parent === undefined && (probed as any).held) session.admitOutside(key, args, frame, fn);
    const first: Run = { passage: session.enter(key, args, frame), key, second: false, signalled: false, firstReturn: undefined };
    observer.climb(session, first.passage); // the real stack above, up to the entry
    // on the goal's sign, the outside runs it again; inside, `result()` then gives the first return
    const again = (returned: unknown): unknown => {
      if (!first.signalled || frame.trial === undefined) return returned;
      const second: Run = { passage: session.enter(key, args, frame, first.passage), key, second: true, signalled: false, firstReturn: returned };
      const rerun = once(this, args, frame, second);
      return isThenable(rerun) ? rerun.then(() => returned) : returned;
    };
    const returned = once(this, args, frame, first);
    return isThenable(returned) ? returned.then(again) : again(returned);
  };
  Object.defineProperties(probed, {
    name: { value: fn.name, configurable: true },
    length: { value: fn.length, configurable: true },
    fn: { value: fn },
    goal: { value: fn },
    impact: { value: probed },
    key: { value: key },
    args: { get: () => lastArgs },
    held: { value: false, writable: true },
    result: { get: () => last && last.session.passages()[last.passage - 1] },
    [PROBED]: { value: true },
  });
  return probed as unknown as Idea<F>;
}
