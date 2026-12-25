# Rust preset

## Rust build folders (`languages/rust/adapters/execution/build-folders/`)

Below `cargo-target/` (or `nitpicker/` in the `CARGO_TARGET_DIR` of the project):

- `<hash>/`: the builds of one project, by the SHA-256 of its live path (16 hex digits). Its modification time is
  the time of the last run that used it, and `source-folder` in it holds the path.
- `<hash>/head`, `<hash>/base`: the Cargo target folder of a snapshot, with the reports of the parts in it. `head-2`
  and so on are for runs that overlap.
- `<hash>/<folder>.<part>.lock`: held while an analyzer part of one run is in that folder. The clippy build of a
  workspace takes no lock: Cargo has its own. Cargo takes a member for fresh by file times, so a run that waited for
  another checkout to build would get that one's diagnostics. It also compares Clippy's arguments, for members only,
  so `--cfg nitpicker_checkout` with the SHA-256 of the checkout's workspace folder builds the members again and keeps the dependencies.
- `folders.lock`: held while a folder is marked as used and unused ones are renamed to `<hash>.unused`. They are
  deleted after it is released.

A project with a package built by path that is no workspace member gets a `<hash>` of its checkout instead, because
nothing tells Cargo to build such a package again.
