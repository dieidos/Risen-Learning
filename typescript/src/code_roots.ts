// Where the code of a project folder lies, and the indexer that reads it: the roots of
// `risen-learning map`. Nothing of the code runs.
import { existsSync, readdirSync, realpathSync } from "node:fs";
import { basename, dirname, extname, join, relative, sep } from "node:path";
import { INDEX, writeSum } from "./code.js";
import { core } from "./ideas.js";
import { git } from "./programs.js";

export type Language = "python" | "typescript" | "rust";
/** A code root and the language its one index is written in. */
export type Root = [folder: string, language: Language];

/** A manifest says which language a folder's code is, and so which indexer reads it. */
const MANIFESTS: Record<string, Language> = { "pyproject.toml": "python", "setup.py": "python", "package.json": "typescript", "Cargo.toml": "rust" };
/** The files of each language, to tell which one a folder is mostly written in when two share it. */
const SUFFIXES: Record<Language, string[]> = { python: [".py"], typescript: [".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs"], rust: [".rs"] };
const LANGUAGES = Object.keys(SUFFIXES) as Language[];
/** Where npm, cargo and pip put what they download or build: left out even where git is not there to say it. */
const FETCHED = ["node_modules", "target", "site-packages", "__pycache__"];
/** The indexers, at the versions the README names. */
const PYTHON = "@sourcegraph/scip-python@0.6.6", TYPESCRIPT = "@sourcegraph/scip-typescript@0.4.0";

/** A folder inside the project, as the screen says it. */
export const shown = (project: string, root: string): string => relative(project, root).split(sep).join("/") || ".";
const within = (folder: string, holder: string) => folder === holder || folder.startsWith(holder.endsWith(sep) ? holder : holder + sep);
const depth = (folder: string) => folder.split(sep).filter(Boolean).length;
const byFolder = ([a, la]: Root, [b, lb]: Root) => {
  const [x, y] = [a, b].map((p) => p.split(sep).join("\0")); // a folder before what it holds
  return x < y ? -1 : x > y ? 1 : la < lb ? -1 : la > lb ? 1 : 0;
};

/** The folders git ignores in a repository: its downloaded dependencies, its builds. Empty without git. */
function ignored(repo: string): Set<string> {
  const out = git(["ls-files", "--others", "--ignored", "--exclude-standard", "--directory", "-z"], repo) ?? "";
  return new Set(out.split("\0").filter((p) => p.endsWith("/")).map((p) => join(repo, p.slice(0, -1))));
}

/** The code roots of a project folder, and the languages left unread. In each repository, a root is the outermost folder
 *  that carries a manifest of its language. One folder holds one index: when two languages share it, the one with more
 *  files under it is read there, and the other one is said left out (its deeper manifests are still roots). */
export function survey(folder: string): { roots: Root[]; left: Root[] } {
  const roots: Root[] = [], left: Root[] = [];
  const walk = (repo: string) => {
    const out = ignored(repo);
    const manifests = new Map<string, Language[]>();
    const files = new Map<string, Record<Language, number>>(); // under each folder, the files of each language
    const stack = [repo];
    for (let here = stack.pop(); here !== undefined; here = stack.pop()) {
      const count: Record<Language, number> = { python: 0, typescript: 0, rust: 0 };
      const languages = new Set<Language>();
      files.set(here, count);
      for (const child of readdirSync(here, { withFileTypes: true })) { // links are not followed
        if (child.isFile()) {
          if (Object.hasOwn(MANIFESTS, child.name)) languages.add(MANIFESTS[child.name]);
          for (const l of LANGUAGES) if (SUFFIXES[l].includes(extname(child.name))) count[l]++;
        } else if (child.isDirectory() && !child.name.startsWith(".") && !FETCHED.includes(child.name)) {
          const path = join(here, child.name);
          if (existsSync(join(path, ".git"))) walk(path); // a repository of its own: its own roots, its own ignores
          else if (!existsSync(join(path, "pyvenv.cfg")) && !out.has(path)) stack.push(path);
        }
      }
      if (languages.size) manifests.set(here, [...languages]);
    }
    for (const here of [...files.keys()].sort((a, b) => depth(b) - depth(a))) { // each folder adds up to its parent
      const above = here === repo ? undefined : files.get(dirname(here));
      if (above) for (const l of LANGUAGES) above[l] += files.get(here)![l];
    }
    const held: Record<Language, string[]> = { python: [], typescript: [], rust: [] };
    for (const here of [...manifests.keys()].sort((a, b) => depth(a) - depth(b))) {
      const free = manifests.get(here)!.filter((l) => !held[l].some((r) => within(here, r)));
      if (!free.length) continue;
      const count = files.get(here)!;
      const [language, ...others] = free.sort((a, b) => count[b] - count[a] || (a < b ? 1 : -1));
      held[language].push(here);
      roots.push([here, language]);
      left.push(...others.map((l): Root => [here, l]));
    }
  };
  walk(realpathSync.native(folder));
  return { roots: roots.sort(byFolder), left: left.sort(byFolder) };
}

/** The command a person types to write `index.scip` at a root by hand. */
export function indexer([root, language]: Root): [program: string, ...args: string[]] {
  if (language === "python") return ["npx", "-y", PYTHON, "index", ".", "--project-name", basename(root)];
  if (language === "rust") return ["rust-analyzer", "scip", "."];
  return ["npx", "-y", TYPESCRIPT, "index", ...(existsSync(join(root, "tsconfig.json")) ? [] : ["--infer-tsconfig"])];
}

/** Writes `index.scip` at a root of the project. The indexer reads the code; it never runs it. */
export function index([folder, language]: Root, project: string, say: (line: string) => void): void {
  const name = basename(folder);
  say(`  indexing ${name} (${language}) …`);
  const why = core().indexCode(folder, project, language, process.execPath);
  if (why !== null) say(`  ${name}: ${why}`);
  else writeSum(folder); // the index is judged by what the files hold
}
