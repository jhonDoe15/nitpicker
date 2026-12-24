# nitpicker

**One way to write each thing, checked on every change.**

[Usage](docs/usage.md) · [Mindset](docs/mindset.md) · [Checks](spec/checks.md) · [Rule reference](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/README.md)

Some code compiles, passes its tests and reads well in review, and is still wrong:

```ts
let rates: Promise<Rates> | undefined;

export function loadRates(): Promise<Rates> {
  rates ??= fetchRates();
  return rates;
}
```

It loads the exchange rates once and shares the result. But if that one request fails, the failure is
what gets shared: every later call returns the same error until the process restarts. nitpicker reports
it and says what to write: clear `rates` when the attempt fails, and only if it still holds that attempt.

Coding agents write a lot of code like this, and so do people. nitpicker is a quality gate for it. It
narrows each language to roughly one way of doing each thing, checks every change against that, and
says what to write instead. Only what a change adds can fail, so it works on an existing codebase.

## What it catches

Each of these looks fine in review. nitpicker reports all of them:

| Code                                                   | What goes wrong                                                     | What to write                                    |
| ------------------------------------------------------ | ------------------------------------------------------------------- | ------------------------------------------------ |
| `limit \|\| DEFAULT_LIMIT`                             | A limit of `0` becomes the default.                                 | `limit ?? DEFAULT_LIMIT`                         |
| `template.replace('{name}', name)`                     | A name that contains `$&` is expanded instead of inserted.          | `template.replace('{name}', () => name)`         |
| `posts.toSorted((a, b) => (a.time > b.time ? -1 : 1))` | Equal times never compare as equal, so their order is not reliable. | `posts.toSorted((a, b) => b.time - a.time)`      |
| `stored.orElse(http.getForObject(...))` (Java)         | The request is sent even when the value is already there.           | `stored.orElseGet(() -> http.getForObject(...))` |
| `pool.begin()` with no `commit()` (Rust, sqlx)         | The function returns `Ok`, and the write is rolled back.            | `tx.commit().await?` before `Ok(())`             |
| `expect(result).toBeDefined()`                         | The test passes for almost any result, including a wrong one.       | `expect(result).toEqual({ id: 1, name: 'Ada' })` |

Single lines are the easy part. Depending on the language, nitpicker also checks what a line cannot show: a database call made
once per item of a loop through two helper functions, a function that has grown too complex, a copy of
code that already exists, a module that reaches into another one's internals, and changed code that no
test would notice breaking (mutation testing).

## What we are aiming for

- **One way per thing.** When a language offers five ways to handle an error, a reader has to check
  which one each file chose. We want the answer to be the same everywhere, so that review is about
  what the code does. Where two styles are equally good, such as 2 or 4 spaces, nitpicker follows
  what your project already does.
- **Every finding is worth acting on.** A gate that cries wolf gets switched off. A finding on
  correct code is a bug in nitpicker, and we fix it by making the rule more precise.
- **Every finding says what to do.** The message names the form to write, for a person and for an
  agent.
- **Problems you would not see by reading.** The rules we care about most are about structure,
  performance, complexity and maintainability, and about code that looks right and does something
  else.
- **You can start today.** Existing problems are recorded and left alone. Only new ones fail. See
  [Adopting nitpicker on existing code](docs/usage.md#adopting-nitpicker-on-existing-code).

The price is that nitpicker is strict, and it makes choices for you. If you want to decide rule by
rule, a configurable linter fits better. [Mindset](docs/mindset.md) explains how the rules are chosen.

## What a run looks like

An agent adds `src/main/features/greeting/adapters/load-names.ts` to a TypeScript project, with a
test whose only assertion is `expect(names.length >= 0).toBe(true)`:

```ts
import { readFile } from 'node:fs/promises';

export async function loadNames(path: string): Promise<string[]> {
  try {
    const text = await readFile(path, 'utf8');
    const data = JSON.parse(text) as { names: string[] };
    return data.names;
  } catch {
    return [];
  }
}
```

nitpicker fails the change and says what to write instead:

<!-- example:typescript-failing -->

```console
$ npx nitpicker
Quality gate summary
✖ 4 new enforceable violations
  by area: lint 3 · mutation 1
  eslint-errors/nitpicker/no-silent-catch: This catch discards the failure: logging it, voiding it or returning a default is not handling it. Rethrow an Error subclass with `{ cause: error }`, return a failure result (`return { kind: 'malformed-json' }`), or answer with an error response. An exception fits only when dropping it is intended.
    src/main/features/greeting/adapters/load-names.ts:8:5
    If this is intended, add {"rule":"nitpicker/no-silent-catch","paths":["src/main/features/greeting/adapters/load-names.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.
  eslint-lint/nitpicker/no-handwritten-boundary-guard: Pass `JSON.parse(text)` straight into `schema.safeParse(...)` inside the same `try`. An exception fits only when the text is trusted and already typed.
    src/main/features/greeting/adapters/load-names.ts:6:18
    If this is intended, add {"rule":"nitpicker/no-handwritten-boundary-guard","paths":["src/main/features/greeting/adapters/load-names.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.
  mutation/mutant-survived: Survived ArrayDeclaration at column 12: replacing `[]` with `["Stryker was here"]` fails no test. Add an assertion that would. If no input can tell the two apart, simplify the code so this mutant disappears.
    src/main/features/greeting/adapters/load-names.ts:9
    If this is intended, add {"rule":"mutant-survived","paths":["src/main/features/greeting/adapters/load-names.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.
  eslint-lint/no-restricted-syntax: Do not assert with `as`. Narrow the value (a discriminated union check or a zod parse) or give it the correct type at its source. `as const` is allowed.
    src/main/features/greeting/adapters/load-names.ts:6:18
    If this is intended, add {"rule":"no-restricted-syntax","paths":["src/main/features/greeting/adapters/load-names.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.
Full diagnostics: reports/quality/diff/combined/report.txt
```

Every message says what to do. Where the code can be right as it is, it ends with the entry to add. The messages name zod, the default validation library; in a project that depends on another one
(valibot, yup, joi and others) they name that library instead.

## Getting started

nitpicker needs a Git repository and Node.js 22.14 or newer (22.19 or newer on TypeScript 7 or below
5.7), also for a project in another language. It is not on npm yet, so install the package that is
attached to the [newest release](https://github.com/jhonDoe15/nitpicker/releases):

```sh
npm install --save-dev typescript @types/node \
  https://github.com/jhonDoe15/nitpicker/releases/download/v0.1.0-rc.5/nitpicker-0.1.0-rc.5.tgz
npx nitpicker init   # writes the config and names anything still missing
npx nitpicker        # checks your change against the commit your branch started from
```

In a project without a `package.json`, run the same tarball through `npx`, and leave out
`init` to check a change:

```sh
npx --yes https://github.com/jhonDoe15/nitpicker/releases/download/v0.1.0-rc.5/nitpicker-0.1.0-rc.5.tgz init
```

`init` detects the language, build tool, test runner and package manager, writes
`nitpicker.config.json`, and prints what is left to install and the agent skill to add. `--agents-md`
also appends the [agent snippet](docs/agents-snippet.md) to `AGENTS.md`, and `--ci github` writes a
GitHub Actions workflow.

[Compatibility](docs/compatibility.md) lists the operating systems, runtimes (Deno too), build tools
and test runners CI tests, with their versions. [Worked examples](docs/examples.md) shows the
common runs and what they print, for TypeScript and for Java on Gradle and Maven.

Tests run with the runner your project already uses: Vitest, Jest, `node:test` or Mocha. A Vitest
project also needs `@vitest/coverage-v8` at its Vitest version.

The TypeScript preset assumes a feature-folder [layout](docs/typescript-strict-preset/layout-and-boundaries.md).
For another language, `init` puts the preset in `nitpicker.config.json`, for example
`{ "preset": "java" }`. Each guide lists what your project provides. A `$schema` line in that file
gives your editor completion and inline errors; see [Editor support](docs/usage.md#editor-support).

| Language                                                              | Preset                 | Agent skill            |
| --------------------------------------------------------------------- | ---------------------- | ---------------------- |
| [TypeScript](docs/typescript-strict-preset.md), React, and react-intl | `typescript` (default) | `nitpicker-typescript` |
| [JavaScript](docs/usage.md#javascript-preset)                         | `javascript`           | `nitpicker-javascript` |
| [Python](docs/python-preset.md)                                       | `python`               | `nitpicker-python`     |
| [Java](docs/java-preset.md)                                           | `java`                 | `nitpicker-java`       |
| [Kotlin](docs/kotlin-preset.md)                                       | `kotlin`               | `nitpicker-kotlin`     |
| [Go](docs/go-preset.md)                                               | `go`                   | `nitpicker-go`         |
| [Rust](docs/rust-preset.md)                                           | `rust`                 | `nitpicker-rust`       |

TypeScript with React, Java with Spring, and Rust come first, so new work goes there. The Python,
Kotlin and Go presets work, but adding to them is on hold for now.

### Teach your agent

The gate finds a problem after the code is written. The agent skill of your preset explains the
allowed forms before that, so the agent can write them the first time. Install it with
[skills](https://skills.sh), which works with Claude Code, Cursor, Codex and other agents, from the
nitpicker you installed, so the skill matches the rules your gate runs:

```sh
npx skills add ./node_modules/nitpicker --skill nitpicker-typescript
```

Without a `node_modules` install (a Python, Java, Kotlin, Go or Rust project run through `npx`), install
it from the release tag of your version, for example
`npx skills add jhonDoe15/nitpicker#v0.1.0-rc.5 --skill nitpicker-python`. `npx nitpicker init` prints
the right one. `npx skills add jhonDoe15/nitpicker --skill nitpicker-typescript` installs the skill
from the default branch, which can describe rules your version does not run yet. `skills` asks which
agents to install for and whether to install into this project (commit the result to share it) or
for your user; `-a claude-code` and `-g` answer those up front. A Kotlin project with Java
sources adds `nitpicker-java` too. For an agent without skills, add the
[agent snippet](docs/agents-snippet.md) to your `AGENTS.md`.

### Run it in CI

Run `npx nitpicker` (or the `npx` command above, without `init`) as a step and fetch enough history to contain the merge base (for
example `fetch-depth: 0`). It exits non-zero when a change adds a problem. On GitHub Actions the
`jhonDoe15/nitpicker` action does the setup, the cache, the job summary and the annotations;
[nitpicker in CI](docs/ci.md) has that and the GitLab CI and Jenkins recipes. `npx nitpicker init --ci
github` writes a workflow that uses that action.

> nitpicker is pre-1.0. Rules and messages can change between versions, so pin the version you
> use.

## Disagree with a rule?

If a rule flags code that is right, please [open an issue](https://github.com/jhonDoe15/nitpicker/issues).
We treat that as a bug, and the fix is a more precise rule, not a rule that is off. Until then, or when
your case is a real exception, add the entry from the end of the message to `exceptions` in
`nitpicker.config.json`: the rule, the paths and a reason. Reviewers see it, and every report lists it.

[Mindset](docs/mindset.md) explains how rules are chosen, and the [rule reference](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/README.md) lists every rule with its allowed form, or
with a link to the tool's own page for the rule where the reference has no allowed form of its own.

## Custom rules

A project can add its own checks without writing an analyzer: one rule per YAML or JSON file in
`.nitpicker/rules/`, matched against the syntax tree of TypeScript, JavaScript, Java or Rust files, with its
own examples as tests. A rule that needs counting or other logic names a small sandboxed WebAssembly
plugin, written in Rust or Go. [Writing custom rules](docs/custom-rules.md) has the format, a cookbook
and the [plugin guide](docs/custom-rules/plugins.md).

## Documentation

- [Mindset](docs/mindset.md): what nitpicker enforces and why.
- [Worked examples](docs/examples.md): the common runs, with the command and what it prints.
- [Usage](docs/usage.md): the command line, reports, exit codes, configuration, caching and
  sharding in CI.
- [nitpicker in CI](docs/ci.md): GitHub Actions (the action and plain steps), GitLab CI, Jenkins,
  the toolchain each preset needs.
- [Checks](spec/checks.md): every check and rule, and what fails.
- [Troubleshooting](docs/troubleshooting.md): the cause and fix for a run that exits 2, a tool that
  cannot start, a base that cannot be analyzed, and the other failures that are not findings.
- [Changelog](CHANGELOG.md): what changed in each release, and what to do when upgrading.
- [Compatibility](docs/compatibility.md): the tested operating systems, runtimes, build tools and
  test runners per preset, and the limits on Windows, Deno and Bun.
- [Rule reference](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/README.md): one entry for every rule any preset can report, with the
  allowed form (or the tool's own page for the rule) and the exception to add.
  `nitpicker explain <tool/rule>` prints one in the terminal.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

nitpicker is under the [MIT License](LICENSE). You may use it for any purpose, commercial or not,
including inside a company and in its CI.

## Acknowledgements

The approach follows Lauren Tan's public talks on the conventions her team uses with coding
agents. nitpicker uses them as a reference, not a spec, and contains no code from them.
