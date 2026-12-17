// The tests' signed lessons (school/4-lessons-signed, -): RFC 8032 § 7.1 TEST 1, a published test key,
// never the service's and never pinned. A stand-in engine signs its lessons with it; a test that crosses the
// public client replaces the pinned keys in this process alone, through the one private point.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { createHash, createPrivateKey, sign } from "node:crypto";
import { replaceLessonKeysForTests } from "../src/held_lanes.js";

export const TEST_KID = 1;
export const TEST_PUBLIC_HEX = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";
const SEED = Buffer.from("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60", "hex");
const PRIVATE = createPrivateKey({ key: Buffer.concat([Buffer.from("302e020100300506032b657004220420", "hex"), SEED]), format: "der", type: "pkcs8" });
const CONTRACT = "school/4-lessons-signed";

const u32 = (n: number) => { const b = Buffer.alloc(4); b.writeUInt32BE(n); return b; };
const u64 = (n: number | bigint) => { const b = Buffer.alloc(8); b.writeBigUInt64BE(BigInt(n)); return b; };

/** A school's binding as the engine derives it: one per person, space and trail. */
export function testBinding(trail = "t-school"): Buffer {
  const lv = (s: string) => { const b = Buffer.from(s, "utf8"); return Buffer.concat([u32(b.length), b]); };
  return createHash("sha256").update(Buffer.concat([Buffer.from("v4-school-binding"), lv("p-test"), lv("s-test"), lv(trail)])).digest();
}

/** A lesson of `rank`, signed by the test key: `DSL4` ‖ kid ‖ rank ‖ binding ‖ len ‖ clear ‖ signature. */
export function signedLesson(rank: number | bigint, clear: Uint8Array = Buffer.from("a lesson, in clear"),
                             binding: Uint8Array = testBinding(), kid = TEST_KID): Buffer {
  const body = Buffer.concat([Buffer.from("DSL4", "latin1"), Buffer.from([kid]), u64(rank), Buffer.from(binding), u32(clear.length), Buffer.from(clear)]);
  const signed = Buffer.concat([Buffer.from("v4-school-lesson"), u32(CONTRACT.length), Buffer.from(CONTRACT), body]);
  return Buffer.concat([body, sign(null, signed, PRIVATE)]);
}

/** The test key in place of the pinned list, in this process; `restore` gives the pinned list back. */
export function useTestLessonKey(): void { replaceLessonKeysForTests({ [TEST_KID]: TEST_PUBLIC_HEX }); }
export function restorePinnedLessonKeys(): void { replaceLessonKeysForTests(undefined); }
