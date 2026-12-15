# nitpicker

## Core rules

- nitpicker narrows each language to roughly one allowed way of doing each thing. Before adding, loosening or removing a rule, read `docs/mindset.md`.
- "Noisy" is not a reason to turn a rule off. When in doubt, keep the rule on and make the exception easy to find.
- An exception is explicit and reviewed: an entry in `nitpicker.config.json` with paths and a reason. Inline suppressions are not an exception route.
- Only problems a change adds fail. Existing problems are recorded and left alone.
- Every message is short and says what to do.
- A test that cannot fail is worse than no test: no sleeps, no conditional assertions, no assertion-free tests.
- GPL, AGPL and source-available code is never used, and its implementation is not read when writing a similar rule.
- Source files carry no comments. Formats and protocols that names cannot express go in `docs/internals.md`.
- Pull requests do not run CI on every push, so run `npm run check` before you push.
- Work is tracked in GitHub Issues on this repository and nowhere else. Before you start or open an issue, read `docs/issues.md`: an issue's labels say whether it may be started and whether a tool's code may be read.
- Related issues ship together in one pull request. Read `CONTRIBUTING.md` before your first change: it says how issues are batched and which tests a pull request runs.

## Docs

Each folder may have its own `AGENTS.md`, `GLOSSARY.md` and `DECISIONS.md`. Read the ones in the folder you are working in and in the folders above it.
