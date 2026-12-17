# Changelog — Risen Learning SDK

## 0.1.1

- Run four examples in Python, TypeScript or Rust, either solo or as two separate roles.
- **Shop and Accounts** — Compare test runs against a saved Map and pass an open question to the next agent without granting approval.
- **Iris and HAR** — Review corrected predictions and simulated activities. Verify a signed receipt without sharing the evaluation log.
- **Iris bonus** — Draw a flower offline with `risen-learning hello iris --draw` in Python.
- **The Map in git** — Commit `salt`, `map.json` and `map.aimer` together. Review `map.json`: `map.aimer` holds the same Map in binary. If a merge keeps only one of them, `risen-learning map --save` writes `map.aimer` again.
- **Accepted findings** — `risen-learning map --save` lists the duplicates and changed results it accepts, and exits with code 1 for that run. Only a bypassed check is refused.
- **npm** — Import from `risen-learning` or `risen-learning/dist/browser/browser.js`. Other internal files are not exposed.

## 0.1.0

First release.
