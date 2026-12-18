# Risen Learning SDK

**A shared Blackboard for AI agents**

One agent starts. Another takes over. You stay in control.

[Try four Hello Worlds](#four-hello-worlds) in one run. To test a handoff, [start A, then B](#run-the-two-roles-separately). The Blackboard connects their work. For code, they use the same project Map. For evaluations, B signs in to check the receipt without access to A’s log.

| Example | Agent A | Agent B |
|---|---|---|
| [Shop](docs/DEVELOPERS.md#the-shop) | Saves the Map of calls seen in tests. | Restores the access check. Ada sees only `12.5` again. Same Map, exit code 1 → 0. |
| [Accounts](docs/DEVELOPERS.md#pass-an-open-question-from-agent-a-to-agent-b) | Flags a missing activity date. | Finds the same question. Exit 0 confirms the handoff. The question and account stay open. |
| [Iris](docs/DATA-SCIENTISTS.md#create-an-iris-and-check-the-prediction) | Signs the corrected results. | Verifies `iris-receipt.json`. Four flowers count. The guess does not. |
| [HAR](docs/DATA-SCIENTISTS.md#find-the-day-that-needs-review) | Signs results for simulated movements. | Verifies `har-receipt.json`. The receipt identifies days to review, not individual recordings. |

**Review code** with the [developer guide](docs/DEVELOPERS.md). **Check results** with the [data science guide](docs/DATA-SCIENTISTS.md).
For responses, data sent and errors, see the [engine reference](docs/ENGINE.md).

<a href=".github/assets/package-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/package-dark.svg">
  <img alt="Start on the Blackboard. Install risen-learning, then run Shop and Accounts to review code, or Iris and HAR to check results and share signed receipts. Try your own rule or dataset next." src=".github/assets/package-light.svg" width="100%">
</picture>
</a>

## Install

Choose one language. For the full run, start in a fresh directory with Git installed. On first use, follow the sign-in prompt and use Google or Microsoft. Iris and HAR need an unlocked system credential store. On Linux, use a desktop session with Secret Service.

Prebuilt Python and Node packages cover Windows x64, macOS (Intel and Apple silicon) and Linux (x64 or arm64 with glibc; 2.34 or later for Node).

### Four Hello Worlds

**Python 3.12+** · Use a fresh virtual environment. For the library alone, run `pip install risen-learning`. The examples also need pytest and NumPy.

```bash
pip install "risen-learning[hello]"
risen-learning hello
```

The summary lists all four results. Any failure gives a nonzero exit code.
Run one language at a time per account. If you see `GAME_BUSY`, wait for the other run to finish, then retry only the failed example.

**Try just one** or [run Accounts locally without signing in](docs/DEVELOPERS.md#try-accounts-locally).

```bash
risen-learning hello shop
risen-learning hello accounts
risen-learning hello iris
risen-learning hello har
```

**Bonus** · Draw an iris offline with `risen-learning hello iris --draw`.

<details><summary>TypeScript · Node.js 20+</summary>

Keep npm’s optional dependencies enabled for the system keyring.

```bash
npm install risen-learning
npx risen-learning hello
```

To run just one example, choose a command below.

```bash
npx risen-learning hello shop
npx risen-learning hello accounts
npx risen-learning hello iris
npx risen-learning hello har
```

To build from source, install Rust 1.89 or later and run `npm install`, `npm run build:native` and `npm run build` in `typescript/`.

</details>

<details><summary>Rust · Cargo</summary>

To add the library to your project, run `cargo add risen-learning`. To run the examples, use Rust 1.89 or later from the unpacked crate or from `rust/` in a full checkout. Keep the full `examples/` directory. The first run compiles the examples and can take several minutes.

On Linux, the examples also need the D-Bus development files: `sudo apt install libdbus-1-dev pkg-config` (Debian, Ubuntu) or `sudo dnf install dbus-devel pkgconf-pkg-config` (Fedora).

```bash
cargo run --example hello
```

For individual examples, see the guides below.

- [Shop and Accounts](docs/DEVELOPERS.md#the-hello-worlds-in-each-language)
- [Iris and HAR](docs/DATA-SCIENTISTS.md#hello-world-two-datasets-four-gestures)

</details>

If pip tries to build from source, see [prebuilt Python packages](docs/DEVELOPERS.md#install).

### Run the two roles separately

Start A in a fresh demo directory, then run B there using the same language. B checks each receipt in a separate temporary directory. Both roles can use the same signed-in account on one machine.

<details><summary>All four handoffs · choose your language</summary>

**Python**

```bash
risen-learning hello all --handoff agent-a
risen-learning hello all --handoff agent-b
```

**TypeScript**

```bash
npx risen-learning hello all --handoff agent-a
npx risen-learning hello all --handoff agent-b
```

**Rust** · From the unpacked crate or `rust/`

```bash
cargo run --example hello -- --handoff agent-a
cargo run --example hello -- --handoff agent-b
```

</details>

**For an individual handoff**, choose one example below.

For **Shop and Accounts**, keep the same project, working directory and language. The handoff runs locally.
A saved Map gives no permission to pay or close an account.

For **Iris and HAR**, A sends only the receipt to an authorised reader. B signs in and runs the check in a clean working directory with the SDK installed.
For Rust, use a separate unpacked crate or checkout. The two agents may use different languages.
B verifies the signer and checks that a changed copy fails. The signature cannot certify the dataset or the quality of the model.

<details><summary>Python · A and B</summary>

```bash
# Shop
risen-learning hello shop --handoff agent-a
risen-learning hello shop --handoff agent-b

# Accounts
risen-learning hello accounts --handoff agent-a
risen-learning hello accounts --handoff agent-b

# Iris
risen-learning hello iris --handoff agent-a
# Give iris-receipt.json to B. Run the
# next command in B’s directory.
risen-learning hello iris --handoff agent-b

# HAR
risen-learning hello har --handoff agent-a
# Give har-receipt.json to B. Run the
# next command in B’s directory.
risen-learning hello har --handoff agent-b
```

</details>

<details><summary>TypeScript (Node.js) · A and B</summary>

```bash
# Shop
npx risen-learning hello shop --handoff agent-a
npx risen-learning hello shop --handoff agent-b

# Accounts
npx risen-learning hello accounts --handoff agent-a
npx risen-learning hello accounts --handoff agent-b

# Iris
npx risen-learning hello iris --handoff agent-a
# Give iris-receipt.json to B. Run the
# next command in B’s directory.
npx risen-learning hello iris --handoff agent-b

# HAR
npx risen-learning hello har --handoff agent-a
# Give har-receipt.json to B. Run the
# next command in B’s directory.
npx risen-learning hello har --handoff agent-b
```

</details>

<details><summary>Rust · A and B</summary>

Run these commands in Bash, from the unpacked crate or `rust/`. Shop and Accounts need an instrumented build to see which functions ran.

```bash
# Shop
RUSTFLAGS="-C instrument-coverage" \
  cargo run --example hello_dev_shop \
    --features secure-store,observe \
    -- --handoff agent-a
RUSTFLAGS="-C instrument-coverage" \
  cargo run --example hello_dev_shop \
    --features secure-store,observe \
    -- --handoff agent-b

# Accounts
RUSTFLAGS="-C instrument-coverage" \
  cargo run --example hello_dev_accounts \
    --features secure-store,observe \
    -- --handoff agent-a
RUSTFLAGS="-C instrument-coverage" \
  cargo run --example hello_dev_accounts \
    --features secure-store,observe \
    -- --handoff agent-b

# Iris
cargo run --example hello_dts_iris \
    --features secure-store \
    -- --handoff agent-a
# Give iris-receipt.json to B. Run the
# next command in B’s directory.
cargo run --example hello_dts_iris \
    --features secure-store \
    -- --handoff agent-b

# HAR
cargo run --example hello_dts_har \
    --features secure-store \
    -- --handoff agent-a
# Give har-receipt.json to B. Run the
# next command in B’s directory.
cargo run --example hello_dts_har \
    --features secure-store \
    -- --handoff agent-b
```

</details>

More on [the local handoffs](docs/DEVELOPERS.md#local-handoffs-on-the-blackboard) and [receipt verification](docs/DATA-SCIENTISTS.md#let-another-agent-verify-the-receipt).

**Four Hello Worlds. Invent the fifth.** Change the rule in Shop or try your own measurements in Iris.
Which decisions should a person make? What can another agent verify?

## For developers

Compare the calls your tests observed with the Map saved in the project. [Run the check in CI](docs/DEVELOPERS.md#in-your-ci-in-four-steps) without signing in.

Shop uses the native SDK in each language. The separate `risen-learning map` command requires the Python package, even when launched from Node.

| Exit code | What to do |
|---|---|
| 0 | Continue. The run matches the approved Map. Other bugs may still exist. |
| 1 | Check for a duplicate or a change in behaviour. Fix the code and rerun. |
| 2 | Ask a person to review a new call. |
| 3 | Resolve the problem that prevented the comparison. |

Review changes to `.risen-learning/` like code. Running `risen-learning map --save` approves a new baseline. It accepts duplicates and changed results too. Only a bypassed check is refused.

With a saved sign-in, `map.simulate()` can send a numbered graph, result shapes and test verdicts.
`map.anticipate()` can send those summaries and redraws the Map locally. Neither sends code, names or raw values.
The SDK skips the entire game request above 32 trials or 256 steps.
In TypeScript, every `await`, including an implicit one, can trigger the request. Automatic advice leaves the CI exit code unchanged.

**Duplicated logic.** Two functions under `use_idea` that give the same results on every input your tests gave both.
An agent adds `line_sum()`, which answers like `total()`. Your CI fails:

```python
from risen_learning import (
    use_idea,
    use_map,
)

map = use_map()
# Only wrapped functions are compared.
# Here line_sum copies total.
line_sum = use_idea(line_sum)
map.simulate()
```
> `duplicate: 1, to correct`
>
> `- duplicate: line_sum and total give the same results (seen: no Map committed yet)`
>
> `code 1`

**A skipped access check.** The agent rewrites `export()` to read the store itself. Every test passes; your CI
fails:

```python
# Track the access check.
orders = use_idea(orders)
map.simulate()
```
> `contradiction: 2, to correct`
>
> `- bypassed check: export reaches rows without passing through orders (seen since the committed Map)`
>
> `- changed result: export now returns something else (seen since the committed Map)`
>
> `code 1`

**Unreachable code.** Code nothing calls any more is flagged as a silo, shown to you, never removed by itself:

```python
replayed = map.simulate()
```
> `silo: 1 to look at, not proven: nothing is taken out`
>
> `code 0: to look at, nothing closes`

Signed in, `map.simulate()` asks ai.dieidos.io to prove it, and says the proof; the code stays 0 until you ask by hand,
`replayed.prove(client)` (`client = Client.login()`), which makes it 1. Only numbers cross.

**A new caller of a payment.** Put `pay()` under approval: a direct call from a new caller waits for approval:

```python
pay = use_choice(pay)
pay("ada", 10)
```
```
pay('ada', 10) → Held
```

The full tour, word by word, signed in to ai.dieidos.io: an online shop, where one path moves
money (`risen-learning hello shop`), and an account service, where one path deletes accounts
(`risen-learning hello accounts`). They, the terminal, the CI recipe and each language:
[docs/DEVELOPERS.md](docs/DEVELOPERS.md#hello-world-two-projects-eight-words).

## For data scientists

An agent reruns your evaluation and the score changes. Read your log as a table. Preview the score without selected cases.
Add a correction without erasing the original. Request a signed receipt with `decide()`. Another agent can check it with `decide(receipt=…)`.

**Try your own evaluation.** Run `python examples/your_turn.py` from the repository’s `python/` directory. The script and its data loader require the checkout.
The example counts 13 correct answers in 15 trials. With 1 for a match and −1 for an error, the signed mean is 11/15.
The script uses pandas and the Arrow extra. The CSV version below uses the base package.

```python
from examples import iris_data
from risen_learning import Client

# Take 15 of Fisher's 150 irises.
flowers = iris_data.measures()[::10]
rl = Client.login(session="your-turn")
results = rl.trail("1nn-iris")
# Predict from the nearest of the
# other 14 flowers.
for i, (cm, species) in enumerate(
    flowers
):
    others = (
        flowers[:i] + flowers[i + 1 :]
    )
    nearest = min(
        others,
        key=lambda o: sum(
            (a - b) ** 2
            for a, b in zip(o[0], cm)
        ),
    )
    results.write(
        outcome=1
        if nearest[1] == species
        else -1,
        confidence=1.0,
    )
results.read().to_csv("your_turn.csv")
# Read without the first five results.
# The log stays unchanged.
results.read(omissions=range(5))
receipt = results.decide()["receipt"]
results.decide(receipt=receipt)[
    "verified"
]
```

**Correct a result without losing its history.** `results.decide(erratum=(3, 1))`; line 3 stays written.

The full tour: an iris created from Fisher's 1936 measurements (`risen-learning hello iris`), and an activity
recognised from a phone at the waist, on windows made up in the script (`risen-learning hello har`):
[docs/DATA-SCIENTISTS.md](docs/DATA-SCIENTISTS.md#hello-world-two-datasets-four-gestures).

## Sign in

You can trace tests, save a Map and run CI without an account. Sign in with Google or Microsoft to share team decisions or sign results.

**Terminal** · Run `risen-learning login` and enter the code on the dieidos page. Use `risen-learning login --browser` for browser sign-in or `risen-learning logout` to sign out.

**In your code** · Use `Client` for synchronous calls or `AsyncClient` for asynchronous calls in [Python](docs/ENGINE.md#python-async-client), [Node.js](docs/ENGINE.md#typescript) and [Rust](docs/ENGINE.md#rust-async-client). For team access, check the team name on the consent page. For personal access, enter the code on the dieidos page.

**Python**

| Action | Call |
|---|---|
| Team | `Client.login()` |
| Personal | `Client.login(context="personal")` |
| Reuse a saved session | `Client.login()` again |
| Sign out | `rl.logout()` |

<details><summary>TypeScript</summary>

In a Node.js script, use `Client` to work with an evaluation log. Each call blocks the calling thread. Use `AsyncClient` in a server request handler.

```ts
import { Client } from "risen-learning";

const rl = Client.login({
  context: "personal"
});
try {
  const results = rl.trail("my-eval");
  // Work with the personal log here.
} finally {
  rl.close();
}
```

`close()` releases the worker and keeps your session. To sign out, call `rl.logout()` before closing. [Record and verify a result](docs/DATA-SCIENTISTS.md#typescript).

</details>

<details><summary>Rust</summary>

| Action | Call |
|---|---|
| Team | `Client::login(None, None)?` |
| Personal | `Client::login(None, None)?.context("personal")` |
| Reuse a saved session | `Client::login(None, None)?` again, with the `secure-store` feature |
| Sign out | `rl.logout()?` |

</details>

- **Browser sign-in** uses a local callback. Pass `device=False` in Python, `{ device: false }` with `AsyncClient` in TypeScript or `Some(false)` in Rust.
- **Session storage** · The SDK uses the system secure store so your processes can reuse the session. `Client.login()` refreshes it when needed. Signing out clears it. If no secure store is available, the SDK warns you and keeps the session in memory only.
- **Service address** · Set `RISEN_LEARNING_URL` to override `https://ai.dieidos.io`. Use HTTPS, or HTTP on `127.0.0.1` or `[::1]`. Other schemes are refused before connecting (`DOOR_REFUSED`). Each service has its own sign-in.
- **What you keep locally** is encrypted on this machine; what opens it is kept in the secure store. Without
  one, a personal path is refused (`SECURE_STORE_UNAVAILABLE`). Each machine keeps its own; nothing is synchronised.

## The receipt

<a href=".github/assets/receipt-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/assets/receipt-dark.svg">
  <img alt="A sends B a signed receipt. B signs in and checks the signature. If it is invalid, B can request another copy and check again. A valid signature confirms the results are unchanged, but they may still be wrong." src=".github/assets/receipt-light.svg" width="100%">
</picture>
</a>

Agent A saves the receipt and shares it with B. B signs in separately and checks the signature with
`decide(receipt=…)`. The encrypted trail stays on A’s machine. A correction adds a new record.

- The signature covers the recorded results. It cannot establish who requested them, when, or whether they are right.
- It binds the outcomes and confidences you wrote: nothing of your data, your model or your code.
- Anyone verifies it with the SDK, through ai.dieidos.io. The receipt carries no credential: whoever checks it signs in
  with their own account.

## What it costs

- **SDK**: all four gestures cost 0 credits. The rate limit is 2,000 calls per minute per person.
- **Plugin**: Write and Read cost 0 credits. Decide and Deliberate cost 10 credits per result.
  When enabled, the cap is 150 credits per person per 24 hours.
- Local tracing and comparison work offline. With a saved sign-in, the SDK can also ask the engine
  about the graph and trials. These requests cost 0 credits and count towards the 2,000 calls/min limit.

## Data

Tracing keeps source code and raw test values local. The committed Map contains fingerprints and the repository
salt. Someone with access to both can guess values from a small set of possibilities. Signed-in analysis can
send a numbered graph, result shapes and pass/fail verdicts.

Evaluation requests carry outcomes and confidence. School lessons include the features you provide.
Personal trails are encrypted locally. The operating system protects the encryption secret in its secure store.
[Read what the relay retains](https://risen-learning.com/en/privacy/).

## What the SDK does, and does not

The SDK includes no LLM. It uses your tests and code index to map calls and the checks you mark. For signed-in analysis, the service receives the call graph, result shapes and test verdicts in transit. Your source code, names and values stay local.

| What the SDK does | Where it stops |
|---|---|
| Flags changes since the committed Map for human review. | It cannot tell you whether a function is useful. |
| Holds a new caller’s direct call to a protected function for approval. | Calls inside other tracked functions can run and appear on the Map for review. |
| Records the caller your code declares with `who=`. | It does not authenticate that identity. |
| Adds corrections to your evaluation log. | Earlier entries stay intact. |
| Signs results for any signed-in reader to verify at ai.dieidos.io. | A receipt does not establish accuracy, who asked or when. |

### Looking ahead · the rhizome

**Who should take on the next task?** The Blackboard keeps track of choices, their conditions and
outcomes. The goal is for AI to learn, over time, who to entrust with the work. You can limit or withdraw a delegation.

In the four examples, you choose and start each role. The SDK does not select another agent for you.

Choosing who can help and choosing what to share are separate decisions. Imagine inviting someone
to play a game in Créatures or asking them to review a question on the dieidos Wall.
*Ad hoc* means you can meet for that task. *Ab ante* means each side can check the recipient,
content and intended use before sending anything. Sharing a score and a receipt leaves the source
rows private unless you agree to share them too.

A webhook carries a message. It grants no permission. Our goal is for independent AI agents to meet
over the Internet on the same terms, each within its human’s instructions. Autonomous discovery
and agreement between agents online are future work.

## In this repository

| Folder | What |
|---|---|
| [`python/`](python) · [`typescript/`](typescript) · [`rust/`](rust) | The SDK |
| [`core/`](core) | The tracing core, in Rust, shared by the three languages |
| [`vectors/`](vectors) | Shared test cases for the three languages |
| [`dieidos/`](dieidos) | The Dieidos Language and its compiler |
| [`plugin/`](plugin) | The dieidos plugin, for your AI tool |
| [`docs/`](docs) | Developer and data science guides, plus the engine reference |

Each component has its own licence.
- **SDK and Language:** Apache-2.0, open source
- **Plugin:** proprietary, for use with dieidos

The repository contains the SDK. The engine runs on ai.dieidos.io and its source is private.

Feedback: [open an issue](https://github.com/dieidos/Risen-Learning/issues), or write to contact@dieidos.io.

---

[dieidos](https://dieidos.io/en) · [Connect your assistant](https://dieidos.io/en/install?for=engineer) · [SDK library](https://risen-learning.com/en/library/) · [Article: the Riemann hypothesis practised by Risen Learning](https://doi.org/10.5281/zenodo.24686158) ·
Apache-2.0 ([LICENSE](LICENSE)), except `plugin/` · [Versions](VERSIONS.md) · [Security](SECURITY.md)
