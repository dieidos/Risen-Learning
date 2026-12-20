# Risen Learning SDK

**A shared Blackboard for AI agents**

[![CI](https://github.com/dieidos/Risen-Learning/actions/workflows/ci.yml/badge.svg)](https://github.com/dieidos/Risen-Learning/actions/workflows/ci.yml) [![PyPI](https://img.shields.io/pypi/v/risen-learning)](https://pypi.org/project/risen-learning/) [![npm](https://img.shields.io/npm/v/risen-learning)](https://www.npmjs.com/package/risen-learning) [![crates.io](https://img.shields.io/crates/v/risen-learning)](https://crates.io/crates/risen-learning) [![License: Apache-2.0, except plugin/](https://img.shields.io/badge/license-Apache--2.0%2C%20except%20plugin%2F-blue)](https://github.com/dieidos/Risen-Learning/blob/main/LICENSE)

One agent can pick up what another has learned. Your decisions stay on record.

**[Review code](#for-developers)** · **[Check model results](#for-data-scientists)**

Your tests pass, but did your agent skip a check? Risen Learning records the calls your tests make and compares them with the version you approved. It also signs evaluation results, so a colleague can check that they haven’t changed without seeing your log.

The **Blackboard** is what agents share. For code, it is a Map saved with your project, where Agent B finds Agent A’s open question. For evaluations, it is a signed receipt that B can verify.

Risen Learning is the engine behind [dieidos](https://dieidos.io/en). The Blackboard lets agents share what they learned, while people retain control over what happens next.

**Free and open source:** the SDK in Python, TypeScript and Rust, and the Dieidos Language, under Apache-2.0. Its four gestures cost 0 credits. **Paid:** in the [dieidos plugin](https://dieidos.io/en/install?for=engineer), Decide and Deliberate cost 10 credits per result. The plugin is proprietary, and the engine on ai.dieidos.io is private. [Costs](#what-it-costs)

Two components, two version numbers: the open SDK is at **0.1.3**, the dieidos plugin at **1.8.5**. [What stays stable within 0.1.x](VERSIONS.md)

[Four gestures](#four-gestures) · [Install](#install) · [Try Accounts](#try-accounts-offline) · [Four examples](#four-hello-worlds) · [Data](#data) · [Costs](#what-it-costs) · [Components](#in-this-repository) · [Research](#research)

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

## Install

| Language | Command |
|---|---|
| [Python 3.12+](python/README.md) | `pip install risen-learning` |
| [TypeScript · Node.js 20+](typescript/README.md) | `npm install risen-learning` |
| [Rust 1.89+](rust/README.md) | `cargo add risen-learning` |

## Try Accounts offline

You run both roles in the same folder. A spots an account with no activity date and asks whether to keep it open. B finds the question on the local Map without adding a duplicate. No LLM, account or plugin is needed for this handoff.

Use Python 3.12+ in a fresh virtual environment and a fresh folder, with Git installed. The `[hello]` extra installs the example dependencies, including pytest and NumPy.

```bash
pip install "risen-learning[hello]"
risen-learning hello accounts --handoff agent-a
risen-learning hello accounts --handoff agent-b
```

<details><summary>TypeScript</summary>

Use Node.js 20+ in a fresh project, with Git installed. This one runs offline.

```bash
npm install risen-learning
npx risen-learning hello accounts --handoff agent-a
npx risen-learning hello accounts --handoff agent-b
```

</details>

<details><summary>Rust</summary>

Use Rust 1.89+ and Git. Download the repository and dependencies first. The handoff runs locally without signing in. The first build can take several minutes. The `observe` feature uses compiler coverage to track calls.

**Bash**

```bash
git clone https://github.com/dieidos/Risen-Learning
cd Risen-Learning/rust
export RUSTFLAGS="-C instrument-coverage"
cargo run --example hello_dev_accounts \
  -F observe -- --handoff agent-a
cargo run --example hello_dev_accounts \
  -F observe -- --handoff agent-b
```

**PowerShell**

```powershell
git clone https://github.com/dieidos/Risen-Learning
cd Risen-Learning/rust
$env:RUSTFLAGS = "-C instrument-coverage"
cargo run --example hello_dev_accounts `
  -F observe -- --handoff agent-a
cargo run --example hello_dev_accounts `
  -F observe -- --handoff agent-b
```

`RUSTFLAGS` turns on call coverage for this terminal. Close it when finished.

</details>

> `agent-a: No activity date. Keep the account open? Saved one open question on the Blackboard.`
>
> `agent-b: found A's question on the Blackboard. No activity date. Keep the account open? No duplicate. Decision pending. Account unchanged.`

Run B again to check the same question. To restart with A, use a fresh folder. For Rust, use a fresh copy of the example project.

<a href=".github/assets/accounts-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/accounts-dark.svg">
  <img alt="Agent A saves a question on the Blackboard. Agent B checks the same Map and finds the question. No duplicate. The question stays open and the account is unchanged." src=".github/assets/accounts-light.svg" width="100%">
</picture>
</a>

## For developers

### Every test passes. What changed?

Ada’s export should show only her order, 12.5. The test only checks that it **starts** with 12.5, so it still passes when Bob’s 4.0 leaks in after it.

Mark the export and the access check, `orders`. The Map records calls observed during tests in `.risen-learning/`. Here is the original code.

```python
from risen_learning import use_idea, use_map

board = use_map()

def rows():
    return [("ada", 12.5), ("bob", 4.0)]

@use_idea
def orders(user):
    return [r for r in rows() if r[0] == user]

@use_idea
def export(user):
    visible = orders(user)
    return ";".join(str(v) for _, v in visible)

assert export("ada").startswith("12.5")
print(board.simulate())
```

<details><summary>TypeScript</summary>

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

</details>

<details><summary>Rust</summary>

```rust
use risen_learning::{use_idea, use_map};

type Rows = Vec<(String, f64)>;
fn rows() -> Rows {
    vec![("ada".into(), 12.5), ("bob".into(), 4.0)]
}
fn orders(user: String) -> Rows {
    rows().into_iter().filter(|r| r.0 == user).collect()
}
fn export(user: String) -> String {
    let visible: Rows = use_idea(orders).impact(user);
    visible.iter().map(|r| format!("{:?}", r.1))
        .collect::<Vec<_>>().join(";")
}
fn main() {
    let board = use_map();
    let csv: String = use_idea(export).impact("ada".to_owned());
    assert!(csv.starts_with("12.5"));
    println!("{}", board.simulate());
}
```

</details>

For [TypeScript](typescript/README.md#every-test-passes-what-changed) or [Rust](rust/README.md#every-test-passes-what-changed), follow the setup for your language. For Python, save the code as `shop.py` in a Git project.

```bash
python shop.py
risen-learning map --save
```

If redirected output on Windows raises `UnicodeEncodeError`, run `python -X utf8 shop.py`.

Expect exit code `2` on the first save. The reference Map was written successfully. Review the listed calls. Keep this reference for both runs below.

An agent then replaces the call to `orders` with `rows()` when assigning `visible`. Both versions pass the prefix test. Run the code again. It prints the two changes below, and `risen-learning map simulate` exits with 1.

| Revision | Path | Ada’s export | Exit code |
|---|---|---|---|
| A saves the reference | `export → orders → rows` | `12.5` | 2 · saved, new calls await review |
| B tries the shortcut | `export → rows` | `12.5;4.0` | 1 · two changes to fix |
| B restores the filter | `export → orders → rows` | `12.5` | 0 · matches |

> `bypassed check: export reaches rows without passing through orders`
>
> `changed result: export now returns something else`

Restore the filter and check that Ada’s **entire** export equals `12.5`. Run the example again, then run `risen-learning map simulate` or `npx risen-learning map simulate` in Node.js. Expect exit code `0`. TypeScript calls the export `exportCsv`. [Run Shop](docs/DEVELOPERS.md#the-shop) for the full example.

<a href=".github/assets/shop-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/shop-dark.svg">
  <img alt="All tests pass. Can Ada see Bob’s order? A duplicate and an export that skips orders each return 1, then 0 after correction. Ada sees 12.5 again. A new caller’s payment stays held until a teammate decides." src=".github/assets/shop-light.svg" width="100%">
</picture>
</a>

### In your CI

No account needed. Keep `map --save` out of CI. It accepts duplicates and changed results as part of the baseline. Only a skipped check blocks the save.

Run the tests and inspect the Map locally. After review, save the reference and commit `.risen-learning/`. On each pull request, run the tests and compare against that reference.

[Python CI](python/README.md#in-your-ci) · [TypeScript CI](typescript/README.md#in-your-ci) · [Rust CI](rust/README.md#in-your-ci)

| Exit code | What to do |
|---|---|
| 0 | Continue. The run matches the approved Map. Other bugs may still exist. |
| 1 | Fix a duplicate, a skipped check or a changed result, then rerun. |
| 2 | Ask a person to review a new call, caller or question. |
| 3 | The comparison could not finish. The message says why. |

**With your own agent** · Ask it to run the tests and the comparison command for your language after each change. Code 1 tells it what to fix. With code 2, a person decides.

TypeScript downloads its code reader from npm on first use. Rust uses `rust-analyzer`. In Python, `risen-learning map` reads your Python code and never runs it. For a project in several languages, see [what reads your code](docs/DEVELOPERS.md#at-the-terminal-one-command).

<details><summary>Ask about missing tax information</summary>

Inside a marked export, record a question if the country is missing. The export continues.

```python
use_choice("no country: which tax applies?")
```

[See the complete tax example](docs/DEVELOPERS.md#in-your-code-eight-words).

</details>

<details><summary>Preview the Map without a run</summary>

Open the [full Shop example](docs/DEVELOPERS.md#the-shop). It records separate runs for `total` and `pay`. Exclude the run containing `total` to see which calls remain. The saved Map stays intact.

```python
print(map.anticipate(without=total))
```

> `Ideas (passages): pay (1)`
>
> `Flows: none`

The preview shows one call to `pay` and no calls between functions.

</details>

<details><summary>Find duplicates and isolated code</summary>

A second function that matches `total` on inputs tested with both is a possible duplicate. Other inputs may differ. A silo is code the project index shows no caller for. Review its use before removing it. A possible silo alone leaves the exit code at 0. See [how Shop and Accounts check changes](docs/DEVELOPERS.md#the-account-service).

<a href=".github/assets/words-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/words-dark.svg">
  <img alt="Mark a function, open the Map, list questions for a person, preview selected runs or compare changes. A comparison can flag a duplicate, a contradiction or a possible silo." src=".github/assets/words-light.svg" width="100%">
</picture>
</a>

</details>

<details><summary>Hold a payment for a new caller</summary>

**Requires team sign-in.** A new direct caller waits for another teammate’s approval. A call inside another marked function runs and appears on the Map for review. Your code declares `who`. The SDK does not authenticate that label.

Wrap your payment function as shown in the team example. In TypeScript, call `await board.admit(pay)` before the direct call.

```python
pay = use_choice(pay)
```

Post the outbox through the dieidos plugin and retry after approval. An approval is cached for 30 seconds. In TypeScript, call `await board.admit(pay)` again to refresh it. A failed approval check leaves the call on hold. Rust signals a hold by panicking. [Full payment example and approval workflow](docs/DEVELOPERS.md#hold-a-payment-for-a-new-caller)

</details>

[Developer guide](docs/DEVELOPERS.md) · [CI recipes](docs/DEVELOPERS.md#ci-recipes-by-language) · [Merge two Maps](docs/DEVELOPERS.md#merge-two-maps)

## For data scientists

**[Can my model abstain?](#iris)** · **[Can a colleague verify my results?](#correct-and-verify-an-evaluation)**

### Iris

A school learns from labelled examples. `School` defines measurements and allowed answers, a `Moment` records a labelled observation and an `Ask` supplies measurements for a prediction.

In the [documented Iris run](docs/DATA-SCIENTISTS.md#create-an-iris-and-check-the-prediction), the school learned from 150 flowers. These are observations from that run.

| Query | Answer |
|---|---|
| First labelled flower (index 0) | `1` · setosa |
| Sepal from flower 100 and petal from flower 0, `[6.3, 3.3, 1.4, 0.2]` cm | `Silence` · a person decides |

The first flower was in the training set. A separate exploratory study held out each of the 150 flowers once, in five groups. The abstention rule was developed on these same flowers. Risen Learning and nearest neighbour each answered 112 times and got 109 and 111 right respectively.

On 5,000 random combinations, Risen Learning answered 393 times and nearest neighbour 2,213 times. These combinations have no reference labels. They measure how often each method answers.

[Measures and reproducibility](docs/DATA-SCIENTISTS.md#measures-and-reproducibility)

**Online examples** require Google or Microsoft sign-in and an unlocked credential store for personal logs. On Linux use a desktop session with Secret Service. [What the engine receives](#data)

| Language | Before you start |
|---|---|
| [Python](python/README.md#iris) | For DataFrames, install `"risen-learning[arrow]"` and pandas. |
| [TypeScript](typescript/README.md#iris) | Use Node.js with npm’s optional dependencies enabled. |
| [Rust](rust/README.md#iris) | Enable `secure-store`. On Linux, install the D-Bus development files. |

<details><summary>Try a separate four-flower example in Python</summary>

This smaller school may give different answers.

```python
from risen_learning import (
    Ask,
    Client,
    Moment,
    School,
)

rl = Client.login(context="personal")
school = rl.trail("my-school")
allowed = (1, 2)  # 1 setosa, 2 versicolor

school.write(
    outcome=School(
        axes=["petal length", "petal width"],
        actions=allowed,
    )
)
# Four labelled flowers, scaled to [0, 1]
school.write(
    outcome=[
        Moment(0, traits, species, allowed, 1.0, "lived")
        for traits, species in [
            ((0.07, 0.04), 1),
            ((0.08, 0.04), 1),
            ((0.63, 0.54), 2),
            ((0.59, 0.58), 2),
        ]
    ]
)
# 1, 2 or None
(species,) = school.deliberate(
    acts=[Ask(0, (0.61, 0.56), allowed)]
)
print(species or "A person decides.")
```

</details>

<details><summary>Try 15 real irises</summary>

From a checkout, run `python examples/your_turn.py` in `python/`. The script runs its own nearest-neighbour model, logs 13 correct answers out of 15 and signs the results. With 1 for a match and −1 for an error, the signed mean is 11/15. Replace that model with yours. The script needs a sign-in, pandas and the Arrow extra. [See the code in the guide](docs/DATA-SCIENTISTS.md#your-own-evaluation).

</details>

<details><summary>Draw your own iris offline · Python</summary>

With `risen-learning[hello]`, enter sepal length and width, then petal length and width in centimetres. This draws an SVG without predicting a species.

```bash
risen-learning hello iris --draw 6.1 2.8 4.7 1.2
```

<img alt="Three irises in colour and your new flower in pencil, all drawn to the same scale" src=".github/assets/iris-four.png" width="100%">

</details>

<details><summary>Pass an Iris receipt from Python to Rust</summary>

A runs this in a fresh Python folder with Git installed.

```bash
pip install "risen-learning[hello]"
risen-learning hello iris --handoff agent-a
```

Give B only `iris-receipt.json`. B puts it in a clean, unpacked Rust crate or a fresh checkout’s `rust/` directory, signs in when prompted and runs this single command with Rust 1.89+.

```bash
cargo run --example hello_dts_iris -F secure-store -- --handoff agent-b
```

B checks four results after correction. The earlier guess does not count. A changed receipt fails verification.

</details>

### Human activity recognition (HAR)

The [activity example](docs/DATA-SCIENTISTS.md#find-the-day-that-needs-review) simulates daily movements. One agent signs the results. Another checks the receipt and identifies days to review without seeing individual recordings.

<details><summary>Compare the simulation with studies on real movements</summary>

The separate UCI HAR studies use recordings from eight participants. Coverage measures how often the model answered. Accuracy among answers excludes abstentions.

<a href=".github/assets/har-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/har-dark.svg">
  <img alt="The Hello World uses simulated movements. Two separate UCI HAR studies with eight participants measured abstention on walking and accuracy on answered windows." src=".github/assets/har-light.svg" width="100%">
</picture>
</a>

</details>

### Correct and verify an evaluation

Try this with your own results. Choose an unused journal name in place of `my-eval`. The preview omits the third result (index 2) temporarily. The correction adds a record and preserves the original. Reusing the name appends another batch, while index 2 still refers to the first batch. Use a new name to repeat the example.

```python
from risen_learning import Client

rl = Client.login(context="personal")
results = rl.trail("my-eval")

# 1 right, -1 wrong, 0 no answer
for outcome in (1, 1, -1, 1):
    results.write(
        outcome=outcome,
        confidence=1.0,
    )
results.read().to_csv("my-eval.csv")

# What if the third were missing?
# The log stays unchanged.
print(results.read(omissions=[2]))

# Correct it. The original stays.
results.decide(erratum=(2, 1))

# Sign the results. Check the receipt.
receipt = results.decide()["receipt"]
check = results.decide(receipt=receipt)
print(check["verified"])  # True
```

To convert the table, call `results.read().to_pandas()`.

<details><summary>TypeScript</summary>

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

`close()` releases the worker and keeps your session.

</details>

<details><summary>Rust</summary>

```rust
use risen_learning::{Client, Error};

fn main() -> Result<(), Error> {
    let rl = Client::login(None, None)?
        .context("personal");
    let results = rl.trail("my-eval")?;

    // 1 right, -1 wrong, 0 no answer
    for outcome in [1, 1, -1, 1] {
        results.write(outcome, Some(1.0))?;
    }
    println!("{}", results.read()?.to_csv()?);

    // What if the third were missing?
    // The log stays unchanged.
    println!(
        "{}",
        results.read_supposing(&[], &[2])?
    );

    // Correct it. The original stays.
    results.decide_erratum(2, 1)?;

    // Sign the results. Check the receipt.
    let signed = results.decide()?;
    let check = results
        .decide_receipt(&signed["receipt"])?;
    println!("{}", check["verified"]); // true
    Ok(())
}
```

</details>

<a href=".github/assets/receipt-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/receipt-dark.svg">
  <img alt="A sends B a signed receipt. B signs in and checks the signature. If it is invalid, B asks for another copy. A valid signature confirms the results are unchanged, but they may still be wrong." src=".github/assets/receipt-light.svg" width="100%">
</picture>
</a>

The signature confirms the integrity of the recorded outcomes and confidence. It cannot establish model accuracy, who requested the evaluation or when.

[Data science guide](docs/DATA-SCIENTISTS.md) · [Measures and reproducibility](docs/DATA-SCIENTISTS.md#measures-and-reproducibility)

### The four gestures on an evaluation journal

[dieidos](https://dieidos.io/en) separates reading context, considering a decision and authorising action (**READ → THINK → WRITE**). The SDK’s four gestures are operations you can use on an evaluation journal. These calls use Python.

| Gesture | On the journal | Example |
|---|---|---|
| Write | Record a result | `results.write(outcome=1, confidence=1.0)` |
| Read | Inspect the journal | `snapshot = results.read()` |
| Deliberate | Check a recorded fingerprint | `results.deliberate(fingerprint=snapshot.fingerprint, acts=snapshot.acts)` |
| Decide | Request a signed receipt | `results.decide()` |

<a href=".github/assets/trail-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/trail-dark.svg">
  <img alt="Write a result, read your log, check a previous record and sign a receipt. A correction adds a new entry. A colleague can check the receipt without your local log." src=".github/assets/trail-light.svg" width="100%">
</picture>
</a>

## Four Hello Worlds

<a href=".github/assets/package-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/package-dark.svg">
  <img alt="Start on the Blackboard. Install risen-learning, then run Shop and Accounts to review code, or Iris and HAR to check results and share signed receipts." src=".github/assets/package-light.svg" width="100%">
</picture>
</a>

| Example | Agent A | Agent B |
|---|---|---|
| [Shop](docs/DEVELOPERS.md#the-shop) | Saves the Map of calls seen in tests. | Restores the access check. Ada sees only her own order again. Exit code 1 → 0. |
| [Accounts](docs/DEVELOPERS.md#pass-an-open-question-from-agent-a-to-agent-b) | Flags a missing activity date. | Finds the same question. The question and the account stay open. |
| [Iris](docs/DATA-SCIENTISTS.md#create-an-iris-and-check-the-prediction) | Signs the corrected results. | Verifies the receipt. Four flowers count. The guess does not. |
| [Activities · HAR](docs/DATA-SCIENTISTS.md#find-the-day-that-needs-review) | Signs results for simulated movements. | Verifies the receipt and finds the days to review, not individual recordings. |

For the full set, [sign in and prepare secure storage](#iris). On Linux, install the D-Bus development files before compiling the Rust examples.

| Language | Run all four |
|---|---|
| [Python](python/README.md#four-hello-worlds) | `risen-learning hello` |
| [TypeScript](typescript/README.md#four-hello-worlds) | `npx risen-learning hello` |
| [Rust](rust/README.md#four-hello-worlds) | `cargo run --example hello` from `rust/` |

The summary lists all four results. Any failure gives a nonzero exit code. If you see `GAME_BUSY`, another run is using your account: wait for it to finish, then retry.

**Run the roles separately.** Use the same folder and language for [Accounts](#try-accounts-offline) and [Shop](docs/DEVELOPERS.md#pass-a-map-from-agent-a-to-agent-b). For [Iris](#iris) and [HAR](docs/DATA-SCIENTISTS.md#let-another-agent-verify-the-receipt), send only the receipt. B signs in and verifies it in a clean folder using any supported language.

**Invent the fifth.** Change the rule in Shop or try your own measurements in Iris. Which decisions should a person make? What can another agent verify?

## Sign in

Sign in to ask your team for approval or sign evaluation results. The SDK requests read and write access to your Blackboard by default.

You can reuse a saved sign-in across Python, TypeScript and Rust on this computer. Personal logs require secure storage.

If a [registered application](docs/ENGINE.md#registered-applications) needs additional permissions, you decide whether to grant the requested access. Its session stays separate from your ordinary sign-in.

See the sign-in examples for [Python](python/README.md#sign-in), [TypeScript](typescript/README.md#sign-in) and [Rust](rust/README.md#sign-in).

[Sessions, service addresses and retries](docs/ENGINE.md#sign-in-and-retries)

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

To keep comparisons local, sign out with `risen-learning logout`. In Node.js, prefix the command with `npx`.

For the uses above, the engine processes submitted data without retaining it. [Account data and service logs](https://risen-learning.com/en/privacy/) are covered separately. A committed Map includes fingerprints and a salt. Someone with both can guess values from a small set. Share project files and receipts only with authorised readers. [Engine reference](docs/ENGINE.md)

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

<details><summary>Looking ahead</summary>

In these examples, you choose and start each agent. Our goal is to help teams learn which tasks they can delegate, under which conditions, and when a person should decide.

</details>

## In this repository

| Folder | What |
|---|---|
| [`python/`](python) · [`typescript/`](typescript) · [`rust/`](rust) | The SDK |
| [`core/`](core) | The tracing core, in Rust, shared by the three languages |
| [`vectors/`](vectors) | Shared test cases for the three languages |
| [`dieidos/`](dieidos) | The Dieidos Language and its compiler |
| [`plugin/`](plugin) | The dieidos plugin, for your AI tool |
| [`docs/`](docs) | Developer and data science guides, plus the engine reference |

<details><summary>Platforms and building from source</summary>

Prebuilt Python and Node packages cover Windows x64, macOS (Intel and Apple silicon) and Linux (x64 or arm64 with glibc; 2.34 or later for Node). In Node, keep npm’s optional dependencies enabled for the system keyring.

To build the Node package, install Rust 1.89 or later and run `npm install`, `npm run build:native` and `npm run build` in `typescript/`. If pip tries to build from source, see [prebuilt Python packages](docs/DEVELOPERS.md#install).

</details>

The SDK and the Dieidos Language are open source under Apache-2.0. The plugin is proprietary, for use with dieidos. The engine runs on ai.dieidos.io and its source is private.

## Research

For measured results and their limits, see [measures and reproducibility](docs/DATA-SCIENTISTS.md#measures-and-reproducibility). A separate research article, [Presence, Convergence, Emergence](https://doi.org/10.5281/zenodo.24686158), explores the ideas behind Risen Learning through a mathematical problem, the Riemann hypothesis. You do not need it to use the SDK.

Feedback: [open an issue](https://github.com/dieidos/Risen-Learning/issues), or write to contact@dieidos.io.

---

[dieidos](https://dieidos.io/en) · [Connect your assistant](https://dieidos.io/en/install?for=engineer) · [SDK library](https://risen-learning.com/en/library/) ·
Apache-2.0 ([LICENSE](LICENSE)), except `plugin/` · [Versions](VERSIONS.md) · [Security](SECURITY.md)
