// The probes' fingerprints, against the vectors every language reads. No network.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fingerprint, ofTree, ProbeRefused, shape, tree } from "../src/probe.js";

const root = join(__dirname, "..", "..", "..");
const vec = JSON.parse(readFileSync(join(root, "vectors", "probe-fingerprints-v1.json"), "utf8"));
const SALT: string = vec.salt;
const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);

/** A JavaScript value from a vector's `native` description. A JSON number is an integer there. */
function native(d: unknown): unknown {
  if (Array.isArray(d)) return d.map(native);
  if (d !== null && typeof d === "object") {
    const o = d as Record<string, unknown>;
    if ("$float" in o) {
      const f = o.$float as string;
      return f === "nan" ? NaN : f === "inf" ? Infinity : f === "-inf" ? -Infinity : f === "-0" ? -0 : Number(f);
    }
    if ("$int" in o) return BigInt(o.$int as string);
    if ("$bytes" in o) return Buffer.from(o.$bytes as string, "hex");
    if ("$map" in o) return new Map((o.$map as [unknown, unknown][]).map(([k, v]) => [native(k), native(v)]));
    if ("$set" in o) return new Set((o.$set as unknown[]).map(native));
    return Object.fromEntries(Object.entries(o).map(([k, v]) => [k, native(v)]));
  }
  return d;
}

function refusal(call: () => unknown): string {
  try { call(); } catch (e) { return e instanceof ProbeRefused ? e.code : `not a ProbeRefused: ${e}`; }
  return "";
}

function main() {
  for (const c of vec.cases) {
    const got = ofTree(JSON.stringify(c.tree), SALT);
    check(`the tree of « ${c.name} »`, got.fingerprint === c.fingerprint && got.shape === c.shape);
    if ("native" in c) {
      const value = native(c.native);
      check(`the JavaScript value of « ${c.name} »`, fingerprint(value, SALT) === c.fingerprint && shape(value) === c.shape);
    }
  }
  for (const r of vec.refusals) {
    check(`refused by its name: ${r.name}`, refusal(() => ofTree(r.tree_text, r.salt)) === r.refused);
  }

  check("3 and 3.0 are one number", fingerprint(3, SALT) === fingerprint(3.0, SALT) && fingerprint(3, SALT) === fingerprint(3n, SALT));
  check("a boolean is not an integer", fingerprint(true, SALT) !== fingerprint(1, SALT));
  check("text is not bytes", fingerprint("ab", SALT) !== fingerprint(Buffer.from("ab"), SALT));
  check("a Map and a plain object of the same entries are one mapping",
    fingerprint(new Map<string, unknown>([["a", 1], ["b", [true]]]), SALT) === fingerprint({ b: [true], a: 1 }, SALT));
  check("undefined is nothing", fingerprint(undefined, SALT) === fingerprint(null, SALT));
  class Connection { secret = "never read"; }
  check("an object of a class is opaque: its name, never its content",
    JSON.stringify(tree(new Connection())) === JSON.stringify(["o", "Connection"]) && shape(new Connection()) === "o");

  let deep: unknown = [];
  for (let i = 0; i < 40; i++) deep = [deep];
  check("too deep is refused by its name", refusal(() => fingerprint(deep, SALT)) === "VALUE_TOO_DEEP");
  check("another salt, another fingerprint", fingerprint(3, SALT) !== fingerprint(3, "11".repeat(16)));

  for (const [n, ok] of checks) console.log(`${ok ? "ok  " : "FAIL"}  ${n}`);
  const passed = checks.filter(([, ok]) => ok).length;
  console.log(`\n${passed}/${checks.length} checks passed`);
  process.exit(passed === checks.length ? 0 : 1);
}

main();
