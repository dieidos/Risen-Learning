// A stand-in for the secure store of the kept sign-in: the suites never reach the real one.
import type { SignInKeychain } from "../src/kept_sign_in.js";

export function standInKeychain(store: Map<string, string> = new Map()): SignInKeychain & { store: Map<string, string> } {
  return {
    store,
    get: (a) => store.get(a) ?? null,
    set: (a, v) => { store.set(a, v); },
    delete: (a) => store.delete(a),
  };
}
