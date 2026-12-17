// Under the tests alone: a data scientist Hello World played against the stand-in door of `common_base.ts`, with no
// network and no real secure store. Run by hand, the journeys go through the real door; nothing
// in them turns this on.
//
//     node dist/test/stand_in_run.js hello_dts_iris.js
import "./no-real-keychain.js"; // first: no journey reaches the real secure store
import net from "node:net";
import { join } from "node:path";
import * as base from "./common_base.js";
import * as steps from "./door_steps.js";

const LOOPBACK = new Set(["127.0.0.1", "::1", "localhost"]);
const connect = net.Socket.prototype.connect as (...args: any[]) => net.Socket;
net.Socket.prototype.connect = function (this: net.Socket, ...args: any[]) {
  const opts = args[0];
  const host = typeof opts === "object" && opts ? (opts.host ?? "localhost") : typeof args[1] === "string" ? args[1] : "localhost";
  if (typeof opts === "object" && opts?.path) return connect.apply(this, args);  // a local pipe
  if (!LOOPBACK.has(host)) throw new Error(`the stand-in run reaches no network (asked: ${host})`);
  return connect.apply(this, args);
} as any;

base.install();
const journey = process.argv[2];
if (!journey) {
  console.log("usage: node dist/test/stand_in_run.js hello_dts_iris.js");
  process.exit(2);
}
// The installed data examples have their own door and use the test service's generic lesson.
// Developer examples exercise the installed client with base.install() and the loopback guard.
steps.standIn(base.ASKED);
if (journey === "../hello/iris.js" || journey === "../hello/har.js") {
  const installed: typeof steps = require("../hello/door_steps.js");
  installed.standIn(base.ASKED);
}
require(join(__dirname, journey));
