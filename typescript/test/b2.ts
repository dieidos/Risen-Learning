// the SDK's side: the held function (`useChoice(fn)`) read at the team's door, and the outbox for the plugin. The door is a
// stand-in that answers in the agreed form.
import "./no-real-keychain.js"; // first: no suite reaches the real secure store
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Board, Held, useChoice, useIdea } from "../src/ideas.js";

const checks: [string, boolean][] = [];
const check = (n: string, ok: unknown) => checks.push([n, Boolean(ok)]);

function pay(amount: number): string { return `paid ${amount}`; }
function checkout(amount: number): string { return pPay(amount); }
const pPay = useChoice(useIdea(pay)), pCheckout = useChoice(useIdea(checkout)), pPlainPay = useIdea(pay);

class Door {
  open = new Map<string, Record<string, { open: boolean }>>();
  asked: any[] = [];
  fail = false;
  everyone = false;
  async request(req: any): Promise<any> {
    this.asked.push(req);
    if (this.fail) throw new Error("ENGINE_SILENT");
    if (this.everyone) return { ideas: { "6": { open: true } } };
    return { ideas: this.open.get(req.point) ?? {} };
  }
}

function held(run: () => unknown): string {
  try { run(); } catch (e) { return e instanceof Held ? e.message : `not Held: ${e}`; }
  return "";
}

async function main() {
  const repo = mkdtempSync(join(tmpdir(), "rl-b2-"));
  const door = new Door();
  try {
    let said = "";
    try { new Board("t", { root: repo, hold: "caller" } as any); } catch (e) { said = String(e); }
    check("hold is refused by name: a held function is useChoice(fn)", said.includes("useChoice(fn)"));
    check("held by default: no Map open", held(() => pPay(1)) === "held: pay does not run: no Map is open (useMap())");
    const alone = new Board("t", { root: repo, who: "agent-a" });
    await alone.admit(pPay);
    check("held by default: no door", alone.run(() => held(() => pPay(1))).endsWith("no approval service (door)"));

    const nobody = new Board("t", { root: repo, door });
    check("without who, the message names nobody",
      nobody.run(() => held(() => pPay(1))) === "held: pay does not run: no caller (who) to read the door for");

    // an agent calls pay for the first time: held, and its « first caller » Choice opens
    const b1 = new Board("t", { root: repo, who: "agent-a", door });
    await b1.admit(pPay);
    const firstHeld = b1.run(() => held(() => pPay(10)));
    check("a first caller is held until the team lets it in", firstHeld === "held: pay does not run for agent-a: nobody has let this caller in yet");
    const caller = b1.found().filter((c) => c.nature === "first_caller");
    check("the held call opens its « first caller » Choice", caller.length === 1);
    check("the door is asked the Choice's own point", JSON.stringify(door.asked) === JSON.stringify([{ type: "read", point: caller[0].point }]));
    check("a held call leaves a cancelled passage, nothing else", JSON.stringify(b1.passages().map((p) => p.state)) === '["cancelled"]');
    const box = b1.outbox();
    check("the outbox: the plugin's form, without a name", box.length === 1
      && box[0].content === `a first caller of an Idea of the code (point ${caller[0].point})`
      && JSON.stringify(Object.keys(box[0].choice)) === '["id","nature","point","trial","trial_end"]'
      && (box[0].choice.trial as number) > 1_700_000_000_000);

    // a person, not the author, says yes on the Wall: the point opens
    door.open.set(caller[0].point, { "6": { open: true } });
    const b2 = new Board("t", { root: repo, who: "agent-a", door });
    check("a function not read ahead is held", b2.run(() => held(() => pPay(1))).endsWith("not read ahead (await board.admit(fn))"));
    await b2.admit(pPay);
    check("once let in, the call runs", b2.run(() => pPay(10)) === "paid 10");

    // held by default
    door.open.set(caller[0].point, { "6": { open: true }, "13": { open: false } });
    const b3 = new Board("t", { root: repo, who: "agent-a", door });
    await b3.admit(pPay);
    check("held by default: an Idea not open", b3.run(() => held(() => pPay(1))).endsWith("not open under Idea 13"));
    door.fail = true;
    const b4 = new Board("t", { root: repo, who: "agent-a", door });
    await b4.admit(pPay);
    check("held by default: a silent door", b4.run(() => held(() => pPay(1))).includes("the approval service did not answer"));
    const b5 = new Board("t", { root: repo, door });
    check("held by default: no caller", b5.run(() => held(() => pPay(1))).endsWith("no caller (who) to read the door for"));

    // only a call from the outside asks
    door.fail = false; door.everyone = true;
    const b6 = new Board("t", { root: repo, who: "agent-b", door });
    const before = door.asked.length;
    await b6.admit(pCheckout);
    check("an inner call runs under the outer call's admission", b6.run(() => pCheckout(5)) === "paid 5");
    check("only a call from the outside asks the door", door.asked.length === before + 1
      && b6.passages().filter((p) => p.idea === b6.idea(pPay.key)).length === 1);

    // saveOutbox: the files the AI tool reads; ranks kept and increasing
    const b7 = new Board("t", { root: repo, who: "dev-1", revision: "r1" });
    b7.run(() => b7.trial("checkout", () => pPlainPay(1)));
    const path = b7.saveOutbox();
    const ranks1 = JSON.parse(readFileSync(join(repo, ".risen-learning", "trials.json"), "utf8"));
    check("the trial's label never leaves", !readFileSync(path, "utf8").includes("checkout") && "checkout" in ranks1);
    check("a trial keeps its rank from one outbox to the next", b7.outbox().every((e) => e.choice.trial === ranks1.checkout));
    const b8 = new Board("t", { root: repo, who: "dev-1" });
    b8.run(() => b8.trial("next", () => pPlainPay(2)));
    const named = b8.outbox({ names: true });
    check("names: true puts this screen's names in the words", named.some((e) => e.content.includes("pay")));
    check("a new trial's rank is greater than every rank before it",
      named.some((e) => (e.choice.trial as number) > ranks1.checkout));
  } finally {
    rmSync(repo, { recursive: true, force: true });
  }
  for (const [n, ok] of checks) console.log(`${ok ? "ok  " : "FAIL"}  ${n}`);
  const passed = checks.filter(([, ok]) => ok).length;
  console.log(`\n${passed}/${checks.length} checks passed`);
  process.exit(passed === checks.length ? 0 : 1);
}

main();
