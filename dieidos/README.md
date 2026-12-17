# Dieidos · The language of eight symbols

Dieidos lets people and software read the same record of an action. A person can read the symbols. A program can use keyboard notation. Both forms describe the same block.

The `dieidos` crate parses either form, including mixed input. If a line falls outside the grammar, the parser returns a named error.

## Try it in Rust

Add the crate to your project with `cargo add dieidos`. Paste this example into `src/main.rs` and run `cargo run`.

```rust
use dieidos::{parse, write, Form};

fn main() {
    let input = "[vous → service] [équipe e]   ? ⇆? Ⓣi\n[service] [équipe e]   Ⓨa ⇆t1:3 Ⓣi ⊐s =2\n";
    let block = parse(input).expect("valid Dieidos block");
    let keyboard = write(&block, Form::Keyboard);
    println!("{keyboard}");

    let restored = parse(&keyboard).expect("valid keyboard notation");
    assert_eq!(write(&restored, Form::Glyph), write(&block, Form::Glyph));
}
```

The example prints the keyboard form of a request and reply. The assertion checks that converting it back preserves the same symbols in canonical form. Spacing may change.

## Check the grammar

From the repository root, run `cargo test -p dieidos`. The file `dieidos/vectors/dieidos-v3.json` contains the example above, other valid blocks and rejected inputs with their expected error codes.

Parsing checks the structure of a record. It does not grant permission to perform the action.

[Source and tests](https://github.com/dieidos/Risen-Learning/tree/main/dieidos) · [Apache-2.0 licence](https://github.com/dieidos/Risen-Learning/blob/main/dieidos/LICENSE)
