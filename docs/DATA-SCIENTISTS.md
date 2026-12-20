# Risen Learning for data scientists

**Decide whether the model answers or a person decides.**

Short of evidence, the school can abstain. A person answers; the school uses it next time. Send the reviewer a signed receipt.

| Iris handoff | What stays in the log | What B counts |
|---|---|---|
| Before review | Three checked predictions and one guess | Three checked flowers |
| After review | The original entries plus a correction | Four checked flowers, each counted once |

[Evaluate your own model](#your-own-evaluation) · [Install the SDK](../README.md#install) · [Run Iris and HAR](#hello-world-two-datasets-four-gestures) · [Compare methods](#measures-and-reproducibility) · [Engine reference](ENGINE.md)

- **Iris** — Create a flower. In Risen Learning, a *school* learns from labelled examples. Will the school suggest a species or abstain? Agent B checks three results and a correction. The earlier guess does not count.
- **HAR** — Try simulated movements. Agent B finds the days that need review. The receipt cannot identify the exact recording.

On the Blackboard, your encrypted evaluation log (`trail`) stays on your computer. Share the signed receipt with an authorised reader.
B signs in separately, verifies the signature and checks that an altered copy fails. The signature covers the recorded results and confidence values.
To reproduce the score, share the model version, data split, preprocessing, metric and mapping from record numbers to cases separately.
A signature cannot establish the origin or quality of the data or model. Offline tests use a sample receipt.

[Review code instead](DEVELOPERS.md)

## Your own evaluation

<a href="../.github/assets/your-turn-ds-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../.github/assets/your-turn-ds-dark.svg">
  <img alt="Record one result per flower. Read back 13 correct answers out of 15, see what happens without the first five, or get a signed receipt and check it. Try another model or dataset next." src="../.github/assets/your-turn-ds-light.svg" width="100%">
</picture>
</a>

Start with your own predictions or try the example with 15 irises. For each flower, predict its species using the most similar of the other 14. How many predictions match?
From `python/`, install the DataFrame dependencies with `pip install "risen-learning[arrow]" pandas`, then run `python examples/your_turn.py`.

```python
from examples import iris_data
from risen_learning import Client

# 15 of Fisher's 150 irises
flowers = iris_data.measures()[::10]
rl = Client.login(session="your-turn")
results = rl.trail("1nn-iris")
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
# rank, outcome, confidence, rectifies
df = results.read().to_pandas()
# 13 correct out of 15
df.outcome.eq(1).sum()
# signed mean = (13 - 2) / 15 = 11/15
df.outcome.mean()
# Without pandas, export the same
# columns to CSV.
# results.read().to_csv("your_turn.csv")
# Leave out the first five without
# changing the log.
results.read(omissions=range(5))
receipt = results.decide()["receipt"]
# Check the signature.
results.decide(receipt=receipt)[
    "verified"
]
```

**Try your model.** Replace `nearest[1]` with your prediction for the held-out flower. If your model abstains, record 0.
The example uses a fixed confidence of 1.0, not a calibrated probability. Its accuracy is 13/15. The mean of the signed outcomes is 11/15.
The four-flower handoff and the [150-flower study](#measures-and-reproducibility) are separate exercises.

[Review changes to the evaluation code](DEVELOPERS.md#hello-world-two-projects-eight-words).

See [sign-in](../README.md#sign-in), [local storage](../README.md#data) and [errors](ENGINE.md#errors).

Without a secure store, `Client.login()` keeps your session in memory. Personal trails still require a secure store.

## Four gestures, for your evaluation results

<a href="../.github/assets/trail-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../.github/assets/trail-dark.svg">
  <img alt="Write a result, read your log, check a previous record, and sign a receipt. A correction adds a new entry. Share a receipt so a colleague can check it without your local log. Simulate an omission without changing the log." src="../.github/assets/trail-light.svg" width="100%">
</picture>
</a>

You write your results on a `trail`, one line each: an outcome, 1 right, -1 wrong, 0 no answer, and a confidence.
`read()` gives the table back, and one word on your last result: `sure` when the oldest identical
earlier result was followed by a right one, `to_see` (« Maybe, if… ») when by a wrong one, `silence` when there is none. A `session` groups your trails by project.

| Gesture | Parameters |
|---|---|
| Write | `outcome` · `confidence` |
| Read | `hypothesis` · `omissions` |
| Deliberate | `acts` · `fingerprint` |
| Decide | `receipt` · `erratum` |

On an evaluation log, `deliberate` checks a previous record and `decide` can request or verify a receipt.
A correction adds a record. Request a new receipt to include it.

### Model abstention

**Selective classification** lets a model abstain. **Coverage** is the fraction of cases it answers. Accuracy among answers counts only those cases.

A school learns from labelled examples and can return `None` when it lacks evidence. Use `school` for predictions and `results` to record how well it performed.

- `write(outcome=School(axes, actions))` defines the measurements and possible answers.
- `write(outcome=examples)` adds labelled examples, each represented by a `Moment`.
- `deliberate(acts=[question])` asks for a prediction. Each `Ask` gets a number from 1 to 12 or `None`.
- `decide(moment=question)` asks the school to choose an action for one situation.

Each input has 1 to 64 numerical features in [−1, 1]. Iris uses [0, 1]. The simulated HAR example divides each value by 10, rounds it to six decimal places and clips it to [−1, 1]. The UCI HAR study scales the initial labelled range to [−0.25, 0.25] and clips subsequent values to [−1, 1].

The engine processes the state of the school during the request. The encrypted state stays on your computer between calls.

## Hello World: two datasets, four gestures

On first use, sign in with Google or Microsoft. Both examples need an unlocked system credential store. On Linux, use a desktop session with Secret Service.

Run either example on its own, or [run A and B separately](#let-another-agent-verify-the-receipt) to exchange a receipt across languages.

**Python 3.12+**

```bash
pip install "risen-learning[hello]"
risen-learning hello iris
risen-learning hello har
```

<details><summary>TypeScript · Node.js 20+</summary>

```bash
npm install risen-learning
npx risen-learning hello iris
npx risen-learning hello har
```

</details>

<details><summary>Rust · Run from the unpacked crate or the repository’s rust/ directory</summary>

```bash
cargo run --example hello_dts_iris \
    --features secure-store
cargo run --example hello_dts_har \
    --features secure-store
```

To run the two roles separately, append `-- --handoff agent-a` or `-- --handoff agent-b`.

</details>

Both examples record results, read them back, check an earlier record and request a signed receipt. They finish by clearing their local logs with `forget`.

### Let another agent verify the receipt

After [installation](#install), run A in a fresh folder. Send only `har-receipt.json` to an authorised reader.
B runs in a fresh folder containing the receipt. Both roles sign in to the service and can use the same account on one machine.

```bash
# Agent A
risen-learning hello har --handoff agent-a
```

```bash
# Agent B
risen-learning hello har --handoff agent-b
```

B checks the signer, verifies the original and confirms that an altered copy fails. The receipt identifies the simulated days that need review.
To find the exact recording, ask A to check the original evaluation. The receipt alone cannot tell you.

Try [Iris or switch languages](../README.md#four-hello-worlds). B can verify a receipt made in another SDK language.
For Iris, B counts the first three results and the correction. The earlier guess is excluded.

### Create an iris and check the prediction

**Why 7 steps in Python and 16 in Node and Rust?** Python counts seven visible steps in the default run. Node and Rust report additional checks separately, including CSV integrity, training, data sent, session handling and encrypted storage. These totals count checks, not predictions or calls to the engine.

<a href="../.github/assets/iris-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../.github/assets/iris-dark.svg">
  <img alt="A flower made from two irises gets a suggestion or silence. Three familiar flowers and the 5,000 random combinations are distinct checks. Draw a flower offline with --draw." src="../.github/assets/iris-light.svg" width="100%">
</picture>
</a>

**Can the school identify a flower it has never seen?** Combine the sepals of one iris with the petals of another.
The school learns from 150 labelled flowers. It suggests a species or returns `None`. Record the result in a separate log called `results`.
Here `seat`, `reward` and `origin` stay fixed.

```python
seat, allowed, reward, origin = (
    0,
    (1, 2, 3),
    1.0,
    "lived",
)
# the four measures, three species
school.write(
    outcome=School(
        axes=iris_data.AXES,
        actions=allowed,
    )
)
school.write(
    outcome=[
        Moment(
            seat,
            to_traits(cm),
            species,
            allowed,
            reward,
            origin,
        )
        for cm, species in flowers
    ]
)
# sepal of flower 100, petal of flower 0
created = (
    flowers[100][0][:2]
    + flowers[0][0][2:]
)
(advice,) = school.deliberate(
    acts=[
        Ask(
            seat,
            to_traits(created),
            allowed,
        )
    ]
)
```

> `[6.3, 3.3, 1.4, 0.2] cm: Silence (the engine's advice)`
>
> `✔ create an iris, the sepal of flower 100 and the petal of flower 0: a species, or silence`

**Python only.** To try another flower online, rerun the example with four measurements in centimetres.
The SDK sends their scaled values to the engine. A suggestion or silence depends on those values.

```bash
risen-learning hello iris --ask 6.1 2.8 4.7 1.2
```

**Bonus · Draw your own iris**

![Three irises in colour and your new flower in pencil, all drawn to the same scale](../.github/assets/iris-four.png)

**Python only.** Mix measurements from two flowers or choose four numbers of your own. Open the drawing in your browser. The pencil sketch shows the shape you created, before anyone names the species.

```bash
risen-learning hello iris --draw
risen-learning hello iris --draw 6.1 2.8 4.7 1.2
```

Each command writes an SVG in the current folder. The Python drawing tool works offline and makes no prediction. The four numbers give the length and width of the sepals, then the petals, in centimetres.

**One line per result in your evaluation table, right (1), wrong (-1) or no answer (0), with how sure you are. A line
is never edited; a correction is written beside it (below).**

`write(outcome, confidence)`: one result, one line. A line is never edited; a correction is written beside it.

```python
results = rl.trail("iris-answers")
# each answer, checked against the
# published species
for outcome in checked:
    results.write(
        outcome=outcome,
        confidence=1.0,
    )
# flower 120: « right, I think », not
# checked yet
results.write(
    outcome=1, confidence=0.5
)
```

> `answers [1, 2, 3], species [1, 2, 3] (the engine's advice)`
>
> `✔ write(outcome, confidence): each answer checked against the flower's species, then the person's guess`

**« What if these cases were missing? »: you read what the trail would answer without them, and the table stays as it
was.**

`read(hypothesis, omissions)`: « what if these cases were missing? ». Nothing is written.

```python
# Compare the current verdict (codes)
# with the simulated verdict (after).
supposed = results.read(
    hypothesis=[1], omissions=[3]
)
```

> `✔ read(hypothesis, omissions): « what if » the guess were left out and one more answer right; nothing written`
>
> `WhatIf(codes={'trail': 'silence'}, after={'trail': 'sure'}, emerged=['trail'], …)`

**Someone hands you a figure. You check that it comes from this table, as it stood at that line.**

`deliberate(fingerprint, acts)`: does this figure come from this trail, as it stood then?

```python
before = results.read()
# "confronted"
results.deliberate(
    fingerprint=before.fingerprint,
    acts=before.acts,
)
```

> `✔ deliberate(fingerprint, acts): this fingerprint is the results', now and at their first three acts`

**You publish an erratum: the wrong line stays, and the correction is written next to it.**

`decide(erratum=(rank, outcome))`: a wrong line is corrected by a new one. It is never erased.

```python
# the guess, now checked, rectified
results.decide(erratum=(3, guess))
```

> `✔ decide(erratum=(rank, outcome)): the guess, checked, rectified by a sealed act; it stays written`

**You attach the signed record to a paper or a report. A colleague presents it and it holds; alter anything in it, as
the Hello World does, and it no longer holds.**

Request the signed receipt with `decide()`. Verify it with `decide(receipt=…)`. Changing a signed result invalidates the signature in `seal`.

```python
receipt = results.decide()["receipt"]
# the original is verified
assert results.decide(
    receipt=receipt
)["verified"] is True
# a changed copy is not
assert results.decide(
    receipt={
        **receipt,
        "tolerance": 0.5,
    }
)["verified"] is False
```

> `✔ decide() then decide(receipt=…): the results sealed; their receipt holds, an altered copy does not`

### Find the day that needs review

**The Hello World uses simulated movements.** Use it to practise recording answers and verifying receipts.
The percentages below come from two separate UCI HAR experiments with the same eight test participants.

<a href="../.github/assets/har-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../.github/assets/har-dark.svg">
  <img alt="The Hello World uses simulated movements. Two separate UCI HAR studies with eight participants measured abstention on walking and accuracy on answered windows. Check a receipt and an altered copy in the example." src="../.github/assets/har-light.svg" width="100%">
</picture>
</a>

**Which day needs another look?** Each simulated recording has twelve measurements of tilt and movement.
Compare predictions with the simulated labels. A second producer changes the first prediction for each simulated day with a recorded prediction. Python also tests the UCI loader with missing and altered files. Node and Rust check the simulated files. These local checks are separate from calls to the engine.
For the separate studies on real recordings, see [Measures and reproducibility](#measures-and-reproducibility) and `examples/har_world.py`.

```python
results, second = (
    rl.trail("har-days"),
    rl.trail("har-second-producer"),
)
results.write(
    outcome=har_trail.outcome(held),
    confidence=har_trail.confidence(
        held
    ),
)
```

> `✔ check the recorded predictions against the simulated labels locally`
>
> `✔ write(outcome, confidence): one act per day, on the person's trail and on the second producer's`

**Share the receipt.** Request it with `decide()`. It contains signed results. Your credentials stay private.

```python
# the trail sealed; its receipt kept
# in a file of yours
receipt = results.decide()["receipt"]
```

> `✔ decide(): the trail sealed; its receipt is kept in a file of yours, no credential in it`

**Check the two runs.** Each log has its own fingerprint. Add a correction for each rejected day so the original remains visible.

```python
# What if day one were missing?
results.read(omissions=[0])
# "confronted": this fingerprint is
# its own
results.deliberate(
    fingerprint=before.fingerprint,
    acts=before.acts,
)
# "not-confronted" on the second log
second.deliberate(
    fingerprint=before.fingerprint,
    acts=before.acts,
)
# each refused day, taken up again:
# never erased
second.decide(erratum=(rank, outcome))
```

> `✔ read(omissions), read(hypothesis): « what if », before and after; nothing written`
>
> `✔ deliberate(fingerprint, acts): the trail's fingerprint is its own, not the second producer's`
>
> `✔ decide(erratum=(rank, outcome)): each refused day taken up by the recomputed outcome, never erased`

**Check the signature.** Call `decide(receipt=…)` on the original and a changed copy. Only the original should pass.

```python
# the original is verified
assert results.decide(
    receipt=receipt
)["verified"] is True
# a changed copy is not
assert results.decide(
    receipt={
        **receipt,
        "tolerance": 0.5,
    }
)["verified"] is False
```

> `✔ decide(receipt=…): the kept receipt holds; an altered copy does not`
>
> `✔ offline: the acts held on this machine are the outcomes and confidences recomputed from the labels`

**When the school abstains, a person supplies the activity label.** The school uses that answer in later predictions.

```python
# one seat; a right answer is worth 1
seat, reward = 0, 1.0
school.write(
    outcome=School(
        axes=[
            f"t{i}" for i in range(12)
        ],
        actions=(1, 2, 3, 4, 5, 6),
    )
)
# [None, None, None]: the first day
school.deliberate(
    acts=[
        Ask(seat, near(k), ALLOWED)
        for k in FIRST_DAY
    ]
)
# the person answers
school.write(
    outcome=[
        Moment(
            seat,
            near(k),
            PUBLISHED[k],
            ALLOWED,
            reward,
            ORIGIN,
        )
        for k in FIRST_DAY
    ]
)
```

> `✔ write(outcome=School(…)): the declaration opens the school`
>
> `✔ deliberate(acts=[Ask(…)]): silence on the first day; the person's answers are taught`
>
> `asked the person 3 times, then answered alone (the engine's advice); silent on 0 of 4 windows`
>
> `✔ the next days it speaks; each day it spoke is a piece, its sha256 in pieces.json`

Some recordings are omitted. When the school chooses an action, report what followed with `towards`.

```python
# [1]: the Action it chose
school.decide(
    moment=Ask(
        seat, window(0), ALLOWED
    )
).advice
# played, scored r; k + 1 followed
lived = [
    Moment(
        seat,
        window(k),
        played,
        ALLOWED,
        r,
        towards=window(k + 1),
        decided=True,
    ),
    # the window sent next
    Moment(
        seat,
        window(k + 2),
        LABELS[k + 2],
        ALLOWED,
        reward,
        ORIGIN,
        towards=window(k + 3),
    ),
]
# the next one to choose on
school.decide(
    moment=Ask(
        seat,
        window(k + 4),
        ALLOWED,
        lived=lived,
    )
).advice
```

> `5 sessions: -1 1 -1 1 1   (1 right, -1 wrong)`
>
> `2 wrong of 5 (the engine's advice)`
>
> `each choice is scored against the label published for its own window, not against what came next`
>
> `✔ each session, the move played comes back with what followed it (towards), then the next window to choose on`
>
> `✔ a moment returned that is not the one decided, or towards on the last lived moment: refused by name`

### The two datasets

#### Iris

Fisher's 150 irises: four measures (sepal length and width, petal length and width), three species. The species are
the school's Actions 1, 2 and 3. The four measures are its traits, each brought to [0, 1] by the smallest and largest
value of the 150 flowers. You keep the sepal of one flower and pull the petal of another. The school then answers with
a species when it has a precedent, and stays silent when it has none: « no precedent: the SDK stays silent ».

What goes to the school: the names of the four measures, once, in the declaration; then numbers only, four traits and
an Action number. Never a flower's row, never a species name.

Run it with `risen-learning hello iris`.

The data ships in this repository, `python/examples/data/iris.csv`, and is never downloaded. Its sha256 is checked
before a single row is read, and a file with another fingerprint is refused by name (`IRIS_ALTERED`). Source and
licence: [IRIS-SOURCE.md](../python/examples/data/IRIS-SOURCE.md).

> Iris data: R. A. Fisher (1936), via the UCI Machine Learning Repository, doi:10.24432/C56C76, CC BY 4.0.
#### UCI HAR

UCI HAR: 30 people carry a phone at the waist; each 2.56 s window is one of six activities (walking, upstairs,
downstairs, sitting, standing, lying). The activities are the school's Actions 1 to 6. Each window gives twelve
traits, computed on this machine from the raw signals: where gravity points (the phone's tilt, which separates the
three postures) and how much the body moves (which separates moving from still). The 561 features UCI ships are not
used.

The school learns online, from the person it serves. It starts from a few labelled windows of other people, then reads
the person's windows in short days of five. When it has no precedent it abstains, and the window goes to the person:
their label is taught at the end of the day, so it helps with their next windows. A second school knows only the three
postures, and is never taught walking: it should hand walking back, never name a posture for it.

What goes to the school: the twelve trait names, once, in the declaration; then numbers only, twelve traits and an
Action number, under one neutral origin. Never a person's number, never a window's row.

Run it with `risen-learning hello har`. It uses twelve-number windows made up in the script, not UCI HAR. On UCI HAR itself,
the full run is `python/examples/har_world.py`, on the dataset you downloaded yourself: nothing is downloaded, and each of the 22 files read is checked against its published sha256
first (`HAR_ALTERED`, `HAR_MISSING`). It needs numpy; the SDK does not. Source, licence and fingerprints:
[HAR-SOURCE.md](../python/examples/data/HAR-SOURCE.md).

> HAR data: D. Anguita, A. Ghio, L. Oneto, X. Parra, J. L. Reyes-Ortiz (2013), via the UCI Machine Learning Repository,
> doi:10.24432/C54S4K, CC BY 4.0.

## Keep what was decided: the full run

<a href="../.github/assets/results-loop-light.svg">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../.github/assets/results-loop-dark.svg">
  <img alt="You share a signed receipt. A colleague checks the signature and asks for a fresh copy if needed. An AI agent can compare the result with reference data and flag a mismatch. You decide whether to add a correction and share a new receipt. The original stays visible." src="../.github/assets/results-loop-light.svg" width="100%">
</picture>
</a>

The HAR example uses simulated movements. To repeat the evaluation on real data, download UCI HAR and run `python/examples/har_trail.py` with the service.
Each step runs in a separate process.

**Predict activities** — The school predicts one participant’s movements. A digital fingerprint lets you check whether the day’s predictions have changed.

`write(outcome=…)`, `deliberate(acts=…)`

**Score predictions** — Compare predictions with the published labels. Record the daily score (+1 or −1) and the fraction correct. For up to ten days, a second producer changes the first prediction of each day.

`write(outcome, confidence)`

**Sign the results** — Save a signed receipt.

`decide()`

**Review changes** — Preview a change, compare the logs and correct errors without erasing earlier entries.

`read(…)`, `deliberate(fingerprint, acts)`, `decide(erratum=…)`

**Resume the review** — Reopen both logs in a fresh process. Check the verdict, count and fingerprint.

`read()`

**Verify the receipts** — Check both signatures and reject an altered copy. Recompute the outcomes and confidence values offline from the published files.

`decide(receipt=…)`

```
python examples/har_trail.py all "path/to/UCI HAR Dataset" OUT --person 21
```

To interpret the latest day, the engine looks for the earliest matching day and uses what followed it.
An early mistake can therefore affect the current verdict. See [Measures and reproducibility](#measures-and-reproducibility).

## Install

Choose the command for your language. For the Python examples, install `risen-learning[hello]` instead of the base package.

```bash
# Python 3.12+
pip install risen-learning
# Node 20+: the library
npm i risen-learning
# Rust 1.89+: the library. Personal logs need
# the system's secure store.
cargo add risen-learning \
  --features secure-store
```

If no prebuilt package is available, pip may try to compile the SDK with Rust.
To require a prebuilt package, use `python -m pip install --only-binary=risen-learning risen-learning`.

Run the installed Python and Node examples in a fresh directory outside the repository. For the standalone Python scripts, use `python/` in a checkout. For Rust, use the unpacked crate or the repository’s `rust/` directory.

The full HAR studies (`python/examples/har_world.py` and `python/examples/har_trail.py`) require NumPy. The base SDK runs without it.

## Measures and reproducibility

### How often did each method answer?

The nearest-neighbour method (1-NN) uses the label of the closest known example.
We matched coverage for the accuracy comparisons. Both methods made the same number of predictions, sometimes on different inputs.

| Measure | Risen Learning | Nearest neighbour (1-NN) |
|---|---:|---:|
| Iris · Correct answers among 112 predictions | 109 / 112 | 111 / 112 |
| Iris · Answers on 5,000 random combinations | 393 | 2,213 |
| UCI HAR · Accuracy on six activities at 65% coverage | 93.1% | 98.9% |
| UCI HAR · Abstention on walking after posture-only training | 99.9% | 93.3% |

At equal coverage, the nearest neighbour was more accurate on Iris and on the six-activity HAR task. Risen Learning answered fewer random combinations and abstained more often on walking.
On Iris, coverage was 112/150. Risen Learning answered 112 times and was right 109 times. The random combinations measure response frequency only.
The studies were exploratory. The Iris abstention rule used these same flowers during development, and the eight HAR participants had been evaluated before.
Neither study was registered in advance. The simulated HAR Hello World cannot reproduce the UCI measurements.

We repeated the measurements through `https://ai.dieidos.io` on 13 December 2026 using
the original data and settings. The results matched the local run. We retried failed requests without changing them,
with no retries for Iris, 1 of 1,633 requests for eight HAR participants and 3 of 2,364 for ten. Two earlier eight-person runs stopped before producing results.
The nearest-neighbour calculation runs locally.

### Iris: abstention on held-out flowers (not pre-registered)

We used five folds of 30 flowers. Each flower was held out once. We developed the abstention rule using these same 150 flowers, so the results are exploratory. Dataset SHA-256:
`0fed2a99db77ec533a62dc66894d3ec6df3b58b6a8f3cf4a6b47e4086b7f97dc`.

| Species | Right | Wrong | Abstain |
|---|---:|---:|---:|
| setosa (50) | 46 | 0 | 4 |
| versicolor (50) | 30 | 1 | 19 |
| virginica (50) | 33 | 2 | 15 |
| **150** | **109** | **3** | **38** |

Risen Learning made 112 predictions on 150 flowers and got 109 right. In a separate test, we sampled 5,000 points uniformly within the feature ranges. The school made 393 predictions and abstained 4,607 times. These points have no reference labels, so we cannot measure accuracy on them.

The encrypted state of the school on your machine includes a flag, `punished`, that records whether any training example received a negative reward. The flag never leaves your machine in plain text. When set, it preserves the behaviour used in games before we introduced the Iris abstention rule.

### Iris · Nearest neighbour at the same coverage (not pre-registered)

We used the same data, folds and scaling for 1-NN. For each flower, we subtracted the distance to the closest species from the distance to the second closest. To match coverage, 1-NN classified the 112 flowers with the largest margins and abstained on the remaining 38. We fixed this procedure before the run, but had already examined the dataset.

| Species | Right | Wrong | Abstain |
|---|---:|---:|---:|
| setosa (50) | 50 | 0 | 0 |
| versicolor (50) | 30 | 0 | 20 |
| virginica (50) | 31 | 1 | 18 |
| **150** | **111** | **1** | **38** |

At matched coverage, 1-NN classified 111 of 112 flowers correctly, compared with 109 for Risen Learning. On the same 5,000 random points, 1-NN made 2,213 predictions using the smallest retained margin (approximately 0.2247) as its threshold. Risen Learning made 393.

```json
{
  "coverage": 112,
  "right": 111,
  "table": {
    "1": {
      "own": 50,
      "other": 0,
      "silent": 0
    },
    "2": {
      "own": 30,
      "other": 0,
      "silent": 20
    },
    "3": {
      "own": 31,
      "other": 1,
      "silent": 18
    }
  },
  "points": 5000,
  "points_kept": 2213,
  "threshold": 0.22472542476020557,
  "flowers_clipped": 6
}
```

### HAR · When does the school abstain? Eight participants (not pre-registered)

We wrote the protocol before the run but did not commit its hash in advance. We used eight participants from the UCI test set (4, 9, 10, 12, 13, 18, 20 and 24). We excluded participant 2 because we had inspected their recordings during feature selection. We had already evaluated the other eight participants with earlier settings. The online run reproduced each participant’s results.

Each percentage is an average across the eight participants. Accuracy counts only windows for which the method made a prediction.

**Six activities**

| Measure | Risen Learning | 1-NN |
|---|---:|---:|
| Coverage | 65.0% | 65.0% |
| Accuracy | 93.1% | 98.9% |

**Postures only**

| Measure | Risen Learning | 1-NN |
|---|---:|---:|
| Accuracy across all predictions, including walking windows | 95.1% | 90.8% |
| Abstention on walking windows | 99.9% | 93.3% |

On posture windows alone, Risen Learning classified 66.4% of windows and got 95.2% of those predictions right. Neither method saw walking examples during posture-only training.

Both methods used the same growing set of labelled examples. Risen Learning evaluated one window at a time. To match coverage, 1-NN ranked all windows for each participant by margin and kept as many predictions as Risen Learning made.

### HAR · Checking results for ten training participants (not pre-registered)

We trained one school for each of ten participants from the UCI training set. This experiment excluded everyone in the eight-person evaluation above.

| Participants | 19, 21, 22, 23, 25 | 26 to 30 |
|---|---|---|
| Model: abstentions | 612 / 1,870 | 580 / 1,877 |
| Model: correct answers | 1,198 / 1,258 | 1,262 / 1,297 |
| Original trail: `sure` | 4 / 5 (23: `to_see`) | 4 / 5 (27: `to_see`) |
| Agent rerun before and after corrections | `to_see` 5 / 5, then `sure` 4 / 5 | `to_see` 5 / 5, then `sure` 4 / 5 |
| What-if queries left the trail unchanged. Each fingerprint matched only its own trail. | 5 / 5 | 5 / 5 |
| A new process could read the trail | 5 / 5 | 5 / 5 |
| Receipts verified, altered copies rejected and lessons recomputed offline | 5 / 5 | 5 / 5 |

The trail status depends on what followed the first matching result. For participants 23 and 27, an incorrect result followed an initially correct one. Errors occurred on days 2 and 3 for participant 23 and on day 3 for participant 27. The corrected second run preserved that early history.

This explains why two of the ten original trails still returned `to_see`. We would test any revised rule on new data and commit the protocol’s SHA-256 hash before inspecting held-out observations. None of the studies above met that pre-registration criterion.

## Python

This example uses `Client`. For an async application, see [the Python example with `AsyncClient`](ENGINE.md#python-async-client).

```python
rl = Client.login()
trail = rl.trail("my-eval")
# Write: one act
trail.write(outcome=1, confidence=1.0)
# Read: sure, to_see (« Maybe, if… »)
# or silence, and the table
trail.read()
# Preview a change without updating
# the log.
trail.read(
    hypothesis=[1] * 12,
    omissions=range(95),
)
# Deliberate: confronted,
# not-confronted or absent
trail.deliberate(
    fingerprint=f, acts=100
)
# Decide: the signed receipt
r = trail.decide()["receipt"]
# Verify the receipt.
trail.decide(receipt=r)["verified"]
# Correct the result. The original
# stays in the log but stops counting.
trail.decide(erratum=(rank, outcome))
trail.forget()
```

A trail is personal. Its `read()` also carries its acts as a table, read on this machine from its held file: `rank`,
`outcome`, `confidence` (1.0 when none was given) and `rectifies` (the rank an erratum rectifies), with
`.to_pandas()` (`pip install "risen-learning[arrow]" pandas`), `.to_arrow()` (`pip install "risen-learning[arrow]"`) and `.to_csv(path)`. Nothing more is sent. A personal trail is held on this machine,
encrypted; what opens it is kept in the secure store. `forget` deletes the trail's file on this machine; the engine keeps
nothing.

### Errors

A request the service refuses records nothing and costs nothing. After a connection failure (`TRANSPORT`, `SESSION`, `NO_ANSWER`) or `OUT_REFUSED`, the operation may have completed: read the log before you retry. Published error codes keep their names.

- `UNAUTHORIZED` — The service does not know the sign-in, or the session ended (a signed-in client renews it once first). Sign in again.

- `TOKENS_EXHAUSTED` — No credits remain. In the plugin, Decide and Deliberate cost 10 credits per result. When enabled, the cap is 150 credits per person per 24 hours. All four SDK gestures cost 0 credits. Wait for the renewal (`renews_at` in the balance answer).

- `TOO_FAST` — Too many calls; waited out for you. Nothing, or wait longer.

- `SECURE_STORE_UNAVAILABLE` — A personal path is held on this machine, and there is no secure store (a server, a container, a Linux without a desktop session). Nothing was sent. Run the personal steps in a desktop session: Windows, macOS, or Linux with a Secret Service (GNOME or KDE).

- `REST_UNOPENED` — A held path's file does not open: opened on another machine or account, moved, or changed. Erase the path (`lane.erase()`, a trail's `trail.forget()`) and start it again.

- `HELD_SEAL_UNTAGGED` — The engine's answer to a seal carried no seal: nothing was kept. Send again.

- `HELD_WIRE_TOO_LARGE`, `HELD_WIRE_TOO_MANY_CHUNKS` — A held container (an answer's, or a held file) over its size or its number of chunks, refused before it is read. Nothing was kept. For an answer: send again; for a held file: erase the path and seal it again.

- `SCHOOL_LESSONS_REFUSED` — A request carried a school's lessons: only its state ever goes to the service, for advice as for a day. Nothing was sent. Nothing to do on your side: the SDK never sends them; report it if you see it.

- `ENGINE` with `SCHOOL_LESSONS_FULL` in the message — The limit is 64 MiB for all uncompressed lessons. The separate 6 MiB state limit can be reached earlier. Keep the existing trail and start a new school on a new trail.

- `DOOR_REFUSED` — `RISEN_LEARNING_URL` names a service that is neither https, nor http on 127.0.0.1 or [::1] alone, refused before any call. Name an https service, or unset it.

- `INVALID_REQUEST` — A malformed gesture, refused before the wire: traits are 1 to 64 numbers in [-1, 1], an Action is numbered 1 to 12. Nothing was sent. Correct the gesture.

- `IRIS_ALTERED` — `iris.csv` has another fingerprint than its published sha256: refused before a single row is read. Take the file as this repository ships it.

- `HAR_ALTERED`, `HAR_MISSING` — A file of UCI HAR is changed or missing: each of the 22 files read is checked against its published sha256 first. Download the dataset again yourself, from its source in [HAR-SOURCE.md](../python/examples/data/HAR-SOURCE.md).

More errors, by language: [ENGINE.md](ENGINE.md). School limits: [the same page](ENGINE.md#school-limits-and-map-errors).

## TypeScript

**Record a result and verify its receipt.** Run this in a Node.js script. Each call completes before the next one starts.

```ts
import { Client } from "risen-learning";

const rl = Client.login({
  context: "personal"
});
try {
  const results = rl.trail("my-eval");
  results.write({
    outcome: 1,
    confidence: 1
  });
  console.log(
    results.read().toRecords()
  );

  const { receipt } = results.decide();
  if (!receipt)
    throw new Error(
      "No receipt returned"
    );
  const check =
    results.decide({ receipt });
  console.log(check.verified); // true
} finally {
  rl.close();
}
```

Each run adds a result to the same personal log. The signature covers the recorded outcomes. Evaluate prediction accuracy separately. Closing the worker keeps your session. To sign out, call `rl.logout()` before closing.

**Review a result.** Use these calls inside the `try` block when you have the relevant inputs.

| Task | Call |
|---|---|
| Preview a change without saving it | `results.read({ hypothesis: [1, 1], omissions: [0, 1] })` |
| Compare the fingerprint of 100 recorded actions | `results.deliberate({ fingerprint: f, acts: 100 })` |
| Correct an entry by rank | `results.decide({ erratum: [rank, outcome] })` |

The local table includes rank, outcome, confidence and the rank of any corrected entry. Confidence defaults to 1. Calling `results.forget()` deletes the local log.

Use `Client` only in Node.js scripts that can wait for network requests. For a server, use [`AsyncClient`](ENGINE.md#typescript).

### Errors

The same codes, in `RisenLearningError.code`; the dataset codes belong to the Python examples.

## Rust

A trail receipt and a school request use different typed operations. Use `decide_receipt` for the receipt field of a transmission. Use `write_school` to declare a school, `write_day` to teach it, `deliberate_moments` for a batch of advice, and `decide_moment` for one decision. Python and TypeScript expose the last operation through the `moment` argument of `decide`. These adapters encode the request within the existing trail protocol.

This example uses `Client`. For an async application, see [the Rust example with `AsyncClient`](ENGINE.md#rust-async-client).

```rust
let rl = Client::login(None, None)?;
let trail = rl.trail("my-eval")?;
// Write: one act
trail.write(1, Some(1.0))?;
// Read: sure, to_see (« Maybe, if… »)
// or silence, and the table
trail.read()?;
// Preview a change without updating
// the log.
trail.read_supposing(
    &[1, 1],
    &[0, 1],
)?;
// Deliberate
trail.deliberate(&f, Some(100))?;
// Decide: the signed receipt
let r = trail.decide()?;
// Verify the receipt.
let check = trail
    .decide_receipt(&r["receipt"])?;
assert_eq!(check["verified"], true);
//   an act rectified by a sealed act
trail.decide_erratum(rank, outcome)?;
trail.forget()?;

// Set up the school
school.write_school(&School {
    axes,
    actions: vec![1, 2, 3],
    ..Default::default()
})?;
// One day of recorded moments.
school.write_day(&day)?;
// Read the advice, if any.
school
    .deliberate_moments(&[Ask {
        seat,
        traits,
        allowed,
        ..Default::default()
    }])?
    .advice;
// Read the selected action.
school.decide_moment(&Ask {
    seat,
    traits,
    allowed,
    lived,
    ..Default::default()
})?;
```

A trail is personal, whatever the client's `context` (none to give). Its `read()` also carries its acts as a table, read here from its held file by the shared core
(`rank`, `outcome`, `confidence`, 1.0 when none was given, and `rectifies`, the rank an erratum rectifies; `.records()`, `.columns_of()`, `.to_csv()`): nothing more is sent. `forget` deletes the trail's file on this machine (the engine keeps nothing); it needs no credential.

### Errors

The same codes, in `Error.code`; the dataset codes belong to the Python examples.

## What it does not see

- An early prediction error can leave a correctly recorded evaluation marked `to_see` (see [Measures](#measures-and-reproducibility)).
- None of the measures is pre-registered.
