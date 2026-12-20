// What a person decided, as the team's door says it: whether a held call may run, and what was answered to a raised hand.
//
// Read at the door, kept in this process's memory alone, never on the disk:
// - a yes serves `HOLDS_MS` at most, counted from the question to the door: no call prolongs it, no option changes it, and the
//   computer's sleep does not hide it (two clocks, the first one past ends it). Then it is read again; a door that does
//   not answer holds the call, the earlier yes never serves in its place;
// - a no, an absence and an error are never kept for a held call: the next one reads the door again;
// - a yes is the point's, this Board's, the function's as it is now and the signed-in person's: a `logout`, another
//   person's sign-in or another code of the function ends it;
// - one reading at a time for a point: the calls that wait share its answer.
// A call already started is not stopped. Internal: no entry point exports this module.
import { signedIn } from "./forget_here.js";

type Door = (req: any) => Promise<any>;
interface When { steady: number; wall: number; signed: number }

/** How long a yes serves without being read again. A constant: no variable, no option. */
export const HOLDS_MS = 30_000;
/** The two clocks; replaced by the suites alone. */
export const clocks = { steady: (): number => performance.now(), wall: (): number => Date.now() };

const when = (signed = signedIn.changes): When => ({ steady: clocks.steady(), wall: clocks.wall(), signed });
const within = (since: number, now: number): boolean => now - since >= 0 && now - since < HOLDS_MS;
const fresh = (at: When): boolean =>
  at.signed === signedIn.changes && within(at.steady, clocks.steady()) && within(at.wall, clocks.wall());

/** The door sent a refusal or an error in the place of its answer. */
class NotAnswered extends Error {
  override name = "NotAnswered";
  constructor(readonly code: unknown) { super(); }
}

/** The answer's Ideas, each open or not; none when nobody decided, or when the answer has another form. */
function ideasOf(answer: any): [string, unknown][] {
  if (answer !== null && typeof answer === "object" && ("refused" in answer || "error" in answer)) throw new NotAnswered(answer.refused);
  const ideas = answer?.ideas;
  return ideas !== null && typeof ideas === "object" && !Array.isArray(ideas)
    ? Object.entries(ideas).map(([idea, said]) => [idea, (said as any)?.open]) : [];
}

/** The answers of one Board's door. */
export class Approvals {
  /** point → when a yes was read, and for which code of the function. */
  private readonly yes = new Map<string, { at: When; code: string | undefined }>();
  /** The readings under way. */
  private readonly asking = new Map<string, Promise<string | undefined>>();
  /** point → "yes" or "no", for the raised hands; when they were last read; when the last reading started; the reading under way. */
  private hands = new Map<string, "yes" | "no">();
  private handsAt: When | undefined;
  private handsSince: When | undefined;
  private handsRead: Promise<void> | undefined;

  constructor(private readonly door: Door | undefined) {}

  /** A yes read less than `HOLDS_MS` ago, for this code of the function. */
  open(point: string, code?: string): boolean {
    const kept = this.yes.get(point);
    return kept !== undefined && kept.code === code && fresh(kept.at);
  }
  /** The door's last answer at this point was a yes. */
  letIn(point: string): boolean { return this.yes.has(point); }

  /** Undefined when every Idea of the point is open now; why the call is held otherwise. A yes read less than
   *  `HOLDS_MS` ago serves, unless `again`. */
  async reason(point: string, code?: string, again = false): Promise<string | undefined> {
    if (this.door === undefined) return "no approval service (door)";
    if (!again && this.open(point, code)) return undefined;
    const name = JSON.stringify([point, code]);
    let reading = this.asking.get(name);
    if (reading === undefined) {
      reading = this.read(this.door, point, code).finally(() => this.asking.delete(name));
      this.asking.set(name, reading);
    }
    return reading;
  }
  private async read(door: Door, point: string, code: string | undefined): Promise<string | undefined> {
    const signed = signedIn.changes, at = when(signed);
    if (!this.open(point, code)) this.yes.delete(point);
    let ideas: [string, unknown][];
    try { ideas = ideasOf(await door({ type: "read", point })); } catch (e) { // held, and only its name is said, never its text
      this.yes.delete(point);
      const named = (e as any)?.code;
      const name = typeof named === "string" && /^[A-Z][A-Z0-9_]{1,40}$/.test(named) ? named : e instanceof Error ? e.name : typeof e;
      return `the approval service did not answer (${name})`;
    }
    this.yes.delete(point);
    if (!ideas.length) return "nobody has let this caller in yet";
    const closed = ideas.filter(([, open]) => open !== true).map(([idea]) => idea).sort();
    if (closed.length) return `not open under Idea ${closed.join(", ")}`;
    if (signed !== signedIn.changes) return "the sign-in changed while the approval service was read";
    this.yes.set(point, { at, code });
    return undefined;
  }

  /** The raised hands' points read at the door again, one reading at a time. Anything but a yes or a no is Silence, and
   *  refuses nothing. A door that does not answer: a yes becomes Silence, a no stays until it answers. */
  readHands(points: () => Set<string>): Promise<void> {
    if (this.door === undefined) return Promise.resolve();
    if (this.handsRead === undefined) {
      this.handsSince = when();
      this.handsRead = this.handsNow(this.door, points).finally(() => { this.handsRead = undefined; });
    }
    return this.handsRead;
  }
  private async handsNow(door: Door, points: () => Set<string>): Promise<void> {
    const now = new Map<string, "yes" | "no">(), at = when();
    for (const point of [...points()].sort()) {
      let opened: unknown[];
      try { opened = ideasOf(await door({ type: "read", point })).map(([, open]) => open); } catch {
        if (this.hands.get(point) === "no") now.set(point, "no");
        continue;
      }
      if (opened.some((o) => o === false)) now.set(point, "no");
      else if (opened.length && opened.every((o) => o === true)) now.set(point, "yes");
    }
    this.hands = now, this.handsAt = at;
  }
  /** What a person decided at a raised hand's point. Past `HOLDS_MS`, the door is read again behind the call, which
   *  cannot wait. An earlier yes serves meanwhile, so that no decided question opens again, for `HOLDS_MS` at most from
   *  the start of that reading, on the two clocks; past them, or once another person signs in, it is Silence. */
  hand(point: string, points: () => Set<string>): "yes" | "no" | undefined {
    const said = this.hands.get(point), at = this.handsAt;
    if (at === undefined) return undefined;
    if (fresh(at)) return said;
    void this.readHands(points);
    const serves = at.signed === signedIn.changes && this.handsSince !== undefined && fresh(this.handsSince);
    return said === "yes" && !serves ? undefined : said;
  }
  /** A yes or a no was read at this raised hand's point. */
  decided(point: string): boolean { return this.hands.has(point); }
}
