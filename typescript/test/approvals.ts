// A yes is read again at the team's door: what a person withdrew stops the agent, and an outage never lets a call run
//. Two clocks stand in for the computer's.
import "./no-real-keychain.js";
import { mkdtempSync, readdirSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Approvals, clocks } from "../src/approvals.js";
import { Client } from "../src/client.js";
import { Board, ChoiceRefused, Held, useChoice, useIdea } from "../src/index.js";

let failures = 0;
function check(name: string, ok: boolean): void {
  console.log(`${ok ? "ok  " : "FAIL"} ${name}`);
  if (!ok) failures++;
}
const time = { steady: 1_000_000, wall: 5_000_000 };
clocks.steady = () => time.steady;
clocks.wall = () => time.wall;
const pass = (ms: number) => { time.steady += ms; time.wall += ms; };

/** The team's door: "yes", "no", "none", "down" or "silent" (the service answers that it could not read). */
function doorOf(says: string) {
  const door = { says, asked: 0, request: async (_req: any) => {
    door.asked++;
    const now = door.says;
    await new Promise((ok) => setTimeout(ok, 5));
    if (now === "down") throw new TypeError("a text of the network");
    if (now === "silent") return { refused: "ENGINE_SILENT", why: "a text of the service" };
    return { ideas: now === "none" ? {} : { 5: { open: now === "yes" } } };
  } };
  return door;
}
const pay = useChoice(useIdea(function pay(n: number) { return `paid ${n}`; }));
const folder = () => mkdtempSync(join(tmpdir(), "rl-approvals-"));
const boardOf = (door: ReturnType<typeof doorOf>, root = folder()) => new Board("t", { root, who: "agent-a", door, observe: false });
function outcome(board: Board): string {
  try { return board.run(() => pay(1)); } catch (e) {
    if (!(e instanceof Held)) throw e;
    return e.message.split(": ").pop()!;
  }
}

async function main(): Promise<void> {
  let door = doorOf("yes"), board = boardOf(door);
  await board.admit(pay);
  const at = door.asked;
  pass(14_900);
  const first = outcome(board);
  pass(14_900);
  check("a yes serves thirty seconds, and a call never prolongs it", first === "paid 1" && outcome(board) === "paid 1" && door.asked === at);
  pass(300);
  check("past them, held until the door is read again", outcome(board) === "read more than 30 seconds ago (await board.admit(fn))");
  door.says = "no";
  await board.admit(pay);
  check("a withdrawn yes stops the call", outcome(board) === "not open under Idea 5");
  const slow = doorOf("yes"), answers = slow.request;
  slow.request = async (req: any) => { pass(20_000); return answers(req); };
  const slowly = boardOf(slow);
  await slowly.admit(pay);
  const soon = outcome(slowly);
  pass(11_000);
  check("the thirty seconds start when the door is asked", soon === "paid 1" && outcome(slowly).startsWith("read more than 30"));
  for (const says of ["no", "none", "down", "silent"]) {
    door.says = says;
    await board.admit(pay);
    const held = outcome(board);
    door.says = "yes";
    await board.admit(pay);
    check(`« ${says} » is never kept`, held !== "paid 1" && outcome(board) === "paid 1");
  }
  door.says = "down";
  await board.admit(pay);
  check("an earlier yes never serves in place of an answer, and the door's text is not said",
    outcome(board) === "the approval service did not answer (TypeError)");
  door.says = "silent";
  await board.admit(pay);
  check("a service that could not read is said as such", outcome(board) === "the approval service did not answer (ENGINE_SILENT)");

  for (const [what, steady, wall] of [["asleep", 0, 7_200_000], ["a clock set back", 31_000, 0], ["set back alone", 0, -60_000]] as const) {
    door.says = "yes";
    await board.admit(pay);
    time.steady += steady;
    time.wall += wall;
    check(`the computer's sleep does not hide the time: ${what}`, outcome(board) !== "paid 1");
  }

  await board.admit(pay);
  const before = outcome(board);
  await new Client(undefined, "http://127.0.0.1:9", { post: null }).logout();
  check("a sign-out ends every yes", before === "paid 1" && outcome(board) !== "paid 1");

  door = doorOf("yes");
  const approvals = new Approvals(door.request);
  await approvals.reason("p", "one code");
  check("another code of the function ends the yes", approvals.open("p", "one code") && !approvals.open("p", "another"));
  door.says = "down", door.asked = 0;
  pass(31_000);
  const got = await Promise.all([1, 2, 3, 4].map(() => approvals.reason("p", "one code")));
  check("the calls that wait share one reading, held when it fails", door.asked === 1 && got.every((said) => said !== undefined));

  const ask = useIdea(function ask(_n: number) { useChoice("keep it?"); return "done"; });
  const root = folder();
  const lone = new Board("t", { root, who: "agent-a", observe: false });
  lone.run(() => ask(1));
  lone.saveOutbox();
  door = doorOf("yes"), board = boardOf(door, root);
  await board.admit();
  const hand = () => { try { return board.run(() => ask(1)); } catch (e) { return e instanceof ChoiceRefused ? "refused" : `${e}`; } };
  const raised = () => board.found().some((c) => c.nature === "raised_hand");
  check("a raised hand: a yes goes on alone", hand() === "done" && !raised());
  const calls: boolean[] = [];
  for (let i = 0; i < 3; i++) {
    pass(31_000);
    calls.push(hand() === "done" && !raised());
    await new Promise((ok) => setTimeout(ok, 30));
  }
  check("calls more than thirty seconds apart never open a decided question again", calls.every(Boolean));
  await new Client(undefined, "http://127.0.0.1:9", { post: null }).logout();
  check("a logout ends it at once: the question opens again", hand() === "done" && raised());
  await new Promise((ok) => setTimeout(ok, 30));
  door.says = "no";
  pass(31_000);
  const behind = hand();
  await new Promise((ok) => setTimeout(ok, 30));
  check("past thirty seconds it is read again behind the call", behind === "done" && hand() === "refused");
  door.says = "down";
  pass(31_000);
  await board.admit();
  check("an outage does not undo a no", hand() === "refused");
  door.says = "silent";
  await board.admit();
  check("nor does a service that could not read", hand() === "refused");
  door.says = "yes";
  await board.admit();
  door.says = "down";
  await board.admit();
  check("an outage turns a yes into Silence, which refuses nothing", hand() === "done");

  for (const [what, steady, wall] of [["thirty seconds", 31_000, 31_000], ["the computer's sleep", 0, 7_200_000]] as const) {
    const mute = doorOf("yes"), answers = mute.request, team = boardOf(mute, root);
    const asks = () => { team.run(() => ask(1)); return team.found().some((c) => c.nature === "raised_hand"); };
    await team.admit();
    mute.request = () => new Promise<never>(() => { /* it never answers */ });
    pass(31_000);
    const meanwhile = asks();
    time.steady += steady;
    time.wall += wall;
    check(`a door that never answers: the yes ends with ${what}`, !meanwhile && asks());
    mute.request = answers;
  }

  const kept = join(root, ".risen-learning");
  check("no yes is written on the disk", readdirSync(kept).every((f) => !/open|yes/.test(readFileSync(join(kept, f), "utf8"))));
  console.log(failures ? `${failures} FAILED` : "all passed");
  process.exitCode = failures ? 1 : 0;
}

void main();
