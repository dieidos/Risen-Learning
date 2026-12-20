// What the engine is told of a trial, and what it said, kept beside the objects and never on them (;
//). Internal: no entry point exports this module, so nothing here is one of the SDK's words.

/** Each trial's verdict, by its label, for each session: won when it ended without an error. */
export const verdicts = new WeakMap<object, Map<string, boolean>>();

/** The trials of a run read back whose verdict is not known: never counted as won. */
export const unknown = new WeakMap<object, Set<string>>();

/** What the engine said, in the names known here, for each Simulation or Map drawn: printed with it. */
export const engineSaid = new WeakMap<object, string[]>();

/** Marks a Simulation or a Map whose `await` asks the engine: a value the SDK's own runs return as it is, never waited
 *  for as a promise (`board.run(() => map.simulate())` gives the Simulation). */
export const askedOnAwait = Symbol("risen-learning: the engine, on await");

/** This trial ended, won or lost: lost stays lost. */
export function ended(session: object, label: string, won: boolean): void {
  let of = verdicts.get(session);
  if (!of) verdicts.set(session, (of = new Map()));
  of.set(label, (of.get(label) ?? true) && won);
}

/** Whether this trial was won: its verdict when a `trial` said one, else whether its calls from the outside each ended
 *  without an error (`useMap`). */
export function won(session: object, label: string, passages: { id?: number; trial?: string; parent?: number; state?: string }[]): boolean {
  const said = verdicts.get(session)?.get(label);
  if (said !== undefined) return said;
  const own = passages.filter((p) => p.trial === label);
  const ids = new Set(own.map((p) => p.id));
  return own.length > 0 && own.every((p) => (p.parent !== undefined && ids.has(p.parent)) || p.state === "done");
}
