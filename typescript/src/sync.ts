import { MessageChannel, Worker, receiveMessageOnPort } from "node:worker_threads";
import { performance } from "node:perf_hooks";
import { RisenLearningError, type LoginOptions, type Trail, type Reading, type WhatIf, type Transmission, type Advice, type Ask } from "./client.js";
import { TABLE_COLUMNS, TABLE_SCHEMA, type TrailReading } from "./browser-parts.js";
import { Traces, type TraceValue } from "./traces.js";
import { LoginError } from "./oauth.js";

export type SyncLoginOptions = Pick<LoginOptions, "context" | "session" | "author" | "answerForMs" | "maxWaits"> & {
  endpoint?: string;
  /** Deadline for each call after login. A timeout ends this client without retrying the call. */
  timeoutMs?: number;
};

type Operation = "login" | "logout" | "write" | "read" | "deliberate" | "decide" | "forget";

/** A private worker owns the session. A blocked caller cannot service callbacks or timers. */
class Channel {
  readonly #signal = new Int32Array(new SharedArrayBuffer(4));
  readonly #port;
  readonly #worker;
  #closed = false;
  constructor(private readonly timeoutMs: number) {
    const { port1, port2 } = new MessageChannel();
    this.#port = port1;
    this.#worker = new Worker(require.resolve("./sync_worker.js"), {
      workerData: { port: port2, signal: this.#signal }, transferList: [port2], execArgv: [],
    });
    this.#worker.on("error", () => this.close());
    this.#worker.unref();
    port1.unref();
  }

  close(): void {
    if (this.#closed) return;
    this.#closed = true;
    this.#port.close();
    void this.#worker.terminate();
  }

  call(op: Operation, name?: string, arg?: unknown) {
    if (this.#closed) throw new RisenLearningError("CLIENT_CLOSED", "this synchronous client is closed");
    const deadline = performance.now() + (op === "login" ? 600_000 : this.timeoutMs);
    Atomics.store(this.#signal, 0, 0);
    this.#port.postMessage({ op, name, arg });
    // The worker posts first, then signals. No event-loop callbacks are needed on this thread.
    const wait = Atomics.wait(this.#signal, 0, 0, Math.max(0, deadline - performance.now()));
    const reply = wait === "timed-out" ? undefined : receiveMessageOnPort(this.#port)?.message;
    if (!reply) {
      this.close();
      throw new RisenLearningError("OUTCOME_UNKNOWN", "no worker response. Check the trail before retrying");
    }
    if (reply.error) {
      const { login, code, message, retryAfter } = reply.error;
      if (login) throw new LoginError(code, message);
      throw new RisenLearningError(code, message, retryAfter);
    }
    if (reply.kept !== undefined) Object.defineProperty(reply.value, "kept", { value: reply.kept });
    return reply;
  }
}

/** Blocking API for Node scripts. Use AsyncClient on servers and in interactive applications. */
export class SyncClient {
  readonly #channel: Channel;
  private constructor(channel: Channel, readonly session: string, readonly endpoint: string) {
    this.#channel = channel;
  }

  static login(options: SyncLoginOptions = {}): SyncClient {
    const { timeoutMs = 120_000, ...login } = options;
    if (!Number.isSafeInteger(timeoutMs) || timeoutMs < 1 ||
        Object.keys(login).some(k => !["context", "session", "author", "answerForMs", "maxWaits", "endpoint"].includes(k))) {
      throw new RisenLearningError("INVALID_REQUEST", "invalid synchronous login option or timeout");
    }
    const channel = new Channel(timeoutMs);
    try {
      const { session, endpoint } = channel.call("login", undefined, login).value;
      return new SyncClient(channel, session, endpoint);
    } catch (error) {
      channel.close();
      throw error;
    }
  }

  trail(name: string): SyncTrail {
    if (typeof name !== "string" || !name) throw new RisenLearningError("INVALID_REQUEST", "a trail needs a name");
    return new SyncTrail(this.#channel, name);
  }

  /** Close the worker and keep the sign-in for the next process. */
  close(): void { this.#channel.close(); }

  /** Forget the sign-in and close this worker. */
  logout(): boolean {
    try { return this.#channel.call("logout").value; }
    finally { this.close(); }
  }
}

class SyncTrail {
  readonly #channel: Channel;
  constructor(channel: Channel, readonly name: string) { this.#channel = channel; }
  write(o: Parameters<Trail["write"]>[0]): Reading { return this.#channel.call("write", this.name, o).value; }

  read(): TrailReading;
  read(o: { hypothesis?: number[]; omissions?: number[] }): WhatIf;
  read(o?: { hypothesis?: number[]; omissions?: number[] }): TrailReading | WhatIf {
    const { value, records } = this.#channel.call("read", this.name, o);
    if (records) {
      const table = new Traces(TABLE_COLUMNS, records.map((r: Record<string, TraceValue>) => TABLE_COLUMNS.map(c => r[c])), TABLE_SCHEMA);
      Object.defineProperties(value, {
        toRecords: { value: () => table.toRecords() },
        toColumns: { value: () => table.toColumns() },
        toCsv: { value: () => table.toCsv() },
      });
    }
    return value;
  }

  deliberate(o: { fingerprint: string; acts?: number }): string;
  deliberate(o: { acts: Ask[] }): Advice;
  deliberate(o: { fingerprint?: string; acts?: number | Ask[] }): string | Advice {
    return this.#channel.call("deliberate", this.name, o).value;
  }
  decide(): Transmission & { receipt: Record<string, unknown> };
  decide(o: { moment: Ask }): Advice;
  decide(o: { erratum: [number, -1 | 0 | 1] }): Reading;
  decide(o: { receipt: Record<string, unknown> }): Record<string, unknown>;
  decide(o?: Parameters<Trail["decide"]>[0]) {
    if (o !== undefined && (!o || [o.receipt, o.moment, o.erratum].filter(x => x !== undefined).length !== 1)) {
      throw new RisenLearningError("INVALID_REQUEST", "choose a receipt, moment or erratum, or call decide() without arguments");
    }
    const value = this.#channel.call("decide", this.name, o).value;
    if (o === undefined && (!value?.receipt || typeof value.receipt !== "object" || Array.isArray(value.receipt))) {
      throw new RisenLearningError("OUTCOME_UNKNOWN", "missing receipt. Check the trail before retrying");
    }
    return value;
  }
  forget(): number { return this.#channel.call("forget", this.name).value; }
}
export type { SyncTrail };
