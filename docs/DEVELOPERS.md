# Risen Learning — for developers

**Steer your AI agents' code. See what they skipped.**

[Shop](#the-shop) catches an access check that disappeared even though every test passed.
[Accounts](#pass-an-open-question-from-agent-a-to-agent-b) shows how a second agent can pick up an open question without asking it again.

[Install the SDK](../README.md#install) · [Run both examples](#hello-world-two-projects-eight-words) · [Check results](DATA-SCIENTISTS.md) · [Engine reference](ENGINE.md)

The Blackboard keeps a **Map** of the calls your tests observed. Save this baseline with the project so the next agent can compare changes against the same starting point.
Use `map.simulate()` to compare runs or `map.anticipate()` to preview a change without saving it.

In Shop, an agent rewrites `export()` to read orders directly. It skips `orders(user)`, the function that limits each customer to their own orders.
The tests still pass. Run `risen-learning map simulate` to see what changed.

The command comes with the package of your language: Python, Node.js or Rust. Exit code 3 means the code could not be read. The message says why.

> `contradiction: 2, to correct`
>
> `- bypassed check: export reaches rows without passing through orders (seen since the committed Map)`
>
> `- changed result: export now returns something else (seen since the committed Map)`

**What B can verify**

| Example | What B sees | What exit 0 means |
|---|---|---|
| [Shop](#pass-a-map-from-agent-a-to-agent-b) | Ada’s export includes Bob’s order (`12.5;4.0`). B restores `orders` and reruns the test against A’s Map. | The comparison goes from 1 to 0. Ada sees only `12.5`. |
| [Accounts](#pass-an-open-question-from-agent-a-to-agent-b) | B finds A’s question about the missing activity date. | The handoff succeeded. The question is still open and the account is unchanged. |

**In CI**, 0 means the observed paths match the baseline, 1 flags a problem, 2 calls for review and 3 means the comparison could not finish.
The engine’s advice does not change the exit code. [Your pipeline decides when to block](#in-your-ci-in-four-steps).
Have a person review the change before approving a new baseline. A passing comparison covers only the paths your tests exercised.

Tracing keeps source code and raw test values local. When signed in, the SDK can send a numbered call graph,
result shapes and pass/fail verdicts to the engine.

**What can B see?** In Accounts, the Map stores a fingerprint of the question. B runs the same code in the same project to recognise it and display its wording.
The local handoff needs no sign-in or plugin. An open question grants no permission. A caller label (`who`) cannot prove identity.

### Try Accounts locally

After [installation](../README.md#install), use a fresh project with Git. Run both commands from the same directory.

```bash
risen-learning hello accounts --handoff agent-a
risen-learning hello accounts --handoff agent-b
```

Run B again. Expect one open question, no duplicate and no change to the account.
Try the [TypeScript and Rust commands](#pass-an-open-question-from-agent-a-to-agent-b) or [compare the two Shop runs](../README.md#four-hello-worlds).

## In your code: eight words

<a href="../.github/assets/your-turn-dev-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../.github/assets/your-turn-dev-dark.svg">
  <img alt="Track total and export. With no country, export raises a tax question and continues. Compare the run, preview the Map without it, or list open questions. Try a rule from your own project." src="../.github/assets/your-turn-dev-light.svg" width="100%">
</picture>
</a>

**Python**

```bash
pip install risen-learning
```

```python
from risen_learning import (
    use_choice,
    use_idea,
    use_map,
)

map = use_map()  # Project Map


@use_idea
# Trace calls. Keep the result.
def total(lines):
    return round(
        sum(q * p for q, p in lines),
        2,
    )


@use_idea
def export(lines, country=None):
    if country is None:
        # Ask and continue.
        use_choice(
            "no country: "
            "which tax applies?"
        )
    return f"total;{total(lines)}"


# your tests, as usual
export([(3, 1.5), (1, 4.0)])

# Check for duplicates,
# contradictions, silos and new calls.
print(map.simulate())
# Preview without export. The Map
# stays intact.
print(map.anticipate(without=export))

# Review questions in your AI tool.
for choice in use_choice():
    print(choice)
```

**TypeScript**

```bash
npm install risen-learning
```

```ts
import {
  useChoice,
  useIdea,
  useMap
} from "risen-learning";

// Project Map
const map = useMap();

// an Idea: the function works exactly
// as before
const total = useIdea(function total(
  lines: [number, number][]
) {
  return (
    Math.round(
      lines.reduce(
        (s, [q, p]) => s + q * p,
        0
      ) * 100
    ) / 100
  );
});
const exportCsv = useIdea(
  function exportCsv(
    lines: [number, number][],
    country?: string
  ) {
    // a Choice: the code goes on
    if (country === undefined)
      useChoice(
        "no country: which tax applies?"
      );
    return `total;${total(lines)}`;
  }
);

// your tests, as usual
exportCsv([
  [3, 1.5],
  [1, 4.0]
]);

// Check for drift and new calls.
console.log(String(map.simulate()));
// the same without exportCsv? nothing
// is written
console.log(
  String(
    map.anticipate({
      without: exportCsv
    })
  )
);

// decided by a person in your AI tool
for (const choice of useChoice())
  console.log(String(choice));
```

**Rust 1.89+**

```bash
cargo add risen-learning
```

```rust
use risen_learning::{
    use_choice, use_idea, use_map,
    ChoiceRefused,
};

fn total(lines: Vec<(u32, f64)>) -> f64 {
    (lines
        .iter()
        .map(|(q, p)| f64::from(*q) * p)
        .sum::<f64>()
        * 100.0)
        .round()
        / 100.0
}

fn export(
    (lines, country): (
        Vec<(u32, f64)>,
        Option<String>,
    ),
) -> Result<String, ChoiceRefused> {
    if country.is_none() {
        // Ask and continue.
        use_choice("no country: which tax applies?")?;
    }
    // Trace calls. Keep the result.
    Ok(format!(
        "total;{}",
        use_idea(total).impact(lines)
    ))
}

fn main() {
    // Project Map
    let map = use_map();

    // your tests, as usual
    use_idea(export)
        .impact((
            vec![(3, 1.5), (1, 4.0)],
            None,
        ))
        .unwrap();

    // Check for drift and new calls.
    println!("{}", map.simulate());
    // Preview without export. The Map
    // stays intact.
    println!(
        "{}",
        map.anticipate(&[], &["export"])
    );

    // decided by a person in your AI
    // tool
    for choice in use_choice(()) {
        println!("{choice}");
    }
}
```

All three report the same two new items. Here’s an excerpt from a project named `shop` (`exportCsv` in TypeScript).

> `Simulation of shop: what changed since the committed Map`
>
> `duplicate: none`
>
> `contradiction: none`
>
> `silo: not checked. It takes a door, named in .risen-learning/doors or accepted with map --accept.`
>
> `New, to decide: 2`
>
> `- new call: export → total (new: no Map committed yet)`
>
> `- raised hand: export: no country: which tax applies? (new: no Map committed yet)`
>
> `Anticipated before an agent acts, without export (nothing is written)`
>
> `...`

**Review pending decisions.** Open your AI tool to answer the questions.

- Python · `use_choice()`
- TypeScript · `useChoice()`
- Rust · `use_choice(())`

**Ask and continue.** If this question has already been approved, the call runs. A refusal raises `ChoiceRefused` (Rust returns `Err(ChoiceRefused)`). The SDK checks the committed Map and the latest outbox. Commit the Map with `risen-learning map --save` to keep a refusal across runs. Silence from the approval service does not count as a refusal. In TypeScript, the first call after 30 seconds still follows the earlier answer while the SDK asks again.

- Python · `use_choice("…")`
- TypeScript · `useChoice("…")`
- Rust · `use_choice("…")?`

**A held function** — it runs only for a caller a person has let in (see [Approvals](#human-decisions-your-agents-can-reuse))

- Python · `use_choice(fn)`
- TypeScript · `useChoice(fn)`
- Rust · `use_choice(idea)`

**A probe on a function** — it works as before, each call is recorded (fingerprints, shapes, never a value). In Rust, an `Err` is recorded as a failed call, and comes back as it was

- Python · `use_idea(fn)`
- TypeScript · `useIdea(fn)`
- Rust · `use_idea(f)`, called with `.impact(input)`

**Inspect the Map.** Read `.lines` for Dieidos Language and `.facts` for facts. Rust uses `.lines()` and `.facts()`.

- Python · `use_map()`
- TypeScript · `useMap()`
- Rust · `use_map()`

**Compare with the committed Map.** A broken rule goes back to the agent (code 1). What is new goes to a person (code 2).
With a saved sign-in (`risen-learning login`), the SDK also asks the engine about silos, similar trials and skipped calls. It sends a
numbered graph, result shapes and verdicts, never a value or a name. In TypeScript, every `await`, even an implicit one,
sends the request. The answer is something to look at: the exit code does not change.

- Python · `map.simulate()`
- TypeScript · `map.simulate()`
- Rust · `map.simulate()`

**Preview without some runs.** The Map is redrawn without the runs you name, by their label or by a function they called.
Nothing is written. It does not predict what would break. With a saved sign-in, the engine names an earlier run to look at: one the last run looks like, or one with a call the last
run skipped. With no such run, it stays silent. It receives result shapes and verdicts. The redrawn Map stays on your machine.

- Python · `map.anticipate(only=…, without=…)`
- TypeScript · `map.anticipate({ only, without })`
- Rust · `map.anticipate(only, without)`

**Three findings in every language**

- `duplicate` — Two functions do the same work, or one runs twice for one result.
- `contradiction` — A result changes or a caller bypasses a check.
- `silo` — No observed test reaches this code.

Review findings locally before saving. A bypass blocks the save. Saving a duplicate or changed result accepts it
as the baseline and still reports exit 1 for that run. A silo marked “to look at” needs investigation.

The next simulation compares findings with local `findings.json` history. “Accepted in the Map” marks findings
you saved. “Corrected since the last simulation” marks those that disappeared without acceptance.

**What travels with the project.** `use_map()` opens the Map at the Git root. Commit `salt`, `map.json` and
`map.aimer` together. The Map records tokens and fingerprints. Names and raw values stay out of it.
Keep `last-run.json`, `verdicts.json` and `findings.json` local. TypeScript records the run on process exit
under the program’s name. Rust records it when the Map is dropped.

In Rust, a named function is known by its path; a closure reads as the function it is written in: give the functions
you want to follow a name. A build without debug assertions (`--release`) does not read the call stack above a probed
function: name your entry points, one a line, in `.risen-learning/doors`, or no silo is presented to the engine ("no
entry seen").

**Reading a simulation.** A finding that needs a fix takes priority over a new call that needs review.
An unconfirmed silo does not change the [CI exit code](#in-your-ci-in-four-steps).

## Words you'll see

<a href="../.github/assets/words-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../.github/assets/words-dark.svg">
  <img alt="Five calls and three findings. Mark a function, open the Map, and list questions for a person. Preview selected runs or compare changes. A comparison can flag a duplicate, a contradiction or a possible silo." src="../.github/assets/words-light.svg" width="100%">
</picture>
</a>

| On your screen | What it means |
|---|---|
| **Map** | the call graph your tests run, committed in `.risen-learning/` as your team's baseline |
| **Idea** | a function wrapped by `use_idea`: it works as before, and each call leaves fingerprints, never a value |
| **check** | a function every call must pass through, as an access check: a function wrapped with `use_idea` (`useIdea` in TypeScript), or named in `.risen-learning/doors`. `bypassed check`: a call reached what it guards without passing through it |
| **result** | what one test run returns. `changed result`: a test now returns something else |
| **first flow**, **first caller** | a call between two functions, or a caller of a function, that the committed Map has never seen |
| **Choice** | what waits for a person: a new call, a new caller, or a question your code asked with `use_choice("…")`; the code goes on, a person answers |
| **silo** | code nothing reaches any more: "to look at", never removed by itself |
| **precedent** | a decision a person already took at the same place in the code: it is not asked again |
| **Held** | raised by a function under approval (`use_choice(fn)`) for a caller nobody approved yet |
| **`door=`** (on a `Board`) | your team's approval service: it says whether a caller is let in |

`door=` also takes a function of your own, from a request to its answer: a held call runs only when it answers open.

## Hello World: two projects, eight words

Run Shop to check who can see an order. Run Accounts to see what happens when an account has no activity date.
[Sign in](#when-to-sign-in) for the full examples, or try the [local Accounts handoff](#pass-an-open-question-from-agent-a-to-agent-b) first.
You can also [preview the four examples](https://risen-learning.com/en/library/).

```bash
pip install "risen-learning[hello]"
# an online shop: one path moves money
risen-learning hello shop
# an account service: one path deletes
# accounts
risen-learning hello accounts
```

[Run the same examples in TypeScript or Rust](#the-hello-worlds-in-each-language).
The examples print values such as `12.5;4.0` so you can see the mistake. The Map does not store those values.

### The shop

**The situation.** An online shop: `total()` adds up an order, `orders(user)` is the access check in front of each export, and `pay()` moves money. Agents edit the code.

<a href="../.github/assets/shop-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../.github/assets/shop-dark.svg">
  <img alt="Shop. A duplicate and an export that skips orders each return 1, then 0 after correction. Ada sees 12.5 again. A new caller’s payment stays held pending a separate decision." src="../.github/assets/shop-light.svg" width="100%">
</picture>
</a>

**`use_idea`: wrap a function your team cares about. It runs exactly as before; its calls are recorded.**

```python
@use_idea
def total(lines): ...


total([(3, 1.5)])  # 4.5, as before
```

```text
total([(3, 1.5)]) → 4.5
```

**In your work:** a decorator on the functions you care about. Behaviour unchanged; each call is recorded as fingerprints (salted hashes of its inputs and outputs), never a value.

**`use_map()`: the Map, the call graph your tests run, kept in your repository. Never a value.**

```python
# Saved in .risen-learning/ at the
# root of the repository.
map = use_map()
```

> `.risen-learning/: .gitignore, findings.json, last-run.json, salt`
>
> `searched in them: 4.5, « ada », « paid » — none found`

**In your work:** a call graph built by your own test suite, kept next to your code. Its files hold fingerprints, not your data.

**`map.anticipate(without=…)`: before an agent removes a function, what your test runs would reach without it. Nothing is written.**

```python
print(map.anticipate(without=total))
```

> `Anticipated before an agent acts, without total (nothing is written)`
>
> `Ideas (passages): pay (1)`
>
> `Flows: none`

**In your work:** before you, or an agent, delete or move a function.

**An agent redoes a function you already have: code 1, and the agent keeps one.**

```python
# an agent's copy of total()
line_sum = use_idea(line_sum)
# 1; once the agent keeps total()
# alone, 0
map.simulate().code
```

> `an agent adds line_sum(), which answers like total():`
>
> `duplicate: 1, to correct`
>
> `- duplicate: line_sum and total give the same results (seen: no Map committed yet)`
>
> `code 1`

**In your work:** two functions that return the same results for the same inputs: the copy is flagged, and the agent removes it. `map.simulate()` is your CI's check against the committed graph: 0 nothing to do, 1 the agent fixes it, 2 a person decides, 3 the code was not read.

**A contradiction is caught, even if tests pass: an agent goes round the access check. Code 1.**

```python
# the access check
orders = use_idea(orders)
# the agent's change: export() reads
# rows() itself, not orders(user)
# bypassed check, code 1
map.simulate().contradiction
```

> `an agent rewrites export() to read the store itself; nothing fails:`
>
> `export('ada') was '12.5', is now '12.5;4.0' — bob's order, in ada's export`
>
> `contradiction: 2, to correct`
>
> `- bypassed check: export reaches rows without passing through orders (seen since the committed Map)`
>
> `- changed result: export now returns something else (seen since the committed Map)`
>
> `code 1`
>
> `orders restored: export('ada') = '12.5', no contradiction (code 0). Same Map.`

**In your work:** a required function was skipped, or a test now returns something else. Every test passes, CI fails, and the message tells the agent what to fix. A function wrapped with `use_idea` guards the functions that run inside it: reaching them without passing through it is a bypassed check.

**`use_choice(fn)`: a function under approval. A new caller is Held, and a decision waits.**

```python
pay = use_choice(pay)
with Board(
    "pay-team",
    root=".",
    who="agent-a",
):
    # Held: a decision waits
    pay("ada", 10)
```

> `agent-a: pay('ada', 10) → Held: no approval service (door=)`
>
> `first_caller pending — new caller: agent-a runs pay (new: no Map committed yet)`

**In your work:** an approval gate on a sensitive function. An unapproved caller gets `Held`, and the decision waits as a Choice.

**An agent adds a new call to it, a new call: code 2. A person approves the call, not the code.**

```python
def refund(user, amount):
    # New call from inside the project.
    return pay(user, -amount)


# 2, until a person runs
# `risen-learning map --save`
map.simulate().code
```

> `an agent adds refund(), which calls pay() from inside:`
>
> `agent-a: pay('ada', 10) → Held: no approval service (door=)`
>
> `agent-a: refund('ada', 2) → paid -2 to ada`
>
> `map.simulate() against the committed graph:`
>
> `New, to decide: 2`
>
> `- new call: refund → pay (new since the committed Map)`
>
> `- new caller: agent-a runs refund (new since the committed Map)`
>
> `code 2`
>
> `a person approves: risen-learning map --save, committed; map.simulate():`
>
> `code 0`

**In your work:** a new edge in the call graph. CI exits 2; a person reviews that one line, then commits the new baseline.

### The account service

**The situation.** An account service: `find()` is the access check in front of each contact; `to_close()` picks the inactive accounts and `close()` closes one, then a cleanup deletes them. Agents edit the code.

The ordinary walkthrough uses the online engine for code analysis. For the separate
[local handoff](#pass-an-open-question-from-agent-a-to-agent-b), run A first, then B from the same directory.

```bash
risen-learning hello accounts --handoff agent-a
risen-learning hello accounts --handoff agent-b
```

<a href="../.github/assets/accounts-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../.github/assets/accounts-dark.svg">
  <img alt="Accounts with --handoff. A saves a question on the Blackboard. B checks the same Map. One question stays open and the account is unchanged." src="../.github/assets/accounts-light.svg" width="100%">
</picture>
</a>

**`use_choice("…")`: where an agent would guess, the code asks a person; it goes on, and the question waits as a Choice.**

```python
if (
    account.get("inactive_days")
    is None
):
    use_choice(
        "no activity date: "
        "close the account or keep it?"
    )
```

> `waits: raised hand: to_close: no activity date: close the account or keep it? (new: no Map committed yet)`

**In your work:** instead of guessing, the code records a question for a person, and carries on.

**`silo`: code nothing reaches any more. To look at, never removed by itself.**

```python
# nothing calls migrate_v1() any more
# (index.scip: who calls whom)
# silo: to look at, code 0
replayed = map.simulate()
# proven by the engine: code 1
replayed.prove(client)
```

> `migrate_v1() → old_schema(): the old migration, called by nothing since the move`
>
> `silo: 1 to look at, not proven: nothing is taken out`
>
> `code 0: to look at, nothing closes`
>
> `the engine proves it (only numbers cross):`
>
> `silo: 1 proven by the engine, to take out`
>
> `code 1`

**In your work:** dead code. `index.scip` is the code index (who calls whom) that `risen-learning map` builds; `prove(client)` asks the hosted engine to prove nothing reaches it, and only counts are sent, never code. Proven, it is marked to take out; a person or the agent takes it out. With a sign-in kept on this machine, `map.simulate()` asks the same on its own, once, and says the proof; only `prove(client)`, asked by hand, turns it into code 1.

Both examples have three scenes. In Python, Accounts also shows how to focus on one function with `use_map(focus=…)` and trace calls during tests with `pytest --probes`.

## In your CI, in four steps

<a href="../.github/assets/loop-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../.github/assets/loop-dark.svg">
  <img alt="A CI comparison returns 1 for a correction, 2 for review, 3 for unreadable code or 0 to continue. Saving the Map records a baseline and grants no right to pay." src="../.github/assets/loop-light.svg" width="100%">
</picture>
</a>

1. Wrap the functions that matter, an access check or a payment, with `use_idea` (`useIdea` in TypeScript). They work exactly as before.
   Wrap the check, not the store it protects.
2. Run your tests under the probes: `pytest --probes` in Python; in TypeScript and Rust, run them with `useMap()` / `use_map()` open. The SDK records the call graph your tests run: who calls whom, with fingerprints of inputs and outputs,
   never a value.
3. Commit that graph as your baseline: `risen-learning map --save`, then commit `.risen-learning/`.
4. In CI, on each change: run your tests under the probes, then `risen-learning map simulate`. The exit code says what to do:

| Exit | What happened | Who acts |
|---|---|---|
| 0 | nothing changed in the structure | nobody |
| 1 | an agent duplicated a function, went round a required function (an access check, say), or changed what a test returns | the agent fixes it, from the message. `risen-learning map --save` refuses a bypassed check: it writes nothing, names each one and exits 1, until the code is fixed. A changed result or a duplicate can be saved: keep `risen-learning map --save` for a person, and review changes to `.risen-learning/`. |
| 2 | a new call appeared in the graph | a person approves it, then commits the new baseline (`risen-learning map --save`) |
| 3 | the SDK could not read the code, the Map or a complete test run | Follow the diagnostic. Rebuild a stale index, restore missing Map files from the same commit, or rerun interrupted tests under the probes. |

Exit 0 means the run matches the approved baseline. Your CI must run step 4 and require it to pass to block a merge.
A save with a pending decision records the Map and exits with 2. The decision stays open.

## Recover a Map or a test run

| What you see | What to do |
|---|---|
| Another save is in progress | Wait for it to finish, then retry. |
| `ACTS_MOVED` after another agent saved | Your save wrote nothing. Run your tests again before saving. The last local run may belong to the other agent. |
| Missing or unreadable `map.json` or `salt` (exit 3) | For a Git conflict, [merge the Maps](#merge-two-maps). Otherwise restore all three Map files from the same good commit. |
| Only `map.aimer` is missing | Run `risen-learning map --save` to rebuild it. |
| A write stopped while replacing test verdicts | Both `risen-learning map` and `risen-learning map --save` exit with 3. Rerun the tests under the probes before retrying. |
| The drive does not support file locks | Use one writer at a time. The SDK keeps the run, reads its verdicts as unknown and withholds them from the engine. |

## Merge two Maps

Two branches that each saved the Map can conflict on `map.json` and `map.aimer`. Git keeps both sides. Do not edit these
files by hand. If git reports no conflict on them, skip step 2: your test run shows what the merged code gives.

1. Resolve the conflicts in your code.
2. Run `risen-learning map --save`. It reads the common ancestor and both branches from Git, without using the
   last local test run. It counts shared observations once and keeps changes made on just one side.
   If both sides changed the same result differently, it reports the conflict count and exits with 1.
   The next run compares against the original result, if there was one. Neither conflicting result becomes the baseline.
3. Run your tests again, then `risen-learning map simulate`. Check that the merged code gives the results you want:
   they can differ from both branches. Then run `risen-learning map --save`.
4. Add `.risen-learning/` and commit the merge.

If `salt` is in conflict too, each branch had started its own Map. Two salts cannot be joined: keep one side with
`git checkout --ours -- .risen-learning/`, then follow steps 3 and 4. Your tests add the other side's functions.

## CI recipes by language

The job fails on exit 1, 2 or 3. `.risen-learning/` must be committed (step 3): without a baseline, everything is new, and the run asks for a person.

### Python

```yaml
# .github/workflows/risen-learning.yml
name: risen-learning
on: pull_request
jobs:
  map:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-python@v5
        with: { python-version: "3.12" }
      # Add project dependencies
      # before running the tests.
      - run: pip install risen-learning
      - run: pytest --probes
      # exit 1, 2 or 3 fails the job
      - run: risen-learning map simulate
```

### TypeScript

```yaml
# .github/workflows/risen-learning.yml
name: risen-learning
on: pull_request
jobs:
  map:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with: { node-version: 20 }
      - run: npm ci
      # each run under useMap() is kept
      # in .risen-learning/
      - run: npm test
      # exit 1, 2 or 3 fails the job
      - run: >-
          npx risen-learning
          map simulate
```

Add `risen-learning` to your development dependencies: `npx` then runs the command of that version. In your tests, call
`useMap()` once, at the top of the test file or of a setup file your runner loads first; the run is kept in
`.risen-learning/` when the process exits.

### Rust

```yaml
# .github/workflows/risen-learning.yml
name: risen-learning
on: pull_request
jobs:
  map:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      # reads your Rust code
      - run: >-
          rustup component add
          rust-analyzer
      - run: >-
          cargo install
          risen-learning
      # each run under use_map() is
      # kept in .risen-learning/
      - run: cargo test
        env:
          RUSTFLAGS: >-
            -C instrument-coverage
      # exit 1, 2 or 3 fails the job
      - run: risen-learning map simulate
```

Take `risen-learning` with its `observe` feature (`cargo add risen-learning --features observe`). Build with
`RUSTFLAGS="-C instrument-coverage"` whenever `observe` is enabled. Without it, linking fails. Without both, a skipped
access check is not seen. The instrumented build writes `*.profraw` files: add them to `.gitignore`.

## Install

```bash
# Python 3.12+
pip install risen-learning
# Node 20+
npm i risen-learning
# Rust 1.89+: the library,
# then the command
cargo add risen-learning
cargo install risen-learning \
  --features secure-store
```

If no prebuilt package is available, pip may try to compile the SDK with Rust.
To require a prebuilt package, use `python -m pip install --only-binary=risen-learning risen-learning`.

Each package provides `risen-learning map`. The Python and npm packages include the compiled core. [What each one needs to read your code](#at-the-terminal-one-command)

### When to sign in

No account to map your code or gate your CI. Sign in, with Google or Microsoft, to ask your team for an approval, to have a silo proven, or to keep signed results. [Sign in](../README.md#sign-in)

Without a secure store, `Client.login()` keeps your session in memory. Personal trails still require a secure store.

## The Hello Worlds in each language

Install Git and choose one language. On first use, follow the sign-in prompt with Google or Microsoft. For an offline handoff, [try Accounts locally](#try-accounts-locally).

### Python

Use Python 3.12+ in a fresh virtual environment. The examples include pytest for Accounts.

```bash
pip install "risen-learning[hello]"
# an online shop: one path moves money
risen-learning hello shop
# an account service: one path deletes
# accounts
risen-learning hello accounts
```

Each project shows the code and its output. The online check sends a numbered graph to ai.dieidos.io. With a saved sign-in, simulations can also send result shapes and trial verdicts. `hello_dev_world.py` contains the shared steps. The shop wraps `pay` with `pay = use_choice(pay)`: a new
caller is held. When an agent adds `refund()`, which calls `pay()` from
inside, the call runs, since only the entry call is gated; the replay shows the new call as exit 2, for a person to
approve with `risen-learning map --save`. The account service shows a `use_choice("…")` where an agent would guess,
`delete_account` under approval, and `pytest --probes`. The test
suite plays both, and their base.

### TypeScript

Use Node.js 20+ in a fresh project.

```bash
npm i risen-learning
npx risen-learning hello shop
npx risen-learning hello accounts
```

From a checkout of the repository, run `test/hello_dev_shop.ts` or `test/hello_dev_accounts.ts` to see the code and output side by side.
Both use `test/hello_dev_world.ts` for the shared steps. The online check sends a numbered graph. Signed-in simulations can also send result shapes and test verdicts.

### Rust

Use Rust 1.89 or later from the unpacked crate or the repository’s `rust/` directory. Run these commands in Bash. For PowerShell, see [Rust setup](../rust/README.md#powershell).

```bash
RUSTFLAGS="-C instrument-coverage" \
  cargo run \
  --example hello_dev_shop \
  --features secure-store,observe
RUSTFLAGS="-C instrument-coverage" \
  cargo run \
  --example hello_dev_accounts \
  --features secure-store,observe
```

The Rust examples share the setup in `examples/hello_dev_world.rs`. Keep the coverage flag in both commands so the Map can detect a skipped call.
The online check sends a numbered graph. Signed-in simulations can also send result shapes and test verdicts.

To [record evaluation results](DATA-SCIENTISTS.md), you can use a log without wrapping any functions.

## What it is

Mark a function with `use_idea`. The SDK records fingerprints of what your tests observe. Raw inputs and outputs stay local.
Open the Map with `use_map` and compare it with the version your team approved using `map.simulate()`.

Use `use_choice` to ask a question or protect a specific operation. A question can remain open while the program continues.
Recorded human decisions apply to a specific caller. A new caller needs approval to pay.

## At the terminal: one command

No account needed. The command reads the code and never runs it. It comes with each package: `risen-learning` in Python and Rust, `npx risen-learning` in Node.js.

| Your code | What reads it |
|---|---|
| Python | The Python package alone. From npm or Rust, an indexer that needs Node.js 20+. |
| TypeScript, JavaScript | An indexer that needs Node.js 20+. |
| Rust | `rust-analyzer`: `rustup component add rust-analyzer`. |

The first time, `map` downloads the Node.js indexers from npm and keeps them in your user folder. `rust-analyzer` may ask Cargo to download the project’s dependencies. If the project sets the address of a registry itself, `map` does not read it and gives you the command to run.

```bash
# the Map, the doors the code proposes,
# the simulation, the Choices
risen-learning map path/to/your/project
# the doors proposed become doors (or a
# folder's: --accept src/)
risen-learning map --accept
# what is seen now becomes the
# committed Map: commit
# .risen-learning/
risen-learning map --save
# the simulation alone, with its exit
# code (0, 1, 2, 3)
risen-learning map simulate
# the last run's tests, without those
# export ran in
risen-learning map anticipate --without export
```

It finds each code root of the folder (never what is fetched) and proposes your doors from the code alone
(`--refuse file:function` or `--refuse folder/` refuses for good; `--list` gives each). Duplicates and contradictions
need test runs under the probes: without one, the simulation says "not checked", which closes nothing.

## Your tests, under the probes (Python)

```bash
# each test is one run; the simulation
# after the tests' summary
pytest --probes
# then: what the test runs show becomes
# the committed Map
risen-learning map --save
# a green run fails when the simulation
# does not hold (index the code first:
# risen-learning map)
pytest --probes=check
```

The plugin comes with the package (entry point `pytest11`) and does nothing until `--probes` is given. It watches the
functions under `use_idea`, and keeps `.risen-learning/` at the root of the git repository, as `use_map()` does (it says
so when pytest's root is another folder); the team's name is the `risen_learning_team` ini option, else that root folder's name.
The repository is the one of pytest's root: in a repository nested in another, add a `pytest.ini`.

pytest knows `--probes` only where `risen-learning` is installed, in the Python that runs pytest; otherwise it says `unrecognized arguments: --probes`. From a clone: `pip install ./python` (it builds the tracing core: Rust needed), or, without installing, `python core/build_bindings.py` (Rust needed) then `pytest -p risen_learning.pytest_plugin --probes` with `python/` on `PYTHONPATH`.

## Local handoffs on the Blackboard

### Pass a Map from agent A to agent B

In a fresh directory, run the Shop example with `--handoff agent-a`, then with `--handoff agent-b`.
For Rust, insert `--` before the flag. Keep the same language and directory.
A saves the reference Map. B runs a revision that skips the orders check and detects the bypass.
B sees `12.5;4.0` in Ada’s export, restores `orders` and runs it again. The same Map first returns code 1,
then code 0 when Ada sees only `12.5`. The demo checks the saved Map byte for byte.
The ordinary Shop run also shows a direct payment held with a pending `first_caller`.
Saving the Map grants no payment permission. Even if a teammate authorizes A, B still needs its own permission.
No payment is made. You can try this with a personal account.

### Pass an open question from agent A to agent B

Use a fresh directory, then keep the same language and project. The two roles share only the local
Blackboard. Neither needs a team account, a plugin or an online sign-in.

Choose one language. Run the first command as A and the second as B.

**Python**

```bash
risen-learning hello accounts --handoff agent-a
risen-learning hello accounts --handoff agent-b
```

**Node**

```bash
npx risen-learning hello accounts --handoff agent-a
npx risen-learning hello accounts --handoff agent-b
```

**Rust** · From the unpacked crate or `rust/` in Bash

```bash
RUSTFLAGS="-C instrument-coverage" \
  cargo run \
  --example hello_dev_accounts \
  --features secure-store,observe \
  -- --handoff agent-a
RUSTFLAGS="-C instrument-coverage" \
  cargo run \
  --example hello_dev_accounts \
  --features secure-store,observe \
  -- --handoff agent-b
```

1. With no activity date, A calls `use_choice` and saves the open question on the Map.
2. B replays the check against that Map. The call still raises a hand, but there are zero new questions.
   The same question remains open. B displays the wording from the code only after matching its
   fingerprint. B does not close the account or write over A’s Map.
3. Run B again. You get the same result. A missing or mismatched reference stops the handoff.

> `agent-a: No activity date. Keep the account open? Saved one open question on the Blackboard.`
>
> `agent-b: found A's question on the Blackboard. No activity date. Keep the account open? No duplicate. Decision pending. Account unchanged.`

Exit 0 confirms the handoff. The Map never grants permission. The three files used for replay are
`.risen-learning/salt`, `map.json` and `map.aimer` in the same directory. The caller labels are declared
by the code. Authentication and authorisation for sensitive actions are separate concerns.

## Human decisions your agents can reuse

A recorded approval applies to one caller. Another agent needs its own. Both local handoffs work without the team plugin.
To ask the team on the Wall, use the dieidos plugin. One person confirms the post and another decides.

### Hold a payment for a new caller

**Python**

```python
from risen_learning import (
    Board,
    Client,
    Held,
    use_choice,
)

# held: it runs only for a caller a
# person has let in
pay = use_choice(pay)

# your team's account: the consent
# page names the team
rl = Client.login()
with Board(
    "my-team",
    root=".",
    who="agent-a",
    door=rl,
) as board:
    try:
        # a new caller: held, its
        # Choice opens
        pay(10)
    except Held as why:
        print(why)
    # .risen-learning/outbox.json: the
    # Choices, without any name

    board.save_outbox()
```

**TypeScript**

```ts
import {
  AsyncClient,
  Board,
  Held,
  useChoice,
  useIdea
} from "risen-learning";

// held until a person lets the caller
// in
const pay = useChoice(
  useIdea(function pay(amount: number) {
    return `paid ${amount}`;
  })
);

const rl = await AsyncClient.login();
const team = new Board("my-team", {
  root: ".",
  who: "agent-a",
  door: rl
});
await team.admit(pay);
// a new caller: held, its Choice opens
try {
  team.run(() => pay(10));
} catch (e) {
  if (e instanceof Held)
    console.log(e.message);
  else throw e;
}
team.saveOutbox();
```

**Rust**

```rust
use risen_learning::{
    use_choice, use_idea, Board,
    Client,
};

fn pay(amount: u32) -> String {
    format!("paid {amount}")
}

// held until a person lets the caller
// in
let pay = use_choice(use_idea(pay));
// your team's account
let rl = std::sync::Mutex::new(
    Client::login(None, None)?,
);
let team = Board::open(
    "my-team",
    ".",
    Some("agent-a"),
    None,
    None,
)?
.door(move |req| {
    rl.lock()
        .unwrap()
        .request(req.clone(), None)
        .map_err(|e| e.to_string())
});
// a new caller: held, its Choice opens
let held =
    std::panic::catch_unwind(|| {
        team.run(|| pay.impact(10))
    });
// the panic says why: `held: …`
assert!(held.is_err());
// .risen-learning/outbox.json, without
// any name
team.save_outbox(false)?;
```

Calls that require approval raise `Held` until a teammate other than the author approves them. In Rust, `impact` panics with the reason (`held: …`) before running the function.

Use the dieidos plugin in your AI tool to post the Choices from the outbox. A teammate other than the author reviews each one. Once approval is sealed, retry the same call. The SDK asks again after 30 seconds, so a withdrawal can take that long to apply. In TypeScript, call `await board.admit(fn)` first. If the Map is closed, the approval service is unavailable, or the reviewer declines or has yet to respond, the call stays on hold.

Only external calls trigger an approval check. If another instrumented function in your code calls the protected function, it runs without a separate check.

Use `Board` to configure the team name, caller and approval service. To inspect the Map around an Idea, use `use_map(focus=fn)` in Python or `useMap({ focus: fn })` in TypeScript. Use `at` for an earlier revision, `level` for function-level detail and `change` to inspect a change. Rust provides `draw`, `map_of`, `map_around` and `map_at`.

**Testing a function that requires approval.** Pass a test double that returns "open" as `door=` only in the test that needs it. An environment variable or global test mode could accidentally bypass approval in production.

```python
from risen_learning import Board


# the approval service, stood in:
# every caller is let in
def open_door(request):
    return {
        "ideas": {
            "test": {"open": True}
        }
    }


def test_pay():
    with Board(
        "my-team",
        root=".",
        who="tests",
        door=open_door,
    ):
        assert (
            pay("ada", 10)
            == "paid 10 to ada"
        )
```

```ts
import { Board } from "risen-learning";

// the approval service, stood in
const openDoor = async () => ({
  ideas: { test: { open: true } }
});
const board = new Board("my-team", {
  root: ".",
  who: "tests",
  door: openDoor
});
// asks the approval service, before
// the call
await board.admit(pay);
board.run(() => pay(10));
```

```rust
// cargo add serde_json
use risen_learning::Board;

// stood in
let open_door =
    |_: &serde_json::Value| {
        Ok(
            serde_json::json!({"ideas": {"test": {"open": true}}}),
        )
    };
let board = Board::open(
    "my-team",
    ".",
    Some("tests"),
    None,
    None,
)?
.door(open_door);
```

**What the hold does not see.** It holds calls through the name `pay` once wrapped. Another reference to the
original function goes round it: `raw_pay = pay`, kept before `pay = use_choice(pay)`, runs without anyone's yes. It
is seen only when the call passes through a wrapped function.

## ai.dieidos.io and the errors

See the [engine reference](ENGINE.md) for what leaves your machine, how to interpret a response and what to do when a request fails.

## What it does not see

- Code your tests never run is reported as "not checked", never as "fine".
- A function under approval holds only the call from outside: called by another probed function of your code, it runs without a yes, and the new call shows up as exit 2, for a person to approve.
- It holds calls through the wrapped name. Another reference kept before wrapping goes round it: `raw_pay = pay`, kept before `pay = use_choice(pay)`, runs without anyone's yes; it is seen only when the call passes through a wrapped function.
- `who=` is declared by your code, not authenticated.
- In Rust, a function skipped by an agent is seen only in a build instrumented for coverage: `RUSTFLAGS="-C instrument-coverage" cargo test --features observe`.
- Fingerprints are salted hashes, and the salt is committed with the Map: whoever reads the repository can test a guess against a fingerprint, so a value from a small set (a flag, a country code) is not hidden from them.
- The first time, `risen-learning map` downloads the indexers it needs from npm: that step needs the network. Python code read by the Python package needs none.
- The Hello Worlds do not demonstrate the code indexer (they write its index by hand), a teammate’s approval and what follows it, or the plugin carrying pending decisions to your AI tool.
