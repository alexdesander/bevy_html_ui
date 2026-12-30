# Contributing

You need Rust 2024 with the target `wasm32-unknown-unknown`, and Chromium for the browser tests. Read [Architecture](docs/architecture.md) for a map of the code.

## While you work

```sh
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features -- --test-threads=4
```

Run one module's tests with `cargo test --all-features --lib layout::`.

## Before you merge

```sh
cargo fmt --all --check

# Every configuration compiles without a warning
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo clippy -p bevy_html_ui --all-targets -- -D warnings
cargo clippy -p bevy_html_ui --all-targets --no-default-features -- -D warnings
cargo clippy -p bevy_html_ui --all-targets --no-default-features --features fluent -- -D warnings
cargo clippy -p bevy_html_ui --target wasm32-unknown-unknown --all-features -- -D warnings
cargo clippy -p web-test --lib --target wasm32-unknown-unknown --all-features -- -D warnings
cargo xwin check -p bevy_html_ui --all-features --target x86_64-pc-windows-msvc
RUSTDOCFLAGS="-D warnings" cargo doc -p bevy_html_ui --all-features --no-deps

# Tests: the core, everything, and the browser
cargo test -p bevy_html_ui --no-default-features -- --test-threads=4
cargo test --workspace --all-features -- --test-threads=4
cargo run --release -p web-test
```

If you touched a hot path, run the [benchmarks](docs/performance.md#measuring) too. They fail above fixed limits.

## Tests

| Where | What |
| --- | --- |
| `src/**/tests.rs`, `src/**/tests/` | Unit tests beside the code |
| [tests/ui](tests/ui/README.md) | HTML cases with what Chromium made of them: boxes, styles, pictures, events |
| `src/docs_tests` | Checks the tables and examples of the documentation against the code |
| `tools/web-test` | The plugin in a real browser |
| `fuzz` | Fuzz targets |

To record a new case from Chromium, see [tests/ui/README.md](tests/ui/README.md#adding-a-case).

## Fuzzing

Install nightly Rust and `cargo-fuzz`. Each target says at the top of its file how to seed its corpus. Do that first: without valid documents, `ui_html` and `ui_layout` never reach their checks.

```sh
cargo +nightly fuzz run ui_bind --release -- -max_total_time=60 -rss_limit_mb=2048 -malloc_limit_mb=2048
```

The targets are `ui_bind`, `ui_css`, `ui_expr`, `ui_html`, `ui_interact`, `ui_layout`, `ui_motion` and `ui_mutate`.

## Code

- One file, one topic. `mod.rs` is a short front door that says where things are.
- Documents are untrusted: no input may panic or run without a bound. New bounds go into `src/limits.rs`.
- When a behavior copies Chromium, record a case that shows it.
- Comments say why. The first line of a doc comment says what an item is, alone.

## Documentation

- Every fact has one place. Other pages link to it.
- Start a page with an example. Keep paragraphs short, and prefer a list or a table.
- Rust examples are compiled as doctests. The tables of the reference pages are checked by `src/docs_tests`.
- One paragraph is one line. Do not wrap by hand.
