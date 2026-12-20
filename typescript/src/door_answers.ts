// The doors the code proposes, and what a person answered: `.risen-learning/doors`, committed with the code.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { doorLines, readBounded, source } from "./code.js";
import { core } from "./ideas.js";

/** How a refusal is kept in the doors file: a comment, so that nothing reads it as a door. */
const REFUSED = "# not a door:";

/** A door the code proposes, and why. */
export type Proposal = [key: string, why: string];

/** The doors the code proposes, from every root that could be read. */
export function proposals(roots: string[]): Proposal[] {
  return roots.flatMap((root) => {
    const got = source(root, roots);
    return typeof got === "string" ? [] : JSON.parse(core().proposedDoors(got.index, got.source)) as Proposal[];
  });
}

/** Every key already answered in the doors file: a door, or a refusal kept as a comment. */
export function answered(file: string): Set<string> {
  const text = existsSync(file) ? (readBounded(file)?.toString("utf8") ?? "") : "";
  const refused = text.split("\n").filter((line) => line.includes(REFUSED))
    .map((line) => line.slice(line.indexOf(REFUSED) + REFUSED.length).trim());
  return new Set([...doorLines(text), ...refused]);
}

/** Whether a proposed door is already answered: itself, or a folder answered whole (`folder/`). */
export function settled(key: string, known: Set<string>): boolean {
  return known.has(key) || [...known].some((k) => k.endsWith("/") && key.startsWith(k));
}

/** The folder of a door's key (`folder/file:function`, or a Rust path `crate::module::function`). */
export function folderOf(key: string): string {
  const path = key.includes("::") ? key.slice(0, key.lastIndexOf("::")).replaceAll("::", "/") : key.split(":", 1)[0];
  return path.includes("/") ? path.slice(0, path.lastIndexOf("/") + 1) : "./";
}

/** Writes the person's answers to the doors file: accepted keys as doors, refused ones as comments. */
export function answer(file: string, accepted: string[], refused: string[]): void {
  if (!accepted.length && !refused.length) return;
  mkdirSync(dirname(file), { recursive: true });
  const before = existsSync(file) ? readFileSync(file, "utf8").replaceAll("\r\n", "\n") : "";
  const head = !before || before.endsWith("\n") ? "" : "\n";
  writeFileSync(file, before + head + [...accepted, ...refused.map((key) => `${REFUSED} ${key}`)].join("\n") + "\n");
}
