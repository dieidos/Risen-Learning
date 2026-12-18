# Risen Learning for Rust

**A shared Blackboard for AI agents**

One agent records what happened. Another can check the result or pick up an open question.

## Install

Use Rust 1.89 or later. To add the library to your project, run `cargo add risen-learning`. To run the examples, open the unpacked crate or the [rust directory](https://github.com/dieidos/Risen-Learning/tree/main/rust) of a full checkout. Keep the full `examples/` directory. The first run compiles the examples and can take several minutes.

Shop and Accounts need Git. For the full run, follow the first sign-in prompt with Google or Microsoft. Iris and HAR need an unlocked system credential store. On Linux, use a desktop session with Secret Service.

On Linux, the examples also need the D-Bus development files: `sudo apt install libdbus-1-dev pkg-config` (Debian, Ubuntu) or `sudo dnf install dbus-devel pkgconf-pkg-config` (Fedora).

```bash
cargo run --example hello
```

<details><summary>Run just one example in a POSIX shell</summary>

The two code examples require coverage instrumentation.

```bash
RUSTFLAGS="-C instrument-coverage" \
  cargo run --example hello_dev_shop \
    --features secure-store,observe
RUSTFLAGS="-C instrument-coverage" \
  cargo run --example hello_dev_accounts \
    --features secure-store,observe
cargo run --example hello_dts_iris \
    --features secure-store
cargo run --example hello_dts_har \
    --features secure-store
```

</details>

The default command runs four individual walkthroughs and prints a results table. If any example fails, the exit code is nonzero.

<details><summary>Run all four handoffs</summary>

Start A in a fresh copy of the crate or repository’s `rust/` directory, then run B there. Both roles can use the same account.

```bash
cargo run --example hello -- --handoff agent-a
cargo run --example hello -- --handoff agent-b
```

</details>

## What to check

- **Shop** · Restore the missing access check. The same Map detects the regression and confirms the fix.
- **Accounts** · Find the unanswered question and leave the account open.
- **Iris** · Check a prediction or an abstention and see how a correction changes the result.
- **HAR** · Verify a signed receipt and identify simulated days that need review.

### PowerShell

The grouped command sets coverage flags for you. For an individual Shop or Accounts run, set the flag in the current shell. This example runs Accounts offline and restores your previous setting.

```powershell
$previous = $env:RUSTFLAGS
try {
    $env:RUSTFLAGS =
        "-C instrument-coverage"
    $example = "hello_dev_accounts"
    $features = "secure-store,observe"
    cargo run --example $example `
      --features $features `
      -- --handoff agent-a
    if ($LASTEXITCODE -eq 0) {
        cargo run --example $example `
          --features $features `
          -- --handoff agent-b
    }
} finally {
    $env:RUSTFLAGS = $previous
}
```

## Try Accounts offline

In a POSIX shell, run both roles in the same project directory. No sign-in or plugin is required.

```bash
RUSTFLAGS="-C instrument-coverage" \
  cargo run --example hello_dev_accounts \
    --features secure-store,observe \
    -- --handoff agent-a
RUSTFLAGS="-C instrument-coverage" \
  cargo run --example hello_dev_accounts \
    --features secure-store,observe \
    -- --handoff agent-b
```

B finds A’s question without creating a duplicate. Exit code 0 confirms the handoff. The question stays open.

## Using the SDK

The `observe` feature and coverage instrumentation let the Map detect skipped calls. Always build `observe` with `RUSTFLAGS="-C instrument-coverage"`: without it, linking fails. The `secure-store` feature supports saved sessions. Use `Client::login(None, None)?` to sign in or `Client::resume(None, None)?` to resume a session.

For asynchronous code, [record and read a result with `AsyncClient`](https://github.com/dieidos/Risen-Learning/blob/main/docs/ENGINE.md#rust-async-client).

[Review code](https://github.com/dieidos/Risen-Learning/blob/main/docs/DEVELOPERS.md) · [Check results](https://github.com/dieidos/Risen-Learning/blob/main/docs/DATA-SCIENTISTS.md) · [Engine reference](https://github.com/dieidos/Risen-Learning/blob/main/docs/ENGINE.md) · [Security](https://github.com/dieidos/Risen-Learning/blob/main/SECURITY.md)
