// Hello, data scientist world, on Iris: create an iris. Fisher's 150 flowers teach a school, a new flower asks it (the
// Python journey `python/hello_dts_iris.py`, in TypeScript).
//
//     node dist/test/hello_dts_iris.js                     through the door https://ai.dieidos.io: you sign in with Google or Microsoft
//     node dist/test/stand_in_run.js hello_dts_iris.js     the same journey against the stand-in door of the tests
//
//     floor iris     iris.csv read under its sha256; 150 flowers teach the school; a created iris asks it; on the wire
//     floor trail    the school's answers checked against the species and kept: write, read, deliberate, decide
//     floor + 4      the administration parameters: token, session, trail, endpoint
//     floor +        refusals before the wire, the encrypted file, forget
//
// The twelve parameters, on Iris. Run by hand, it goes through the real door to the engine, as all of the SDK does, and falls
// back on nothing; under the tests, the stand-in of `common_base.ts` plays the door, with no network (`stand_in_run.ts`).
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import * as base from "./door_steps.js"; // the steps, and the door they go through
import { AsyncClient } from "../src/index.js";

// Fisher's irises, shipped once for the three languages (`python/examples/data/`, source and licence in IRIS-SOURCE.md)
const IRIS_CSV = join(__dirname, "data", "iris.csv");
const IRIS_SHA256 = "0fed2a99db77ec533a62dc66894d3ec6df3b58b6a8f3cf4a6b47e4086b7f97dc";
const SPECIES = ["Iris-setosa", "Iris-versicolor", "Iris-virginica"]; // Actions 1, 2, 3, in this order
const AXES = ["sepal length", "sepal width", "petal length", "petal width"];
const ORIGIN = "lived"; // every moment's origin: never a flower's row, never its species

/** The 150 flowers in centimetres, each with its Action number: read only if the bytes' sha256 is the published one. */
function irisMeasures(raw: Buffer): [number[], number][] {
  const found = createHash("sha256").update(raw).digest("hex");
  if (found !== IRIS_SHA256) throw Object.assign(new Error(`IRIS_ALTERED: sha256 ${found}, not ${IRIS_SHA256}: nothing is read`), { code: "IRIS_ALTERED" });
  return raw.toString("ascii").split("\n").map((l) => l.trim()).filter((l) => l).map((l) => {
    const cells = l.split(",");
    return [cells.slice(0, 4).map(Number), SPECIES.indexOf(cells[4]) + 1];
  });
}

/** The four measures brought to [0, 1] by the 150 flowers' smallest and largest value. */
function irisScale(rows: [number[], number][]): (cm: number[]) => number[] {
  const lo = AXES.map((_, d) => Math.min(...rows.map(([x]) => x[d])));
  const hi = AXES.map((_, d) => Math.max(...rows.map(([x]) => x[d])));
  return (cm) => cm.map((v, d) => Math.min(1, Math.max(0, (v - lo[d]) / (hi[d] - lo[d]))));
}

async function journey(): Promise<number> {
  if (await base.receiptHandoff("iris")) return 0;
  const lanes = base.lanes();
  console.log("Hello, data scientist world, on Iris");
  base.tell("the four measures' names once, then numbers: the measures of Fisher's public iris dataset; your "
    + "outcomes and confidences. No species name.", 24);
  const rl = await base.signIn("notebook");
  const names = Object.fromEntries(["iris", "iris-answers", "ci-trail", "other"].map((n) => [n, base.runName(n)]));
  const state: Record<string, any> = {};

  console.log("\nfloor iris (create an iris: four measures, three species)");
  const irisBytes = readFileSync(IRIS_CSV);
  const flowers = irisMeasures(irisBytes);
  const toTraits = irisScale(flowers);
  const garden = rl.trail(names["iris"]);

  await base.step("iris.csv is read only under its published sha256; another copy is refused by name", () => {
    assert.equal(flowers.length, 150);
    const altered = Buffer.from(irisBytes.toString("latin1").replace("5.1,3.5", "5.1,3.6"), "latin1");
    assert.throws(() => irisMeasures(altered), (e: any) => e.code === "IRIS_ALTERED");
  });

  await base.step("the measures are the traits, the species the Actions 1, 2, 3: 150 flowers teach the school", async () => {
    await garden.write({ outcome: { axes: AXES, actions: [1, 2, 3] } });
    await garden.write({ outcome: flowers.map(([cm, species]) => ({ seat: 0, traits: toTraits(cm), action: species, allowed: [1, 2, 3], reward: 1.0, origin: ORIGIN })) });
  });

  await base.step("create an iris, the sepal of flower 100 and the petal of flower 0: a species, or silence", async () => {
    const created = [...flowers[100][0].slice(0, 2), ...flowers[0][0].slice(2)];
    const advice = (await garden.deliberate({ acts: [{ seat: 0, traits: toTraits(created), allowed: [1, 2, 3] }] })).advice;
    assert.ok(advice.length === 1 && [1, 2, 3, null].includes(advice[0]));
    console.log(`    [${created.join(", ")}] cm: ${advice[0] ?? "Silence"} (${base.door()} advice)`);
  });

  await base.step("on the wire: the four measures' names once, then numbers only; no flower's row, no species name", () => {
    const sent = JSON.stringify(base.ASKED);
    assert.ok(![...SPECIES, "setosa", "versicolor", "virginica"].some((name) => sent.includes(name)));
    const days = base.ASKED.map((r) => r.receipt).filter((r) => Array.isArray(r) && r.length === 150);
    assert.ok(days.length > 0 && days.every((day) => day.every((m: any[]) => m[5] === ORIGIN)));
    assert.equal(AXES.reduce((n, axis) => n + sent.split(axis).length - 1, 0), 4, "each measure's name, once");
  });

  console.log("\nfloor trail (keep what the school answered)");
  const notebook = rl.trail(names["iris-answers"]);
  const asked = [0, 50, 100]; // one flower of each species, asked again
  const shown = (xs: unknown[]) => `[${xs.map((x) => (typeof x === "string" ? base.repr(x) : String(x))).join(", ")}]`;

  await base.step("write(outcome, confidence): each answer checked against the flower's species, then the person's guess", async () => {
    const advice = (await garden.deliberate({ acts: asked.map((i) => ({ seat: 0, traits: toTraits(flowers[i][0]), allowed: [1, 2, 3] })) })).advice;
    const checked = advice.map((a, k): -1 | 0 | 1 => (a === null ? 0 : a === flowers[asked[k]][1] ? 1 : -1));
    for (const outcome of checked) await notebook.write({ outcome, confidence: 1.0 }); // checked: the species is the published one
    state.three = (await notebook.read()).fingerprint; // the fingerprint at its first three acts
    await notebook.write({ outcome: 1, confidence: 0.5 }); // flower 120: « right, I think », unchecked
    state.checked = checked;
    assert.equal((await notebook.read()).acts, 4);
    console.log(`    answers ${shown(advice.map((a) => a ?? "Silence"))}, species ${shown(asked.map((i) => flowers[i][1]))} (${base.door()} advice)`);
  });

  await base.step("read(hypothesis, omissions): « what if » the guess were left out and one more answer right; nothing written", async () => {
    const before = state.before = await notebook.read();
    const supposed = await notebook.read({ hypothesis: [1], omissions: [3] });
    assert.ok(supposed.acts === before.acts && (await notebook.read()).fingerprint === before.fingerprint);
  });

  await base.step("deliberate(fingerprint, acts): this fingerprint is the notebook's, now and at its first three acts", async () => {
    const before = state.before;
    assert.equal(await notebook.deliberate({ fingerprint: before.fingerprint, acts: before.acts }), "confronted");
    assert.equal(await notebook.deliberate({ fingerprint: state.three, acts: 3 }), "confronted");
  });

  await base.step("decide({ erratum: [rank, outcome] }): the guess, checked, rectified by a sealed act; it stays written", async () => {
    const [answer] = (await garden.deliberate({ acts: [{ seat: 0, traits: toTraits(flowers[120][0]), allowed: [1, 2, 3] }] })).advice;
    const checked = answer === null ? 0 : answer === flowers[120][1] ? 1 : -1;
    const words = await notebook.decide({ erratum: [3, checked] });
    assert.equal(words.acts, 5);
    assert.deepEqual(words.rectified, [3]);
    assert.equal((await notebook.read()).toRecords()[3].outcome, 1);
  });

  await base.step("decide() then decide({ receipt }): the notebook sealed; its receipt holds, an altered copy does not", async () => {
    const receipt = (await notebook.decide()).receipt;
    const held = await notebook.decide({ receipt });
    assert.equal(held.verified, true);
    assert.equal(held.signer_is_engine_in_service, true);
    const altered = await notebook.decide({ receipt: { ...receipt, tolerance: 0.5 } });
    assert.equal(altered.verified, false);
    assert.equal(altered.signer_is_engine_in_service, true);
    base.shareReceipt("iris", receipt);
  });

  console.log("\nfloor + 4 (the administration parameters)");

  await base.step("sign-in: AsyncClient.login() carries the sign-in on each call", async () => {
    if (base.STAND_IN) {
      state.ci = new AsyncClient("stand-in", undefined, { session: "ci", post: null }).trail(names["ci-trail"]);
      assert.equal((await state.ci.write({ outcome: 1 })).acts, 1);
    } else assert.ok(rl.endpoint.startsWith("https://"));
  });

  await base.step("session: the notebook's name, given at sign-in", () => {
    assert.equal(rl.session, "notebook");
  });

  await base.step("trail: one name, one trail; another name holds nothing of it", async () => {
    assert.equal((await notebook.read()).acts, 5);
    assert.equal((await rl.trail(names["other"]).read()).acts, 0);
  });

  await base.step("endpoint: the door's address, https://ai.dieidos.io unless told", () => {
    assert.ok(rl.endpoint.startsWith("https://"));
    assert.equal(new AsyncClient("t", "https://door.example", { post: null }).endpoint, "https://door.example");
  });

  console.log("\nfloor + (what holds around)");

  await base.step("malformed gestures are refused by name, before the door", async () => {
    await base.refused(() => notebook.write({ outcome: 2 as any }));
    await base.refused(() => notebook.write({ outcome: 1, confidence: 1.5 }));
    await base.refused(() => notebook.read({ hypothesis: [0, 3] }));
    await base.refused(() => notebook.decide({ erratum: [-1, 1] }));
    await base.refused(() => garden.deliberate({ acts: [{ seat: 0, traits: [0.5], allowed: [0] }] }));
    await base.refused(() => rl.trail(""));
  });

  await base.step("held here, encrypted: no file names a trail or shows an act in the clear", () => {
    assert.deepEqual(base.shownInClear(lanes, [names["iris"], names["iris-answers"], names["ci-trail"]]), []);
  });

  await base.step("forget(): each trail's file goes from this machine", async () => {
    assert.ok((await garden.forget()) === 1 && (await notebook.forget()) === 1 && (!base.STAND_IN || (await state.ci.forget()) === 1));
    assert.ok(!base.STAND_IN || !readdirSync(lanes).some((n) => n.endsWith(".lane"))); // on your machine, your other trails stay
  });

  return base.end("the engine's own words, fingerprints, receipts and advice (the stand-in's).");
}

journey().then((code) => process.exit(code), (e) => { console.error(e); process.exit(1); });
