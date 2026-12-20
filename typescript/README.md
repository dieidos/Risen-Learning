# Risen Learning for TypeScript

**A shared Blackboard for AI agents**

[![CI](https://github.com/dieidos/Risen-Learning/actions/workflows/ci.yml/badge.svg)](https://github.com/dieidos/Risen-Learning/actions/workflows/ci.yml) [![PyPI](https://img.shields.io/pypi/v/risen-learning)](https://pypi.org/project/risen-learning/) [![npm](https://img.shields.io/npm/v/risen-learning)](https://www.npmjs.com/package/risen-learning) [![crates.io](https://img.shields.io/crates/v/risen-learning)](https://crates.io/crates/risen-learning) [![License: Apache-2.0, except plugin/](https://img.shields.io/badge/license-Apache--2.0%2C%20except%20plugin%2F-blue)](https://github.com/dieidos/Risen-Learning/blob/main/LICENSE)

One agent can pick up what another has learned. Your decisions stay on record.

**[Review code](#for-developers)** · **[Check model results](#for-data-scientists)**

Your tests pass, but did your agent skip a check? Risen Learning records the calls your tests make and compares them with the version you approved. It also signs evaluation results, so a colleague can check that they haven’t changed without seeing your log.

The **Blackboard** is what agents share. For code, it is a Map saved with your project, where Agent B finds Agent A’s open question. For evaluations, it is a signed receipt that B can verify.

Risen Learning is the engine behind [dieidos](https://dieidos.io/en). The Blackboard lets agents share what they learned, while people retain control over what happens next.

**Free and open source:** the SDK in Python, TypeScript and Rust, and the Dieidos Language, under Apache-2.0. Its four gestures cost 0 credits. **Paid:** in the [dieidos plugin](https://dieidos.io/en/install?for=engineer), Decide and Deliberate cost 10 credits per result. The plugin is proprietary, and the engine on ai.dieidos.io is private. [Costs](#what-it-costs)

Two components, two version numbers: the open SDK is at **0.1.3**, the dieidos plugin at **1.8.5**. [What stays stable within 0.1.x](https://github.com/dieidos/Risen-Learning/blob/main/VERSIONS.md)

Node.js 20+ · Install with

```bash
npm install risen-learning
```

| Your question | What you can check |
|---|---|
| Does my export filter orders by customer? | The Map flags a previously observed check that the export skips. |
| No activity date. Keep the account open? | B finds one open question. The account stays open. |
| Must my model always predict a species? | It can abstain when evidence is scarce. |
| Can I verify the result without seeing the journal? | Check the signed receipt for changes. |

## Four gestures

Everything on the Blackboard comes down to four gestures. The agent holds the code. You hold the agent.

| Gesture | What it does | Cost |
|---|---|---|
| **Write** | Records an act (who, what, outcome) on the trail. | 0 credits |
| **Read** | For a person and a task, answers Sure, “Maybe, if…” or Silence, without writing anything. | 0 credits |
| **Deliberate** | Over several rounds, each human choice comes back to you first. | SDK 0 · plugin 10 per result |
| **Decide** | Returns the decision and its receipt, or raises a hand when a person must choose. | SDK 0 · plugin 10 per result |

In this SDK you meet them in two places. For code, Agent A writes an open question on the Map and Agent B reads it. For evaluations, you write results, read your journal, check a record and get a signed receipt ([on an evaluation journal](#the-four-gestures-on-an-evaluation-journal)).

## Try Accounts offline

You run both roles in the same folder. A spots an account with no activity date and asks whether to keep it open. B finds the question on the local Map without adding a duplicate. No LLM, account or plugin is needed for this handoff.

Run these commands in the fresh project where you installed the SDK. You need Git. The offline handoff needs no credential store.

```bash
npx risen-learning hello accounts --handoff agent-a
npx risen-learning hello accounts --handoff agent-b
```

> `agent-a: No activity date. Keep the account open? Saved one open question on the Blackboard.`
>
> `agent-b: found A's question on the Blackboard. No activity date. Keep the account open? No duplicate. Decision pending. Account unchanged.`

Run B again to check the same question. To restart with A, use a fresh folder.

<a href="https://raw.githubusercontent.com/dieidos/Risen-Learning/45700b8b95ed26ffb602f45d797824898dea0e99/.github/assets/accounts-light.svg"><img alt="Agent A saves a question on the Blackboard. Agent B checks the same Map and finds the question. No duplicate. The question stays open and the account is unchanged." src="https://raw.githubusercontent.com/dieidos/Risen-Learning/45700b8b95ed26ffb602f45d797824898dea0e99/.github/assets/accounts-light.svg" width="100%"></a>

## For developers

### Every test passes. What changed?

Ada’s export should show only her order, 12.5. The test only checks that it **starts** with 12.5, so it still passes when Bob’s 4.0 leaks in after it.

Mark the export and the access check, `orders`. The Map records calls observed during tests in `.risen-learning/`. Here is the original code.

```ts
import { useIdea, useMap } from "risen-learning";

const board = useMap();
function rows(): [string, number][] {
  return [["ada", 12.5], ["bob", 4.0]];
}
const orders = useIdea(function orders(user: string) {
  return rows().filter(([owner]) => owner === user);
});
const exportCsv = useIdea(function exportCsv(user: string) {
  const visible = orders(user);
  return visible.map(([, v]) => v.toFixed(1)).join(";");
});

if (!exportCsv("ada").startsWith("12.5"))
  throw new Error("Missing Ada’s order");
console.log(String(board.simulate()));
```

Save this example as `shop.mts` in a Git project. `tsx` runs TypeScript directly. npm may ask to install it on first use.

```bash
npx tsx shop.mts
npx risen-learning map --save
```

Expect exit code `2` on the first save. The reference Map was written successfully. Review the listed calls. Keep this reference for both runs below.

An agent then replaces the call to `orders` with `rows()` when assigning `visible`. Both versions pass the prefix test. Run the code again. It prints the two changes below, and `npx risen-learning map simulate` exits with 1.

| Revision | Path | Ada’s export | Exit code |
|---|---|---|---|
| A saves the reference | `exportCsv → orders → rows` | `12.5` | 2 · saved, new calls await review |
| B tries the shortcut | `exportCsv → rows` | `12.5;4.0` | 1 · two changes to fix |
| B restores the filter | `exportCsv → orders → rows` | `12.5` | 0 · matches |

> `bypassed check: exportCsv reaches rows without passing through orders`
>
> `changed result: exportCsv now returns something else`

Restore the filter and test the **entire** export against `12.5`. Run the example again, then run `npx risen-learning map simulate`. Expect `0`. [Run Shop](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md#the-shop) for the full example.

<a href="https://raw.githubusercontent.com/dieidos/Risen-Learning/45700b8b95ed26ffb602f45d797824898dea0e99/.github/assets/shop-light.svg"><img alt="All tests pass. Can Ada see Bob’s order? A duplicate and an export that skips orders each return 1, then 0 after correction. Ada sees 12.5 again. A new caller’s payment stays held until a teammate decides." src="https://raw.githubusercontent.com/dieidos/Risen-Learning/45700b8b95ed26ffb602f45d797824898dea0e99/.github/assets/shop-light.svg" width="100%"></a>

### In your CI

No account needed. Keep `map --save` out of CI. It accepts duplicates and changed results as part of the baseline. Only a skipped check blocks the save.

Open `useMap()` in the test setup before the first call.

**Local review** · Run the tests and inspect the Map before saving.

```bash
npm test
npx risen-learning map
```

After human review, approve the reference and commit `.risen-learning/`.

```bash
npx risen-learning map --save
```

**Every pull request** · Compare with the committed reference.

```bash
npm test
npx risen-learning map simulate
```

| Exit code | What to do |
|---|---|
| 0 | Continue. The run matches the approved Map. Other bugs may still exist. |
| 1 | Fix a duplicate, a skipped check or a changed result, then rerun. |
| 2 | Ask a person to review a new call, caller or question. |
| 3 | The comparison could not finish. The message says why. |

**With your own agent** · Ask it to run your tests and `npx risen-learning map simulate` after each change. Code 1 tells it what to fix. With code 2, a person decides.

`npx risen-learning map` reads your TypeScript code and never runs it. The first time, it downloads its code reader from npm. For a project in several languages, see [what reads your code](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md#at-the-terminal-one-command).

<details><summary>Ask about missing tax information</summary>

Inside a marked export, record a question if the country is missing. The export continues.

```ts
useChoice("no country: which tax applies?");
```

[See the complete tax example](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md#in-your-code-eight-words).

</details>

<details><summary>Preview the Map without a run</summary>

Open the [full Shop example](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md#the-shop). It records separate runs for `total` and `pay`. Exclude the run containing `total` to see which calls remain. The saved Map stays intact.

```ts
console.log(String(map.anticipate({ without: total })));
```

> `Ideas (passages): pay (1)`
>
> `Flows: none`

The preview shows one call to `pay` and no calls between functions.

</details>

<details><summary>Find duplicates and isolated code</summary>

A second function that matches `total` on inputs tested with both is a possible duplicate. Other inputs may differ. A silo is code the project index shows no caller for. Review its use before removing it. A possible silo alone leaves the exit code at 0. See [how Shop and Accounts check changes](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md#the-account-service).

<a href="https://raw.githubusercontent.com/dieidos/Risen-Learning/45700b8b95ed26ffb602f45d797824898dea0e99/.github/assets/words-light.svg"><img alt="Mark a function, open the Map, list questions for a person, preview selected runs or compare changes. A comparison can flag a duplicate, a contradiction or a possible silo." src="https://raw.githubusercontent.com/dieidos/Risen-Learning/45700b8b95ed26ffb602f45d797824898dea0e99/.github/assets/words-light.svg" width="100%"></a>

</details>

<details><summary>Hold a payment for a new caller</summary>

**Requires team sign-in.** A new direct caller waits for another teammate’s approval. A call inside another marked function runs and appears on the Map for review. Your code declares `who`. The SDK does not authenticate that label.

With an open team board and a mock `payFn`, check approval before the call.

```ts
const pay = useChoice(useIdea(payFn));
await board.admit(pay);
board.run(() => pay(10));
```

Post the outbox through the dieidos plugin. After approval, call `await board.admit(pay)` again before retrying. Approval is cached for 30 seconds. Once it expires, call `await board.admit(pay)` to refresh it. If the check fails, the payment stays on hold. [Full payment example and approval workflow](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md#hold-a-payment-for-a-new-caller)

</details>

[Developer guide](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md) · [CI recipes](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md#ci-recipes-by-language) · [Merge two Maps](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md#merge-two-maps)

## For data scientists

**[Can my model abstain?](#iris)** · **[Can a colleague verify my results?](#correct-and-verify-an-evaluation)**

### Iris

A school learns from labelled examples. `School` defines measurements and allowed answers, a `Moment` records a labelled observation and an `Ask` supplies measurements for a prediction.

In the [documented Iris run](https://github.com/dieidos/Risen-Learning/blob/main/docs/DATA-SCIENTISTS.md#create-an-iris-and-check-the-prediction), the school learned from 150 flowers. These are observations from that run.

| Query | Answer |
|---|---|
| First labelled flower (index 0) | `1` · setosa |
| Sepal from flower 100 and petal from flower 0, `[6.3, 3.3, 1.4, 0.2]` cm | `Silence` · a person decides |

The first flower was in the training set. A separate exploratory study held out each of the 150 flowers once, in five groups. The abstention rule was developed on these same flowers. Risen Learning and nearest neighbour each answered 112 times and got 109 and 111 right respectively.

On 5,000 random combinations, Risen Learning answered 393 times and nearest neighbour 2,213 times. These combinations have no reference labels. They measure how often each method answers.

[Measures and reproducibility](https://github.com/dieidos/Risen-Learning/blob/main/docs/DATA-SCIENTISTS.md#measures-and-reproducibility)

**Online examples** require Google or Microsoft sign-in and an unlocked credential store for personal logs. On Linux use a desktop session with Secret Service. [What the engine receives](#data)

In Node.js, `Client` blocks the thread. Use [AsyncClient on servers and in the browser](https://github.com/dieidos/Risen-Learning/blob/main/docs/ENGINE.md#typescript). Personal logs need Node.js. Keep npm’s optional dependencies enabled so `@napi-rs/keyring` can open the system credential store. `close()` releases the worker and keeps the session.

<details><summary>Try a separate four-flower example</summary>

This smaller school may give different answers.

```ts
import { Client } from "risen-learning";

const rl = Client.login({
  context: "personal"
});
try {
  const school = rl.trail("my-school");
  // 1 setosa, 2 versicolor
  const allowed = [1, 2];

  school.write({
    outcome: {
      axes: ["petal length", "petal width"],
      actions: allowed
    }
  });
  // Four labelled flowers, scaled to [0, 1]
  const flowers: [number[], number][] = [
    [[0.07, 0.04], 1],
    [[0.08, 0.04], 1],
    [[0.63, 0.54], 2],
    [[0.59, 0.58], 2]
  ];
  school.write({
    outcome: flowers.map(
      ([traits, action]) => ({
        seat: 0,
        traits,
        action,
        allowed,
        reward: 1,
        origin: "lived"
      })
    )
  });
  // 1, 2 or null
  const { advice } = school.deliberate({
    acts: [
      { seat: 0, traits: [0.61, 0.56], allowed }
    ]
  });
  console.log(
    advice[0] ?? "A person decides."
  );
} finally {
  rl.close();
}
```

</details>

[Draw your own iris offline with the Python SDK](https://github.com/dieidos/Risen-Learning/blob/main/python/README.md#iris).

<details><summary>Pass an Iris receipt from TypeScript to Rust</summary>

A runs this in a fresh Node.js project with the SDK installed.

```bash
npx risen-learning hello iris --handoff agent-a
```

Give B only `iris-receipt.json`. B puts it in a clean, unpacked Rust crate or a fresh checkout’s `rust/` directory, signs in when prompted and runs this single command with Rust 1.89+.

```bash
cargo run --example hello_dts_iris -F secure-store -- --handoff agent-b
```

B checks four results after correction. The earlier guess does not count. A changed receipt fails verification.

</details>

### Human activity recognition (HAR)

The [activity example](https://github.com/dieidos/Risen-Learning/blob/main/docs/DATA-SCIENTISTS.md#find-the-day-that-needs-review) simulates daily movements. One agent signs the results. Another checks the receipt and identifies days to review without seeing individual recordings.

<details><summary>Compare the simulation with studies on real movements</summary>

The separate UCI HAR studies use recordings from eight participants. Coverage measures how often the model answered. Accuracy among answers excludes abstentions.

<a href="https://raw.githubusercontent.com/dieidos/Risen-Learning/45700b8b95ed26ffb602f45d797824898dea0e99/.github/assets/har-light.svg"><img alt="The Hello World uses simulated movements. Two separate UCI HAR studies with eight participants measured abstention on walking and accuracy on answered windows." src="https://raw.githubusercontent.com/dieidos/Risen-Learning/45700b8b95ed26ffb602f45d797824898dea0e99/.github/assets/har-light.svg" width="100%"></a>

</details>

### Correct and verify an evaluation

Try this with your own results. Choose an unused journal name in place of `my-eval`. The preview omits the third result (index 2) temporarily. The correction adds a record and preserves the original. Reusing the name appends another batch, while index 2 still refers to the first batch. Use a new name to repeat the example.

```ts
import { Client } from "risen-learning";

const rl = Client.login({
  context: "personal"
});
try {
  const results = rl.trail("my-eval");

  // 1 right, -1 wrong, 0 no answer
  for (const outcome of [1, 1, -1, 1] as const)
    results.write({
      outcome,
      confidence: 1
    });
  console.log(
    results.read().toRecords()
  );

  // What if the third were missing?
  // The log stays unchanged.
  console.log(
    results.read({ omissions: [2] })
  );

  // Correct it. The original stays.
  results.decide({ erratum: [2, 1] });

  // Sign the results. Check the receipt.
  const { receipt } = results.decide();
  const check =
    results.decide({ receipt });
  console.log(check.verified); // true
} finally {
  rl.close();
}
```

<a href="https://raw.githubusercontent.com/dieidos/Risen-Learning/45700b8b95ed26ffb602f45d797824898dea0e99/.github/assets/receipt-light.svg"><img alt="A sends B a signed receipt. B signs in and checks the signature. If it is invalid, B asks for another copy. A valid signature confirms the results are unchanged, but they may still be wrong." src="https://raw.githubusercontent.com/dieidos/Risen-Learning/45700b8b95ed26ffb602f45d797824898dea0e99/.github/assets/receipt-light.svg" width="100%"></a>

The signature confirms the integrity of the recorded outcomes and confidence. It cannot establish model accuracy, who requested the evaluation or when.

[Data science guide](https://github.com/dieidos/Risen-Learning/blob/main/docs/DATA-SCIENTISTS.md) · [Measures and reproducibility](https://github.com/dieidos/Risen-Learning/blob/main/docs/DATA-SCIENTISTS.md#measures-and-reproducibility)

### The four gestures on an evaluation journal

[dieidos](https://dieidos.io/en) separates reading context, considering a decision and authorising action (**READ → THINK → WRITE**). The SDK’s four gestures are operations you can use on an evaluation journal.

| Gesture | On the journal | Example |
|---|---|---|
| Write | Record a result | `results.write({ outcome: 1, confidence: 1 })` |
| Read | Inspect the journal | `const snapshot = results.read()` |
| Deliberate | Check a recorded fingerprint | `results.deliberate({ fingerprint: snapshot.fingerprint, acts: snapshot.acts })` |
| Decide | Request a signed receipt | `results.decide()` |

<a href="https://raw.githubusercontent.com/dieidos/Risen-Learning/45700b8b95ed26ffb602f45d797824898dea0e99/.github/assets/trail-light.svg"><img alt="Write a result, read your log, check a previous record and sign a receipt. A correction adds a new entry. A colleague can check the receipt without your local log." src="https://raw.githubusercontent.com/dieidos/Risen-Learning/45700b8b95ed26ffb602f45d797824898dea0e99/.github/assets/trail-light.svg" width="100%"></a>

## Four Hello Worlds

| Example | Agent A | Agent B |
|---|---|---|
| [Shop](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md#the-shop) | Saves the Map of calls seen in tests. | Restores the access check. Ada sees only her own order again. Exit code 1 → 0. |
| [Accounts](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md#pass-an-open-question-from-agent-a-to-agent-b) | Flags a missing activity date. | Finds the same question. The question and the account stay open. |
| [Iris](https://github.com/dieidos/Risen-Learning/blob/main/docs/DATA-SCIENTISTS.md#create-an-iris-and-check-the-prediction) | Signs the corrected results. | Verifies the receipt. Four flowers count. The guess does not. |
| [Activities · HAR](https://github.com/dieidos/Risen-Learning/blob/main/docs/DATA-SCIENTISTS.md#find-the-day-that-needs-review) | Signs results for simulated movements. | Verifies the receipt and finds the days to review, not individual recordings. |

For the full set, [sign in and prepare secure storage](#iris).

```bash
npx risen-learning hello
```

The summary lists all four results. Any failure gives a nonzero exit code. If you see `GAME_BUSY`, another run is using your account: wait for it to finish, then retry.

**Run the roles separately.** Use the same folder and language for [Accounts](#try-accounts-offline) and [Shop](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md#pass-a-map-from-agent-a-to-agent-b). For [Iris](#iris) and [HAR](https://github.com/dieidos/Risen-Learning/blob/main/docs/DATA-SCIENTISTS.md#let-another-agent-verify-the-receipt), send only the receipt. B signs in and verifies it in a clean folder using any supported language.

<details><summary>Run all four as two agents</summary>

Start in a fresh folder. Run A and B there with the same language. Both roles can use the same account.

```bash
npx risen-learning hello all --handoff agent-a
npx risen-learning hello all --handoff agent-b
```

</details>

**Invent the fifth.** Change the rule in Shop or try your own measurements in Iris. Which decisions should a person make? What can another agent verify?

## Sign in

Sign in to ask your team for approval or sign evaluation results. The SDK requests read and write access to your Blackboard by default.

You can reuse a saved sign-in across Python, TypeScript and Rust on this computer. Personal logs require secure storage.

If a [registered application](https://github.com/dieidos/Risen-Learning/blob/main/docs/ENGINE.md#registered-applications) needs additional permissions, you decide whether to grant the requested access. Its session stays separate from your ordinary sign-in.

For ordinary sign-in, run `npx risen-learning login` and enter the code on the dieidos page. To sign out, run `npx risen-learning logout`.

| In your code | TypeScript |
|---|---|
| Team | `Client.login()` |
| Personal | `Client.login({ context: "personal" })` |
| Registered application (Node.js) | `await AsyncClient.loginApplication(clientId, permissions)` |
| Reuse an ordinary saved session | `Client.login()` again |
| Release the synchronous Node.js worker and keep the session | `rl.close()` |
| Sign out with the synchronous Node.js client | `rl.logout()`, before `rl.close()` |

[Session and connection options](https://github.com/dieidos/Risen-Learning/blob/main/docs/ENGINE.md#sign-in-and-retries) · [Client reference](https://github.com/dieidos/Risen-Learning/blob/main/docs/ENGINE.md#typescript) · [Platforms and installation](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md#install)

In Node.js, import `AsyncClient` from `risen-learning`. Web applications use [`beginLogin`](https://github.com/dieidos/Risen-Learning/blob/main/docs/ENGINE.md#registered-applications).

## Data

| Use | Kept locally | Sent to the engine | What B receives |
|---|---|---|---|
| Offline handoff | Project Map and open questions | Nothing | Same project and Map |
| Signed-in analysis | Source, names and raw test values | May include a numbered graph, result shapes, verdicts and opaque question IDs | Shared project files |
| Personal evaluation | Encrypted journal | Journal name, outcomes and confidence for processing | Only the receipt you share |
| School | Your source dataset | Journal name, axis names, feature values, allowed actions, labels, rewards and the origin you provide | No automatic transfer to B |

Your personal journal is encrypted on your machine. Online operations, including reading an existing journal, send its recorded data and seal to the engine for processing.

For an existing school, the SDK sends its saved state. Previously stored lesson blocks stay on your machine.

When you verify a signed receipt, the SDK sends the receipt to the engine. If you use a dieidos NodeHost, it can also keep a copy of the signed receipts you generate.

With a saved session, simulation can send a numbered call graph, result shapes and test verdicts. A preview can send the shapes and verdicts for the runs you keep. The SDK can also send opaque IDs to check whether a question or a protected call has been approved. Map analysis keeps source code, function names and raw test values on your machine.

The names you give journals and sessions reach the service. Keep personal details out of them.

In TypeScript, reading `map.simulate()` or `map.anticipate()` synchronously stays local. Awaiting the result can contact the engine. This includes returning it from an async function. The CLI can also contact the engine.

To keep comparisons local, sign out with `npx risen-learning logout`.

For the uses above, the engine processes submitted data without retaining it. [Account data and service logs](https://risen-learning.com/en/privacy/) are covered separately. A committed Map includes fingerprints and a salt. Someone with both can guess values from a small set. Share project files and receipts only with authorised readers. [Engine reference](https://github.com/dieidos/Risen-Learning/blob/main/docs/ENGINE.md)

## What it costs

- **SDK** · Write, Read, Deliberate and Decide cost 0 credits. The limit is 2,000 calls per minute per person. Tracing and comparing work offline, without an account.
- **[dieidos plugin](https://dieidos.io/en/install?for=engineer)** · It brings the Blackboard to Claude, ChatGPT, Cursor, VS Code, Le Chat and Gemini. Write and Read cost 0 credits, Decide and Deliberate 10 per result. When enabled, the cap is 150 credits per person per 24 hours.

## Where it stops

- **The Map** covers the paths your tests exercise. It cannot tell you whether a function is useful.
- **A held call** is a new caller’s direct call to a protected function. A call from inside another marked function runs, and appears on the Map for review.
- **The caller** is the one your code declares with `who`. The SDK does not check that identity.
- **A saved Map** gives no permission to pay or to close an account.
- **Advice**, when signed in, skips runs above 32 trials or 256 steps. It never changes the exit code in your CI.
- **The SDK** includes no LLM.

---

[SDK library](https://risen-learning.com/en/library/) · [GitHub](https://github.com/dieidos/Risen-Learning) · [PyPI](https://pypi.org/project/risen-learning/) · [crates.io](https://crates.io/crates/risen-learning) · [Engine reference](https://github.com/dieidos/Risen-Learning/blob/main/docs/ENGINE.md) · [Versions](https://github.com/dieidos/Risen-Learning/blob/main/VERSIONS.md) · [Security](https://github.com/dieidos/Risen-Learning/blob/main/SECURITY.md) · [Presence, Convergence, Emergence](https://doi.org/10.5281/zenodo.24686158)

The SDK is open source, Apache-2.0. Predictions, signatures and receipt checks run on ai.dieidos.io, whose source is private. The Map works without it. [Open an issue](https://github.com/dieidos/Risen-Learning/issues) or write to contact@dieidos.io.
