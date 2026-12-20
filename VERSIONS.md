# Versions and compatibility

Use the same SDK version across your team and CI. Python, TypeScript and Rust share a version number and a Map.

## Upgrading to `0.1.3`

Pin the version you test, for example `risen-learning==0.1.3` in Python. Upgrade every program on a computer, so that they share one sign-in.

- Saved Maps do not change. Versions `0.1.2` and `0.1.3` read each other’s Maps.
- `risen-learning map` comes with each package. The npm package no longer uses Python, so the error `MAP_NEEDS_PYTHON` is gone. [What reads your code](docs/DEVELOPERS.md#at-the-terminal-one-command)
- New error codes: `LOGOUT_INCOMPLETE` when a sign-in may remain on the computer, and `RATE_LIMITED` when too many programs start within a minute. [What to do for each](docs/ENGINE.md)

From a version before `0.1.2`, follow the steps below first.

## Upgrading to `0.1.2`

If you build from source, use Rust 1.89 or later.

If your project already has a Map:

1. Stop older agents and test runs before upgrading. An older process can overwrite a newer save.
2. Check `.risen-learning/` in Git. If a merge lost or mixed files, restore `salt`, `map.json` and `map.aimer` together from the last good commit.
3. Upgrade the team and CI. Have one person run the tests under the probes (`pytest --probes` in Python), review the results, run `risen-learning map --save` and commit the Map.

Older Maps open without `salt_mark`. Saving adds this optional field to `map.json` so the SDK can detect a mismatched salt.
Node and Rust expose the existing error names `MAP_MALFORMED` for an invalid Map and `SALT_MALFORMED` for an invalid salt.

## What stays the same within `0.1.x`

Each release is checked against the public contract before publication.

- Exported names and signatures in Python, TypeScript and Rust.
- Commands, options, exit codes and error codes. Match errors by code because wording can change.
- The three committed Map files and the ability to verify previously signed receipts.

Private names starting with `_`, TypeScript members marked `@internal`, the `risen-learning-core` crate, local working files,
terminal formatting and engine advice can change independently.

## Planning an upgrade

Patch releases contain fixes. Before 1.0, a new minor version such as `0.2.0` may introduce breaking changes.
From `1.0.0` onward, breaking API changes require a new major version.

## If a release has a problem

Fixes ship under a new version number. The [changelog](CHANGELOG.md) explains why a release was deprecated or yanked.
Security fixes go to the latest release. See [Security](SECURITY.md) to report a vulnerability.
