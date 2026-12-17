// Dieidos — the language a receipt comes out in, as lines (the short API).
// The native binding includes the service's analyser. Invalid lines are refused before anything is
// sent. What needs the service goes through write/read as a named request (`{type: "dieidos", op}`) —
// no fifth tool. Reading a receipt as lines is here.
import { loadNative } from "./native.js";
import type { Client } from "./client.js";

interface Analyser {
  parse_json(text: string): string;
  write_lines(block: string, form: string): string;
  to_public(block: string): string;
  facts_json(facts: string, keeper: string): string;
}

function native(): Analyser { return loadNative<Analyser>(); }

/** A line outside the grammar, refused by its name before anything is sent. */
export class Refused extends Error {
  constructor(readonly code: string, message: string, readonly line = 0, readonly column = 0) {
    super(`${code} (line ${line}, column ${column}): ${message}`);
  }
}

function call<T>(f: () => T): T {
  try {
    return f();
  } catch (e) {
    const m = e instanceof Error ? e.message : String(e);
    let r: { code?: string; message?: string; line?: number; column?: number } | undefined;
    try {
      r = JSON.parse(m);
    } catch {
      throw e;
    }
    throw new Refused(r?.code ?? "LINE_REFUSED", r?.message ?? m, r?.line, r?.column);
  }
}

/** A block of Dieidos lines, as the analyser read it. */
export class Block {
  /** The cabinet's words the door served with it, if any (a board's journal): your words for the Actions, by number. */
  lexicon?: Record<number, string>;
  constructor(readonly json: string) {}
  /** The canonical lines; `"keyboard"` for the ASCII form. */
  toDieidos(form: "glyph" | "keyboard" = "glyph"): string { return call(() => native().write_lines(this.json, form)); }
  /** The same, in the public register: `vous`, `service`, `équipe`. */
  public(): Block { return new Block(call(() => native().to_public(this.json))); }
  /** The proposed lines: edges without identifier, waiting for a named validation. */
  get proposals(): Block[] {
    const b = JSON.parse(this.json);
    return b.items
      .filter((i: any) => i.Line?.body?.Edge && i.Line.body.Edge.edge.id === null && i.Line.body.Edge.word === null)
      .map((i: any) => new Block(JSON.stringify({ items: [i], names: b.names })));
  }
  toString(): string { return this.toDieidos(); }
}

/** Lines (glyph or keyboard form) → a Block; throws `Refused` by its name. */
export function parse(text: string): Block { return new Block(call(() => native().parse_json(text))); }

/** A transmitted receipt, in lines: from its facts (`facts`), else the lines it carries (`dieidos`), in the
 *  public register; else its seal alone. `verified`: the ranks whose engine seal holds. */
export function receipt(t: Record<string, any>): { block: Block; verified: number[] } {
  if (t.facts && typeof t.facts === "object") {
    const d = JSON.parse(call(() => native().facts_json(JSON.stringify(t.facts), "service")));
    return { block: new Block(JSON.stringify(d.block)), verified: d.verified };
  }
  if (typeof t.dieidos === "string" && t.dieidos) {
    const b = parse(t.dieidos).public();
    return { block: b, verified: JSON.parse(b.json).items.map((_: unknown, i: number) => i + 1) };
  }
  const r = t.receipt ?? {};
  let head = "[service]";
  if (typeof t.rank === "number") head += ` [rang ${t.rank}]`;
  if (typeof r.seal === "string" && r.seal) head += ` [empreinte ${r.seal.toLowerCase()}]`;
  // the receipt's signer, by its version's own name: `signer_id` from v6, `kid` up to v5
  const signer = Number.isInteger(r.version) && r.version >= 6 ? r.signer_id : r.kid;
  if (typeof signer === "string" && signer) head += ` [cle ${signer}]`;
  return { block: parse(`${head}\n`), verified: [] };
}

/** The door's answer: its facts (`{"facts", "rank"}`, as transmit), read as `receipt` reads them; else its lines
 *  (`dieidos`). A refusal comes back by its name (`{"refused"}`). */
export function answer(a: Record<string, any>): Block {
  if (a.refused) throw new Refused(String(a.refused), "the door refuses");
  if (a.facts && typeof a.facts === "object") {
    const b = receipt(a).block;
    if (a.lexicon && typeof a.lexicon === "object") b.lexicon = Object.fromEntries(Object.entries(a.lexicon).map(([k, v]) => [Number(k), String(v)]));
    return b;
  }
  return parse(a.dieidos ?? "");
}

function withHeader(query: string, header: string): string {
  const q = query.trim();
  return q.startsWith("[") && !q.startsWith("[-") ? q : `${header}   ${q}`;
}

/** The module bound to a client: ask, listen, journal, validate — by write/read, judged first. */
export class Bound {
  constructor(private readonly client: Client) {}
  private async send(op: string, lines?: string, extra: Record<string, unknown> = {}): Promise<any> {
    if (lines !== undefined) parse(lines); // the grammar judges before anything is sent
    return this.client.request({ type: "dieidos", op, ...(lines === undefined ? {} : { lines }), ...extra } as any);
  }
  /** A line with holes (`? <>? (T)i`); the answer is the same line, holes filled. `token`: your lane, when the
   *  line does not name it. */
  async ask(query: string, token?: string): Promise<Block> {
    return answer(await this.send("ask", withHeader(query, "[vous -> service]"), token ? { token } : {}));
  }
  /** Listen: the same request, left open — at most `bound` lines a step, for `within` (`"10min"`). */
  async *listen(query: string, bound = 50, within = "10min", token?: string): AsyncGenerator<Block> {
    const m = /^(\d+)(s|min|h)$/.exec(within);
    if (!m) throw new Refused("LINE_REFUSED", `the duration \`${within}\`: a number and s, min or h`);
    const until = Date.now() + Number(m[1]) * { s: 1, min: 60, h: 3600 }[m[2] as "s" | "min" | "h"] * 1000;
    const q = withHeader(query, `[vous ~> service <=${bound}/${within}]`);
    let rank: number | undefined; // none before the first line: the first step reads the lane from its first (rank 0)
    while (Date.now() < until) {
      const a = await this.send("listen", q, { ...(token ? { token } : {}), ...(rank === undefined ? {} : { after: rank }) });
      rank = typeof a.rank === "number" ? a.rank : rank;
      // a step with nothing new is `{"facts": {"receipts": []}, "rank": null}`: wait, never ask again at once
      if ((a.facts as { receipts?: unknown[] } | undefined)?.receipts?.length || a.dieidos || a.refused) yield answer(a);
      else await new Promise((r) => setTimeout(r, 1000));
    }
  }
  /** The lines, in rank order — of your lane (`token`) on an Idea (`idea`) when you name them. */
  /** `board`: on the team's door, a team's board (its session) — the keeper's facts with the team's words. */
  async journal(token?: string, idea?: string, board?: string): Promise<Block> {
    return answer(await this.send("journal", undefined, { ...(token ? { token } : {}), ...(idea ? { idea } : {}), ...(board ? { board } : {}) }));
  }
  /** Validate a proposed line by name and ask the service to write it; the line as written. */
  async validate(proposal: Block, by: string): Promise<Block> {
    const b = JSON.parse(proposal.json);
    for (const i of b.items) i.Line?.body?.Edge?.quals.push({ ValidatedBy: by });
    const lines = new Block(JSON.stringify(b)).toDieidos("keyboard");
    return answer(await this.send("write", lines));
  }
}
