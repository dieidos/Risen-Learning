// A firm's Traces in codes, for the data scientist and the developer — `Client.traces` (the Python client's
// own of).
//
//   const client = await Client.login();                              // the team's door, the firm's direction
//   const traces = await client.traces({ sealedBefore: "2026-11-01" }); // every line sealed before that instant
//   traces.toRecords(); traces.toColumns(); traces.toCsv();
//
// What comes back is what the core lets out, and nothing more: codes and numbers (`seq`, `rank`, `sealed_at`, `op`,
// `idea_id`, `verb_id`, `action`, `threshold`, `outcome`, `timestamp`), the identifiers as opaque tokens (`tr-`, `ag-`,
// `jr-`, `sk-`), never a text — schema `traces-codes/1`. The firm's direction alone may ask (`TRACES_DIRECTION_ONLY`);
// a sovereign firm's lines never leave its post (`TRACES_ON_THE_POST`). The lines come by pages, followed for you.

export const TRACES_SCHEMA = "traces-codes/1";

/** An instant as UTC milliseconds: `null`/`undefined`, a number (already milliseconds), a `Date`, or an ISO 8601
 *  string (`Z` or an offset; none is UTC; a bare day is its midnight, UTC). */
export function instantMs(at: number | Date | string | null | undefined): number | null {
  if (at === null || at === undefined) return null;
  if (typeof at === "number") {
    if (!Number.isInteger(at)) throw new TypeError("an instant in milliseconds is an integer");
    return at;
  }
  if (at instanceof Date) {
    const t = at.getTime();
    if (Number.isNaN(t)) throw new TypeError("an invalid Date is not an instant");
    return t;
  }
  if (typeof at === "string") {
    const text = at.trim();
    // no offset: UTC (as the Python client), never the machine's zone
    const utc = /([zZ]|[+-]\d\d:?\d\d)$/.test(text) || /^\d{4}-\d\d-\d\d$/.test(text) ? text : `${text}Z`;
    const t = Date.parse(utc);
    if (Number.isNaN(t)) throw new TypeError(`not an ISO 8601 instant: ${at}`);
    return t;
  }
  throw new TypeError(`an instant is a number (ms), a Date or an ISO string, not ${typeof at}`);
}

export type TraceValue = string | number | null;

/** The lines, in the firm's total order: iterate them (a record each), count them, or turn them into a table. */
export class Traces implements Iterable<Record<string, TraceValue>> {
  readonly columns: string[];
  readonly rows: TraceValue[][];
  constructor(columns: string[], rows: TraceValue[][], readonly schema: string = TRACES_SCHEMA) {
    this.columns = [...columns];
    this.rows = rows.map((r) => [...r]);
  }
  get length(): number { return this.rows.length; }
  *[Symbol.iterator](): Iterator<Record<string, TraceValue>> {
    for (const r of this.rows) yield Object.fromEntries(this.columns.map((c, i) => [c, r[i] ?? null]));
  }
  /** One record per line. */
  toRecords(): Record<string, TraceValue>[] { return [...this]; }
  /** Column by column — what Arrow (`apache-arrow`'s `tableFromArrays`) or a dataframe takes as it is. */
  toColumns(): Record<string, TraceValue[]> {
    return Object.fromEntries(this.columns.map((c, i) => [c, this.rows.map((r) => r[i] ?? null)]));
  }
  /** The same columns as the core's own export (`# traces-codes/1` first), as text. */
  toCsv(): string {
    const cell = (v: TraceValue) => {
      if (v === null || v === undefined) return "";
      const s = String(typeof v === "number" ? f32(v) : v);
      return /[",\r\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
    };
    return [`# ${this.schema}`, this.columns.map(cell).join(","), ...this.rows.map((r) => r.map(cell).join(","))].join("\r\n") + "\r\n";
  }
  toString(): string { return `Traces(${this.length} lines, schema ${JSON.stringify(this.schema)})`; }
}

/** A confidence is kept as a 32-bit float: written as the shortest decimal that reads back to that float, 0.8 and not
 *  0.800000011920929. Only the text changes; the value kept and sealed does not. */
function f32(v: number): number {
  if (Number.isInteger(v) || !Number.isFinite(v) || Math.fround(v) !== v) return v;
  for (let digits = 1; digits <= 9; digits++) {
    const shorter = Number(v.toPrecision(digits));
    if (Math.fround(shorter) === v) return shorter;
  }
  return v;
}
