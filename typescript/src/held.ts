// What a client keeps at the person's post, said without Node: the browser client takes a post entry, the
// Node client finds the one of this computer (`post.ts`). A browser has none: the sealed bytes come back to the
// client, the token stays in memory.

/** The post's local entry, as a client calls it. `call` answers the route's JSON, throws a `RisenLearningError` named
 *  by the post for its refusals (STORE_FULL, TOKEN_WRONG_FIRM…), and gives `null` when there is no post — `absent` then
 *  says why (`NO_CONFIG`, `ENTRY_CLOSED`, `POST_UNCLAIMED`, `ENTRY_KEY_WRONG`…): only that falls back to the default. */
export interface PostEntry {
  call(route: string, body: Record<string, unknown>, bearer?: string): Promise<any | null>;
  readonly absent: string | null;
}

/** JSON with its keys sorted, no space: the same object, the same text. */
export function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`;
  if (value && typeof value === "object") {
    return `{${Object.keys(value).sort().map((k) => `${JSON.stringify(k)}:${canonical((value as Record<string, unknown>)[k])}`).join(",")}}`;
  }
  return JSON.stringify(value) ?? "null";
}

/** A receipt's id at the post: `r-` and the SHA-256 of its canonical JSON — the same receipt, the same id (the Python
 *  SDK's `receipt_id`). */
export async function receiptId(answer: { receipt?: unknown }): Promise<string> {
  const digest = await globalThis.crypto.subtle.digest("SHA-256", new TextEncoder().encode(canonical(answer.receipt ?? null)));
  return "r-" + Array.from(new Uint8Array(digest), (b) => b.toString(16).padStart(2, "0")).join("");
}

/** where a person's own paths are held on this machine (the Node client's `NodeHeldLanes`); a browser has none. */
export interface HeldLanes {
  ask(path: { token: string; idea: string }, endpoint: string, session: string, type: string, fields: Record<string, unknown>,
    send: (fields: Record<string, unknown>) => Promise<any>): Promise<any>;
  consolidate(endpoint: string, session: string, paths: [string, string][], send: (req: Record<string, unknown>) => Promise<any>): Promise<any>;
}
