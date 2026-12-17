// A stand-in for the post's local entry (NODEHOST-PERSONNEL § 11.3) and for the SDK door that answers in `write`'s own
// result: the two locks, the routes, the named refusals. Loopback only, no network. Shared by `post.ts` and `cli.ts`.
import { mkdtempSync, writeFileSync } from "node:fs";
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";
import { proof } from "../src/post.js";
import { AIMER_MIME, toBase64, write } from "../src/held_wire.js";
import { tmpdir } from "node:os";
import { join } from "node:path";

export const KEY = "k".repeat(64);
export const FIRM = "p-" + "0".repeat(24);
/** A store's sealed bytes: an `.aimer` (`AIMR`), opaque. */
export const SEALED = Buffer.concat([Buffer.from("AIMR"), Buffer.from([0]), Buffer.from("sealed bytes"), Buffer.from([0xff])]).toString("base64");

const read = (req: IncomingMessage) => new Promise<string>((ok) => { let s = ""; req.on("data", (c) => (s += c)); req.on("end", () => ok(s)); });
const send = (res: ServerResponse, status: number, o: unknown, h: Record<string, string> = {}) => {
  res.writeHead(status, { "content-type": "application/json", ...h });
  res.end(o === null ? "" : JSON.stringify(o));
};
const listen = (srv: ReturnType<typeof createServer>) => new Promise<string>((ok) => srv.listen(0, "127.0.0.1", () => ok(`http://127.0.0.1:${(srv.address() as AddressInfo).port}`)));

export const door = { written: [] as any[], wires: [] as (string | undefined)[], firmBoard: false };
export async function serveDoor(): Promise<{ url: string; close: () => void }> {
  const srv = createServer(async (req, res) => {
    const m = JSON.parse((await read(req)) || "{}");
    if (m.method === "initialize") return send(res, 200, { jsonrpc: "2.0", id: m.id, result: {} }, { "mcp-session-id": "s" });
    if (m.id === undefined) return send(res, 202, null);
    // held-wire/1: a store's sealed bytes come back as the result's blob, one HLAN
    const result = (body: unknown, blob?: string) => send(res, 200, { jsonrpc: "2.0", id: m.id, result: { content: [{ type: "text", text: JSON.stringify(body) },
      ...(blob === undefined ? [] : [{ type: "resource", resource: { uri: "aimer:held", mimeType: AIMER_MIME, blob } }])] } });
    const args = m.params.arguments;
    if (m.params.name === "blackboard.read") return result({ entries: [], count: 0 });
    const r = JSON.parse(args.content);
    door.written.push(r);
    door.wires.push(args.aimer);
    if (door.firmBoard && !["read", "transmit", "confront"].includes(r.type)) return result({ ok: false, answer: { refused: "CONTRIBUTION_THROUGH_DECIDE" } });
    const answer = r.type === "store" ? { sealed: args.session_id }
      : r.type === "recall" ? { recalled: args.session_id }
      : r.type === "transmit" ? { state: "served", receipt: { version: 4, lane: r.idea }, public: "ab".repeat(32) } : { ok: true };
    return result({ ok: true, ack: { seq: door.written.length }, answer },
      r.type === "store" ? toBase64(write([["HLAN", Buffer.from(SEALED, "base64")]])) : undefined);
  });
  const url = await listen(srv);
  return { url, close: () => { srv.closeAllConnections(); srv.close(); } };
}

const STATUS: Record<string, number> = { ENTRY_KEY_MISSING: 401, ENTRY_KEY_WRONG: 401, TOKEN_MISSING: 401, TOKEN_REFUSED: 401, TOKEN_WRONG_FIRM: 403,
  POST_UNCLAIMED: 409, STORE_FULL: 507, STORE_UNKNOWN: 404, RECEIPT_EXISTS: 409, RECEIPT_UNKNOWN: 404, LEXICON_ABSENT: 404, TOKEN_ABSENT: 404,
  TOKEN_MISMATCH: 400, ROUTE_UNKNOWN: 404 };
class Refuse { constructor(readonly code: string) {} }

/** `heldKey`: the key the post holds and proves with; `proveAs`: an answer to `prove` forced (`404`, `307`, `429`,
 *  `wrong`, `short`, `upper`, `long`, `v1`, `array`), to see the SDK refuse it. */
export const post = { items: new Map<string, any>(), seen: [] as { route: string; headers: Record<string, any>; body: any }[],
  firm: FIRM as string | null, refuse: null as string | null, token: "person-token", heldKey: KEY, proveAs: null as string | null };

function prove(res: ServerResponse, b: any) {
  const how = post.proveAs;
  if (how === "404" || how === "429") return send(res, Number(how), { error: "NO" });
  if (how === "307") return send(res, 307, null, { location: "http://127.0.0.1:9/sdk/v1/prove" });
  const right = proof(post.heldKey, String(b.nonce ?? ""));
  const given = how === "wrong" ? proof("x".repeat(64), String(b.nonce ?? "")) : how === "short" ? right.slice(0, 63) : how === "upper" ? right.toUpperCase() : right;
  if (how === "array") return send(res, 200, [{ post: "dieidos", entry_version: 2, proof: right }]);
  return send(res, 200, { post: "dieidos", entry_version: how === "v1" ? 1 : 2, proof: given, ...(how === "long" ? { pad: "p".repeat(1100) } : {}) });
}

function route(name: string, b: any): any {
  const it = post.items;
  switch (name) {
    case "health": return { post: "dieidos", entry_version: 2, firm: post.firm, routes: [], limits: {} };
    case "store/put": { const replaced = it.has(`store:${b.name}`); it.set(`store:${b.name}`, b.sealed);
      return { name: b.name, size: Buffer.from(b.sealed, "base64").length, digest: "d", replaced }; }
    case "store/get": if (!it.has(`store:${b.name}`)) throw new Refuse("STORE_UNKNOWN");
      return { name: b.name, sealed: it.get(`store:${b.name}`), size: 1, digest: "d", stored_at: "t" };
    case "store/list": return { stores: [...it.keys()].filter((k) => k.startsWith("store:")).map((k) => ({ name: k.slice(6), size: 1, stored_at: "t" })) };
    case "store/delete": return { name: b.name, deleted: it.delete(`store:${b.name}`) };
    case "lexicon/put": it.set("lexicon", b.lexicon); return { size: 1, digest: "d" };
    case "lexicon/get": if (!it.has("lexicon")) throw new Refuse("LEXICON_ABSENT"); return { lexicon: it.get("lexicon"), stored_at: "t" };
    case "token/put": if (b.access_token !== post.token) throw new Refuse("TOKEN_MISMATCH");
      it.set("token", { access_token: b.access_token, refresh_token: b.refresh_token ?? null, expires_at: 4102444800, sub: "a" });
      return { kept: true, expires_at: 4102444800 };
    case "token/get": if (!it.has("token")) throw new Refuse("TOKEN_ABSENT"); return { ...it.get("token"), stored_at: "t" };
    case "token/delete": return { deleted: it.delete("token") };
    case "receipts/put": if (it.has(`receipt:${b.id}`)) throw new Refuse("RECEIPT_EXISTS"); it.set(`receipt:${b.id}`, b.receipt);
      return { id: b.id, size: 1, digest: "d" };
    case "receipts/get": if (!it.has(`receipt:${b.id}`)) throw new Refuse("RECEIPT_UNKNOWN"); return { id: b.id, receipt: it.get(`receipt:${b.id}`), stored_at: "t" };
    case "receipts/list": return { receipts: [...it.keys()].filter((k) => k.startsWith("receipt:")).map((k) => ({ id: k.slice(8), size: 1, stored_at: "t" })) };
  }
  throw new Refuse("ROUTE_UNKNOWN");
}

export async function servePost(): Promise<{ url: string; close: () => void }> {
  const srv = createServer(async (req, res) => {
    const name = (req.url ?? "").replace(/^\/sdk\/v1\//, "");
    const raw = await read(req);
    const b = raw ? JSON.parse(raw) : {};
    post.seen.push({ route: name, headers: req.headers, body: b });
    if (name === "prove") return prove(res, b);
    try {
      const key = req.headers["x-dieidos-entry-key"];
      if (key === undefined) throw new Refuse("ENTRY_KEY_MISSING");
      if (key !== KEY) throw new Refuse("ENTRY_KEY_WRONG");
      if (post.refuse) throw new Refuse(post.refuse);
      if (!["health", "token/get", "token/delete"].includes(name)) {
        if (!post.firm) throw new Refuse("POST_UNCLAIMED");
        const bearer = String(req.headers.authorization ?? "").replace(/^Bearer /, "");
        if (!bearer) throw new Refuse("TOKEN_MISSING");
        if (bearer !== post.token) throw new Refuse("TOKEN_REFUSED");
      }
      return send(res, 200, route(name, b));
    } catch (e) {
      if (!(e instanceof Refuse)) throw e;
      return send(res, STATUS[e.code] ?? 400, { error: e.code, message: e.code.toLowerCase() });
    }
  });
  const url = await listen(srv);
  return { url, close: () => { srv.closeAllConnections(); srv.close(); } };
}

/** A shared configuration in a folder of its own; `key: null` writes no key file. */
export function desktop(entry: Record<string, unknown>, key: string | null = KEY, extra: Record<string, unknown> = {}): string {
  const dir = mkdtempSync(join(tmpdir(), "rl-post-"));
  const keyFile = join(dir, "sdk-entry.key");
  if (key !== null) writeFileSync(keyFile, key + "\n");
  const file = join(dir, "desktop.json");
  writeFileSync(file, JSON.stringify({ version: 2, post: "dieidos", sdk_door: "https://ai.dieidos.io", ...extra,
    entry: { ...entry, ...("url" in entry ? { key_file: keyFile } : {}) } }));
  return file;
}
