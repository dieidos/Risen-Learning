#!/usr/bin/env node
// `risen-learning` — the SDK's command line (NODEHOST-PERSONNEL § 11.5 ⑦): the one the desktop installer puts in
// the PATH (`sdk\bin\risen-learning.cmd`, `/usr/local/bin/risen-learning`), the same as `npx risen-learning`.
//
//   risen-learning login [--browser] [--endpoint <url>]
//   risen-learning logout
//   risen-learning store list [--json]
//   risen-learning store get <name> [--out <file>]
//   risen-learning store delete <name>
//   risen-learning status
//   risen-learning map [simulate | anticipate] …   the Map: the Python command's, run from here
//
// It reads the shared configuration of the post (`DIEIDOS_DESKTOP_CONFIG`, else its known place). With a post here, the
// sign-in is kept there, and the stores the SDK sealed are listed, read and deleted there. Without one, `login` keeps
// the sign-in in the secure store, else in memory only and
// `store` is refused by name (POST_ABSENT).
// Four gestures on an evaluation log; team decisions and Skills go through the dieidos plugin.
//
// Exit codes: 0 done; 1 a refusal, said by its name (`CODE: message` on stderr); 2 a command not understood.
import { spawnSync } from "node:child_process";
import { copyFileSync, lstatSync, mkdtempSync, rmdirSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DEFAULT_ENDPOINT, RisenLearningError } from "./browser.js";
import { Client } from "./client.js";
import { checkedDoor, ENDPOINT_ENV, fixedClientId, LoginError } from "./oauth.js";
import { erase, held, systemSignInKeychain, type SignInKeychain } from "./kept_sign_in.js";
import { LocalPost } from "./post.js";

const VERSION = "0.1.1";
const INSTALL = "https://dieidos.io/install";

const WORDS = {
  fr: {
    usage: `risen-learning ${VERSION} — la ligne de commande du SDK Risen Learning.

  risen-learning hello [all|shop|accounts|iris|har] [--handoff agent-a|agent-b]
  risen-learning login [--browser] [--endpoint <url>]
  risen-learning logout
  risen-learning store list [--json]
  risen-learning store get <nom> [--out <fichier>]
  risen-learning store delete <nom>
  risen-learning status
  risen-learning map [simulate | anticipate] …   la Carte de votre code (pip install risen-learning)

Sur un carnet d'évaluation, quatre gestes : Écrire, Lire, Délibérer et Décider. Les décisions d'équipe et les Skills passent
par le plugin dieidos : ${INSTALL}.
store et status servent avec un poste dieidos, pas encore sorti.`,
    signedKept: "Connecté. Votre connexion est gardée sur ce poste, chiffrée, lisible par vous seul.",
    signedMemory: "Connecté. Aucun poste ni magasin sécurisé ici : la connexion reste en mémoire et ne survit pas à cette commande.",
    signedKeychain: "Connecté. Aucun poste ici : la connexion est gardée dans le magasin sécurisé, pour tous vos processus (risen-learning logout l'efface).",
    loggedOutKeychain: "Déconnecté : la connexion gardée dans le magasin sécurisé est effacée.",
    loggedOutKeychainNone: "Aucune connexion n'était gardée dans le magasin sécurisé.",
    loggedOut: "Déconnecté : la connexion gardée sur ce poste est effacée.",
    loggedOutNone: "Aucune connexion n'était gardée sur ce poste.",
    noStores: "Aucun magasin n'est gardé sur ce poste.",
    deleted: (n: string) => `Le magasin ${n} est effacé de ce poste.`,
    notThere: (n: string) => `Aucun magasin ${n} sur ce poste.`,
    wrote: (n: string, f: string, size: number) => `Le magasin ${n} (${size} octets scellés) est écrit dans ${f}.`,
    post: (firm: string) => `Poste : prêt (${firm}). Ses magasins, son lexique, sa connexion et ses reçus sont gardés sur cet ordinateur.`,
    noPost: (why: string) => `Poste : aucun (${why}). Le SDK fonctionne, mais ne garde rien ici. Le poste : ${INSTALL}.`,
    signedIn: (until: string) => `Connexion : gardée sur ce poste, valable jusqu'à ${until}.`,
    notSignedIn: "Connexion : aucune gardée sur ce poste — risen-learning login.",
    endpoint: (d: string) => `Endpoint : ${d}`,
    unknown: (c: string) => `Commande inconnue : ${c}`,
  },
  en: {
    usage: `risen-learning ${VERSION} — the command line of the Risen Learning SDK.

  risen-learning hello [all|shop|accounts|iris|har] [--handoff agent-a|agent-b]
  risen-learning login [--browser] [--endpoint <url>]
  risen-learning logout
  risen-learning store list [--json]
  risen-learning store get <name> [--out <file>]
  risen-learning store delete <name>
  risen-learning status
  risen-learning map [simulate | anticipate] …   the Map of your code (pip install risen-learning)

On an evaluation log, four gestures: Write, Read, Deliberate and Decide. Team decisions and Skills go through the
dieidos plugin: ${INSTALL}.
store and status are for use with a dieidos NodeHost, not yet released.`,
    signedKept: "Signed in. Your sign-in is kept on this post, encrypted, readable by you alone.",
    signedMemory: "Signed in. No post nor secure store here: the sign-in stays in memory and does not outlive this command.",
    signedKeychain: "Signed in. No post here: the sign-in is kept in the secure store, for all your processes (risen-learning logout erases it).",
    loggedOutKeychain: "Signed out: the sign-in kept in the secure store is erased.",
    loggedOutKeychainNone: "No sign-in was kept in the secure store.",
    loggedOut: "Signed out: the sign-in kept on this post is erased.",
    loggedOutNone: "No sign-in was kept on this post.",
    noStores: "No store is kept on this post.",
    deleted: (n: string) => `Store ${n} is erased from this post.`,
    notThere: (n: string) => `No store ${n} on this post.`,
    wrote: (n: string, f: string, size: number) => `Store ${n} (${size} sealed bytes) is written to ${f}.`,
    post: (firm: string) => `Post: ready (${firm}). Its stores, its lexicon, its sign-in and its receipts are kept on this computer.`,
    noPost: (why: string) => `Post: none (${why}). The SDK works, but keeps nothing here. The post: ${INSTALL}.`,
    signedIn: (until: string) => `Sign-in: kept on this post, valid until ${until}.`,
    notSignedIn: "Sign-in: none kept on this post — risen-learning login.",
    endpoint: (d: string) => `Endpoint: ${d}`,
    unknown: (c: string) => `Unknown command: ${c}`,
  },
};

export interface Io {
  out: (line: string) => void;
  err: (line: string) => void;
  env: NodeJS.ProcessEnv;
  /** How the consent page is opened (`--browser`); the system's browser by default. */
  openUrl?: (url: string) => unknown;
  /** The post to use; the one of this computer by default. */
  post?: LocalPost;
  /** Where the sign-in is kept without a post; the secure store by default. */
  keychain?: SignInKeychain | null;
}

function flags(argv: string[]): { args: string[]; opts: Record<string, string | true> } {
  const args: string[] = [];
  const opts: Record<string, string | true> = {};
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--out" || a === "--endpoint") {
      if (i + 1 >= argv.length) throw new Usage(`${a} <…>`);
      opts[a.slice(2)] = argv[++i];
    } else if (a.startsWith("--")) {
      if (!["--help", "--version", "--browser", "--json"].includes(a)) throw new Error("unknown option");
      opts[a.slice(2)] = true;
    }
    else args.push(a);
  }
  return { args, opts };
}

class Usage extends Error {}

/** The language the person chose at the install (`desktop.json`), else the system's. */
function language(post: LocalPost, env: NodeJS.ProcessEnv): "fr" | "en" {
  const chosen = post.desktop?.language ?? env.DIEIDOS_LANG ?? env.LC_ALL ?? env.LANG ?? "";
  return /^fr/i.test(chosen) ? "fr" : "en";
}

/** `risen-learning map …` is one command in every language: the Python one, which reads every language's code
 *. Run here when Python and the package are on this computer; said by name otherwise. */
export function map(argv: string[], io: Pick<Io, "err">, pythons = process.platform === "win32" ? ["py", "python"] : ["python3", "python"]): number {
  for (const python of pythons) {
    const found = spawnSync(python, ["-c", "import risen_learning"], { stdio: "ignore" });
    if (found.error || found.status !== 0) continue;
    const ran = spawnSync(python, ["-m", "risen_learning", ...argv], { stdio: "inherit" });
    return ran.status ?? 1;
  }
  io.err("MAP_NEEDS_PYTHON: risen-learning map is the Python package's command: pip install risen-learning");
  return 3; // the code could not be read
}

/** One command; its exit code. */
export async function main(argv: string[], io: Io = { out: (l) => console.log(l), err: (l) => console.error(l), env: process.env }): Promise<number> {
  if (argv[0] === "hello") {
    const [, example = "all", ...options] = argv;
    const names = ["shop", "accounts", "iris", "har"];
    if ((example !== "all" && !names.includes(example)) ||
        (options.length && !(options.length === 2 && options[0] === "--handoff" && ["agent-a", "agent-b"].includes(options[1])))) {
      io.err("risen-learning hello [all|shop|accounts|iris|har] [--handoff agent-a|agent-b]");
      return 2;
    }
    function run(name: string, cwd?: string): number {
      const file = require.resolve("../hello/" + name + ".js");
      const child = spawnSync(process.execPath, [file, ...options], { cwd, stdio: "inherit" });
      if (child.error) io.err(child.error.message);
      return child.status ?? 1;
    }
    if (example !== "all") return run(example);
    const mode = options[1] ?? "single run";
    io.out("Blackboard | " + mode + " | Uses the online engine and demo data.");
    const passed = new Set<string>();
    for (const name of names) {
      io.out("\n--- " + name + " ---");
      try {
        if (mode === "agent-b" && (name === "iris" || name === "har")) {
          const receipt = name + "-receipt.json";
          if (!lstatSync(receipt, { throwIfNoEntry: false })?.isFile()) throw new Error("Expected " + receipt + " from agent-a");
          const folder = mkdtempSync(join(tmpdir(), "risen-reader-"));
          const target = join(folder, receipt);
          try {
            copyFileSync(receipt, target);
            if (run(name, folder) === 0) passed.add(name);
          } finally {
            if (lstatSync(target, { throwIfNoEntry: false })) unlinkSync(target);
            rmdirSync(folder);
          }
        } else if (run(name) === 0) passed.add(name);
      } catch (error) {
        passed.delete(name);
        io.err(String(error));
      }
    }
    io.out("Blackboard | " + mode + " | " + passed.size + "/4 passed");
    for (const name of names) io.out(name + (passed.has(name) ? ": OK" : ": FAILED"));
    return passed.size === names.length ? 0 : 1;
  }
  if (argv[0] === "map") return map(argv, io);
  const post = io.post ?? new LocalPost({ say: io.err });
  const found = post.present().then(() => null, (e: unknown) => e); // a refusal of `health` is said below, by its name
  const failed = await found;
  const w = WORDS[language(post, io.env)];
  let parsed: ReturnType<typeof flags>;
  try { parsed = flags(argv); } catch (e) { io.err(w.usage); return 2; }
  const { args, opts } = parsed;
  let endpoint: string;
  try { // `--endpoint`, else the post's door, else RISEN_LEARNING_URL (checked: DOOR_REFUSED), else https://ai.dieidos.io
    const named = io.env?.[ENDPOINT_ENV];
    endpoint = typeof opts.endpoint === "string" ? opts.endpoint : post.desktop?.sdkDoor ?? (named ? checkedDoor(named) : DEFAULT_ENDPOINT);
  } catch (e) { io.err((e as Error).message); return 1; }
  const [command, sub, name] = args;
  try {
    if (failed) throw failed;
    if (command === "help" || opts.help) { io.out(w.usage); return 0; }
    if (!command && !opts.version) { io.err(w.usage); return 2; }
    if (opts.version || command === "version") { io.out(VERSION); return 0; }
    if (command === "login") {
      const client = await Client.login(endpoint, { device: !opts.browser, context: "personal", post, say: io.err, openUrl: io.openUrl,
        ...(io.keychain === undefined ? {} : { keychain: io.keychain }) });
      const chain = io.keychain === undefined ? systemSignInKeychain() : io.keychain;
      io.err(client.post?.absent === null ? w.signedKept : held(chain, endpoint, fixedClientId(undefined)) ? w.signedKeychain : w.signedMemory);
      return 0;
    }
    if (command === "logout") {
      const kept = await post.call("token/delete", {});
      if (kept === null) { // no post: the sign-in kept in the secure store
        const erased = erase(io.keychain === undefined ? systemSignInKeychain() : io.keychain, endpoint, fixedClientId(undefined));
        io.err(erased ? w.loggedOutKeychain : w.loggedOutKeychainNone);
        return 0;
      }
      io.err(kept.deleted ? w.loggedOut : w.loggedOutNone);
      return 0;
    }
    if (command === "status") {
      io.out(w.endpoint(endpoint));
      io.out(post.absent === null ? w.post(String(post.firm)) : w.noPost(post.absent));
      if (post.absent === null) {
        const kept = await post.call("token/get", {}).catch((e) => { if (e instanceof RisenLearningError && e.code === "TOKEN_ABSENT") return null; throw e; });
        io.out(kept ? w.signedIn(new Date(Number(kept.expires_at) * 1000).toISOString()) : w.notSignedIn);
      }
      return 0;
    }
    if (command === "store") {
      if (!["list", "get", "delete"].includes(sub ?? "") || (sub !== "list" && !name)) throw new Usage();
      if (post.absent !== null) throw new RisenLearningError("POST_ABSENT", w.noPost(post.absent));
      const client = await Client.resume(endpoint, { post });
      if (sub === "list") {
        const stores = await client.store.list();
        if (opts.json) io.out(JSON.stringify(stores));
        else if (!stores.length) io.err(w.noStores);
        else for (const s of stores) io.out(`${s.name}\t${s.size}\t${s.stored_at}`);
        return 0;
      }
      if (sub === "get") {
        const got = await client.store.get(name!);
        if (typeof opts.out === "string") {
          writeFileSync(opts.out, Buffer.from(got.sealed, "base64"));
          io.err(w.wrote(name!, opts.out, got.size));
        } else io.out(JSON.stringify(got));
        return 0;
      }
      const deleted = await client.store.delete(name!);
      io.err(deleted ? w.deleted(name!) : w.notThere(name!));
      return deleted ? 0 : 1;
    }
    io.err(w.unknown(command));
    io.err(w.usage);
    return 2;
  } catch (e) {
    if (e instanceof Usage) { io.err(w.usage); return 2; }
    if (e instanceof RisenLearningError || e instanceof LoginError) { io.err(e.message); return 1; }
    if (e instanceof TypeError && e.message === "fetch failed") { // no network, or a service that does not answer
      const cause = (e.cause ?? {}) as { code?: string };
      io.err(`TRANSPORT: the sign-in service cannot be reached (${cause.code ?? e.message}). Check your connection, then try again.`);
      return 1;
    }
    throw e;
  }
}

if (require.main === module) {
  main(process.argv.slice(2)).then((code) => { process.exitCode = code; }, (e) => { console.error(e?.stack ?? String(e)); process.exitCode = 1; });
}
