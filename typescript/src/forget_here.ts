// the one in-process way to forget a sign-in in this process's memory alone — the token, its renewal,
// the MCP session — with no route of the post and no secure store touched. Set by `browser.ts`, used by `client.ts`
// when a renewal meets a `logout` made elsewhere. Exported by no entry point (`index.ts`, `browser.ts`): not in
// the SDK's words.
export const forgetHere: { inMemory: (client: object) => void } = {
  inMemory: () => { throw new Error("forget_here: browser.ts is not loaded"); },
};

/** Moves at each `logout` and at each sign-in of another person: no yes read before serves after (`approvals.ts`). */
export const signedIn = { changes: 0 };
