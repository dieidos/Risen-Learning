// The TypeScript client against a stand-in for the door (loopback, no network), built on its
// contract (the hosted door's contract): Read & Write, the two tools, keep the production signatures —
// `write(session_id, author, content: str, space)`, `read(session_id)` — a request is written as
// JSON in `content` and its answer read back in the session's entries under `reply_to`. No engine
// tool, no pillar, no `path`, no argument added.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { createServer, type IncomingMessage } from "node:http";
import type { AddressInfo } from "node:net";
import * as sdk from "../src/index.js";
import { AsyncClient, DEFAULT_ENDPOINT, RisenLearningError, TOOLS, sources } from "../src/index.js";
import { BLACKBOARD_SCOPES } from "../src/scopes.js";
import { standInHeld } from "./held_stand_in.js";
import { AIMER_MIME, read as readWire, toBase64, write as writeWire } from "../src/held_wire.js";

// The door's declarations, which it keeps.
const DECLARED: Record<string, string[]> = {
  // held-wire/1 (WIRE § 2): `aimer`, the one argument the tool adds, a held request's or a recall's container
  "blackboard.write": ["session_id", "author", "content", "space", "aimer"],
  "blackboard.read": ["session_id"],
};
const KINDS = ["seal", "store", "erase", "read", "recall", "confront", "transmit"];

const calls: { name: string; args: any; auth?: string }[] = [];
const boxes = new Map<string, any[]>();
let seq = 0, tooFast = 1;
const run = (r: any, session: string): any => {
  switch (r.type) {
    case "seal": return { codes: { results: "sure" }, acts: 5, fingerprint: "p" };
    case "store": return { sealed: session };
    case "erase": return { erased: 1 };
    case "recall": return { recalled: session };
    case "confront": return { state: "same" };
    case "transmit": return r.token === "nobody" ? { error: "no such path" } : { state: "served", receipt: { version: 5 }, public: "ab".repeat(32) };
    default: return r.drop ? { codes: { results: "sure" }, after: { results: "to_see" }, emerged: [], acts: 5, fingerprint: "p" }
      : { codes: { results: "sure" }, acts: 5, fingerprint: "p", // § 10 D4–D5: a string source (the sas), a list, no reason
          because: { results: { filled: 0, followed: 2, source: "refused_p" }, means: { source: ["nothing_elected"] }, goals: null } };
  }
};
const body = (req: IncomingMessage) => new Promise<any>((ok) => { let s = ""; req.on("data", (c) => (s += c)); req.on("end", () => ok(s ? JSON.parse(s) : null)); });
const server = createServer(async (req, res) => {
  const m = await body(req);
  const send = (o: unknown, h: Record<string, string> = {}) => { res.writeHead(200, { "content-type": "application/json", ...h }); res.end(JSON.stringify(o)); };
  if (req.url !== "/mcp") { res.writeHead(404); return res.end(); }
  if (!req.headers.authorization) { res.writeHead(401); return res.end(); }
  if (m.method === "initialize") return send({ jsonrpc: "2.0", id: m.id, result: { protocolVersion: "2025-06-18", capabilities: {} } }, { "mcp-session-id": "s1" });
  if (!m.id) { res.writeHead(202); return res.end(); }
  const { name, arguments: args } = m.params;
  calls.push({ name, args, auth: req.headers.authorization });
  const answer = (o: unknown, meta = {}, blob?: string) => send({ jsonrpc: "2.0", id: m.id, result: { content: [{ type: "text", text: JSON.stringify(o) },
    ...(blob === undefined ? [] : [{ type: "resource", resource: { uri: "aimer:held", mimeType: AIMER_MIME, blob } }])], _meta: meta } });
  const refuse = (code: string, error: string) => send({ jsonrpc: "2.0", id: m.id, result: { isError: true, content: [{ type: "text", text: JSON.stringify({ code, error }) }] } });
  if (args.session_id === "jamais-rattachee") return send({ jsonrpc: "2.0", id: m.id, result: { isError: true, content: [{ type: "text", text: "SESSION_NOT_ATTACHED: rattachez ce tableau dans Claude d'abord" }] } });
  if (name === "blackboard.read") return answer({ entries: boxes.get(args.session_id) ?? [], count: (boxes.get(args.session_id) ?? []).length });
  if (typeof args.content !== "string") return refuse("OFFER_REFUSED", "content is a JSON request");
  const r = JSON.parse(args.content);
  if (!KINDS.includes(r.type)) return refuse("OFFER_REFUSED", `unknown request ${r.type}`);
  if (r.type === "seal" && r.verb_id === 99) return refuse("TOKENS_EXHAUSTED", "0 tokens left, the call costs 1");
  if (r.type === "store" && typeof r.porrection_rate !== "number") return refuse("OFFER_REFUSED", "a store needs its porrection_rate");
  if (r.type === "read" && tooFast-- > 0) return refuse("TOO_FAST", "ten a second");
  const s = ++seq, box = boxes.get(args.session_id) ?? [];
  box.push({ seq: s, author: args.author, content: r }, { seq: s, author: "trust", content: { type: "answer", reply_to: s, ...run(r, args.session_id) } });
  boxes.set(args.session_id, box);
  // a store's answer comes in write's own result, its sealed bytes as the result's blob (one HLAN)
  const inWrite = r.type === "store" || r.type === "recall";
  answer({ ok: true, ack: { seq: s }, ...(inWrite ? { answer: run(r, args.session_id) } : {}) },
    { "risen-learning/price": r.type === "erase" ? 0 : r.drop ? 5 : 2, "risen-learning/tokens_remaining": 500 - s,
      "risen-learning/usage": { text_in: 120, text_out: 80, engine_calls: 1, engine_units: r.drop ? 4 : 1 } },
    r.type === "store" ? toBase64(writeWire([["HLAN", Buffer.from(`AIMR ${args.session_id}`)]])) : undefined);
});

async function main() {
  await new Promise<void>((ok) => server.listen(0, "127.0.0.1", ok));
  const url = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  const checks: [string, boolean][] = [];
  const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);
  const writes = () => calls.filter((c) => c.name === "blackboard.write");
  const lastWrite = () => JSON.parse(writes().at(-1)!.args.content);

  check("the default door is https://ai.dieidos.io", DEFAULT_ENDPOINT === "https://ai.dieidos.io");
  check("the SDK exports no verifier", !("verifyReceipt" in sdk) && !("Receipt" in sdk));
  check("Read & Write, the two tools, and only them", JSON.stringify(Object.values(TOOLS)) === JSON.stringify(Object.keys(DECLARED)));
  check("the scopes asked are read and write alone", BLACKBOARD_SCOPES === "blackboard.read blackboard.write");

  const rl = new AsyncClient("k-test", url, { session: "aurore", author: "site" });
  for (const gone of ["presence", "convergence", "emergence", "trust", "tools"]) check(`no \`${gone}\` on the client`, !(gone in rl));
  try { await rl.call("use_presence", {}); check("call refuses an engine tool before the wire", false); }
  catch (e) { check("call refuses an engine tool before the wire", e instanceof RisenLearningError && e.code === "UNKNOWN_TOOL" && calls.length === 0); }
  // Decide & Deliberate are served by the dieidos plugin, in your AI tool: not in the public API, and
  // refused by their generic name before the wire.
  for (const gone of ["decide", "deliberate", "attachBoard"]) check(`no \`${gone}\` in the public API`, !(gone in rl) && !(gone in TOOLS));
  for (const tool of ["blackboard.decide", "blackboard.deliberate"]) {
    try { await rl.call(tool, { session_id: "aurore" }); check(`call(${tool}) is refused UNKNOWN_TOOL`, false); }
    catch (e) { check(`call(${tool}) is refused UNKNOWN_TOOL, before the wire`, e instanceof RisenLearningError && e.code === "UNKNOWN_TOOL" && calls.length === 0); }
  }
  try { await rl.read("jamais-rattachee"); check("a refusal the door names in its text is raised by that name", false); }
  catch (e) { check("a refusal the door names in its text is raised by that name", e instanceof RisenLearningError && e.code === "SESSION_NOT_ATTACHED"); }

  const lane = rl.lane("ines", "relance");
  const s = await lane.seal(4, 1);
  check("lane.seal: a write of {type: seal}, its answer read back", s.codes.results === "sure" && lastWrite().type === "seal"
    && calls.at(-1)!.name === "blackboard.read" && calls.at(-1)!.args.session_id === "aurore");
  check("the answer comes without type nor reply_to", !("type" in s) && !("reply_to" in s));
  check("write carries content as a JSON string, author and space", typeof writes().at(-1)!.args.content === "string"
    && writes().at(-1)!.args.author === "site" && writes().at(-1)!.args.space === "public");
  check("the key rides as a Bearer", calls.at(-1)!.auth === "Bearer k-test");
  check("a path's request is metered: price, tokens, usage", rl.lastPrice === 2 && rl.tokensRemaining === 499 && rl.lastUsage?.engine_calls === 1);
  const r = await lane.read();
  check("because.source is an ordered list; one string (the sas) reads as a one-element list",
    JSON.stringify(sources(r, "results")) === '["refused_p"]' && r.because?.results?.followed === 2
    && JSON.stringify(sources(r, "means")) === '["nothing_elected"]' && r.because?.goals === null && sources(r, "goals").length === 0);
  check("lane.read: a request {type: read}, TOO_FAST retried", r.codes.results === "sure" && lastWrite().type === "read"
    && writes().length >= 3);
  const w = await lane.whatIf({ drop: [4], add: [{ verb_id: 4, outcome: -1 }], master: "hugo" });
  check("a « what if »: a request {type: read} carrying drop, add, master, priced as such", w.after.results === "to_see" && lastWrite().conduct === undefined
    && lastWrite().master === "hugo" && rl.lastPrice === 5 && rl.lastUsage?.engine_units === 4);
  const t = await lane.transmit();
  check("transmit: the receipt comes raw, to verify apart", t.state === "served" && typeof t.public === "string");
  check("erase", (await lane.erase()) === 1 && lastWrite().type === "erase");
  try { await rl.lane("nobody", "x").transmit(); check("an engine error raises ENGINE", false); }
  catch (e) { check("an engine error raises ENGINE", e instanceof RisenLearningError && e.code === "ENGINE"); }

  await rl.store.seal("mon-store", [[1, 0]], [1, 0], 0.3);
  check("store.seal: {type: store} in the store's session, its rate given, no path", writes().at(-1)!.args.session_id === "mon-store" && lastWrite().type === "store"
    && lastWrite().porrection_rate === 0.3 && !("path" in lastWrite()));
  try { await rl.request({ type: "store", data: [[1]], idea: [1] } as any, "mon-store"); check("a store without its rate is refused", false); }
  catch (e) { check("a store without its rate is refused", e instanceof RisenLearningError && e.code === "OFFER_REFUSED"); }
  const OPAQUE = Buffer.from("AIMR opaque store").toString("base64");
  check("store.recall: {type: recall}, its bytes beside the JSON (one HLAN), never in it",
    (await rl.store.recall("mon-store", OPAQUE)).recalled === "mon-store" && !("aimer" in lastWrite())
    && Buffer.from(readWire(Buffer.from(writes().at(-1)!.args.aimer, "base64"))[0][1]).toString("base64") === OPAQUE);
  check("a store names no context the client has none of", !("context" in lastWrite()));
  check("read is the bare tool: the session's entries", (await rl.read("mon-store")).count === 4);
  const me = new AsyncClient("k-test", url, { session: "aurore", author: "site", context: "personal", heldLanes: standInHeld() });
  await me.store.seal("mon-personal", [[1, 0]], [1, 0], 0.3);
  check("a personal store carries its context, as a path's request", lastWrite().context === "personal" && lastWrite().type === "store");
  await me.store.recall("mon-personal", OPAQUE);
  check("a personal recall presents the bytes, with its context", lastWrite().context === "personal" && typeof writes().at(-1)!.args.aimer === "string");
  const sentBefore = writes().length;
  const refusedHere = async (f: () => Promise<unknown>) => {
    try { await f(); return false; } catch (e) { return e instanceof RisenLearningError && e.code === "CONTRIBUTION_THROUGH_DECIDE"; }
  };
  check("F8: in a personal context, free text is refused here, by the door's name, and never sent",
    await refusedHere(() => me.fact("ci", "failed", { pr: "7" }))
    && await refusedHere(() => me.write({ type: "ask_po", question: "why?" } as any))
    && await refusedHere(() => me.write({ type: "answer", answer: "because" } as any))
    && writes().length === sentBefore);

  try { await lane.seal(99, 1); check("a refusal raises its code", false); }
  catch (e) { check("a refusal raises its code", e instanceof RisenLearningError && e.code === "TOKENS_EXHAUSTED"); }
  try { await new AsyncClient(undefined, url).read(); check("no key: UNAUTHORIZED", false); }
  catch (e) { check("no key: UNAUTHORIZED", e instanceof RisenLearningError && e.code === "UNAUTHORIZED"); }

  check("every call carried a session_id", calls.every((c) => typeof c.args.session_id === "string"));
  check("every argument is one the tool declares", calls.every((c) => Object.keys(c.args).every((k) => DECLARED[c.name]?.includes(k))));

  // The cabinet's door (mcp.dieidos.io) answers a lane request in write's own result: read there, nothing polled.
  const cab = new AsyncClient("k", "http://127.0.0.1:1");
  let polled = 0;
  (cab as any).write = async () => ({ ok: true, answer: { type: "answer", codes: { results: "sure" }, acts: 1, fingerprint: "p" } });
  (cab as any).read = async () => { polled++; return { entries: [] }; };
  const cr = await cab.lane("agent-a", "13").read();
  (cab as any).write = async () => ({ ok: true, answer: { error: "no attested practice" } });
  let named = "";
  try { await cab.lane("a", "13").read(); } catch (e) { named = e instanceof RisenLearningError ? e.code : ""; }
  check("a door that answers in write's result is read there, nothing polled", cr.codes.results === "sure" && polled === 0 && named === "ENGINE");
  const facts: unknown[] = [];
  (cab as any).write = async (req: unknown, session: string) => { facts.push([req, session]); return { ok: true, ack: "ack" }; };
  await cab.fact("ci", "failed", { pr: "412", agent: "agent-code", migration: 61 }, "tableau");
  check("a fact of the code is written on the board, never a seal", JSON.stringify(facts) === JSON.stringify([[{ type: "fact", source: "ci", signal: "failed", pr: "412", agent: "agent-code", migration: 61 }, "tableau"]]));
  (cab as any).write = async () => ({ ok: true, answer: { refused: "LANE_NOT_YOURS" } });
  let refusedCode = "";
  try { await cab.lane("avatar-lea", "13").read(); } catch (e) { refusedCode = e instanceof RisenLearningError ? e.code : ""; }
  const left = await cab.request({ type: "dieidos", op: "journal", token: "a", idea: "13" } as any);
  check("a refused lane is thrown by its name, a Dieidos refusal left to dd", refusedCode === "LANE_NOT_YOURS" && left.refused === "LANE_NOT_YOURS");

  // Waits (as python/test_waits.py): a call refused for speed is waited out and sent again; a refusal keeps its
  // name; a personal client names its own paths. No network: `fetch` is a stand-in, the waits are recorded, not slept.
  const realFetch = globalThis.fetch;
  const standIn = (c: AsyncClient, answers: (number | [number, string] | { text: string; error?: boolean; blob?: string })[]) => {
    const sent: any[] = [], slept: number[] = [], bodies: string[] = [];
    (c as any).wait = async (ms: number) => { slept.push(ms); };
    globalThis.fetch = (async (_u: unknown, init: any) => {
      const m = JSON.parse(init.body);
      if (m.method === "initialize") return new Response(JSON.stringify({ jsonrpc: "2.0", id: m.id, result: {} }), { headers: { "content-type": "application/json", "mcp-session-id": "w" } });
      if (!m.id) return new Response("", { status: 202 });
      sent.push(m.params);
      bodies.push(String(init.body));
      const a = answers.shift()!;
      if (typeof a === "number" || Array.isArray(a)) return new Response("", { status: 429, headers: Array.isArray(a) ? { "Retry-After": a[1] } : {} });
      const blob = a.blob === undefined ? [] : [{ type: "resource", resource: { uri: "aimer:held", mimeType: AIMER_MIME, blob: a.blob } }];
      return new Response(JSON.stringify({ jsonrpc: "2.0", id: m.id, result: { content: [{ type: "text", text: a.text }, ...blob], isError: a.error === true } }), { headers: { "content-type": "application/json" } });
    }) as typeof fetch;
    return { sent, slept, bodies };
  };
  try {
    const w1 = new AsyncClient("k", "http://127.0.0.1:1");
    const r1 = standIn(w1, [[429, "7"], 429, { text: JSON.stringify({ ok: true, ack: { seq: 1 } }) }]);
    const ack = await w1.write({ type: "read" } as any);
    check("HTTP 429: waits what the door says (Retry-After), else 1, 2, 4… s, then sends again",
      ack.ack.seq === 1 && JSON.stringify(r1.slept) === "[7000,2000]" && r1.sent.length === 3);
    const long = new AsyncClient("k", "http://127.0.0.1:1");
    const rl = standIn(long, [[429, "86400"], { text: JSON.stringify({ ok: true, ack: { seq: 1 } }) }]);
    await long.write({ type: "read" } as any);
    check("one wait is never longer than 65 seconds", JSON.stringify(rl.slept) === "[65000]");

    const w2 = new AsyncClient("k", "http://127.0.0.1:1", { maxWaits: 2 });
    const r2 = standIn(w2, [429, 429, 429]);
    let e2: unknown;
    try { await w2.write({ type: "read" } as any); } catch (e) { e2 = e; }
    check("the waits are bounded (maxWaits) and the refusal is named TOO_FAST",
      e2 instanceof RisenLearningError && e2.code === "TOO_FAST" && e2.retryAfter === null && JSON.stringify(r2.slept) === "[1000,2000]");

    const gate = new AsyncClient("k", "http://127.0.0.1:1");
    const rg = standIn(gate, [{ text: JSON.stringify({ code: "TOO_FAST", error: "ten a second" }), error: true }, { text: JSON.stringify({ entries: [], count: 0 }) }]);
    await gate.read();
    check("the gate's TOO_FAST waits for the start of the next second", rg.slept.length === 1 && rg.slept[0] > 20 && rg.slept[0] <= 1020);

    for (const [said, code] of [["ACCESS_REFUSED", "ACCESS_REFUSED"], ["SESSION_NOT_ATTACHED: attach it first", "SESSION_NOT_ATTACHED"], ["something went wrong", "REFUSED"]]) {
      const c = new AsyncClient("k", "http://127.0.0.1:1");
      standIn(c, [{ text: said, error: true }]);
      let got = "";
      try { await c.read(); } catch (e) { got = e instanceof RisenLearningError ? e.code : ""; }
      check(`a refusal keeps its name: « ${said} » → ${code}`, got === code);
    }

    const personal = new AsyncClient("k", "http://127.0.0.1:1", { context: "personal", heldLanes: standInHeld() });
    // held-wire/1: the answer's bytes come back as the result's blob resource, the next request's go as `aimer`, spliced
    const one = toBase64(writeWire([["HLAN", Buffer.from("A")]])), two = toBase64(writeWire([["HLAN", Buffer.from("AB")]]));
    const rp = standIn(personal, [
      { text: JSON.stringify({ ok: true, answer: { codes: { results: "sure" }, acts: 1, fingerprint: "p", tag: "ab" } }), blob: one },
      { text: JSON.stringify({ ok: true, answer: { codes: { results: "sure" }, acts: 2, fingerprint: "p", tag: "cd" } }), blob: two },
      { text: JSON.stringify({ ok: true, answer: { codes: { results: "sure" }, acts: 3, fingerprint: "p", aimer: "QUE=", tag: "ef" } }) },
    ]);
    const honest = personal.lane("honest", "riemann");
    const sealed = await honest.seal(6, 1);
    check("a personal client names its own paths, held: context at the end of each path's request, no byte field", sealed.acts === 1
      && rp.sent[0].arguments.content === JSON.stringify({ type: "seal", token: "honest", idea: "riemann", verb_id: 6, outcome: 1, held: true, context: "personal" })
      && !("aimer" in rp.sent[0].arguments));
    const again = await honest.seal(6, -1);
    const crossed = JSON.parse(rp.sent[1].arguments.content);
    check("held-wire/1: the kept bytes go as the argument `aimer`, one container spliced last in the body; the tag stays in the JSON",
      again.acts === 2 && !("tag" in again) && crossed.tag === "ab" && !("aimer" in crossed)
      && rp.bodies[1].endsWith(`,"aimer":"${one}"}}}`) && rp.sent[1].arguments.aimer === one
      && Object.keys(rp.sent[1].arguments).join() === "session_id,author,content,space,aimer");
    let jsonBytes = "";
    try { await honest.seal(6, 1); } catch (e) { jsonBytes = e instanceof RisenLearningError ? e.code : String(e); }
    check("held-wire/1: the answer's blob was kept; an answer with bytes in its JSON is refused HELD_NOT_AIMER",
      jsonBytes === "HELD_NOT_AIMER" && JSON.parse(rp.sent[2].arguments.content).tag === "cd"
      && Buffer.from(readWire(Buffer.from(rp.sent[2].arguments.aimer, "base64"))[0][1]).toString() === "AB");

    // the Store on the held wire (held-wire/1): its sealed bytes cross as one HLAN, never in the JSON
    {
      const st = new AsyncClient("k", "http://127.0.0.1:1");
      const sealedStore = Buffer.from("AIMR a sealed store");
      const ok = (o: object) => JSON.stringify({ ok: true, ack: { seq: 1 }, answer: o });
      const rs = standIn(st, [
        { text: ok({ sealed: "s" }), blob: toBase64(writeWire([["HLAN", sealedStore]])) },
        { text: ok({ sealed: "s", aimer: sealedStore.toString("base64") }) },
        { text: ok({ sealed: "s" }), blob: toBase64(writeWire([["HLAN", sealedStore], ["HTAG", Buffer.from("ab")]])) },
        { text: ok({ sealed: "s" }), blob: toBase64(writeWire([["HMST", sealedStore]])) },
        { text: ok({ sealed: "s" }), blob: toBase64(writeWire([["HLAN", Buffer.alloc(3_000_016)]])) },
        { text: ok({ sealed: "s" }), blob: toBase64(Buffer.concat([writeWire([["HLAN", sealedStore]]), Buffer.alloc(16)])) },
        { text: ok({ recalled: "s" }) },
        { text: ok({ sealed: "s" }) },
        { text: JSON.stringify({ ok: true, ack: { seq: 9 } }) },
        { text: JSON.stringify({ ok: true, ack: { seq: 10 } }) },
      ]);
      const storeCode = async (f: () => Promise<unknown>) => { try { await f(); return ""; } catch (e) { return e instanceof RisenLearningError ? e.code : String(e); } };
      const sealedOne = await st.store.seal("s", [[1]], [1], 0.3);
      check("Store.seal: the sealed bytes come in the result's blob (one HLAN), handed back as `aimer` in base64",
        sealedOne.aimer === sealedStore.toString("base64") && sealedOne.sealed === "s" && Object.getOwnPropertySymbols(sealedOne).length === 0);
      check("Store.seal: an answer whose JSON still carries `aimer` is HELD_NOT_AIMER", (await storeCode(() => st.store.seal("s", [[1]], [1], 0.3))) === "HELD_NOT_AIMER");
      check("Store.seal: a container of more than one HLAN is HELD_WIRE_TOO_MANY_CHUNKS", (await storeCode(() => st.store.seal("s", [[1]], [1], 0.3))) === "HELD_WIRE_TOO_MANY_CHUNKS");
      check("Store.seal: a container of another chunk than HLAN is HELD_NOT_AIMER", (await storeCode(() => st.store.seal("s", [[1]], [1], 0.3))) === "HELD_NOT_AIMER");
      check("Store.seal: an HLAN over 3 000 000 bytes is HELD_WIRE_TOO_LARGE", (await storeCode(() => st.store.seal("s", [[1]], [1], 0.3))) === "HELD_WIRE_TOO_LARGE");
      check("Store.seal: bytes after the last chunk are HELD_NOT_AIMER (strict form)", (await storeCode(() => st.store.seal("s", [[1]], [1], 0.3))) === "HELD_NOT_AIMER");
      await st.store.recall("s", sealedStore.toString("base64"));
      const recalled = rs.sent.at(-1);
      check("Store.recall: no `aimer` in the JSON; one HLAN by the tool's argument `aimer`, spliced last",
        !("aimer" in JSON.parse(recalled.arguments.content)) && rs.bodies.at(-1)!.endsWith(`,"aimer":"${toBase64(writeWire([["HLAN", sealedStore]]))}"}}}`)
        && readWire(Buffer.from(recalled.arguments.aimer, "base64")).map(([k]) => k).join() === "HLAN");
      const sentStore = rs.sent.length;
      check("Store.recall: bytes that are not standard base64 are HELD_NOT_AIMER, nothing sent",
        (await storeCode(() => st.store.recall("s", "QUlNUg-_"))) === "HELD_NOT_AIMER" && (await storeCode(() => st.store.recall("s", "QUlNUg"))) === "HELD_NOT_AIMER");
      check("Store.recall: bytes that do not start AIMR once decoded are HELD_NOT_AIMER, nothing sent",
        (await storeCode(() => st.store.recall("s", Buffer.from("XIMR store").toString("base64")))) === "HELD_NOT_AIMER");
      check("Store.recall: bytes over an HLAN's 3 000 000 are HELD_WIRE_TOO_LARGE, before decoding, nothing sent",
        (await storeCode(() => st.store.recall("s", Buffer.concat([Buffer.from("AIMR"), Buffer.alloc(3_000_000)]).toString("base64")))) === "HELD_WIRE_TOO_LARGE"
        && rs.sent.length === sentStore);
      check("Store.seal: an answer that says `sealed` without its container is HELD_NOT_AIMER",
        (await storeCode(() => st.store.seal("s", [[1]], [1], 0.3))) === "HELD_NOT_AIMER");
      const beforeNo = rs.sent.length;
      check("Store.seal and recall: an answer not in write's result is NO_ANSWER, the session never read again",
        (await storeCode(() => st.store.seal("s", [[1]], [1], 0.3))) === "NO_ANSWER"
        && (await storeCode(() => st.store.recall("s", sealedStore.toString("base64")))) === "NO_ANSWER"
        && rs.sent.length === beforeNo + 2 && rs.sent.slice(beforeNo).every((p: any) => p.name === "blackboard.write"));
    }

  } finally {
    globalThis.fetch = realFetch;
  }

  server.close();
  for (const [n, k] of checks) console.log(`${k ? "ok  " : "FAIL"}  ${n}`);
  const failed = checks.filter(([, k]) => !k).length;
  console.log(`\n${checks.length - failed}/${checks.length} checks passed`);
  process.exit(failed ? 1 : 0);
}
main().catch((e) => { console.error(e); process.exit(1); });
