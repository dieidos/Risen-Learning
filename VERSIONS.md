# Versions and compatibility

What you can rely on when you upgrade the Risen Learning SDK. Python, TypeScript and Rust share one version number.

| Release | What changes | What you do |
|---|---|---|
| `0.1.x` | Fixes. Your code, commands and saved files keep working. | Upgrade when you like. |
| `0.2.0`, `0.3.0`… | New features. A breaking change can happen here. The changelog says so and shows what to change. | Read the changelog first. |
| `1.0.0` | The public API is stable. Later breaking changes wait for `2.0.0`. | |

## What stays the same from `0.1.1`, within `0.1.x`

- The names and signatures exported by `risen_learning` (Python), `risen-learning` (npm) and the `risen_learning` crate.
- The `risen-learning` commands, their options and their exit codes.
- The error codes. The wording of a message can improve: test the code, not the sentence.
- The files you commit in `.risen-learning/`: `salt`, `map.json` and `map.aimer`.
- Receipts. A receipt signed today stays verifiable with later `0.1.x` releases.

From `0.1.1` on, every release is compared with this list before it is published.

## What can change at any time

Names that start with `_`, the `risen-learning-core` crate, files your project does not commit, the layout of terminal text and
the engine’s advice.

## If a release has a problem

A fix comes out under a new number. The affected release is marked as deprecated or yanked, with the reason in the
[changelog](CHANGELOG.md). Security fixes go to the latest release. To report a vulnerability, see [Security](SECURITY.md).

Pin the version you test with, for example `risen-learning==0.1.1`, and upgrade on purpose. Use the same version across your
team and CI: they share the Map.
