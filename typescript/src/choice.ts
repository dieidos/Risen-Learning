// `useChoice`: the moment the agent passes to cooperation.
//
// Up to it, the agent codes alone, in the code. Where several ways on are possible, it leaves the code for the shared
// Board: if a precedent says it is safe, it goes on alone; otherwise it raises its hand, and a Choice opens before the
// people and the other agents. A person decides it, in the AI tool, never from the code.
//
//   useChoice("no country: which tax applies?")   // inside a probed function: the raised hand
//   const toCsv = useChoice(useIdea(csv));        // a function: held until a person lets its caller in
//   useChoice()                                   // nothing: the Choices that wait, to read
//
// The raised hand gives nothing back: with a precedent that says yes, the code goes on and no Choice
// opens; with none (Silence), a Choice opens and the code goes on; with a precedent that says no, `ChoiceRefused` is
// thrown, with the source of the refusal. The precedents are read as the Board opens, at each `await board.admit()` and again after 30 seconds, in memory only;
// without a network it is Silence, so nothing is refused wrongly. The words stay on this screen: the
// files and the Wall see only their fingerprint, unless a person lets them.
import { currentFrame, frames, useIdea, type Idea } from "./ideas.js";
import { Board, type Choice } from "./team_board.js";

/** The mark a raised hand leaves on its passage, and the nature of the Choice it opens. */
export const RAISED_HAND = "raised_hand";

/** A person already said no to this raised hand: the call stops here. `source` is the point the
 *  precedent was read at, the same on every machine of the team; the agent reads it, and the Choice in the AI tool. */
export class ChoiceRefused extends Error {
  override name = "ChoiceRefused";
  constructor(message: string, readonly source: string) {
    super(message);
  }
}

/** The Choices that wait for a person, in the Board in use. */
export function useChoice(): Choice[];
/** Inside a probed function, the raised hand: it gives nothing back. */
export function useChoice(words: string): void;
/** A held function: a call from the outside runs only for a caller the team has let in. */
export function useChoice<F extends (...args: any[]) => any>(fn: F): Idea<F>;
export function useChoice(what?: unknown): unknown {
  if (what === undefined) {
    const session = currentFrame()?.session;
    return session instanceof Board ? session.found().filter((c) => c.replay === null) : [];
  }
  if (typeof what === "string") return raiseHand(what);
  if (typeof what === "function") {
    const idea = useIdea(what as (...args: any[]) => any);
    idea.held = true;
    return idea;
  }
  throw new TypeError(`useChoice: words, a function, or nothing; not ${typeof what}`);
}

function raiseHand(words: string): void {
  const frame = frames.getStore();
  const run = frame?.run;
  if (!frame || !run || run.second) return; // outside a probed call, no passage to raise a hand from
  const { session } = frame;
  const about = `${RAISED_HAND}:${words}`;
  const point = session.markPoint(run.key, about);
  const said = session.precedent(point);
  if (said === "yes") return; // a person said yes to this very hand: the agent goes on alone
  if (said === "no") {
    const name = session.name(session.idea(run.key));
    throw new ChoiceRefused(`refused: a person said no to ${name} going on here (${words}); read the Choice at point `
      + `${point} in the AI tool`, point);
  }
  session.mark(run.passage, RAISED_HAND, about, words);
}
