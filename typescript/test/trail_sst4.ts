// The trail suite's school/4-lessons-signed checks (`trail.ts`), moved here as they were (the
// 400-line limit): they run in trail.js, in the same place and order, as `trail_r1.ts` does.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { RisenLearningError, type Moment, type School } from "../src/browser.js";
import { Client } from "../src/client.js";
import { legacyOf, standInHeld, wireAnswer } from "./held_stand_in.js";
import { read as readWire, write as writeWire, WIRE_BYTES, type Chunk } from "../src/held_wire.js";
import { core } from "../src/ideas.js";
import { restorePinnedLessonKeys, signedLesson, TEST_PUBLIC_HEX, testBinding, useTestLessonKey } from "./lesson_key.js";
import { SCHOOL_LESSON_KEYS } from "../src/held_lanes.js";

// school/4-lessons-signed: two sealed parts, the state and the lesson chunks; one condition, one check
export async function lessonsSigned(check: (n: string, ok: unknown) => void, code: (p: () => Promise<unknown> | unknown) => Promise<string>,
  part: (prefix: string, n: number, body?: string) => string, block: (n: number) => string, lessonOf: (n: number) => string): Promise<void> {
    const held = standInHeld();
    const z = new Client("t", "http://127.0.0.1:1", { session: "notes", post: null, heldLanes: held });
    const crossedZ: any[] = [];
    let answer: (req: any) => any = () => ({});
    let during: () => void = () => {};
    (z as any).request = async (req: any) => { crossedZ.push(req); during(); return answer(req); };
    const engineZ = (req: any) => { // the engine's answer, held-wire/1 (JSON without bytes, one container beside it)
      const l = legacyOf(req);
      if (req.type === "deliberate") return { advice: [2], audit_failed: false, deadline: false };
      if (!l.school) return wireAnswer({ codes: { trail: "silence" }, acts: 0, fingerprint: "p", school: block(0) });
      const n = Number(Buffer.from(l.school, "base64").readBigUInt64BE(5));
      return wireAnswer({ codes: { trail: "silence" }, acts: 0, fingerprint: "p", school: block(n + 1), lesson: lessonOf(n + 1) });
    };
    answer = engineZ;
    const zs = z.trail("z-school");
    const key = held.key(), name = held.place(key, "http://127.0.0.1:1/mcp", "notes", "z-school", "");
    const file = join(held.root(), `${name}.lane`);
    const atRest = () => readWire(core().openAtRest(Buffer.from(key, "hex"), name, readFileSync(file)));
    const restOf = () => atRest().map(([k, p]) => `${k}:${Buffer.from(p).toString("base64")}`).join(" ");
    const kept = (plain: Uint8Array) => writeFileSync(file, core().sealAtRest(Buffer.from(key, "hex"), Buffer.alloc(12, 3), name, plain));
    const DECL: School = { axes: ["food", "near", "ground"], actions: [2, 5, 9], seats: 2 };
    const day: Moment[] = [{ seat: 0, traits: [0.5, -1, 1], action: 5, allowed: [2, 5, 9], reward: 1, origin: "lived" }];
    const ask = { acts: [{ seat: 0, traits: [0.5, 0.5, 1], allowed: [2, 5, 9] }] };

    await zs.write({ outcome: DECL });
    check("school: a declaration's answer, SST4 at counter 0 and no SLE4, kept as [SST4]", restOf() === `SST4:${block(0)}`);
    await zs.write({ outcome: day });
    await zs.write({ outcome: day });
    check("school: at rest [SST4, SLE4 rank 1, SLE4 rank 2], each Decide's state replaced and its lesson appended at the end",
      restOf() === `SST4:${block(2)} SLE4:${lessonOf(1)} SLE4:${lessonOf(2)}`);
    await zs.deliberate(ask);
    const delib = crossedZ.at(-1), dec = crossedZ.at(-2);
    check("school: to Deliberate as to Decide, the request carries SST4 alone, never a lesson chunk",
      [delib, dec].every((r) => readWire(r[WIRE_BYTES]).map(([k]) => k).join() === "SST4" && !("school" in r) && !("lesson" in r)));
    check("school: Deliberate answers no school chunk, the file stays", restOf() === `SST4:${block(2)} SLE4:${lessonOf(1)} SLE4:${lessonOf(2)}`);

    answer = () => wireAnswer({ advice: [2], audit_failed: false, deadline: false, school: part("DSS4", 2, "rotated, sealed") });
    await zs.deliberate(ask);
    check("school: a rotation's SST4 alone replaces the state, the lessons stay",
      restOf() === `SST4:${part("DSS4", 2, "rotated, sealed")} SLE4:${lessonOf(1)} SLE4:${lessonOf(2)}`);
    answer = engineZ;

    const before = readFileSync(file);
    during = () => kept(writeWire([["SST4", Buffer.from(block(9), "base64")]]));
    check("school: the recomposed file replaces it whole, only if it is still the one read at the start (ACTS_MOVED)",
      (await code(() => zs.write({ outcome: day }))) === "ACTS_MOVED" && restOf() === `SST4:${block(9)}`);
    during = () => {};
    writeFileSync(file, before);

    answer = () => wireAnswer({ codes: { trail: "silence" }, acts: 0, fingerprint: "p", school: block(1), lesson: lessonOf(1) });
    check("school: the counter, read on DSS4's header, never goes back", (await code(() => zs.write({ outcome: day }))) === "SCHOOL_BLOCK_RECOILED"
      && readFileSync(file).equals(before));
    answer = () => ({ advice: [2], audit_failed: false, deadline: false,
      [WIRE_BYTES]: writeWire([["SST4", Buffer.from(block(3), "base64")], ["SLE4", Buffer.from(lessonOf(3), "base64")]]) });
    check("school: an SLE4 in an answer other than a Decide's is HELD_NOT_AIMER, nothing kept",
      (await code(() => zs.deliberate(ask))) === "HELD_NOT_AIMER" && readFileSync(file).equals(before));
    answer = () => wireAnswer({ codes: { trail: "silence" }, acts: 0, fingerprint: "p", school: part("DSB2", 5), lesson: lessonOf(5) });
    check("school: an answer's block starting DSB2 is SCHOOL_FORMAT_RETIRED, nothing kept",
      (await code(() => zs.write({ outcome: day }))) === "SCHOOL_FORMAT_RETIRED" && readFileSync(file).equals(before));
    // the counter of DSS4's header counts the lessons kept, as the Python SDK refuses it
    const stateBytes = (n: number) => Buffer.from(block(n), "base64"), lessonBytes = (n: number) => Buffer.from(lessonOf(n), "base64");
    const wired = (chunks: Chunk[]) => () => ({ codes: { trail: "silence" }, acts: 0, fingerprint: "p", [WIRE_BYTES]: writeWire(chunks) });
    answer = wired([["SST4", stateBytes(4)], ["SLE4", lessonBytes(4)]]);
    check("a Decide whose counter is not the number of lessons kept is HELD_NOT_AIMER, nothing kept",
      (await code(() => zs.write({ outcome: day }))) === "HELD_NOT_AIMER" && readFileSync(file).equals(before));
    answer = wired([["SST4", stateBytes(3)], ["SLE4", Buffer.from(part("DSX4", 3), "base64")]]);
    check("a lesson chunk that is no DSL4 is SCHOOL_BLOCK_REFUSED, nothing kept",
      (await code(() => zs.write({ outcome: day }))) === "SCHOOL_BLOCK_REFUSED" && readFileSync(file).equals(before));
    { // -, C2 and P4: a Decide's lesson checked before anything is kept, in the three SDKs alike
      const flipped = lessonBytes(3); flipped[flipped.length - 1] ^= 1;
      const cases: [string, Buffer, string][] = [
        ["its signature altered", flipped, "SCHOOL_BLOCK_REFUSED"],
        ["a rank that is not the state's counter", signedLesson(2), "SCHOOL_BLOCK_REFUSED"],
        ["another school's binding", signedLesson(3, undefined, testBinding("another trail")), "SCHOOL_BLOCK_REFUSED"],
        ["signed under a kid this SDK does not hold", signedLesson(3, undefined, undefined, 9), "SCHOOL_KEY_UNKNOWN"],
        ["the retired lesson, DSL3", Buffer.concat([Buffer.from("DSL3"), lessonBytes(3).subarray(4)]), "SCHOOL_FORMAT_RETIRED"],
      ];
      for (const [what, lesson, named] of cases) {
        answer = wired([["SST4", stateBytes(3)], ["SLE4", lesson]]);
        check(`C2: a lesson ${what} is ${named}, neither the state nor the lesson kept`,
          (await code(() => zs.write({ outcome: day }))) === named && readFileSync(file).equals(before));
      }
      // the published test key is never pinned; with the pinned list back, a test-signed lesson does not hold
      check("the pinned lesson keys never hold the RFC 8032 test key",
        !Object.values(SCHOOL_LESSON_KEYS).includes(TEST_PUBLIC_HEX));
      restorePinnedLessonKeys();
      answer = wired([["SST4", stateBytes(3)], ["SLE4", lessonBytes(3)]]);
      check("on the pinned list (kid 1, c683cd09), a test-signed lesson does not hold, nothing kept",
        (await code(() => zs.write({ outcome: day }))) === "SCHOOL_BLOCK_REFUSED" && readFileSync(file).equals(before));
      // no environment variable adds a key — the engine's own names and ours, set to the test key, change nothing
      const names = ["SCHOOL_LESSON_SIGNING_KEYS_FILE", "SCHOOL_LESSON_KEYS", "RISEN_LEARNING_SCHOOL_LESSON_KEYS", "RISEN_LEARNING_LESSON_KEYS"];
      for (const name of names) process.env[name] = `${1}=${TEST_PUBLIC_HEX}`;
      check("an environment naming the test key adds no key, nothing kept",
        (await code(() => zs.write({ outcome: day }))) === "SCHOOL_BLOCK_REFUSED" && readFileSync(file).equals(before));
      for (const name of names) delete process.env[name];
      useTestLessonKey();
    }
    answer = wired([["HLAN", Buffer.from("x")], ["SST4", stateBytes(3)], ["SLE4", lessonBytes(3)], ["HPNT", Buffer.from("y")]]);
    check("an answer of more than HLAN, SST4 and SLE4 is HELD_WIRE_TOO_MANY_CHUNKS, nothing kept",
      (await code(() => zs.write({ outcome: day }))) === "HELD_WIRE_TOO_MANY_CHUNKS" && readFileSync(file).equals(before));
    answer = wired([["HLAN", Buffer.alloc(16 * 1024 * 1024)]]);
    check("an answer over the sum of its chunks' ceilings is HELD_WIRE_TOO_LARGE, nothing kept",
      (await code(() => zs.write({ outcome: day }))) === "HELD_WIRE_TOO_LARGE" && readFileSync(file).equals(before));
    answer = () => { const c = writeWire([["SST4", stateBytes(3)], ["SLE4", lessonBytes(3)]]);
      return { codes: { trail: "silence" }, acts: 0, fingerprint: "p", [WIRE_BYTES]: Buffer.concat([c, Buffer.alloc(16)]) }; };
    check("bytes after the last chunk of an answer are HELD_NOT_AIMER, nothing kept",
      (await code(() => zs.write({ outcome: day }))) === "HELD_NOT_AIMER" && readFileSync(file).equals(before));
    answer = engineZ;
    const restRefused = async (plain: Uint8Array) => { kept(plain); const c = await code(() => zs.deliberate(ask)); writeFileSync(file, before); return c; };
    const sentM3 = crossedZ.length;
    check("At rest: a school holds SST4 and as many SLE4 as its counter, no more (HELD_WIRE_TOO_MANY_CHUNKS)",
      (await restRefused(writeWire([["SST4", stateBytes(1)], ["SLE4", lessonBytes(1)], ["SLE4", lessonBytes(2)]]))) === "HELD_WIRE_TOO_MANY_CHUNKS");
    check("At rest: a trail holds HLAN and HTAG, no more (HELD_WIRE_TOO_MANY_CHUNKS)",
      (await restRefused(writeWire([["HLAN", Buffer.from("x")], ["HTAG", Buffer.from("ab")], ["HMST", Buffer.from("y")]]))) === "HELD_WIRE_TOO_MANY_CHUNKS");
    check("At rest: a trail over its ceiling is HELD_WIRE_TOO_LARGE",
      (await restRefused(writeWire([["HLAN", Buffer.alloc(3_100_000)], ["HTAG", Buffer.from("ab")]]))) === "HELD_WIRE_TOO_LARGE");
    check("At rest: bytes after the last chunk are HELD_NOT_AIMER",
      (await restRefused(Buffer.concat([writeWire([["SST4", stateBytes(0)]]), Buffer.alloc(16)]))) === "HELD_NOT_AIMER");
    check("At rest: every refusal before anything was sent", crossedZ.length === sentM3 && restOf() === `SST4:${block(2)} SLE4:${lessonOf(1)} SLE4:${lessonOf(2)}`.replace(`SST4:${block(2)}`, `SST4:${part("DSS4", 2, "rotated, sealed")}`));
    answer = wired([["SST4", stateBytes(3)], ["SLE4", Buffer.concat([Buffer.from("DSL4"), Buffer.alloc(6 * 1024 * 1024 + 16 - 4)])]]);
    check("WIRE § 9: a lesson chunk over its 6 MiB is HELD_WIRE_TOO_LARGE, within the answer's total",
      (await code(() => zs.write({ outcome: day }))) === "HELD_WIRE_TOO_LARGE" && readFileSync(file).equals(before));
    answer = engineZ;
    { // the total at rest is 1 + n chunks' ceilings, n the counter: lessons up to their own ceiling, never fewer
      const full = (i: number) => { const b = Buffer.alloc(6 * 1024 * 1024); b.write("DSL4", 0, "latin1"); b[4] = 1; b.writeBigUInt64BE(BigInt(i), 5); return b; };
      kept(writeWire([["SST4", stateBytes(2)], ["SLE4", full(1)], ["SLE4", full(2)]]));
      const sent = crossedZ.length;
      await zs.deliberate(ask);
      check("WIRE § 9 at rest: a school of n lessons of 6 MiB each opens, its total 16 + Σ (16 + ceiling) over 1 + n chunks",
        crossedZ.length === sent + 1 && readWire(crossedZ.at(-1)[WIRE_BYTES]).map(([k]) => k).join() === "SST4");
      writeFileSync(file, before);
    }
    answer = wired([["SST4", stateBytes(1)]]);
    const fresh = z.trail("z-fresh");
    check("a declaration's state at a counter other than 0 is HELD_NOT_AIMER",
      (await code(() => fresh.write({ outcome: DECL }))) === "HELD_NOT_AIMER");
    answer = wired([["SST4", stateBytes(0)], ["SLE4", lessonBytes(0)]]);
    check("a declaration's answer with a lesson chunk is HELD_NOT_AIMER",
      (await code(() => fresh.write({ outcome: DECL }))) === "HELD_NOT_AIMER");
    answer = engineZ;

    const sentBefore = crossedZ.length;
    kept(Buffer.from(part("DSB2", 4), "base64"));
    const retiredBlock = await code(() => zs.deliberate(ask));
    kept(Buffer.concat([Buffer.from("AIMR"), Buffer.from([3, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]), Buffer.from("SBLK"), Buffer.alloc(12)]));
    const retiredChunk = await code(() => zs.deliberate(ask));
    kept(writeWire([["SST4", Buffer.from(part("DSB2", 4), "base64")]]));
    let remedy = "";
    try { await zs.deliberate(ask); } catch (e) { remedy = `${(e as RisenLearningError).code} ${(e as Error).message}`; }
    check("school: a file starting DSB2, holding SBLK or a DSB2 state is SCHOOL_FORMAT_RETIRED with its remedy, nothing sent",
      retiredBlock === "SCHOOL_FORMAT_RETIRED" && retiredChunk === "SCHOOL_FORMAT_RETIRED" && remedy.startsWith("SCHOOL_FORMAT_RETIRED")
      && remedy.includes("declare it again") && crossedZ.length === sentBefore);
    check("school: forgotten, declared again", (await zs.forget()) === 1
      && (await zs.write({ outcome: DECL })).acts === 0 && restOf() === `SST4:${block(0)}`);
    const zc = new Client("t", "http://127.0.0.1:1", { session: "notes", context: "personal", post: null, heldLanes: held });
    (zc as any).request = async (req: any) => { crossedZ.push(req); return {}; };
    const n0 = crossedZ.length;
    check("school: a school is refused in consolidate, nothing sent",
      (await code(() => zc.consolidate([["z-school", ""]]))) === "INVALID_REQUEST" && crossedZ.length === n0);
}
