import { loadNative } from "./native.js";
// The probes' fingerprints: a value never leaves this machine, only its salted fingerprint does.
//
// This module turns a JavaScript value into a *value tree* and hands it to the core (`core`, the same code under
// Python, TypeScript and Rust, compiled here for Node-API), which decides its canonical bytes, its fingerprint and its
// shape. The same value gives the same fingerprint in the three languages; the public vectors
// (`vectors/probe-fingerprints-v1.json`) prove it.
//
// What a value becomes:
//   null, undefined            nothing
//   boolean                    a boolean
//   bigint                     an integer, of any size
//   number                     a float; a whole one (3, 3.0) is the integer 3
//   string                     text
//   Uint8Array, Buffer         bytes
//   Array                      a sequence, in order
//   Map, a plain object        a mapping; its order does not matter
//   Set                        a set (a mapping of each item to nothing)
//   anything else              opaque: only the name of its constructor is kept

/** A value tree: what the core reads in place of a value. */
export type Tree = ["n"] | ["b", boolean] | ["i" | "f" | "s" | "y" | "o", string] | ["l", Tree[]] | ["m", [Tree, Tree][]];

/** The core's own limit; beyond it the core refuses by name (`VALUE_TOO_DEEP`). */
export const MAX_DEPTH = 32;

interface Core {
  fingerprint(saltHex: string, treeJson: string): string;
  shape(treeJson: string): string;
}

function core(): Core { return loadNative<Core>(); }

/** A refusal of the core, by its name (`SALT_MALFORMED`, `VALUE_TOO_DEEP`, `VALUE_MALFORMED`). */
export class ProbeRefused extends Error {
  constructor(readonly code: string) {
    super(code);
  }
}

function refusing<T>(call: () => T): T {
  try {
    return call();
  } catch (e) {
    throw new ProbeRefused(e instanceof Error ? e.message : String(e));
  }
}

function floatBits(value: number): string {
  const view = new DataView(new ArrayBuffer(8));
  view.setFloat64(0, value, false);
  return view.getBigUint64(0, false).toString(16).padStart(16, "0");
}

/** The value tree of a JavaScript value (see the table above). */
export function tree(value: unknown, depth = 0): Tree {
  if (depth > MAX_DEPTH + 1) return ["n"]; // stop following; the core names the refusal
  if (value === null || value === undefined) return ["n"];
  switch (typeof value) {
    case "boolean": return ["b", value];
    case "bigint": return ["i", value.toString()];
    case "number": return ["f", floatBits(value)];
    case "string": return ["s", value];
    case "object": break;
    default: return ["o", typeof value]; // a function, a symbol
  }
  const d = depth + 1;
  if (value instanceof Uint8Array) return ["y", Buffer.from(value).toString("hex")];
  if (Array.isArray(value)) return ["l", value.map((item) => tree(item, d))];
  if (value instanceof Map) return ["m", [...value].map(([k, v]): [Tree, Tree] => [tree(k, d), tree(v, d)])];
  if (value instanceof Set) return ["m", [...value].map((item): [Tree, Tree] => [tree(item, d), ["n"]])];
  const proto = Object.getPrototypeOf(value);
  if (proto === Object.prototype || proto === null) {
    return ["m", Object.entries(value as object).map(([k, v]): [Tree, Tree] => [["s", k], tree(v, d)])];
  }
  return ["o", (value as object).constructor?.name ?? "object"];
}

/** The salted fingerprint of a value: 32 hex digits. `salt` is the repository's salt, in hex (16 bytes or more). */
export function fingerprint(value: unknown, salt: string): string {
  return refusing(() => core().fingerprint(salt, JSON.stringify(tree(value))));
}

/** The shape of a value: its kinds, without any content. */
export function shape(value: unknown): string {
  return refusing(() => core().shape(JSON.stringify(tree(value))));
}

/** The fingerprint and the shape of a tree already built (the vectors' door). */
export function ofTree(treeJson: string, salt: string): { fingerprint: string; shape: string } {
  return refusing(() => ({ fingerprint: core().fingerprint(salt, treeJson), shape: core().shape(treeJson) }));
}
