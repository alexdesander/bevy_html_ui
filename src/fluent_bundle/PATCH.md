# Changes to fluent-bundle 0.16.0

This folder is a modified copy of `fluent-bundle` 0.16.0, from [crates.io](https://crates.io/crates/fluent-bundle/0.16.0) and [projectfluent/fluent-rs](https://github.com/projectfluent/fluent-rs).

**License:** the original is available under Apache-2.0 or MIT. It is used here under the [MIT license](LICENSE-MIT), © 2017 Mozilla. Keep that file with the code.

## Behavior

- `types/number.rs` adds `FluentNumber::displayed` for half-even rounding to the maximum fraction digits (by default three or the requested minimum, whichever is greater), then padding to the minimum. Plural operands use those digits, and so does the number formatter of the crate. For operands larger than a `u64`, the low digits used by plural rules survive without overflowing, even at 20 fraction digits.
- `types/mod.rs` compares displayed numeric values for exact selector keys, ignoring formatting options.
- `resolver/scope.rs` passes bare `true` and `false` for `useGrouping` as selector strings. Fluent parses them as references to messages named `true` and `false`.
- `resource.rs` treats an entry with a broken attribute as junk even when the parser returns a partial entry followed by junk. This keeps the whole previous entry on reload.
- `bundle.rs` and `entry.rs` keep messages, terms and functions in separate namespaces, so `brand`, `-brand` and a message named `NUMBER` next to the `NUMBER()` function can coexist.
- `bundle.rs` adds `FluentBundle::add_resource_with_conflicts`, which reports the rejected source entry for each duplicate so the catalog can locate it. `add_resource` calls it.

## Form

- It is a module of this crate instead of a crate, in Rust 2024.
- What this crate does not use is removed: the bundle for a single thread, values of custom types, ordinal numbers and currencies, the built-in `NUMBER` (`src/translation/fluent/number.rs` has another one), overriding resources, the examples in the documentation, and the benchmarks.
- A bundle has one language instead of a list.
