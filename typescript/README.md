# Risen Learning for TypeScript

**A shared Blackboard for AI agents**

One agent records what happened. Another can check the result or pick up an open question.

## Install

Use `risen-learning` for Node.js and `risen-learning/dist/browser/browser.js` for the asynchronous browser client.
The package also exposes `risen-learning/package.json`. Replace imports into `dist/src` with public exports before upgrading.

Use Node.js 20+ in a fresh project. Keep the optional `@napi-rs/keyring` dependency enabled for Iris and HAR.

Prebuilt packages cover Windows x64, macOS (Intel and Apple silicon) and Linux (x64 or arm64 with glibc).

Shop and Accounts need Git. For the full run, follow the first sign-in prompt with Google or Microsoft. Iris and HAR need an unlocked system credential store. On Linux, use a desktop session with Secret Service.

```bash
npm install risen-learning
npx risen-learning hello
```

<details><summary>Run just one example</summary>

```bash
npx risen-learning hello shop
npx risen-learning hello accounts
npx risen-learning hello iris
npx risen-learning hello har
```

</details>

The default command runs four individual walkthroughs and prints a results table. If any example fails, the exit code is nonzero.

<details><summary>Run all four handoffs</summary>

Start A in a fresh demo directory, then run B there. Both roles can use the same account.

```bash
npx risen-learning hello all --handoff agent-a
npx risen-learning hello all --handoff agent-b
```

</details>

## What to check

Shop uses the native Map API without Python. Only the separate `map` command delegates to the Python package. Without it, `npx risen-learning map` reports `MAP_NEEDS_PYTHON` (exit 3). The `store` and `status` commands are for use with a dieidos NodeHost, not yet released. A stale index can also cause exit 3 during simulation.

- **Shop** · Restore the missing access check. The same Map detects the regression and confirms the fix.
- **Accounts** · Find the unanswered question and leave the account open.
- **Iris** · Check a prediction or an abstention and see how a correction changes the result.
- **HAR** · Verify a signed receipt and identify simulated days that need review.

## Try Accounts offline

Run both roles in the same project directory. No sign-in or plugin is required.

```bash
npx risen-learning hello accounts --handoff agent-a
npx risen-learning hello accounts --handoff agent-b
```

B finds A’s question without creating a duplicate. Exit code 0 confirms the handoff. The question stays open.

## Record a result in a Node.js script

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
} finally {
  rl.close();
}
```

Each run appends a result. Closing the worker keeps your session. Call `rl.logout()` before closing to sign out.

`Client` blocks the calling thread. Use it only in scripts that can wait for network requests. Use `AsyncClient` for Node.js servers and team operations. Browser applications use [the asynchronous entry point](https://github.com/dieidos/Risen-Learning/blob/main/docs/ENGINE.md#typescript).

The four examples run directly in Node.js. The separate `npx risen-learning map` command delegates to the Python CLI and requires the Python package.

[Review code](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md) · [Check results](https://github.com/dieidos/Risen-Learning/blob/main/docs/DATA-SCIENTISTS.md) · [Engine reference](https://github.com/dieidos/Risen-Learning/blob/main/docs/ENGINE.md) · [Security](https://github.com/dieidos/Risen-Learning/blob/main/SECURITY.md)
