// `risen-learning map --save` in a git merge: both sides of `map.json` are joined by the core, and what each changed in
// its own way is said.
import { existsSync } from "node:fs";
import { join } from "node:path";
import { boardSalt, checkSalt, ignoreLocal, read, writeMap } from "./board_parts.js";
import { core } from "./ideas.js";
import { git } from "./programs.js";

/** `map.json` carries git's marks. */
export function inConflict(dir: string): boolean {
  const path = join(dir, "map.json");
  return existsSync(path) && `\n${read(path)}`.includes("\n<<<<<<< ");
}

/** Joins the two sides of a merge in conflict on `map.json` and writes the Map: how many results each side changed in its
 *  own way, or undefined when git holds no such conflict. The marked file itself is not read, and the last run is left
 *  out: it was made before the merge. */
export function joinSides(dir: string): number | undefined {
  const salt = boardSalt(dir), text = read(join(dir, "map.json"));
  const ledger = new (core().Ledger)(salt);
  const [base, left, right] = [1, 2, 3].map((stage) => git(["show", `:${stage}:./map.json`], dir));
  if (left === undefined || right === undefined) return undefined;
  const sides = [base ?? "{}", left, right];
  for (const side of sides) JSON.parse(side), checkSalt(ledger, side);
  const joined = core().prepare("join", `[${sides.join(",")}]`);
  if (joined === null) throw new Error("MAP_MALFORMED");
  const [map, apart] = JSON.parse(joined) as [string, number];
  const facts = ledger.committedJson(map);
  ignoreLocal(dir);
  writeMap(dir, salt, text, facts, core().mapFile(facts));
  return apart;
}
