# Internals

Contributor notes on formats and protocols that code and names cannot carry. Source files stay comment-free (`nitpicker/no-comments`).

The notes are in [internals/](internals), one file for each area or language. Add the notes for a new rule to the file of the code that runs it: `engine/<language>.md` for a rule of the Rust engine (`engine/context.md` for engine facts that several languages share), `presets/<language>.md` for a rule of a preset's own tools (JavaScript is in `presets/typescript.md`), `shared/` for code under `shared/` and `core.md` for code under `core/`. Start a new file before one grows toward 500 KB and list it here. A folder holds at most 6 entries, so a file that does not fit goes into a subfolder.

## Core

- [Core](internals/core.md): Diff engine, Process log, Monorepos

## Shared

- [Facts schema](internals/shared/facts.md): Facts schema
- [Design facts](internals/shared/design-facts.md): Design facts
- [Shared analysis](internals/shared/analysis.md): Library behaviours, Logic normal form, Near-duplicate engine
- [Shared rules](internals/shared/rules.md): Shared rules, Parameter rules across presets, Dependency and repository hygiene, Change history, Tests without production runtime

## Engine

- [Engine, TypeScript](internals/engine/typescript.md): List rows that fetch, Environment variables in browser code, Server actions without a sign-in check, Props kept in state, Spreads that replace each other, Merged values that a spread replaces, Types that JSON cannot hold, Failed reads that look like nothing found, Messages read again for every chunk, Work that goes on after its timeout, Changes to what another module exports, Prices that become cents without rounding, Given values that are ignored as missing, Request rules that never run, Payment amounts from the request, Tokens that are trusted without a check, Queries that leave their transaction, Lost updates, Queue consumers that hide their failure, Table of equal forms, What our own rules take for granted
- [Engine, Java](internals/engine/java.md): Repeated conditions and conversions, Collection sizes, Lost updates
- [Engine, Rust](internals/engine/rust.md): Query per item, Rust, Failed reads that look like nothing found, Rust
- [Engine, shared context](internals/engine/context.md): Repeated formats, restated lists, libraries and defaults, Engine call sites, Engine code model, State facts, Helper index, Local engine builds

## Presets

- [TypeScript and JavaScript presets](internals/presets/typescript.md): TypeScript preset, JavaScript preset
- [Java preset](internals/presets/java.md): Java preset
- [Kotlin preset](internals/presets/kotlin.md): Kotlin preset
- [Python preset](internals/presets/python.md): Python preset
- [Go preset](internals/presets/go.md): Go preset
- [Rust preset](internals/presets/rust.md): Rust build folders
