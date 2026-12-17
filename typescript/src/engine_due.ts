// the deadline of the requests made while the engine is asked on its own (`await map.simulate`,
// `await map.anticipate()`). Internal, never exported: `mapping.ts` sets `engineDue.at` (Node's async context); unset
// anywhere else, and in the browser, where nothing changes.

export const engineDue: { at: () => number | undefined } = { at: () => undefined };

/** `ms`, or what is left before the engine's deadline if less. Past it, no request starts. */
export function withinDue(ms: number): number {
  const at = engineDue.at();
  if (at === undefined) return ms;
  const left = at - Date.now();
  if (left <= 0) throw new Error("past the engine's wait: not sent");
  return Math.min(ms, left);
}

/** A signal that ends a request at the engine's deadline; none outside the engine's work. */
export function dueSignal(): AbortSignal | undefined {
  return engineDue.at() === undefined ? undefined : AbortSignal.timeout(Math.max(1, Math.ceil(withinDue(2 ** 31 - 1))));
}
