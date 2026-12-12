# Beyond the gate

The gate can't check these; reviewers keep catching them. Back to [SKILL.md](SKILL.md).

## Changing shared code

- Look for a function, type or constant that already does the job under another name before you
  add one, in the crate and in the workspace's other crates.
- Fix a bug where it happens. When one caller of a shared function misbehaves, change that caller,
  not the contract the other callers rely on. If the contract must change, run and extend the
  tests of its existing callers.
- When you move or rename a `pub` item, switch every caller in the same change; keep no
  deprecated alias or re-export. In a crate other crates depend on, ask before you change a `pub`
  API.
- A state with more than two values is an `enum` matched without a `_` arm, not a pair of `bool`s
  or an `Option<bool>` where `None` means "not loaded yet".
- Errors: one error type per module or crate boundary (`thiserror` in libraries is common), with
  the cause kept as a source; no `String` errors and no `Box<dyn Error>` in a library's `pub` API.
- Generated code (`build.rs` output, protobuf, bindings): change the generator or the spec, then
  regenerate. Never edit the output.
- Dependencies: add a crate only when the standard library does not cover the job, and with only
  the features you use.

## Ownership and concurrency

- Borrow before you clone: take `&str`, `&[T]` or `impl AsRef<...>` in parameters, and clone only
  where a value must be owned.
- Every spawned thread or task has an owner that joins or awaits it, or a cancellation signal that
  stops it. A detached task that can wait forever is a leak.
- Shared state is guarded by one `Mutex` or `RwLock` kept next to the data it guards, or owned by
  one task that others talk to over channels. Never both. Never hold a lock across an `.await`.
- `unsafe` blocks carry a `// SAFETY:` explanation of why the invariant holds, and stay as small
  as the operation that needs them.

## Tests for a fix

- Reproduce the failure through the path that broke (the `pub` function, the binary's command),
  not by calling the private function you changed.
- Test collections with two or more items, a duplicate and an empty one; test `None` and `Err`
  inputs as well as the happy path.
- Round-trip values that need escaping or mapping: serialize, deserialize and compare with the
  original.
- Test a limit with the production constant, not a copy of its value.
