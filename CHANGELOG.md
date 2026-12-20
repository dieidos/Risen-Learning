# Changelog — Risen Learning SDK

## 0.1.3

- **One package for your language.** `risen-learning map` now comes with each of the three packages. Python reads your Python code without any other tool. Rust projects use `cargo install risen-learning` and `rust-analyzer`. [What each one needs](docs/DEVELOPERS.md#at-the-terminal-one-command)
- **Sign in once.** Python, TypeScript and Rust programs share one sign-in on your computer and renew it one at a time.
- **Sign out.** `logout` erases the sign-in from your computer and ends it at the service. If the service cannot be reached, the message says so.
- **Approvals.** The SDK asks the team again after 30 seconds, for a protected call as for a question. If the service does not answer, the protected call is held.
- **Reference.** The [engine guide](docs/ENGINE.md) lists more error codes, with what to do for each.

## 0.1.2

**Before upgrading from 0.1.0 or 0.1.1**, stop older writers. If a merge lost Map files and you saved afterwards,
restore the last complete Map from Git. See [Upgrading to 0.1.2](VERSIONS.md#upgrading-to-012). Source builds require Rust 1.89 or later.

- **The article.** [Presence, Convergence, Emergence: the Riemann hypothesis practised by Risen Learning](https://doi.org/10.5281/zenodo.24686158) is published. [Its repository](https://github.com/dieidos/Presence_Convergence_Emergence) lets you check a signed receipt and recompute the results.
- **Saving a Map.** A stale save fails with `ACTS_MOVED`. On drives with file locking, writers take turns and readers see complete files.
- **Opening a Map.** The SDK refuses saved Maps missing `map.json` or `salt` and detects mismatched salts on Maps saved with 0.1.2. An unreadable Map causes `pytest --probes` to exit with 3.
- **Interrupted tests.** If a write stops after invalidating the previous verdicts, `risen-learning map` and `risen-learning map --save` exit with 3 until you rerun the tests.
- **Git merges.** Shared history counts once. If both branches changed the same result differently, the SDK reports the conflict and exits with 1. See [Merge two Maps](docs/DEVELOPERS.md#merge-two-maps).
- **Signed-in advice.** `map.simulate()` brings the engine's advice and its proof of unreachable code to every signed-in Map, in Python and TypeScript as in Rust.
- **Examples.** Receipt examples print the service response. Session tables show how to reuse a sign-in.

## 0.1.1

- Run four examples in Python, TypeScript or Rust, either solo or as two separate roles.
- **Shop and Accounts** — Compare test runs against a saved Map and pass an open question to the next agent without granting approval.
- **Iris and HAR** — Review corrected predictions and simulated activities. Verify a signed receipt without sharing the evaluation log.
- **Iris bonus** — Draw a flower offline with `risen-learning hello iris --draw` in Python.
- **The Map in git** — Commit `salt`, `map.json` and `map.aimer` together. Review `map.json`: `map.aimer` holds the same Map in binary. If `map.aimer` is missing or does not match, `risen-learning map --save` writes it again.
- **Accepted findings** — `risen-learning map --save` lists the duplicates and changed results it accepts, and exits with code 1 for that run. Only a bypassed check is refused.
- **npm** — Import from `risen-learning` or `risen-learning/dist/browser/browser.js`. Other internal files are not exposed.

## 0.1.0

First release.
