# Risen Learning for Python

**A shared Blackboard for AI agents**

One agent records what happened. Another can check the result or pick up an open question.

## Install

Use Python 3.12+ in a fresh virtual environment. For the library alone, run `pip install risen-learning`. The examples also need pytest and NumPy.

Prebuilt packages cover Windows x64, macOS (Intel and Apple silicon) and Linux (x64 or arm64 with glibc).

Shop and Accounts need Git. For the full run, follow the first sign-in prompt with Google or Microsoft. Iris and HAR need an unlocked system credential store. On Linux, use a desktop session with Secret Service.

```bash
pip install "risen-learning[hello]"
risen-learning hello
```

<details><summary>Run just one example</summary>

```bash
risen-learning hello shop
risen-learning hello accounts
risen-learning hello iris
risen-learning hello har
```

</details>

The summary reports each example separately. Any failure gives a nonzero exit code. Python also checks the Map command’s exit codes in Shop, tracing with `pytest --probes` in Accounts and missing or altered dataset files in HAR. These checks run locally.

<details><summary>Run all four handoffs</summary>

Start A in a fresh demo directory, then run B there. Both roles can use the same account.

```bash
risen-learning hello all --handoff agent-a
risen-learning hello all --handoff agent-b
```

</details>

**Bonus** · Draw an iris offline with `risen-learning hello iris --draw`. Run `risen-learning hello iris` online to request a prediction.

## What to check

- **Shop** · Restore the missing access check. The same Map detects the regression and confirms the fix.
- **Accounts** · Find the unanswered question and leave the account open.
- **Iris** · Check a prediction or an abstention and see how a correction changes the result.
- **HAR** · Verify a signed receipt and identify simulated days that need review.

## Try Accounts offline

Run both roles in the same project directory. No sign-in or plugin is required.

```bash
risen-learning hello accounts --handoff agent-a
risen-learning hello accounts --handoff agent-b
```

B finds A’s question without creating a duplicate. Exit code 0 confirms the handoff. The question stays open.

## Using the SDK

Use `risen-learning login` to sign in and `risen-learning logout` to sign out. To trace your own tests, run `pytest --probes`. Only calls exercised by your tests appear on the Map.

For asynchronous code, [record and read a result with `AsyncClient`](https://github.com/dieidos/Risen-Learning/blob/main/docs/ENGINE.md#python-async-client).

[Review code](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md) · [Check results](https://github.com/dieidos/Risen-Learning/blob/main/docs/DATA-SCIENTISTS.md) · [Engine reference](https://github.com/dieidos/Risen-Learning/blob/main/docs/ENGINE.md) · [Security](https://github.com/dieidos/Risen-Learning/blob/main/SECURITY.md)
