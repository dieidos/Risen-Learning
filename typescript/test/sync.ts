import "./no-real-keychain.js";
import { strict as assert } from "node:assert";
import { Worker, isMainThread, type WorkerOptions } from "node:worker_threads";
import { AsyncClient, Client, RisenLearningError, SyncClient } from "../src/index.js";
import { Trail } from "../src/client.js";

// Only this test starts the worker with a fake login and a private in-memory transport.
if (!isMainThread) {
  const rows: unknown[] = [];
  (AsyncClient as any).login = async () => {
    const client = {
      session: "test", endpoint: "offline",
      receipts: { keep: async () => "local" },
      logout: async () => true,
      trail: (name: string) => new Trail(client as any, name),
      heldLanes: {
        async ask(trail: Trail, _url: string, _session: string, op: string, data: any) {
          if (trail.name === "slow") await new Promise(resolve => setTimeout(resolve, 2000));
          if (op === "table") return rows;
          if (op === "write") {
            if (data.outcome === -1) throw new RisenLearningError("TOO_FAST", "wait", 7);
            await new Promise(resolve => setTimeout(resolve, 10));
            rows.push({ rank: rows.length, outcome: data.outcome, confidence: null, rectifies: null });
          }
          if (op === "deliberate") return { state: "confronted" };
          if (op === "decide") return { state: "served", receipt: { count: rows.length } };
          if (op === "erase") { rows.length = 0; return { erased: 1 }; }
          return { acts: rows.length, fingerprint: "0".repeat(64) };
        },
      },
    };
    return client;
  };
  require("../src/sync_worker.js");
} else {
  const threads = require("node:worker_threads");
  threads.Worker = class extends Worker {
    constructor(_filename: string, options: WorkerOptions) { super(__filename, options); }
  };
  try {
    assert.throws(() => SyncClient.login({ timeoutMs: -1 }), { code: "INVALID_REQUEST" });
    assert.equal(Client, SyncClient);
    const rl = Client.login({ context: "personal" });
    try {
      const t = rl.trail("demo");
      assert.equal(t.write({ outcome: 1 }).acts, 1);
      const read = t.read();
      assert.equal(read.toRecords()[0].outcome, 1);
      assert.deepEqual(read.toColumns().outcome, [1]);
      assert.match(read.toCsv(), /outcome/);
      assert.equal(t.deliberate({ fingerprint: read.fingerprint }), "confronted");
      assert.throws(() => t.write({ outcome: -1 }), { code: "TOO_FAST", retryAfter: 7 });
      assert.throws(() => t.decide({ receipt: undefined } as any), { code: "INVALID_REQUEST" });
      const result = t.decide();
      assert.equal(result.receipt.count, 1);
      assert.equal(result.kept, "local");
      assert.equal(t.forget(), 1);
      assert.equal(rl.logout(), true);
      assert.throws(() => t.read(), { code: "CLIENT_CLOSED" });
    } finally { rl.close(); }
    const other = SyncClient.login({ timeoutMs: 40 });
    try {
      const t = other.trail("slow");
      assert.throws(() => t.write({ outcome: 1 }), { code: "OUTCOME_UNKNOWN" });
      assert.throws(() => t.read(), { code: "CLIENT_CLOSED" });
    } finally { other.close(); }
    console.log("SyncClient: ordered calls, table, invalid receipt, refusal, close and timeout OK");
  } finally { threads.Worker = Worker; }
}
