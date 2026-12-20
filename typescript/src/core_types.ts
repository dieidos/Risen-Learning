// The shapes of the probes' core as the SDK sees it, split from `ideas.ts` (the repository's file-length
// rule); `ideas.ts` re-exports `CoreLedger`.

/** @internal */
export interface CoreLedger {
  idea(key: string): string;
  who(code: string): string;
  callerPoint(key: string, who: string): string;
  factsJson(revision?: string, selectionJson?: string): string;
  choicesJson(knownJson?: string, revision?: string, selectionJson?: string): string;
  threadJson(id: number): string;
  enter(key: string, inputJson: string, contextJson: string): number;
  leave(id: number, state: string, outputJson?: string): void;
  signal(id: number): void;
  observe(id: number, key: string): void;
  /**the real call stack above a passage that starts, the nearest caller first (once, while pending). */
  climb(id: number, keys: string[]): void;
  toJson(): string;
  /**where a function lies in the code, a repository's index, and the next committed Map. */
  place(key: string, place: string): void;
  /** A door named from the code; whether the code read knows it. */
  door(key: string): boolean;
  readCode(index: Uint8Array, sourceJson: string): string;
  committedJson(knownJson?: string, revision?: string): string;
  /** What a passage is marked with (the raised hand, and), and the point a mark is read at. */
  mark(id: number, mark: string, key: string): void;
  markPoint(key: string, about: string): string;
  /** The points of the raised hands this run and the committed Map know: where precedents are read. */
  handPoints(knownJson?: string): string;
}

export interface CoreModule {
  /** What git answers in a folder; null without git, or when it refuses. */
  git(args: string[], cwd: string): Buffer | null;
  /** Writes `index.scip` at a code root of a project, with this Node; null once written, else why it is not. */
  indexCode(root: string, project: string, language: string, node: string): string | null;
  /** The program that opens a page in the person's browser, then what comes before the address. */
  opener(): string[] | null;
  prepare(kind: "graph" | "game" | "join", data: string): string | null;
  reply(kind: "graph" | "game", data: string): string | null;
  Ledger: { new (saltHex: string): CoreLedger; fromJson(saltHex: string, text: string): CoreLedger };
  lines(factsJson: string): string;
  mapFile(factsJson: string): Uint8Array;
  mapFileRefusal(factsJson: string, file: Uint8Array): string | null;
  /**what reaches `token` and what it reaches, `{upstream, downstream, cycles}`, in the Map's order. */
  around(factsJson: string, token: string): string;
  judge(text: string): string;
  /** The lock a save holds, or null when another process still holds it after `waitMs`. */
  takeLock(path: string, waitMs: number): { readonly held: boolean; release(): void } | null;
  merged(knownJson: string, newerJson: string): string;
  codeFiles(index: Uint8Array): string;
  proposedDoors(index: Uint8Array, sourceJson: string): string;
  /** a held path at rest, sealed and opened (AES-256-GCM, the place as associated data). */
  sealAtRest(key: Uint8Array, nonce: Uint8Array, place: string, plain: Uint8Array): Uint8Array;
  openAtRest(key: Uint8Array, place: string, sealed: Uint8Array): Uint8Array;
  /** Question 19: a held trail's table, read from its `.aimer` bytes, as JSON `[{rank, outcome, confidence}]`. */
  trailTable(aimer: Uint8Array): string;
  laneName(key: Uint8Array, url: string, session: string, token: string, idea: string): string;
}
