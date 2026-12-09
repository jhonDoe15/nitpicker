# nitpicker

## Map

Start here, then read only the lines whose trigger matches what you are doing.

Before any change:

- Read `CONTRIBUTING.md` before making any change: the repository layout, the TypeScript source rules, how issues are batched into pull requests, how to run the checks, and which tests a pull request runs.
- Read `docs/mindset.md` before adding, loosening or removing a rule.
- Read `GLOSSARY.md` when a term such as finding, exception, preset or legacy inventory is unclear.
- Read `DECISIONS.md` before restructuring these docs, or before proposing BlockHound or Infer.

How it works inside:

- Read `docs/internals.md` when a format or protocol is not clear from the code. Source files carry no comments, so this is where that knowledge lives. It has one section per directory: search it for the directory you are in.
- Read `docs/comparison.md` when changing how base and head findings are matched or classified.
- Read `docs/shard-weights.md` when changing a check's `shardWeight` or how checks are split across CI shards.
- Read `docs/evaluations.md` when working in `evals/`.

One preset:

- Read `docs/typescript-strict-preset.md` and `docs/typescript-single-command.md` when working on the TypeScript preset.
- Read `docs/java-preset.md` when working on the Java preset; `docs/java-preset/` has one page per rule family.
- Read `docs/kotlin-preset.md` when working on the Kotlin preset.
- Read `docs/python-preset.md` when working on the Python preset.
- Read `docs/go-preset.md` when working on the Go preset.

What users see:

- Read `README.md` when you need what nitpicker does for the people who use it.
- Read `docs/usage.md` when changing a CLI option, the configuration or other behaviour users rely on. It is the full user reference and is long: search it.
- Read `docs/examples.md` when changing what a common command prints.
- Read `docs/ci.md` when changing how nitpicker runs in a user's CI.
- Read `docs/troubleshooting.md` when changing a failure that is not a finding, such as a run that exits 2.
- Read `docs/compatibility.md` when changing a supported operating system, runtime, build tool or test runner.
- Read `docs/agents-snippet.md` when changing what users copy into their own `AGENTS.md`.

Releases and proposals:

- Read `docs/releasing.md` before cutting or changing a release.
- Read `CHANGELOG.md` when you need what a release changed. Pull requests do not edit it; it is written when a release is cut.
- Read `docs/mutation-testing.md` before working on mutation testing; it is a proposal pending owner review.
- Read `docs/blockhound-evaluation.md` or `docs/infer-evaluation.md` before proposing either tool again.

Parts with their own docs:

- Read `engine/README.md` before changing the Rust analysis engine. It covers the layout, how to run it, how a Java run uses it, how its findings are kept the same as PMD's, and the speed rules for engine code. It is long: search it.
- Read `engine/parity/cpd/README.md` before changing how the engine's duplicate detection is compared with PMD CPD.
- Read `spec/checks.md` when you need what a check category in the TypeScript preset covers. It is derived from `languages/typescript/preset/quality-checks.mts`.
- Read `spec/conformance/README.md` before adding a conformance fixture or changing how base and head findings are compared.
- Read `languages/typescript/preset/coding-standards/README.md` before changing the coding and architecture standards check.
- Read `languages/typescript/preset/callback-protocols/README.md` before changing the callback protocol policy or its contracts.
- Read `scripts/test-coverage/README.md` before changing how Vitest records coverage.
- Read `scripts/test-shards/README.md` before changing how test files are assigned to shards or how durations are recorded.
- Read `evals/flow-model/README.md` before changing the flow-model spike. Nothing there ships.
- Read `skills/nitpicker-<preset>/SKILL.md` when changing what a preset's agent skill teaches. Each `SKILL.md` links the other files in its folder.
