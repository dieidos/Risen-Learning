// What you write for each step of the developer Hello Worlds, printed before what it gives (keyed by the step's title).

export const SHOP: Record<string, string> = {
  "useIdea: a wrapped function": `const total = useIdea(function total(lines) { … });
total([[3, 1.5]]);                   // 4.5, as before`,
  "pay = useChoice(pay): closed": `const pay = useChoice(payFn);
pay("ada", 10);                      // Held: nobody approved a caller yet`,
  "useMap(): the call graph": `const map = useMap();                // kept in .risen-learning/, at the git root`,
  "map.simulate(): the three rules": `console.log(String(map.simulate()));`,
  "map.anticipate({ without })": `console.log(String(map.anticipate({ without: total })));`,
  "Duplicates are caught.": `const lineSum = useIdea(lineSumFn);   // an agent's copy of total()
map.simulate().code;                 // 1; once the agent keeps total() alone, 0`,
  "Contradictions are flagged.": `const orders = useIdea(ordersFn);    // the access check
// the agent's change: exportFor() reads rows() itself, not orders(user)
map.simulate().contradiction;        // bypassed check, code 1`,
  "Silos are flagged.": `const replayed = map.simulate();     // silo: to look at, code 0
await replayed.prove(client);        // proven by the engine: code 1`,
  "A sensitive function stays closed": `const board = new Board("pay-team", { root: ".", who: "agent-a" });
await board.admit(pay);              // Held: a decision waits`,
  "Only the entry call is gated": `function refund(user, amount) { return pay(user, -amount); }  // runs, and is new
map.simulate().code;                 // 2, until a person runs \`risen-learning map --save\``,
  "the committed graph: once saved": `$ risen-learning map --save          # then commit .risen-learning/
useChoice();                         // from now on, only what is new`,
};

export const ACCOUNTS: Record<string, string> = {
  "useIdea: a wrapped function": `const validEmail = useIdea(function validEmail(s) { … });
validEmail("ada@x.io");              // true, as before`,
  "Not sure? It asks, you decide.": `if (account.inactiveDays === undefined)
  useChoice("no activity date: close the account or keep it?");`,
  "useMap(): the call graph": `const map = useMap();                // kept in .risen-learning/, at the git root`,
  "map.simulate(): the three rules": `console.log(String(map.simulate()));`,
  "map.anticipate({ without })": `console.log(String(map.anticipate({ without: toClose })));`,
  "Duplicates are caught.": `const emailOk = useIdea(emailOkFn);  // an agent's copy of validEmail()
map.simulate().code;                 // 1; once the agent keeps one, 0`,
  "Contradictions are flagged.": `const find = useIdea(findFn);        // the access check
// the agent's change: contact() reads users() itself, not find(who, name)
map.simulate().contradiction;        // bypassed check, code 1`,
  "Silos are flagged.": `// nothing calls migrateV1() any more (index.scip: who calls whom)
const replayed = map.simulate();     // silo: to look at, code 0
await replayed.prove(client);        // proven by the engine: code 1`,
  "Nothing else to read": `const deleteAccount = useChoice(deleteAccountFn);
$ risen-learning map simulate        # 1: back to the agent; 2: a person reads the new calls
$ risen-learning map --save          # the person's yes`,
  "the readings: useMap({ focus })": `useMap({ focus: emailOk });          // the graph around one function
useMap({ level: "function" });       // or by module`,
};

export const WORLD: Record<string, string> = {
  "useIdea: a wrapped function": `const price = useIdea(function price(qty, unit) { … });
price(2, 3);                         // 6, as before`,
  "send = useChoice(send): closed": `const send = useChoice(sendFn);
send(6);                             // Held: nobody approved a caller yet`,
  "useMap(): the call graph": `const map = useMap();                // kept in .risen-learning/, at the git root`,
  "map.simulate(): the three rules": `console.log(String(map.simulate()));`,
  "map.anticipate({ without })": `console.log(String(map.anticipate({ without: price })));`,
  "Duplicates are caught.": `const times = useIdea(timesFn);      // an agent's copy of price()
map.simulate().code;                 // 1; once the agent keeps price() alone, 0`,
  "Contradictions are flagged.": `const mine = useIdea(mineFn);        // the access check
// the agent's change: read() goes to store() itself, not mine(user)
map.simulate().contradiction;        // bypassed check, code 1`,
  "Silos are flagged.": `const replayed = map.simulate();     // silo: to look at, code 0
await replayed.prove(client);        // proven by the engine: code 1`,
  "A sensitive function stays closed": `const board = new Board("send-team", { root: ".", who: "agent-a" });
await board.admit(send);             // Held: a decision waits`,
  "the committed graph: once saved": `$ risen-learning map --save          # then commit .risen-learning/
useChoice();                         // from now on, only what is new`,
};
