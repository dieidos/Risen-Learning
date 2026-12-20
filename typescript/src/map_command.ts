// `risen-learning map …`, read from the command line: the same options and the same exit codes in every language.
import { unavailable } from "./last_run.js";
import { anticipate, run } from "./project.js";

const USAGE = `risen-learning map [folder] [--save] [--accept [FOLDER/ …]] [--refuse DOOR …] [--level module|function] [--list]
risen-learning map simulate [folder]
risen-learning map anticipate [folder] --without X … | --only X … [--run]

  folder     the project's folder (default: here)
  --save     what is seen now becomes the committed Map (.risen-learning/): commit it with the code
  --accept   the doors proposed become doors: all of them, or those of these folders
  --refuse   these proposed doors are not doors; a FOLDER/ refuses every door in it
  --level    module (by default), or down to each function nothing reaches
  --list     list every door proposed, not only their count by folder
  --without  without the trials X ran in (a probed function's name, or a trial's label)
  --only     only the trials X ran in
  --run      run the project's tests first (npm test)

Exit codes: 0 everything holds; 1 a rule is broken; 2 a Choice waits for a person; 3 the code could not be read.`;

/** How many words each option takes: none, one, one or more, or any number. */
type Takes = "none" | "one" | "some" | "any";
const OPTIONS: Record<"map" | "simulate" | "anticipate", Record<string, Takes>> = {
  map: { save: "none", list: "none", accept: "any", refuse: "some", level: "one" },
  simulate: {},
  anticipate: { without: "some", only: "some", run: "none" },
};

class Misread extends Error {}

function parse(argv: string[], options: Record<string, Takes>): { folder: string; opts: Record<string, string[]> } {
  const opts: Record<string, string[]> = {};
  const folders: string[] = [];
  for (let i = 0; i < argv.length; i++) {
    if (!argv[i].startsWith("-")) { folders.push(argv[i]); continue; }
    const at = argv[i].indexOf("=");
    const name = (at < 0 ? argv[i] : argv[i].slice(0, at)).replace(/^--/, "");
    if (!Object.hasOwn(options, name)) throw new Misread(`unknown option: ${argv[i]}`);
    const takes = options[name];
    const words = at < 0 ? [] : [argv[i].slice(at + 1)];
    const most = at >= 0 || takes === "none" ? 0 : takes === "one" ? 1 : Infinity;
    for (let n = 0; n < most && i + 1 < argv.length && !argv[i + 1].startsWith("-"); n++) words.push(argv[++i]);
    if (takes === "none" && words.length) throw new Misread(`--${name} takes no value`);
    if ((takes === "one" || takes === "some") && !words.length) throw new Misread(`--${name}: a value is missing`);
    opts[name] = words;
  }
  if (folders.length > 1) throw new Misread(`one folder, not ${folders.length}: ${folders.join(" ")}`);
  return { folder: folders[0] ?? ".", opts };
}

export async function map(argv: string[], io: { out: (line: string) => void; err: (line: string) => void }): Promise<number> {
  const action = argv[0] === "simulate" || argv[0] === "anticipate" ? argv[0] : "map";
  const words = action === "map" ? argv : argv.slice(1);
  if (words.includes("--help") || words.includes("-h")) { io.out(USAGE); return 0; }
  let asked: ReturnType<typeof parse>;
  try {
    asked = parse(words, OPTIONS[action]);
    if (action === "anticipate" && !asked.opts.without && !asked.opts.only) throw new Misread("map anticipate: --without or --only");
    if (asked.opts.level && !["module", "function"].includes(asked.opts.level[0])) throw new Misread("--level: module or function");
  } catch (e) {
    if (!(e instanceof Misread)) throw e;
    io.err(USAGE);
    io.err(e.message);
    return 2;
  }
  const { folder, opts } = asked;
  try {
    if (action === "anticipate") return await anticipate(folder, { only: opts.only ?? [], without: opts.without ?? [], rerun: !!opts.run }, io.out);
    if (action === "simulate") return await run(folder, { replayOnly: true }, io.out);
    const level = opts.level?.[0] as "module" | "function" | undefined;
    return await run(folder, { accept: opts.accept, refuse: opts.refuse, save: !!opts.save, list: !!opts.list, level }, io.out);
  } catch (e) {
    io.err(unavailable(e));
    return 3;
  }
}
