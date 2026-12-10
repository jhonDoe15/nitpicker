# nitpicker

## Map

Before any change:

- Read `CONTRIBUTING.md` when making any change here.
- Read `DECISIONS.md` when adding, splitting or moving one of these docs.
- Read `GLOSSARY.md` when a term such as finding, exception, preset or legacy inventory is unclear.
- Read `docs/mindset.md` when adding, loosening or removing a rule.

How it works:

- Read `docs/blockhound-evaluation.md` when proposing to run BlockHound.
- Read `docs/evaluations.md` when working on the agent evaluations in evals.
- Read `docs/go-preset.md` when planning work on the Go preset or checking what it covers.
- Read `docs/infer-evaluation.md` when proposing to run Infer.
- Read `docs/internals.md`, section "Diff engine (core/)", when changing code in core, such as how findings are matched or how the configuration schema is generated.
- Read `docs/internals.md`, section "Monorepos (core/projects/)", when changing how the projects of a monorepo are found, planned or run.
- Read `docs/internals.md`, section "Shared rules (shared/, spec/)", when changing the findings format or a rule that every preset shares.
- Read `docs/internals.md`, section "Logic normal form (shared/logic/)", when changing how conditions are compared or simplified.
- Read `docs/internals.md`, section "Parameter rules across presets", when changing the unused-parameter or boolean-flag-parameter rules.
- Read `docs/internals.md`, section "Dependency and repository hygiene (shared/hygiene/)", when changing the repository-hygiene analyzer.
- Read `docs/internals.md`, section "Change history (shared/history/)", when changing the change-history analyzer.
- Read `docs/internals.md`, section "Tests without production runtime (shared/rules/test-runtime/)", when changing the no-production-runtime or type-only-production-dependency rules.
- Read `docs/internals.md`, section "Near-duplicate engine (shared/near-duplicates/)", when changing how near-duplicate functions are found.
- Read `docs/internals.md`, section "Facts schema (shared/rules/facts/)", when changing the facts a language produces for the shared rules.
- Read `docs/internals.md`, section "Design facts (shared/rules/design/)", when changing the design signals or the facts they read.
- Read `docs/internals.md`, section "TypeScript preset (languages/typescript/)", when changing code in languages/typescript.
- Read `docs/internals.md`, section "JavaScript preset (languages/javascript/)", when changing code in languages/javascript.
- Read `docs/internals.md`, section "Java preset (languages/java/)", when changing the Java part of languages/java.
- Read `docs/internals.md`, section "Kotlin preset (languages/java/)", when changing the Kotlin part of languages/java.
- Read `docs/internals.md`, section "Python preset (languages/python/)", when changing code in languages/python.
- Read `docs/internals.md`, section "Go preset (languages/go/)", when changing code in languages/go.
- Read `docs/java-preset.md` when planning work on the Java preset or checking what it covers.
- Read `docs/kotlin-preset.md` when planning work on the Kotlin preset or checking what it covers.
- Read `docs/mutation-testing.md` when proposing or changing mutation testing.
- Read `docs/python-preset.md` when planning work on the Python preset or checking what it covers.
- Read `docs/shard-weights.md` when changing the shard weight of a check.
- Read `docs/typescript-single-command.md` when working on the single-command setup for TypeScript projects.
- Read `docs/typescript-strict-preset.md` when planning work on the TypeScript preset or checking what it covers.

Using it:

- Read `README.md` when you need what nitpicker does for the people who use it.
- Read `docs/agents-snippet.md` when changing what users copy into their own agent instructions.
- Read `docs/ci.md` when changing how nitpicker runs in a CI job.
- Read `docs/comparison.md` when comparing nitpicker with other code quality tools.
- Read `docs/compatibility.md` when changing a supported operating system, runtime, build tool or test runner.
- Read `docs/examples.md` when changing what a common command prints.
- Read `docs/troubleshooting.md` when changing a failure that is not a finding, such as a run that exits 2.
- Read `docs/usage.md`, section "Install", when changing how nitpicker is installed or which peer dependencies it needs.
- Read `docs/usage.md`, section "First run", when changing what a first run does or prints.
- Read `docs/usage.md`, section "Exit codes", when changing an exit code or what causes it.
- Read `docs/usage.md`, section "Command line", when adding or changing a command-line option.
- Read `docs/usage.md`, section "Commit hooks", when changing the quick or staged modes that commit hooks use.
- Read `docs/usage.md`, section "Configuration", when adding or changing a key in nitpicker.config.json.
- Read `docs/usage.md`, section "Design signals", when changing how design signals are reported.
- Read `docs/usage.md`, section "Monorepos", when changing what users of a monorepo see.
- Read `docs/usage.md`, section "Preview and pick fixes", when changing the dry run of fixes.
- Read `docs/usage.md`, section "Fix recipes", when adding or changing a fix recipe.
- Read `docs/usage.md`, section "ESLint rule fixes", when changing a fix of one of nitpicker's own ESLint rules.
- Read `docs/usage.md`, section "Java preset", when changing what users of the Java preset see.
- Read `docs/usage.md`, section "Kotlin preset", when changing what users of the Kotlin preset see.
- Read `docs/usage.md`, section "Go preset", when changing what users of the Go preset see.
- Read `docs/usage.md`, section "JavaScript preset", when changing what users of the JavaScript preset see.
- Read `docs/usage.md`, section "Python preset", when changing what users of the Python preset see.
- Read `docs/usage.md`, section "The strict preset", when changing what users of the TypeScript preset see.
- Read `docs/usage.md`, section "Test runners", when changing which test runners are supported or how tests are run.
- Read `docs/usage.md`, section "Adopting nitpicker on existing code", when changing the legacy inventory.
- Read `docs/usage.md`, section "Container images", when changing the Dockerfile or the published images.
- Read `docs/usage.md`, section "Sharding in CI", when changing how analyzers are split over CI shards.

Releasing:

- Read `CHANGELOG.md` when you need what a release changed.
- Read `docs/releasing.md` when cutting a release or changing how releases are cut.

Parts below:

- Read `engine/AGENTS.md` when working on the Rust analysis engine.
- Read `evals/flow-model/README.md` when changing the flow-model spike.
- Read `languages/typescript/preset/callback-protocols/README.md` when changing the callback protocol policy or its contracts.
- Read `languages/typescript/preset/coding-standards/README.md` when changing the coding and architecture standards check.
- Read `scripts/test-coverage/README.md` when changing how Vitest records coverage.
- Read `scripts/test-shards/README.md` when changing how test files are assigned to shards or how their durations are recorded.
- Read `skills/nitpicker-go/SKILL.md` when changing what the Go agent skill teaches.
- Read `skills/nitpicker-java/SKILL.md` when changing what the Java agent skill teaches.
- Read `skills/nitpicker-javascript/SKILL.md` when changing what the JavaScript agent skill teaches.
- Read `skills/nitpicker-kotlin/SKILL.md` when changing what the Kotlin agent skill teaches.
- Read `skills/nitpicker-python/SKILL.md` when changing what the Python agent skill teaches.
- Read `skills/nitpicker-typescript/SKILL.md` when changing what the TypeScript agent skill teaches.
- Read `spec/checks.md` when looking up what a check category of the TypeScript preset covers.
- Read `spec/conformance/README.md` when adding a conformance fixture or changing how base and head findings are compared.

## Keeping this map current

- Every map line is ``- Read `<path>` when <trigger>.`` It names one existing file and can add ``, section "<heading>",`` after the path.
- The groups come in this order: Before any change, How it works, Using it, Releasing, Parts below. Any line whose path is in a subdirectory other than `docs/` goes under Parts below.
- Lines in a group are sorted by path. Lines for one file follow the order of its sections.
- When a doc is added, add its line. When a doc is moved or deleted, change or remove its line.
- A family of pages gets one line, for its index page. The index page links its member pages.
- Not mapped: `.github/**`.
