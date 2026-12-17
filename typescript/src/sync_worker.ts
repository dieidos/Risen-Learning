import { workerData, type MessagePort } from "node:worker_threads";
import { writeSync } from "node:fs";
import { Client, RisenLearningError } from "./client.js";
import { LoginError } from "./oauth.js";

const { port, signal }: { port: MessagePort; signal: Int32Array } = workerData;
let client: Client;

async function execute(op: string, name: string, arg: any) {
  if (op === "login") {
    const { endpoint, ...options } = arg;
    // The caller is blocked, so the usual asynchronous console cannot display the device code.
    client = await Client.login(endpoint, { ...options, say: line => { writeSync(2, line + "\n"); } });
    return { session: client.session, endpoint: client.endpoint };
  }
  if (op === "logout") return client.logout();
  const trail = client.trail(name);
  switch (op) {
    case "write": return trail.write(arg);
    case "read": return trail.read(arg);
    case "deliberate": return trail.deliberate(arg);
    case "decide": return trail.decide(arg);
    case "forget": return trail.forget();
    default: throw new RisenLearningError("INVALID_REQUEST", "unknown synchronous operation");
  }
}

port.on("message", async ({ op, name, arg }) => {
  try {
    const value = await execute(op, name, arg);
    port.postMessage({ value, records: value?.toRecords?.(), kept: value?.kept });
  } catch (error) {
    const known = error instanceof RisenLearningError || error instanceof LoginError;
    const code = known ? error.code : "OUTCOME_UNKNOWN";
    const message = known ? error.message.replace(code + ": ", "").replace("AsyncClient.login() again", "Client.login() again") : "worker failed. Check the trail before retrying";
    port.postMessage({ error: { code, message, login: error instanceof LoginError,
      retryAfter: error instanceof RisenLearningError ? error.retryAfter : null } });
  } finally {
    Atomics.store(signal, 0, 1);
    Atomics.notify(signal, 0);
  }
});
