# Risen Learning — The engine

**Can the agent act, or does someone need to decide?**

[Review code](DEVELOPERS.md) · [Check results](DATA-SCIENTISTS.md) · [Python](#python) · [TypeScript](#typescript) · [Rust](#rust)

| What you receive | What to do next |
|---|---|
| Sure | Check that the earlier decision applies to this caller and task. |
| Maybe, if… | Check the stated condition before proceeding. |
| Silence | No applicable precedent. Ask a person for a decision. |
| No predicted label | The classifier abstained. Record an unanswered case and review the inputs. |
| Open question | An agent has asked, but nobody has decided. Leave the account unchanged. |
| Request refused | Check the [Python](#errors), [TypeScript](#errors-1) or [Rust](#errors-2) error and correct the request. |
| Connection failed | Check connectivity and whether the operation completed before retrying. |

Advice never extends the authority you granted. A signed receipt lets someone check the recorded results. You decide who may receive it.

## What does the next agent receive?

| Task | What B uses | What stays with A |
|---|---|---|
| Shop and Accounts | The project code and saved Map. The local handoff needs no plugin. | A’s personal sign-in and any permission granted only to A. |
| Iris and HAR | A signed receipt. B signs in to verify it. | The encrypted log and its local secrets. |

**Which service is involved?** The SDK uses `ai.dieidos.io` for online checks. Signed-in code analysis can send a numbered graph, result shapes and test verdicts.
The plugin uses `mcp.dieidos.io` for team workflows. A local question does not automatically appear on the Wall.

## Sign-in and retries

Local Shop and Accounts handoffs work without a session. Sign in for the full online examples and to verify a receipt.
Enter the displayed code on the dieidos page using Google or Microsoft. Browser sign-in returns to a local address.

An ordinary sign-in requests `blackboard.read` and `blackboard.write`. The SDK keeps this session in the system’s secure store, or in your dieidos NodeHost if you have one. Python, TypeScript and Rust programs running under the same user account on this computer can reuse it for the same service and client ID. Only one program renews it at a time. Without secure storage, the session lasts only in memory.

To sign out, call `logout`. The SDK attempts to clear the local session and end it at the service. If the service cannot be reached, the message says so. `LOGOUT_INCOMPLETE` names what may still keep it: try again.

**Approvals.** A protected call runs only after the approval service says yes. The SDK asks again after 30 seconds. If the service does not answer, the call is held. A call that has already started is not stopped. In TypeScript, call `await board.admit(fn)` to ask again.

**Choose a service.** For ordinary sign-in, the default is `https://ai.dieidos.io` with the public client `risen-learning-personal`. Override the client with `RISEN_LEARNING_CLIENT_ID`.
Set `RISEN_LEARNING_URL` to use another service. Supply a scheme, host and optional port. Use HTTPS except for local HTTP on `127.0.0.1` or `[::1]`.
The SDK rejects invalid addresses with `DOOR_REFUSED` before connecting. Check the service address displayed at login. Each service has a separate session and local storage protected by the operating system’s secure store.

**Rate limits.** A `TOO_FAST` refusal costs nothing and records nothing. The SDK waits for `Retry-After` on HTTP 429 when supplied, 65 seconds at most.
Otherwise it waits until the next clock second or backs off from 1 to 2, 4 and up to 30 seconds.
After eight waits by default, it returns `TOO_FAST` with the retry delay.

### Registered applications

Use ordinary sign-in for the four examples. If your application needs additional permissions, first register it with the service for the intended account space. The service must allow the requested permissions for that client. You decide whether to grant the requested access.

**Native applications.** Use the registered public client ID (`sdk-` followed by its assigned suffix) and pass 1 to 32 configured `app.*` names in `permissions`. The SDK adds the two Blackboard permissions. Each call opens a new consent flow in the system browser, uses PKCE with S256 and receives the callback at a local address. The SDK rejects the response if the granted permissions differ from the requested set.

| Runtime | Call | Type of `permissions` |
|---|---|---|
| Python | `Client.login_application(client_id, permissions)` | `list[str]` or `tuple[str, ...]` |
| Node.js | `await AsyncClient.loginApplication(clientId, permissions)` | `readonly string[]` |
| Rust | `Client::login_application(client_id, permissions, None)?` | `&[&str]` |

Pass a string for the client ID (`&str` in Rust). To choose a service, pass `endpoint=` in Python, the optional third argument in Node.js or `Some(endpoint)` instead of `None` in Rust.

The native application keeps access in memory only. It cannot open your local personal journals. Your saved sign-in stays separate and does not inherit these permissions. When access expires, sign in to the application again.

**Web applications.** Use the registered web client and its redirect URI on the same origin. Import `beginLogin` and `finishLogin` from `risen-learning/dist/browser/browser.js`. Call `await beginLogin({ clientId, redirectUri, additionalScopes: permissions })` and then `await finishLogin()` on return. For extended requests, the SDK checks that the granted permissions match the requested set at exchange and on each refresh. If they differ, the SDK rejects the response.

## School limits and Map errors

These apply to Python, TypeScript and Rust.

| School limit | Value |
|---|---|
| Situations in one request for advice | 1,920 |
| Moments taught in one day | 600, and 512 KiB |
| Moments per minute, for one person | 1,920 |
| Traits | 1 to 64 numbers in [-1, 1] |
| State sent with each request | 6 MiB |
| All lessons kept on your machine, uncompressed | 64 MiB |

The state limit is usually reached first. Start a new school on a new trail before then.

**School errors**

- `SCHOOL_BUSY` — Another request is running on this school. The SDK neither waits nor retries. Send yours when the first one has finished.

- `SCHOOL_RATE` — More than 1,920 moments in one minute. The SDK neither waits nor retries. Wait a minute, or send smaller batches.

- `SCHOOL_BLOCK_REFUSED`, `SCHOOL_BLOCK_RECOILED` — The returned state does not belong to this school, cannot be read, or is older than yours. Nothing was kept. Send again.

- `SCHOOL_KEY_UNKNOWN` — The lesson is signed with a service signature this version does not know. Nothing was kept. Update the SDK.

- `INVALID_REQUEST` — A value is outside its form: a trait, an Action, a batch size. Nothing was sent. Correct the value.

- `TABLE_UNREAD` — The log on this machine was opened, but its table cannot be read. Update the SDK. If it persists, report it.

`SCHOOL_LESSONS_FULL`, `SCHOOL_FORM` and `DEADLINE` come from the engine: the code is `ENGINE` and the name is in the message.

**Map errors.** The name is in the message. In Python, the error is a `ValueError`. The `risen-learning map` command
prints one line that says which file is concerned and what to do, then exits with code 3.

- `MAP_LINES_EDITED` — `map.aimer` does not match `map.json`: one changed without the other, after a merge or an edit. Review `map.json`, then run `risen-learning map --save`.

- `MAP_MALFORMED`, `SALT_MALFORMED`, `INDEX_MALFORMED` — `map.json`, `salt` or `index.scip` cannot be read, or `salt` is not the one the Map was saved with. During a git merge, see [Merge two Maps](DEVELOPERS.md#merge-two-maps). Otherwise restore `salt`, `map.json` and `map.aimer` from the same commit. Delete a damaged `index.scip` and run `risen-learning map` again.

- `FILE_REFUSED` — `map.aimer` is damaged. Delete it, then run `risen-learning map --save` to write it again from `map.json`.

- `ACTS_MOVED` — Nothing was saved. The message says why: another save is in progress (try again; opening the Map can say so too), or `map.json` or `salt` changed after this Map was opened (run your tests again, then save again).

- `BYPASS_NOT_SAVED` — The run skips a required check, so the Map is not saved. Exit code 1. Fix the code first.

- `OUT_REFUSED` — The engine’s answer does not match the request, so nothing of it is shown. With the Map, your local Map stays as it is: try again. With the log, the operation may have completed: read the log before you retry. If it persists, update the SDK.

- `NO_KEPT_SIGN_IN` — A protected call asked the team’s approval service, and no sign-in is kept on this computer. The call is held. Run `risen-learning login`.

**NodeHost errors.** `POST_…` and `ENTRY_…` concern a dieidos NodeHost, available on request: contact@dieidos.io. Without one, the SDK works and keeps nothing there.

- `POST_ABSENT` — There is no NodeHost on this computer, or it does not answer. Nothing was sent to it.

- `ENTRY_FAILED` — The NodeHost’s answer could not be read. Try again.

- `TOKEN_MISSING`, `TOKEN_ABSENT` — There is no sign-in to use, or the NodeHost keeps none. Sign in first.

- `TOKEN_WRONG_FIRM` — This NodeHost belongs to another account. Sign in with the account it was set up for.

- `RATE_LIMITED` — Too many programs started within a minute. The SDK waits, then tries again.

- `ROUTE_UNKNOWN` — The SDK asked the NodeHost for something it does not offer. Use the SDK’s own calls.

## Python

### Python async client

Use `Client` for synchronous code. With `AsyncClient`, your application can do other work while it waits for the service. Each run below adds one result to a personal log.

```python
from risen_learning import AsyncClient


async def record_result():
    async with (
        await AsyncClient.login(
            context="personal"
        ) as rl
    ):
        results = rl.trail("my-eval")
        await results.write(outcome=1)
        reading = await results.read()
        return reading
```

Call `await record_result()` inside an async function. The context manager closes the client. If you manage its lifetime yourself, use `await rl.aclose()` in a `finally` block.

Each client processes one request at a time. Cancelling the wait can leave a write in progress. Check the log before retrying.

### Online requests

On an evaluation log, the SDK offers four gestures: Write, Read, Deliberate and Decide. Here, Deliberate checks a
fingerprint and Decide signs or verifies a receipt. Team decisions and Skill deliberations go through the dieidos plugin.


```python
# a code to type on the dieidos page
rl = Client.login(context="personal")
trail = rl.trail("my-eval")
# write: 1, -1 or 0
trail.write(outcome=1)
# read: Sure, « Maybe, if… », Silence
print(trail.read().codes)
```

Your personal paths stay on this machine, encrypted, their secret in the secure store (`keyring`,
installed with the package). The engine processes the bytes you send and does not
keep them. The [privacy page](https://risen-learning.com/en/privacy/) describes account data and logs. Without a secure store, a personal path is
refused (`SECURE_STORE_UNAVAILABLE`). Each machine keeps its own paths; nothing is synchronised.
The secret is drawn once, under a lock beside the paths; two processes whose `RISEN_LEARNING_LANES` differ but which
share one secure store must have drawn the secret before they start together.

For browser sign-in, use `Client.login(…, device=False)`. The CLI provides `risen-learning login` and `risen-learning logout`.

**Reuse a session.** `Client.login()` looks for your session in the system keyring.

**Retry settings.** Set `Client(…, max_waits=n)` and inspect `e.retry_after`.

Every other refusal is a `RisenLearningError` with its name in `.code` (see [Errors](#errors)).

The Dieidos analyser (local parsing of Dieidos lines and of a receipt's lines, `risen_learning.dieidos`) is optional: the native module `dieidos`, built from
`dieidos/python` with maturin (`pip install maturin`, then `pip install` that folder). Without it, everything else works, and its first use says how to install it.

Read team activity in bulk. The response contains codes, numbers and opaque identifiers. It omits the original text.

```python
# every page followed for you
traces = Client.login().traces(
    sealed_before="2026-11-01"
)
# pip install "risen-learning[arrow]"
table = traces.to_arrow()
frame = traces.to_pandas()
# schema traces-codes/1
traces.to_csv("traces.csv")
```

Only a team manager may ask (`TRACES_DIRECTION_ONLY`); a team with its own NodeHost keeps its lines on that NodeHost
(`TRACES_ON_THE_POST`).

### On your computer

Your sign-in is kept in the secure store, else in memory (`rl.post_absent` says why). A dieidos NodeHost on this
computer (available on request) is used only once it has proved it holds its configured secret; else nothing is sent to it
(`ENTRY_UNPROVEN`).

Your Skills stay in your AI tool.

### Errors

A request the service refuses records nothing and costs nothing. After a connection failure (`TRANSPORT`, `SESSION`, `NO_ANSWER`) or `OUT_REFUSED`, the operation may have completed: read the log before you retry. The code is in `RisenLearningError.code`. Published codes keep their names.

[School limits and Map errors](#school-limits-and-map-errors) are the same in the three languages.

- `UNAUTHORIZED` — The service does not know the sign-in, or the session ended (a signed-in client renews it once first). Sign in again.

- `OFFER_REFUSED` — The request is not served by this service: outside the four gestures, a store without its `porrection_rate`, an unknown request. Use the request as the service serves it.

- `TOKENS_EXHAUSTED` — No credits remain. In the plugin, Decide and Deliberate cost 10 credits per result. When enabled, the cap is 150 credits per person per 24 hours. All four SDK gestures cost 0 credits. Wait for the renewal (`renews_at` in the balance answer).

- `TOO_FAST` — Too many calls; waited out for you (above). Nothing, or wait longer.

- `ACTS_MOVED` — The path changed between its reading and its writing (another gesture wrote it), or, on a team's path, `seal(…, expect_acts=n)` found another count. Read the path again, then seal.

- `ACCESS_REFUSED` — Your account does not have access to this Board or operation. Sign in with an account authorised to perform this operation on the Board.

- `SESSION_NOT_ATTACHED` — A team's Board not yet attached. Attach it in your AI tool, with the dieidos plugin.

- `LANE_NOT_YOURS` — On a team's Board, the lane belongs to another person. Write on your own lanes.

- `CONTRIBUTION_THROUGH_DECIDE` — On a team's Board, the SDK takes no contribution; in a personal context, a free text (a fact, a question to a colleague, its answer) is refused on this machine, and nothing is sent. Make it in your AI tool, with the dieidos plugin.

- `TRACES_DIRECTION_ONLY`, `TRACES_ON_THE_POST` — Traces in bulk are asked by a team manager alone; a team with its own NodeHost keeps its lines on that NodeHost. Ask a team manager; read them on the NodeHost.

- `LEDGER_UNAVAILABLE`, `BUSY` — The ledger did not answer, or the service is busy. Nothing was done. Send again later.

- `GAME_BUSY` — A calculation is already running on this personal account. Wait for it to finish before starting the next example.

- `REFUSED` — A refusal the service did not name; its text is in the message. Read the message.

- `UNKNOWN_TOOL` — A tool that is not `blackboard.write` or `blackboard.read`, refused before the wire. Use the SDK's own calls.

- `NO_ANSWER` — No answer to the request in the session's entries in time. Read the session again, or wait longer.

- `ENGINE` — The service answered with an error, or a path was not transmitted. Read the message.

- `TRANSPORT`, `SESSION`, `PROTOCOL` — The connection or the MCP session failed, or an answer broke MCP. Send again; `seal(…, expect_acts=n)` seals at most once.

- `AIMER_REQUIRED` — A recall without the store's bytes, and nothing here to give them: the service keeps no store. Present the bytes `seal` handed back.

- `SECURE_STORE_UNAVAILABLE` — A personal path is held on this machine, and there is no secure store (a server, a container, a Linux without a desktop session). Nothing was sent. Run the personal steps in a desktop session: Windows, macOS, or Linux with a Secret Service (GNOME Keyring, KWallet).

- `REST_UNOPENED` — A held path's file does not open: another secret, moved, or changed. Erase the path (`lane.erase()`, a trail's `trail.forget()`) and start it again.

- `HELD_SEAL_UNTAGGED` — The engine's answer to a seal carried no seal: nothing was kept. Send again.

- `HELD_NOT_AIMER` — A held path's bytes were not one `.aimer` container: a held file kept as JSON, or an answer carrying bytes in its JSON, or a blob that is no container. Nothing was kept, or nothing was sent. For a held file: erase the path (`lane.erase()`, `trail.forget()`) and seal it again. For an answer: send again; if it persists, the service is not up to date.

- `HELD_WIRE_TOO_LARGE`, `HELD_WIRE_TOO_MANY_CHUNKS` — A held container (an answer's, or a held file) over its size or its number of chunks, refused before it is read. Nothing was kept. For an answer: send again; for a held file: erase the path and seal it again.

- `SCHOOL_FORMAT_RETIRED` — A school saved in the retired format (a `DSB2` block, an `SBLK` chunk), refused before anything is opened or sent. Erase the school (`trail.forget()`) and declare it again.

- `SCHOOL_LESSONS_REFUSED` — A request carried a school's lessons: only its state ever goes to the service, for advice as for a day. Nothing was sent. Nothing to do on your side: the SDK never sends them; report it if you see it.

- `ENGINE` with `SCHOOL_LESSONS_FULL` in the message — The limit is 64 MiB for all uncompressed lessons. The separate 6 MiB state limit can be reached earlier. Keep the existing trail and start a new school on a new trail.

- `CLIENT_CLOSED` — The `AsyncClient` was closed. Create a new one.

- `MASTER_NOT_HELD` — A "what if" names a master path that is not held on this machine. Nothing was sent. Seal on the master path here first.

- `NOT_HELD` — A gesture that is not served on a held path, or a consolidation outside your own paths. Use your own paths.

A sign-in refusal is a `LoginError` with its `code`: `DISCOVERY` (the service's OAuth metadata refused), `DEVICE` (no
device grant, or the code refused), `SERVER`, `TOKEN`, `expired_token`, `access_denied`, or the server's own
(`invalid_grant`…), passed as it is: sign in again.

Licence: Apache-2.0.

## TypeScript

Use [`Client` in a Node.js script](DATA-SCIENTISTS.md#typescript) to work with a personal log. It blocks the calling thread until each operation completes. Always release the worker with `close()` in a `finally` block.

If you receive `OUTCOME_UNKNOWN`, check the log before repeating a write. The operation may have completed. After `close()` or `logout()`, create a new client before using the log again (`CLIENT_CLOSED`).

Use `AsyncClient` in Node.js for team activity, approvals and other asynchronous operations. In a browser, import `AsyncClient` from `risen-learning/dist/browser/browser.js`. The browser entry point supports asynchronous calls only.

### Online requests

On an evaluation log, the SDK offers four gestures: Write, Read, Deliberate and Decide. Here, Deliberate checks a
fingerprint and Decide signs or verifies a receipt. Team decisions and Skill deliberations go through the dieidos plugin.


```ts
import {
  AsyncClient
} from "risen-learning";

const me = await AsyncClient.login({
  context: "personal"
});
const trail = me.trail("my-eval");
await trail.write({ outcome: 1 });
console.log((await trail.read()).codes);
```

Your personal paths stay on this machine, encrypted, their secret in the secure store (the optional
dependency `@napi-rs/keyring`). The engine processes the bytes you send and does not
keep them. The [privacy page](https://risen-learning.com/en/privacy/) describes account data and logs. Without a secure store — a browser,
a server without one — a personal path is refused (`SECURE_STORE_UNAVAILABLE`). Each machine keeps its own paths.
The secret is drawn once, under a lock beside the paths; two processes whose `RISEN_LEARNING_LANES` differ but which
share one secure store must have drawn the secret before they start together.

In Node.js, use `AsyncClient.login(endpoint, { device: false })` to sign in through a browser. For web applications, see [registered applications](#registered-applications) for the `beginLogin` flow.

**Reuse a session.** `AsyncClient.login()` looks for your session in the system keyring via `@napi-rs/keyring`.

**Retry settings.** Set `{ maxWaits: n }` and inspect `e.retryAfter`.

Every other refusal is a `RisenLearningError` with its name in `.code` (see [Errors](#errors-1)).

Read team activity in bulk. The response contains codes, numbers and opaque identifiers. It omits the original text.

```ts
import {
  AsyncClient
} from "risen-learning";

const team = await AsyncClient.login();
const traces = await team.traces({
  sealedBefore: "2026-11-01"
});
traces.toRecords();
traces.toColumns();
traces.toCsv();
```

Only a team manager may ask (`TRACES_DIRECTION_ONLY`); a team with its own NodeHost keeps its lines on that NodeHost
(`TRACES_ON_THE_POST`).

### On your computer

Your sign-in is kept in the secure store, else in memory (`rl.post?.absent` says why). A dieidos NodeHost on this
computer (available on request) is used only once it has proved it holds its configured secret; else nothing is sent to it
(`ENTRY_UNPROVEN`).

Your Skills stay in your AI tool.

### Errors

A request the service refuses records nothing and costs nothing. After a connection failure (`TRANSPORT`, `SESSION`, `NO_ANSWER`) or `OUT_REFUSED`, the operation may have completed: read the log before you retry. The code is in `RisenLearningError.code`. Published codes keep their names.

[School limits and Map errors](#school-limits-and-map-errors) are the same in the three languages.

- `UNAUTHORIZED` — The service does not know the sign-in, or the session ended (a signed-in client renews it once first). Sign in again.

- `OFFER_REFUSED` — The request is not served by this service: outside the four gestures, a store without its `porrection_rate`, an unknown request. Use the request as the service serves it.

- `TOKENS_EXHAUSTED` — No credits remain. In the plugin, Decide and Deliberate cost 10 credits per result. When enabled, the cap is 150 credits per person per 24 hours. All four SDK gestures cost 0 credits. Wait for the renewal (`renews_at` in the balance answer).

- `TOO_FAST` — Too many calls; waited out for you (above). Nothing, or wait longer.

- `ACTS_MOVED` — The path changed between its reading and its writing (another gesture wrote it), or, on a team's path, `seal(…, { expectActs })` found another count. Read the path again, then seal.

- `ACCESS_REFUSED` — Your account does not have access to this Board or operation. Sign in with an account authorised to perform this operation on the Board.

- `SESSION_NOT_ATTACHED` — A team's Board not yet attached. Attach it in your AI tool, with the dieidos plugin.

- `LANE_NOT_YOURS` — On a team's Board, the lane belongs to another person. Write on your own lanes.

- `CONTRIBUTION_THROUGH_DECIDE` — On a team's Board, the SDK takes no contribution; in a personal context, a free text (a fact, a question to a colleague, its answer) is refused on this machine, and nothing is sent. Make it in your AI tool, with the dieidos plugin.

- `TRACES_DIRECTION_ONLY`, `TRACES_ON_THE_POST` — Traces in bulk are asked by a team manager alone; a team with its own NodeHost keeps its lines on that NodeHost. Ask a team manager; read them on the NodeHost.

- `LEDGER_UNAVAILABLE`, `BUSY` — The ledger did not answer, or the service is busy. Nothing was done. Send again later.

- `GAME_BUSY` — A calculation is already running on this personal account. Wait for it to finish before starting the next example.

- `REFUSED` — A refusal the service did not name; its text is in the message. Read the message.

- `UNKNOWN_TOOL` — A tool that is not `blackboard.write` or `blackboard.read`, refused before the wire. Use the SDK's own calls.

- `NO_ANSWER` — No answer to the request in the session's entries in time. Read the session again, or wait longer.

- `ENGINE` — The service answered with an error, or a path was not transmitted. Read the message.

- `TRANSPORT`, `SESSION`, `PROTOCOL` — The connection or the MCP session failed, or an answer broke MCP. Send again; `seal(…, { expectActs })` seals at most once.

- `AIMER_REQUIRED` — A recall without the store's bytes, and nothing here to give them: the service keeps no store. Present the bytes `seal` handed back.

- `SECURE_STORE_UNAVAILABLE` — A personal path is held on this machine, and there is no secure store (a browser, or `@napi-rs/keyring` missing). Nothing was sent. Run it in Node, on a machine with a secure store.

- `REST_UNOPENED` — A held path's file does not open: another secret, moved, or changed. Erase the path (`lane.erase()`, a trail's `trail.forget()`) and start it again.

- `HELD_SEAL_UNTAGGED` — The engine's answer to a seal carried no seal: nothing was kept. Send again.

- `MASTER_NOT_HELD` — A "what if" names a master path that is not held on this machine. Nothing was sent. Seal on the master path here first.

- `NOT_HELD` — A gesture that is not served on a held path, or a consolidation outside your own paths. Use your own paths.

- `HELD_NOT_AIMER` — What the engine compiles travels and is kept as `.aimer` only: a held file kept as JSON, a container that does not read, or an answer carrying its bytes as JSON. Nothing was sent, or nothing kept. For a held file, erase the path (`lane.erase()`, `trail.forget()`) and seal it again; otherwise send again.

- `HELD_WIRE_TOO_LARGE`, `HELD_WIRE_TOO_MANY_CHUNKS` — A held container is over its size or its number of chunks, refused before it is read. Nothing was kept. For an answer, send again. For a held file, erase the path and record again.

- `SCHOOL_FORMAT_RETIRED` — A school in the retired format (`DSB2`), held here or in the engine's answer. Nothing was sent, or nothing kept. Erase the school (`trail.forget()`) and declare it again.

- `SCHOOL_LESSONS_REFUSED` — A school's lesson chunks were sent to the service: only its state goes, to Deliberate as to Decide. This client never sends them; nothing was sent. Send the state alone.

- `ENGINE` with `SCHOOL_LESSONS_FULL` in the message — The limit is 64 MiB for all uncompressed lessons. The separate 6 MiB state limit can be reached earlier. Keep the existing trail and start a new school on a new trail.

A sign-in refusal is a `LoginError` with its `code`: `DISCOVERY` (the service's OAuth metadata refused), `DEVICE` (no
device grant, or the code refused), `SERVER`, `TOKEN`, `expired_token`, `access_denied`, or the server's own
(`invalid_grant`…), passed as it is: sign in again.

Licence: Apache-2.0.

## Rust

### Rust async client

Use `Client` for synchronous code. With `AsyncClient`, your application can do other work while it waits for the service. Each run below adds one result to a personal log.

```rust
use risen_learning::AsyncClient;

let rl =
    AsyncClient::login(None, None)
        .await?;
let results = rl.trail("my-eval")?;
results.write(1, None).await?;
let reading = results.read().await?;
```

Enable the `secure-store` feature for personal logs. Run the snippet inside an async function that propagates errors. Dropping the client releases local resources. Sign out explicitly to remove the saved session.

Each client processes one request at a time. Cancelling the wait can leave a write in progress. Check the log before retrying.

### Online requests

On an evaluation log, the SDK offers four gestures: Write, Read, Deliberate and Decide. Here, Deliberate checks a
fingerprint and Decide signs or verifies a receipt. Team decisions and Skill deliberations go through the dieidos plugin.


```rust
// a code to type on the dieidos page
let me = Client::login(None, None)?
    .context("personal");
let trail = me.trail("my-eval")?;
// write: 1, -1 or 0
trail.write(1, None)?;
// read: Sure, « Maybe, if… », Silence
let reading = trail.read()?;
```

Your personal paths stay on this machine, encrypted, their secret in the secure store, with the
`secure-store` feature (`cargo add risen-learning --features secure-store`; on Linux it needs the D-Bus development files). The engine processes the bytes you send and does not
keep them. The [privacy page](https://risen-learning.com/en/privacy/) describes account data and logs. Without it, or without
a secure store, a personal path is refused (`SECURE_STORE_UNAVAILABLE`). Each machine keeps its own paths.
The secret is drawn once, under a lock beside the paths; two processes whose `RISEN_LEARNING_LANES` differ but which
share one secure store must have drawn the secret before they start together.

Use `Client::login(endpoint, Some(false))` for browser sign-in or `Client::login_as(endpoint, device, Some(client_id), say, open_url)` for another public client.

**Reuse a session.** `Client::login` looks for your session in the system keyring with the `secure-store` feature.

**Retry settings.** Set `.max_waits(n)` on the client and inspect `e.retry_after()` (a `Duration`).

Every other refusal is an `Error` with its name in `.code` (see [Errors](#errors-2)).

A receipt in Dieidos lines: `risen_learning::dd`.

### On your computer

Your sign-in is kept in the secure store (feature `secure-store`), else in memory (`rl.post_absent()` says why). A
dieidos NodeHost on this computer (available on request) is used only once it has proved it holds its configured secret;
else nothing is sent to it (`ENTRY_UNPROVEN`).

### Errors

A request the service refuses records nothing and costs nothing. After a connection failure (`TRANSPORT`, `SESSION`, `NO_ANSWER`) or `OUT_REFUSED`, the operation may have completed: read the log before you retry. The code is in `Error.code`. Published codes keep their names.

[School limits and Map errors](#school-limits-and-map-errors) are the same in the three languages.

- `UNAUTHORIZED` — The service does not know the sign-in, or the session ended (a signed-in client renews it once first). Sign in again.

- `OFFER_REFUSED` — The request is not served by this service: outside the four gestures, a store without its `porrection_rate`, an unknown request. Use the request as the service serves it.

- `TOKENS_EXHAUSTED` — No credits remain. In the plugin, Decide and Deliberate cost 10 credits per result. When enabled, the cap is 150 credits per person per 24 hours. All four SDK gestures cost 0 credits. Wait for the renewal (`renews_at` in the balance answer).

- `TOO_FAST` — Too many calls; waited out for you (above). Nothing, or wait longer.

- `ACTS_MOVED` — The path changed between its reading and its writing (another gesture wrote it), or, on a team's path, `seal_expecting` found another count. Read the path again, then seal.

- `ACCESS_REFUSED` — Your account does not have access to this Board or operation. Sign in with an account authorised to perform this operation on the Board.

- `SESSION_NOT_ATTACHED` — A team's Board not yet attached. Attach it in your AI tool, with the dieidos plugin.

- `LANE_NOT_YOURS` — On a team's Board, the lane belongs to another person. Write on your own lanes.

- `CONTRIBUTION_THROUGH_DECIDE` — On a team's Board, the SDK takes no contribution; in a personal context, a free text (a fact, a question to a colleague, its answer) is refused on this machine, and nothing is sent. Make it in your AI tool, with the dieidos plugin.

- `TRACES_DIRECTION_ONLY`, `TRACES_ON_THE_POST` — Traces in bulk are asked by a team manager alone; a team with its own NodeHost keeps its lines on that NodeHost. Ask a team manager; read them on the NodeHost.

- `LEDGER_UNAVAILABLE`, `BUSY` — The ledger did not answer, or the service is busy. Nothing was done. Send again later.

- `GAME_BUSY` — A calculation is already running on this personal account. Wait for it to finish before starting the next example.

- `REFUSED` — A refusal the service did not name; its text is in the message. Read the message.

- `UNKNOWN_TOOL` — A tool that is not `blackboard.write` or `blackboard.read`, refused before the wire. Use the SDK's own calls.

- `SECURE_STORE_UNAVAILABLE` — A personal path is held on this machine, and there is no secure store (or no `secure-store` feature). Nothing was sent. Build with `--features secure-store`, on a machine with a secure store.

- `REST_UNOPENED` — A held path's file does not open: another secret, moved, or changed. Erase the path (`lane.erase()`, a trail's `trail.forget()`) and start it again.

- `HELD_SEAL_UNTAGGED` — The engine's answer to a seal carried no seal: nothing was kept. Send again.

- `HELD_NOT_AIMER` — A held path's bytes are not one `.aimer` container (`held-wire/1`): a file kept before it (JSON), an answer carrying bytes in its JSON, a lesson chunk outside a Decide's answer, a malformed container. Nothing was sent, nothing kept. For a file: erase the path (`lane.erase()`, `trail.forget()`) and seal it again. Otherwise send again.

- `HELD_WIRE_TOO_LARGE`, `HELD_WIRE_TOO_MANY_CHUNKS` — A held container is over its size or its number of chunks, refused before it is read. Nothing was kept. For an answer, send again. For a held file, erase the path and record again.

- `OUTCOME_UNKNOWN`, `WORKER_UNAVAILABLE` — `AsyncClient` only. The worker stopped before it answered: the operation may have completed, read the log before you retry. Or the worker could not start: nothing was sent.

- `SCHOOL_FORMAT_RETIRED` — A school saved in the retired format (`DSB2`, `SBLK`), refused before anything is read. Nothing was sent. Erase the trail (`trail.forget()`) and declare the school again.

- `SCHOOL_LESSONS_REFUSED` — The service refused a request carrying a school's lesson chunks: only the school's state goes with a gesture. This client never sends them. Update the SDK; report it if it persists.

- `ENGINE` with `SCHOOL_LESSONS_FULL` in the message — The limit is 64 MiB for all uncompressed lessons. The separate 6 MiB state limit can be reached earlier. Keep the existing trail and start a new school on a new trail.

- `MASTER_NOT_HELD` — A "what if" names a master path that is not held on this machine. Nothing was sent. Seal on the master path here first.

- `NOT_HELD` — A gesture that is not served on a held path, or a consolidation outside your own paths. Use your own paths.

- `NO_ANSWER` — No answer to the request in the session's entries in time. Read the session again, or wait longer.

- `ENGINE` — The service answered with an error, or a path was not transmitted. Read the message.

- `TRANSPORT`, `SESSION`, `PROTOCOL` — The connection or the MCP session failed, or an answer broke MCP. Send again; `seal_expecting` seals at most once.

- `AIMER_REQUIRED` — A recall without the store's bytes, and nothing here to give them: the service keeps no store. Present the bytes `seal` handed back (`recall_held`).

- `INSTANT`, `PAGE` — Not an ISO 8601 instant, a page not from 1. Give the value in its form.

- `VALUE` — A resource or a deadline is not in its form. Nothing was sent. Correct the value.

- `NO_STEP`, `NOT_A_MOVE` — A game was asked about before its first step, or given a move it does not have. Nothing was sent. Play a step first, or use one of the game’s moves.

- `ACTION_REFUSED` — An Action is a number from 1 to 12. Nothing was sent. Correct the number.

A sign-in refusal is an `Error` too, with its `code`: `DISCOVERY` (the service's OAuth metadata refused), `DEVICE` (no
device grant, or the code refused), `SERVER`, `TOKEN`, `expired_token`, `access_denied`, `LOOPBACK`, `RANDOM`, or the server's own
(`invalid_grant`…), passed as it is: sign in again.

Licence: Apache-2.0.
