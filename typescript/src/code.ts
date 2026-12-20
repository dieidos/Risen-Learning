// What the code says of itself: the repository's SCIP index, read for the Map.
//
// A standard indexer writes `index.scip` at the root of the repository (`scip-typescript index`, `rust-analyzer scip .`).
// The Board reads it there, with the texts it speaks of, and hands both to the core. Nothing of it leaves this machine:
// the Map keeps tokens. A repository without an index, or whose index is older than its code, is said so on the Map.
// Beside the index, `index.scip.sum` holds the SHA-256 of each file it read: when it is there, the index
// is judged by what the files hold, not by their dates, so an index committed with the code holds after a clone.
// Beside its digests, a file the index read that is gone, or a file of its languages come since, makes it old too: the
// module an agent adds is never left out of the Map.
import { createHash } from "node:crypto";
import {
  closeSync, constants, existsSync, fstatSync, lstatSync, openSync, readdirSync, readFileSync, readSync, realpathSync,
  statSync, writeFileSync,
} from "node:fs";
import { basename, extname, join, resolve, sep } from "node:path";
import { core, type CoreLedger } from "./ideas.js";

export const INDEX = "index.scip";
/** The SHA-256 of each file the index read, one `digest  path` a line: freshness by content. */
const SUM = "index.scip.sum";

/** Folders the code of a repository is not written in: tools, builds, environments (the same in the three languages). */
const SKIP = ["node_modules", "target", "__pycache__", "site-packages", "dist", "build"];
/** The digest written for a file the indexer was shown and did not read: it was there, so it is not new. */
const SEEN = "0".repeat(64);

/** A path the index gives that lies in the repository, where its code is written: relative, in no SKIP folder. */
function ours(file: string): boolean {
  const parts = file.split("/");
  return !!parts[parts.length - 1] && !file.includes(":")
    && parts.slice(0, -1).every((p) => p !== "" && p !== ".." && !p.startsWith(".") && !SKIP.includes(p));
}

/** The files of the repository in the languages the index read (by their last suffix), relative, sorted. Neither hidden
 *  files and folders nor SKIP folders, an environment (`pyvenv.cfg`) or a deeper root (its own index); links are not
 *  followed. */
function candidates(root: string, files: string[]): string[] {
  const suffixes = new Set(files.filter(ours).map((f) => extname(f.split("/").pop()!)).filter((s) => s));
  const out: string[] = [];
  const walk = (dir: string, rel: string) => {
    for (const e of readdirSync(dir, { withFileTypes: true })) {
      if (e.name.startsWith(".")) continue;
      const path = join(dir, e.name), at = rel ? `${rel}/${e.name}` : e.name;
      if (e.isDirectory()) {
        if (!SKIP.includes(e.name) && !existsSync(join(path, "pyvenv.cfg")) && !existsSync(join(path, INDEX))) walk(path, at);
      } else if (e.isFile() && suffixes.has(extname(e.name))) out.push(at);
    }
  };
  walk(root, "");
  return out.sort();
}

/** The digests beside the index, by file; undefined when there are none (then the dates judge). */
function readSum(root: string): Map<string, string> | undefined {
  let text: string;
  try { text = readFileSync(join(root, SUM), "utf8"); } catch { return undefined; }
  const sums = new Map<string, string>();
  for (const line of text.split(/\r?\n/)) {
    const at = line.indexOf("  ");
    if (at === 64 && line.length > 66) sums.set(line.slice(66), line.slice(0, 64));
  }
  return sums;
}
/** A file's digest, its line endings made one: a clone on another system writes CRLF or LF, the code is the same. */
function digest(raw: Buffer): string {
  return createHash("sha256").update(raw.toString("latin1").replace(/\r\n?/g, "\n"), "latin1").digest("hex");
}
/** The doors the team names from the code, one `file:function` a line, in `.risen-learning/`, committed with it. */
export const DOORS = "doors";

/** What a repository's functions start with: nothing for one repository, its folder's name for several. */
export function prefix(root: string, roots: string[]): string {
  return roots.length > 1 ? `${basename(root)}/` : "";
}

/** What a doors file may hold: it comes with a clone, so it is read as untrusted. */
export const DOORS_BYTES = 64 * 1024, DOORS_MAX = 256, DOOR_CHARS = 512;
/** Never printed back: controls, and the characters that hide or reorder text (the same set in the three languages). */
const HIDDEN = /[\u0000-\u001f\u007f-\u009f\u061c\u200b-\u200f\u2028-\u202e\u2060-\u2064\u2066-\u2069\ufeff]/;

/** The doors a file names, one a line (`\n`): `#` starts a comment; a line too long (in characters), or with a hidden
 *  character, is left out (a name is printed back as it is); at most DOORS_MAX. */
export function doorLines(text: string): string[] {
  const named = text.split("\n").map((line) => line.split("#", 1)[0].replace(/^[ \t\r]+|[ \t\r]+$/g, ""));
  return named.filter((d) => d && [...d].length <= DOOR_CHARS && !HIDDEN.test(d)).slice(0, DOORS_MAX);
}

/** The file's bytes, opened once without following a link where the system allows it, and read at most `limit`;
 *  null for a link, anything but a file, or more. The doors file and the salt come with a clone: both are read so. */
export function readBounded(path: string, limit = DOORS_BYTES): Buffer | null {
  let fd: number;
  try {
    fd = openSync(path, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0));
  } catch {
    return null;
  }
  try {
    if (!fstatSync(fd).isFile()) return null;
    const buffer = Buffer.alloc(limit + 1);
    let size = 0, n: number;
    while (size < buffer.length && (n = readSync(fd, buffer, size, buffer.length - size, null)) > 0) size += n;
    return size <= limit ? buffer.subarray(0, size) : null;
  } finally {
    closeSync(fd);
  }
}

/** Names the doors of `.risen-learning/doors` to the ledger. Nothing runs: the Map draws each door's module and the
 *  flows between doors from the code alone. Returns the doors the code does not know. The file comes with the
 *  repository: a link (the file or its folder), a file outside it or larger than DOORS_BYTES is not read. */
export function readDoors(ledger: CoreLedger, folder: string): string[] {
  const path = join(folder, DOORS);
  if (!existsSync(path) || lstatSync(path).isSymbolicLink() || lstatSync(folder).isSymbolicLink()) return [];
  if (!realpathSync(path).startsWith(realpathSync(join(folder, "..")) + sep)) return [];
  const data = readBounded(path);
  return data ? doorLines(data.toString("utf8")).filter((door) => !ledger.door(door)) : [];
}

/** A repository's index and what the core reads beside it (its texts, its prefix, the folders a deeper root holds); or,
 *  in words, why it cannot be read. */
export function source(root: string, roots: string[]): { index: Buffer; source: string } | string {
  const index = join(root, INDEX);
  const name = basename(root);
  if (!existsSync(index)) return `${name}: no ${INDEX}, so what nothing reaches is not known`;
  const data = readFileSync(index);
  const inside = realpathSync(root) + sep;
  const held = roots.filter((r) => existsSync(r)).map((r) => realpathSync(r)).filter((r) => r.startsWith(inside))
    .map((r) => `${r.slice(inside.length).split(sep).join("/")}/`).sort(); // read there, never here too
  const deeper = (file: string) => held.some((h) => file.startsWith(h));
  const texts: Record<string, string> = {};
  let newest = 0;
  let files: string[];
  try {
    files = JSON.parse(core().codeFiles(data));
  } catch (refused) {
    return `${name}: ${INDEX} is refused (${refused instanceof Error ? refused.message : String(refused)})`;
  }
  const sums = readSum(root);
  let stale = false;
  for (const file of files) {
    if (deeper(file)) continue;
    const asked = resolve(root, file);
    if (!existsSync(asked)) {
      if (sums !== undefined && (sums.get(file) ?? SEEN) !== SEEN) stale = true; // a file the index read is gone
      continue;
    }
    const path = realpathSync(asked); // a link that leaves the repository is not followed
    if (!path.startsWith(inside) || !statSync(path).isFile()) continue;
    const raw = readFileSync(path);
    if (sums === undefined) newest = Math.max(newest, statSync(path).mtimeMs);
    else if (sums.get(file) !== digest(raw)) stale = true;
    texts[file] = raw.toString("utf8").replace(/\r\n?/g, "\n");
  }
  if (sums !== undefined && !stale) { // a file of its languages that neither the index nor its digests know: come since
    const known = new Set([...files, ...sums.keys()]);
    stale = candidates(root, files).some((f) => !known.has(f) && !deeper(f));
  }
  if (stale || (sums === undefined && newest > statSync(index).mtimeMs)) return `${name}: ${INDEX} is older than the code; write it again`;
  return { index: data, source: JSON.stringify({ prefix: prefix(root, roots), texts, held }) };
}

/** Writes the digests of the files the index read, once the indexer is done; and SEEN for each file of
 *  its languages it did not read, so that only a file come since makes the index old. */
export function writeSum(root: string): void {
  let files: string[];
  try { files = JSON.parse(core().codeFiles(readFileSync(join(root, INDEX)))); } catch { return; }
  const inside = realpathSync(root) + sep;
  const lines: string[] = [];
  for (const file of [...files].sort()) {
    const path = resolve(root, file);
    if (existsSync(path) && realpathSync(path).startsWith(inside) && statSync(path).isFile()) lines.push(`${digest(readFileSync(path))}  ${file}\n`);
  }
  const read = new Set(files);
  for (const file of candidates(root, files)) if (!read.has(file)) lines.push(`${SEEN}  ${file}\n`);
  writeFileSync(join(root, SUM), lines.join(""));
}

/** Reads each repository's index. Returns the functions' keys, by token, for this screen only; and what could not be
 *  read, in words. */
export function readCode(ledger: CoreLedger, roots: string[]): { names: Map<string, string>; unread: string[] } {
  const names = new Map<string, string>();
  const unread: string[] = [];
  for (const root of roots) {
    const got = source(root, roots);
    if (typeof got === "string") { unread.push(got); continue; }
    try {
      const read = JSON.parse(ledger.readCode(got.index, got.source)) as Record<string, string>;
      for (const [token, key] of Object.entries(read)) names.set(token, key);
    } catch (refused) {
      unread.push(`${basename(root)}: ${INDEX} is refused (${refused instanceof Error ? refused.message : String(refused)})`);
    }
  }
  return { names, unread };
}
