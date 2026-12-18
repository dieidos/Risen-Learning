// The school's wire: its bounds, its types, and how its moments and advice are read and checked — apart from
// `browser-parts.ts` so that each stays readable; `browser-parts.ts` uses them and exports its bounds and types.
import { RisenLearningError } from "./browser.js";

/** The Security's bounds on a school (and its review): checked here first, so the refusal is named. */
/** Advice: 1 920 moments, the minute's rate, the door's and the engine's one limit. */
export const SCHOOL_MAX_ADVICE = 1920;
export const SCHOOL_MAX_DAY = 600;
export const SCHOOL_MAX_TRAITS = 64;
/** The Actions a school may declare, numbered as the Language lowers them: the twelve Actions. */
export const SCHOOL_ACTIONS = 12;
/** A school's declaration, its first writing: the axes its traits are read on, its Actions (numbered 1 to 12,
 *  ascending, each once), its seats; `sharedReward` when the seats share one reward; `adviseEverywhere` when it advises
 *  a moment it does not know (else it is silent there). */
export type School = { axes: string[]; actions: number[]; seats?: number; sharedReward?: boolean; adviseEverywhere?: boolean };
/** A moment lived: at `seat`, with these `traits` (1 to 64 numbers in [-1, 1]), the `action` taken among the `allowed`
 *  ones, its `reward`, its `origin`; `towards`, the traits it is observed towards; `decided`, the move the school
 *  decided, played and come back (it has no origin of its own). */
export type Moment = { seat: number; traits: number[]; action: number; allowed: number[]; reward: number; origin?: string;
  towards?: number[]; decided?: boolean };
/** A moment to advise (`deliberate({ acts })`) or to decide (`decide({ moment })`); with `decide`, `lived` carries the
 *  moments lived since the last call, and `governed` is a game master's trail's alone. */
export type Ask = { seat: number; traits: number[]; allowed: number[]; lived?: Moment[]; governed?: boolean };
/** A school's advice: one case per moment, an Action's number or null (silence); `audit_failed` says a silence is a
 *  failure, not « I do not know »; `deadline` that the advice was not given in time. */
export type Advice = { advice: (number | null)[]; audit_failed: boolean; deadline: boolean };

export function traitsOf(t: unknown): number[] {
  if (!Array.isArray(t) || t.length < 1 || t.length > SCHOOL_MAX_TRAITS || !t.every((x) => typeof x === "number" && x >= -1 && x <= 1)) {
    throw new RisenLearningError("INVALID_REQUEST", `traits are 1 to ${SCHOOL_MAX_TRAITS} numbers in [-1, 1]`);
  }
  return t;
}

function isAction(x: unknown): x is number {
  return Number.isInteger(x) && (x as number) >= 1 && (x as number) <= SCHOOL_ACTIONS;
}

function actionOf(x: unknown): number {
  if (!isAction(x)) throw new RisenLearningError("INVALID_REQUEST", `an Action is numbered 1 to ${SCHOOL_ACTIONS}, not ${String(x)}`);
  return x;
}

export function gesturesOf(g: unknown): number[] {
  if (!Array.isArray(g) || g.length < 1 || new Set(g).size !== g.length || !g.every(isAction)) {
    throw new RisenLearningError("INVALID_REQUEST", `the allowed Actions are distinct numbers 1 to ${SCHOOL_ACTIONS}, at least one`);
  }
  return g;
}

/** The declaration's Actions: 1 to 12 numbers from 1 to 12, ascending, each once. */
function actionsOf(a: unknown): number[] {
  if (!Array.isArray(a) || a.length < 1 || !a.every(isAction) || a.some((x, i) => i > 0 && a[i - 1] >= x)) {
    throw new RisenLearningError("INVALID_REQUEST", `a declaration's Actions are numbered 1 to ${SCHOOL_ACTIONS} (ascending, each once)`);
  }
  return a;
}

export const wrong = (what: string, sense: string) => new RisenLearningError("INVALID_REQUEST", `${what}: ${sense}`);
export const isRecord = (x: unknown): x is Record<string, unknown> => typeof x === "object" && x !== null && !Array.isArray(x);

/** A School, as the wire writes a declaration: `[axes, actions, seats, "own"|"shared", "known"|"any"]`. */
export function declaration(s: School): unknown[] {
  const seats = s.seats ?? 1;
  if (!Array.isArray(s.axes) || s.axes.length < 1 || !Number.isInteger(seats) || seats < 1
      || ![undefined, true, false].includes(s.sharedReward as any) || ![undefined, true, false].includes(s.adviseEverywhere as any)) {
    throw wrong("a School", "axes named (at least one), seats 1 or more, sharedReward and adviseEverywhere true or false");
  }
  return [s.axes.map(String), actionsOf(s.actions), seats, s.sharedReward ? "shared" : "own", s.adviseEverywhere ? "any" : "known"];
}

/** A Moment, as the wire writes a lived moment: `[seat, traits, action, allowed, reward, origin(towards)]`. */
export function lived(m: unknown, i: number): unknown[] {
  if (!isRecord(m) || Array.isArray(m) || !("action" in m)) throw wrong(`moment ${i}`, "a lived moment is a Moment { seat, traits, action, allowed, reward, origin }");
  const origin = m.origin ?? "", decided = m.decided ?? false;
  if (typeof decided !== "boolean" || typeof origin !== "string" || origin.startsWith("⟂") || Boolean(origin) === decided) {
    throw wrong(`moment ${i}`, "an origin (a text), or decided: true for the move the school decided, not both");
  }
  return [Number(m.seat), traitsOf(m.traits), actionOf(m.action), gesturesOf(m.allowed), Number(m.reward),
    decided ? "⟂decided" : origin, ...(m.towards === undefined ? [] : [traitsOf(m.towards)])];
}

export function day(moments: unknown, room = 0): unknown[] {
  if (!Array.isArray(moments)) throw wrong("a day", "a list of Moment");
  if (moments.length + room > SCHOOL_MAX_DAY) throw wrong("a day", `at most ${SCHOOL_MAX_DAY} moments, not ${moments.length + room}`);
  return moments.map(lived);
}

export function asked(a: unknown, i: number): unknown[] {
  if (!isRecord(a) || "action" in a) throw wrong(`moment ${i}`, "a moment to advise is an Ask { seat, traits, allowed }");
  if (a.lived !== undefined || a.governed !== undefined) throw wrong(`moment ${i}`, "lived and governed go with decide({ moment }) alone");
  return [Number(a.seat), traitsOf(a.traits), gesturesOf(a.allowed)];
}

export function adviceOf(a: any, allowed: number[][]): Advice {
  if (!Array.isArray(a?.advice)) throw new RisenLearningError("ENGINE", String(a?.error ?? a?.refused ?? "no advice"));
  if (!a.advice.every((c: unknown) => c === null || c === "silence" || isAction(c))) {
    throw new RisenLearningError("ENGINE", `advice out of the Actions: each case is a silence or numbered 1 to ${SCHOOL_ACTIONS}`);
  }
  if (a.advice.length !== allowed.length || a.advice.some((c: any, i: number) =>
    c !== null && c !== "silence" && !allowed[i].includes(c))) {
    throw new RisenLearningError("ENGINE", "expected one allowed Action or silence per moment");
  }
  return { advice: a.advice.map((c: unknown) => (c === "silence" ? null : c)), audit_failed: Boolean(a.audit_failed), deadline: Boolean(a.deadline) };
}
