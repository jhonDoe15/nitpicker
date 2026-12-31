# Using nitpicker

The full reference: install, how the comparison works, reports, exit codes, every command-line
option, configuration, the presets, adopting nitpicker on existing code, and running it in CI.
For a short introduction, see the [README](../README.md).

## Install

Add nitpicker as a dev dependency, together with the peers it needs from your project:

```sh
npm install --save-dev nitpicker vitest @vitest/coverage-v8 typescript @types/node
```

Until the package is on npm, put the URL of the release tarball in place of `nitpicker`: see
[From a GitHub release](#from-a-github-release).

`pnpm add --save-dev`, `yarn add --dev` and `bun add --dev` take the same packages; run nitpicker
with `npx nitpicker`, `pnpm exec nitpicker`, `yarn nitpicker` or `bunx nitpicker`.

Requirements: Node.js 22.14 or newer (22.19 or newer for a project on TypeScript 7 or below 5.7, see
[Type check engine](#type-check-engine); on an older Node.js `nitpicker` stops with exit code 2 and
names the version it needs), a Git repository, and a project whose dependencies are
installed in `node_modules` by npm, pnpm, Yarn (Yarn Plug'n'Play is not supported: set
`nodeLinker: node-modules`) or Bun. In a workspace the `node_modules` of the workspace root serves
every member that has none of its own, and a missing install names the workspace root. The base's
own install supports all four managers; nitpicker itself is tested end to end with npm projects. nitpicker brings its own pinned ESLint, Prettier, dependency-cruiser, knip, jscpd,
Stryker and CRAP tooling and loads them from its own package, so neither side of the comparison can
choose them. `typescript` and the project's test runner come from your project: Vitest, Jest,
`node:test` or Mocha (see [Test runners](#test-runners)). A Vitest project also needs
`@vitest/coverage-v8` at its Vitest version (4.1.11 or newer, or 5). If a peer is missing or
incompatible, the tool that needs it fails and the report shows a tool error. On Node.js 22 with its bundled npm 10, see [npm 10 and Vitest 4.1](#npm-10-and-vitest-41).

### npm 10 and Vitest 4.1

Node.js 22 ships with npm 10, and npm 10 cannot resolve the peers of Vitest 4.1 (every 4.1.x
release, with or without `@vitest/coverage-v8`) when there is no lockfile to start from:

```text
npm error Cannot read properties of null (reading 'edgesOut')
```

Nothing is installed, so a later `npx nitpicker` fails with "Required tool vitest is not installed",
followed by this hint. Any one of these avoids it:

- Install with npm 11: `npx npm@11 install --save-dev nitpicker vitest @vitest/coverage-v8`, or
  `npm install -g npm@11` once. The lockfile it writes then installs with npm 10 too, so `npm ci` in
  CI on Node.js 22 works.
- Use Vitest 5 (`vitest@5 @vitest/coverage-v8@5`), which npm 10 installs.
- Add `--legacy-peer-deps` to the npm 10 install.

Vitest 4.0 does not hit it, but nitpicker needs 4.1.11 or newer.

### Set up with `nitpicker init`

`npx nitpicker init` sets a project up for its language. Run it in the project's folder: the one
with the `package.json`, `pom.xml`, `build.gradle(.kts)`, `pyproject.toml`, `go.mod` or `Cargo.toml`, inside a Git
repository. It asks nothing, so a coding agent can run it, and it prints what it did and what is
left for you:

1. **Detects the project.** The preset comes from the sources under the source roots (`src`, or
   `layout.sourceRoots` of an existing `nitpicker.config.json`) and the project files. When a
   Node project has no sources there but has TypeScript or JavaScript files elsewhere, it says so and names
   the folders to put in `layout.sourceRoots`; every later run reports the same as a tool error (exit 2). A package
   that keeps its code at the root (`main` or `exports` naming a root file, an `index.js`, or only
   `.js`, `.cjs` or `.mjs` files at the top and no `src`; a `package.json` with `workspaces` is a monorepo
   root, not such a package) gets `"layout": { "sourceRoots": ["."] }`. A folder
   with TypeScript or JavaScript sources is a script project when it has a `package.json` or no
   other project file: TypeScript (also React, which the TypeScript preset covers) when it has a
   `tsconfig.json` or any `.ts`, `.tsx`, `.mts`, `.cts` or `.jsx` file (or a `.jsx` or `.tsx` file
   under the test roots), and JavaScript otherwise.
   Without such sources, or when a `pom.xml`, Gradle build or Python file sits next to them and
   there is no `package.json`, it is Python (`pyproject.toml`, `setup.py`, `setup.cfg`, `Pipfile`
   or `requirements.txt`), Go (`go.mod`), Rust (`Cargo.toml`), Java (Gradle or Maven) or Kotlin (Gradle, when there are `.kt` files and
   they outnumber the `.java` ones or a build script applies a Kotlin plugin the kotlin preset runs on:
   `kotlin("jvm")`, `kotlin("multiplatform")`, `kotlin("android")`, `id("org.jetbrains.kotlin.jvm")` (or
   `.multiplatform`, `.android`), `apply plugin: 'kotlin'` (or `'kotlin-multiplatform'`, `'kotlin-android'`),
   or a version catalog alias such as `alias(libs.plugins.kotlin.jvm)`, looked up in
   `gradle/libs.versions.toml` and the catalogs `settings.gradle(.kts)` declares, also inside the
   convention plugins of `buildSrc` or `build-logic` (`.gradle.kts` and `.kt`); a plugin declared
   with `apply false` does not count, nor do `.kts` build
   scripts and the files of `buildSrc` and `build-logic` as sources). A Gradle project with fewer `.kt` than `.java` files and no Kotlin plugin
   in its build scripts gets the `java` preset with a note. The Kotlin preset needs Gradle today: a
   Maven project with Kotlin and Java sources gets the `java` preset with a note that only its Java
   sources are checked, and one with Kotlin sources only stops with exit 2. It also reads the package manager the way the gate does (the
   `packageManager` field or the lockfile of the nearest folder, up to the repository root, that
   has a lockfile; without a lockfile, the nearest `packageManager` field; npm without either; a
   lockfile above the project counts only when the project is a member of that root's
   workspaces), and stops with exit 2 for Yarn Plug'n'Play (Yarn 2 or newer without
   `nodeLinker: node-modules` in `.yarnrc.yml`), which nitpicker cannot read, the test runner (Vitest, Jest, `node:test` or Mocha, for both presets, the way
   [the strict preset](typescript-strict-preset.md) finds it) and, for Python, the project tool
   (uv, poetry, pipenv, pdm, hatch, conda, or pip for a plain or `.venv` project).
2. **Prints the install command** for the project's package manager with only the peers that are
   missing: `nitpicker` (pinned to the version that runs init), `typescript`, `@types/node` and the test runner's packages (`vitest` and
   `@vitest/coverage-v8` pinned to the installed Vitest, `jest` or `mocha`; `node:test` needs none).
   A peer that is installed but older than nitpicker supports is listed as `too old (have 4.0.5,
need ...)` and gets the lowest supported range in the command (`'vitest@^4.1.11'`), so the
   command changes the declared range or the lock; a bare name would leave a satisfied range as it is.
   At a workspace root it adds the flag that pnpm (`-w`) and Yarn 1 (`-W`) need there. A Python
   project gets `coverage`, its type checker, `pytest`, `mutmut` and a runner plugin if its runner
   needs one (`pytest-django`, `nose2`), added with `uv add --dev`, `poetry add --group dev`,
   `pipenv install --dev`, `pdm add -dG dev`, `hatch run python -m pip install` (into the default
   hatch environment, which nitpicker uses; list them under `[tool.hatch.envs.default]` to keep
   them), `conda install --channel conda-forge` (in the project's active environment) or
   `python -m pip install`. A package counts as present when the project declares it (in
   `package.json`, `pyproject.toml`, `setup.cfg`, `setup.py`, `Pipfile`, `hatch.toml`,
   `environment.yml` or a requirements file) or has it installed (`node_modules`, `.venv`); one
   that only `.venv` holds is named, so you can declare it. `typescript` counts from 5.0 on,
   TypeScript 7 included (the installed version, else the declared range); an older one is asked
   for again, and the heading says why (`typescript too old (have 4.7.4, need >=5.0)`) instead of calling it
   missing. The printed `typescript` is pinned to the range that nitpicker's own tools accept: its
   own minimum up to the upper bound that `typescript-eslint` declares for TypeScript
   (`'typescript@>=5.0 <6.1.0'`). `vitest` and `@vitest/coverage-v8` follow the Vite the project
   has (installed, else declared) and the Vite range each Vitest major declares (a declared range with nothing installed counts as the highest major it allows; `@types/node`, an optional peer, never blocks): the newest supported Vitest
   that runs with them is named as is (or, over an installed Vitest that is too old, the lowest
   supported range), and an older supported one is pinned (`vitest@^4.1.11`) when the newest does
   not fit. When no supported Vitest runs on the installed Vite (Vitest 4
   and 5 both need Vite 6 or newer), init leaves Vitest out of the command and says to upgrade
   Vite first. A project on TypeScript below 5.7 counts as too old on a Node.js before 22.19. A project on TypeScript 7 needs Node.js 22.19 or newer, so on an older Node.js init
   stops with exit 2 and names the version, and asks for `typescript@^6 <6.1.0` (capped like the pin above) instead of `typescript`. Java and Kotlin projects need Java 21 and nothing else. Go and Rust projects get no install command: init lists the toolchain the preset needs from the project ([Go](go-preset.md), [Rust](rust-preset.md)).
3. **Writes `nitpicker.config.json`** with the preset only, `{ "preset": "python" }`, formatted as
   Prettier formats it. Everything else (React, the test runner, the formatter, the build tool) is
   detected at run time, so init never writes it. The one exception is a Java or Kotlin project that
   has both a `pom.xml` and a Gradle build: init says which build it chose and why, and writes
   `"java": { "buildTool": "..." }` so the choice is explicit (set the other value to switch).
4. **Prints the skill to install**, from the same version as the gate. With nitpicker in the
   project's `node_modules` (or a workspace root's), it installs from that package:
   `npx skills add ./node_modules/nitpicker --skill nitpicker-typescript`. Otherwise it installs
   from the release tag of the running version, for example
   `npx skills add jhonDoe15/nitpicker#v0.1.0 --skill nitpicker-python` (`nitpicker-kotlin` and,
   with Java sources, `nitpicker-java`). Each skill's opening paragraph names the version it was
   written for, so an agent can see a mismatch with `npx nitpicker --version`.
5. **Offers the agent guidance and the CI job**, and does them only when asked.

```sh
npx nitpicker init                    # config, install command, skill
npx nitpicker init --agents-md        # also append the agent snippet to AGENTS.md
npx nitpicker init --ci github        # also write the GitHub Actions workflow
```

`--agents-md` appends the [agent guidance snippet](agents-snippet.md) to `AGENTS.md` (to
`CLAUDE.md` when only that file exists, and it creates `AGENTS.md` when neither does), keeping the
file's line endings. It adds the section once: running it again, or with the snippet already in
either file, changes nothing.

`--ci github` writes a workflow at the repository root from the template
`core/init/templates/github-workflow.yml`: `.github/workflows/nitpicker.yml` for a project at the
root, and `.github/workflows/nitpicker-<path>.yml` with a `working-directory` default for a project
in a subfolder, so two projects of one repository get two workflows. The path keeps a folder name
of lowercase letters, digits and single `-`, `_` or `.` as it is and joins folders with `--`
(`apps/web` gives `nitpicker-apps--web.yml`); any other folder name is lowercased with a short
hash of the original added (`Web App` gives `web-app-60d39972`), so no two folders share a file. It runs on pull requests, checks out with `fetch-depth: 0`, sets up Node.js 24 (plus
Java 21 or Python for those presets: from `.python-version`, else the lower bound of
`requires-python` or the poetry `python` dependency, raised to 3.10 when the range allows it, else
3.13; a Rust project instead gets the `clippy`, `rustfmt` and `llvm-tools-preview` components and the [cargo tools](rust-preset.md)), installs the dependencies and runs nitpicker through the
[GitHub Action](ci.md#with-the-action) at the tag of the running version
(`jhonDoe15/nitpicker@v<version>`), with `node-version: ''` and `install-command: none` so it keeps
the Node.js and dependencies of the steps before it, `working-directory` for a project in a
subfolder, and `package: nitpicker@<version>` for a project without a `package.json`.
The action adds the findings cache, the job summary and annotations. Python 3.10 is the oldest one the python-rules,
mutmut and dependency checks run on; when `.python-version` or a range that leaves 3.10 out asks
for an older one, init prints a note that those checks report that they were skipped:

- **Node.js.** `npm ci`, `pnpm install --frozen-lockfile`, `yarn install --frozen-lockfile` (Yarn 1),
  `yarn install --immutable` (Yarn 2 or newer) or `bun install --frozen-lockfile` with a lockfile,
  and a plain install without one (`yarn install --no-immutable` for Yarn 2 or newer, which is
  immutable on CI by default). A `corepack enable` step comes first for Yarn 2 or newer and for any
  project whose `package.json`, or one above it up to the repository root, declares
  `packageManager`. pnpm is set up with `pnpm/action-setup`: from the declaring `package.json`
  (`package_json_file` when that file is not at the repository root), else at the major version of
  the lockfile's `lockfileVersion` (`9.0`: 10, `6.x`: 8, `5.4`: 7), else 10.
- **Python.** uv, poetry, pipenv, pdm and hatch sync with their own tool (`uv sync`,
  `poetry install`, `pipenv install --dev`, `pdm install`, `hatch env create`) and then install
  every peer into that environment (`uv pip install`, or `python -m pip install` through
  `poetry run`, `pipenv run`, `pdm run` or `hatch run`), which leaves a declared one as it is, so
  the workflow stays the same after you declare them. A conda project gets `conda-incubator/setup-miniconda` instead of `setup-python`, which
  creates the environment from its `environment.yml` under the file's `name:` (`nitpicker` without
  one); the run steps use the login shell `bash -el {0}`, so that environment is active, and
  `conda install --yes --channel conda-forge` installs every peer into it. pip
  projects install the root `requirements*.txt` files, the project itself when `pyproject.toml`
  has a `[project]` or `[build-system]` table (or there is a `setup.py` or `setup.cfg`), and every
  peer, with pip into the runner's Python.
- **Java and Kotlin.** The build runs as it always does.

init never overwrites a file, and never writes through a symbolic link that leads outside the
project (or the repository, for the workflow); it stops with exit 2 and names the link. It also
stops with exit 2, before writing anything, when a folder stands where it writes a file (an
`AGENTS.md` folder) or a file stands where it needs a folder (a `.github` file). For an
existing file that needs a change it prints a unified diff from your file to what it would write
and leaves the file alone, with three lines of context around each change; line endings (CRLF or
LF) and a missing final newline do not count as a change. A rerun offers `--agents-md` and
`--ci github` only while their file is not there yet.
`nitpicker.config.json` is up to date when it sets the detected preset, whatever else it holds, or
sets no preset on a TypeScript project, whose preset is the default. Otherwise the diff changes or
adds only the `"preset"` line and keeps every other key.

init has exit codes of its own:

| Code | Meaning                                                                                                                                                                                                                                                           |
| ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0    | Everything it was asked to write is in place: created, or already set up.                                                                                                                                                                                         |
| 1    | An existing `nitpicker.config.json` or workflow needs a change, shown as a diff. The rest of the setup still happens.                                                                                                                                             |
| 2    | It cannot run: an unknown argument, Node.js older than the `engines` range of the package (22.14), no Git repository, no project in the folder, Yarn Plug'n'Play, Kotlin on Maven without Java sources, or a link, folder or file in the way of a file it writes. |

#### At the top of a monorepo

Run at the top of a repository with several projects (see [Monorepos](#monorepos)), init sets up
every project a run there would gate, and prints each one's preset, install command and config
line under its folder:

- When the top config lists `projects`, or the top declares a workspace or a Gradle composite
  build, init takes the projects from there and writes no top config. A project gets its own
  `nitpicker.config.json` only where the run would give it the wrong preset (a JavaScript package
  in an npm workspace would otherwise get the TypeScript preset) or where it needs a setting (the
  Java build tool when it has both builds, or `layout.sourceRoots` for a package without a config
  whose code is in folders other than `src`, such as `components`). A package whose code sits only
  at its folder top gets a note instead: every run reports `source-roots/empty-sources` for it
  until the code moves into a folder that `layout.sourceRoots` names.
- When the top holds no project file but folders below it do (a `web/package.json`, an
  `api/pyproject.toml`, a `service/build.gradle`, a `crate/Cargo.toml` with a `[package]` or
  `[workspace]` table, or a `svc/go.mod`), init writes the top `nitpicker.config.json`
  with a `projects` list of `{ "path", "preset" }` entries. A top config that lists no projects
  is left as it is; init prints the diff that adds the list and exits 1.
- When the top holds a Maven or Gradle build of Java or Kotlin code and a `package.json` whose
  TypeScript or JavaScript sources are under `src/main/webapp`, `src/main/frontend` or `frontend`
  (as in JHipster, Vaadin and Hilla applications), and no config there sets a preset, init writes
  the top `nitpicker.config.json` with the folder listed twice: once with the `java` or `kotlin`
  preset, and once with the `typescript` or `javascript` preset, which checks the frontend folders
  (see [Listing the projects](#listing-the-projects)).
- `--ci github` writes one workflow for the whole repository: the setup step of every toolchain
  the projects need (Node.js, Java, Python, Go, Rust) once, the install steps of each project with its
  `working-directory` (a workspace installs once, at its root), and one nitpicker step at the top
  with `package: nitpicker@<version>`.
- It prints the skill of every preset involved, and how settings that several projects share can
  live in one file their configs name with `extends` (see
  [Shared config with `extends`](#shared-config-with-extends)).

### From a GitHub release

A release made by following [the release steps](releasing.md) also attaches the package as a
tarball, `nitpicker-<version>.tgz`, with a `SHA256SUMS` file. The package is not on npm yet, so
this is how to install it. Keep the tarball in your repository, so teammates and CI install the same file
without access to the release:

```sh
VERSION=0.1.0-rc.3
gh release download "v$VERSION" --repo jhonDoe15/nitpicker --pattern 'nitpicker-*.tgz' --pattern SHA256SUMS --dir vendor
(cd vendor && shasum -a 256 -c SHA256SUMS && rm SHA256SUMS)
npm install --save-dev "./vendor/nitpicker-$VERSION.tgz" vitest @vitest/coverage-v8 typescript @types/node
```

`package.json` then records `"nitpicker": "file:vendor/nitpicker-<version>.tgz"`. Yarn 1 records `./vendor/...` instead; `repository-hygiene` accepts that, `link:` and `portal:` too, so the committed tarball is not a `committed-binary` finding. The peers are the
TypeScript preset's; for another preset, install the tarball with the peers its guide lists, if any.
`gh` signs in with your GitHub account, which a private repository needs. On a public repository,
`npm install` takes the asset URL directly:
`https://github.com/jhonDoe15/nitpicker/releases/download/v<version>/nitpicker-<version>.tgz`.

The tarball carries the agent skills; [Teach your agent](#teach-your-agent) installs the one for your
preset from `./node_modules/nitpicker`.

### Without a `package.json`

A Java, Kotlin, Python, Go or Rust project can run the tarball through `npx`. It needs Node.js 22.14 or
newer:

```sh
npx --yes https://github.com/jhonDoe15/nitpicker/releases/download/v0.1.0-rc.6/nitpicker-0.1.0-rc.6.tgz init
```

`init` writes `nitpicker.config.json` and names what is still missing. Run the same command without `init`
to check a change. The guide of each preset lists what your project provides.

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
`npx skills add jhonDoe15/nitpicker#v0.1.0-rc.6 --skill nitpicker-python`. `npx nitpicker init` prints
the right one. `npx skills add jhonDoe15/nitpicker --skill nitpicker-typescript` installs the skill
from the default branch, which can describe rules your version does not run yet. `skills` asks which
agents to install for and whether to install into this project (commit the result to share it) or
for your user; `-a claude-code` and `-g` answer those up front. A Kotlin project with Java
sources adds `nitpicker-java` too. For an agent without skills, add the
[agent snippet](agents-snippet.md) to your `AGENTS.md`.

## First run

```sh
npx nitpicker
```

[Worked examples](examples.md) shows this and the other common runs with what they print.

Run it from anywhere inside your project. A TypeScript project needs no configuration; for any
other language, `npx nitpicker init` writes the one line it needs (see
[Set up with `nitpicker init`](#set-up-with-nitpicker-init)).

The project is the nearest directory, up to the repository root, that holds a `package.json`, a
`nitpicker.config.json` or a uv workspace (or, when none of those exists, a Cargo workspace or a
Gradle composite build). A Java project needs only that config file, no `package.json`. Run inside
a package, nitpicker checks that one project. Run at the top of a repository that lists or has
several projects (a TypeScript `web/` beside a Python `api/` and a Gradle `service/`, or npm, pnpm,
Yarn, Bun, uv and Cargo workspaces), it checks the ones your change touches and combines the result: see
[Monorepos](#monorepos).

### The fix loop

The loop is: run `npx nitpicker --fix` in the background and wait for its exit code, read the
findings, fix them, and rerun until it exits 0. While you iterate, `--quick` or `--analyzer <name>`
is faster, and the run you finish with is always a full one. If the console output is cut off, read
`reports/quality/diff/report.txt`. The note about existing findings in edited code never fails a
run. The steps for each language are in the `nitpicker-<preset>` skill (`npx nitpicker init` installs
it), and the same loop for an `AGENTS.md` is in the [agent snippet](agents-snippet.md). Both are
generated from one source, so they do not repeat or contradict this guide.

### One file or folder

Pass files or folders to look at only part of the project:

```sh
npx nitpicker src/orders/order.ts    # gate your change to one file
npx nitpicker --all src/orders       # every finding in one folder
```

Paths are read relative to the current folder, and the project is the one that holds the first path,
so `npx nitpicker services/orders/src/main/java/Order.java` works from the repository top. All paths
must be in that project. The analyzers still run over the whole project, so cross-file rules (dead
code, unused exports, coupling, the type check, architecture) keep their full context. Mutation, the
slowest step, is the exception: on the head side it mutates only the source files under the paths
(Stryker's `mutate`; PIT's `--targetClasses`, listing the classes compiled from those files, nested
ones included; mutmut's `do_not_mutate` for every other Python file), while every test still runs
against each mutant, so a mutant can be killed by any test. In a comparison it narrows the changed
lines mutation already follows, and the base side is unchanged. Only the findings in files under the paths fail the run and
appear in the console and the reports. Tool errors still count wherever they come from. Findings about the
whole project (path `.`) count only when a path is the project folder itself. The summary names the
scope and how many findings it left out, for example `Scope: src/orders (12 findings outside it not
shown)`, and `summary.json` records it as `scope: { "paths": [...], "outside": <count> }`; `outside`
counts the new findings of a comparison, or all findings with `--all`. The per-tool new, resolved,
unchanged and changed-metric counts are narrowed too, while the per-tool base and head counts stay
those of the whole analysis. The GitHub step summary names the scope as well. With `--fix`, only the
changed files under the paths are fixed. A path that does not exist, holds no tracked or untracked
file, or leads (through a link) outside the repository or into `.git`, a path outside the project, a
path in another project and an empty path are errors. Paths cannot be combined with sharding. A
folder named like a subcommand (`base`, `cache`, `aggregate`, `explain`, `rules`, `hygiene`,
`history`) needs a `./` in front.

Using a coding agent? Copy the [agent guidance snippet](agents-snippet.md) into your
`AGENTS.md`.

### What it compares

- **Base**: the merge base of the base ref and `HEAD`.
- **Head**: your checkout, including committed, staged, unstaged and untracked changes (ignored
  files are excluded). Your index, branches and files are not touched. In CI the checkout is clean,
  so the same command checks the committed `HEAD`.
- **No changes**: when the head has the same files as the merge base (before your first edit, after
  `git stash`, or after you undo a change), no finding can be new, so no analyzer runs. The run
  prints `No changes since <base> (<merge base>); nothing to check.`, exits 0, and writes the
  reports with zero counts and `"noChanges": true` in `summary.json`.
- **Unaffected analyzers**: each built-in analyzer declares which changed files can change its
  result, and an analyzer none of the changed files (head against base, untracked files included)
  can affect is skipped on both sides. Its base findings are shown as unchanged when the
  [findings cache](#findings-cache) holds them. The summary names the skipped analyzers in one line
  (`Skipped <names>: no changed file is in their inputs.`) and `summary.json` lists them in
  `skippedAnalyzers`. A change to a Markdown file or a `LICENSE`, `README`, `CHANGELOG` or
  `NOTICE` file touches no analyzer, unless it sits under a source or test root of the layout, or in
  a folder named `src`, `lib`, `main`, `test`, `tests`, `spec`, `fixtures`, `resources`, `e2e`,
  `__snapshots__`, `__mocks__`, `assets`, `public`, `static`, `examples`, `samples`, `data` or
  `templates`. A docs-only change therefore skips the test-running analyzers: a test that reads a
  Markdown file outside those folders is not re-run. An image touches only the analyzers that run
  tests, which may read it. The analyzers that build or test the project (`java`, `kotlin`,
  `python`, `go`, every `mutation` run, `coverage`, `test-console`, `test-runtime` and `crap`) read
  every other file, so they are skipped only for such documentation. The TypeScript and JavaScript
  static analyzers (`eslint-*`, `prettier-format`, `entry-points`, `typescript-typecheck`,
  `dependency-architecture`, `coding-standards`, `coupling`, `structure`, `duplicates` and
  `dead-code`) read code, stylesheet, markup and configuration files and dotfiles, so a change to
  a test data file such as a `.csv` runs only the analyzers that run tests. The repository checks
  (`repository-hygiene`) run for a documentation file that is added, removed or renamed, grows
  past 1 MB or holds a private key header. `change-history`, custom analyzers and an analyzer
  without declared inputs always run. A change to `nitpicker.config.json`, a lockfile, a manifest
  (`package.json`, `pyproject.toml`, `go.mod`), a build file (`build.gradle*`, `settings.gradle*`,
  `pom.xml`, the Gradle and Maven wrappers), a `tsconfig*.json` or a tool configuration file
  (ESLint, Prettier, Vitest, Jest, Stryker, ruff, mypy, checkstyle, PMD and the like) runs every
  analyzer, and so does a removed or renamed file that is not documentation. When no
  analyzer is affected the run exits 0 after one line that begins "No analyzer reads the files changed since", and writes `"skippedAll": true` next to `skippedAnalyzers` (not `noChanges`, which means the head
  equals the base). A shard run and a run with config-file overrides skip nothing.
- **Result**: every finding on both sides is fingerprinted. Only findings that are new on the head
  side and enforceable fail the run. Resolved and unchanged findings are reported but never fail.
  Descriptive findings and metric changes are reported only.
- **Moves**: a file that git sees as a rename keeps its findings as unchanged, also when the
  move only changes its `package` and import lines. A finding follows the class or module name,
  the package, the Gradle project path (`:lib` follows a moved `lib` folder) and the Maven module
  folder of the moved code. For Java, Kotlin, Groovy and Scala the package comes from the `package`
  line of the old and the new file, so a default package, a Kotlin package that omits the folder
  root and a file moved with its `package` line unchanged are read right; a top-level Python
  module (`tax.py` to `shop/tax.py`) follows its path. A package is the same package after a move
  only when every file of it moved to one new package or folder, and at least two files moved. When
  only some files moved, the files that stayed keep the old package and the moved ones are a
  different package, so a package-level finding that moves with them may be new. A Gradle project
  or Maven module follows its folder only when every file under the folder moved to the same new
  folder, and the old project path or folder is kept when the head still reports it. A message
  that names a class of a moved package (an unused import, an Error Prone or kotlinc warning) stays
  unchanged when the head message differs only in the moved class names; a different class of the
  same name is new.
- **Mutation testing** in a comparison mutates, for TypeScript, only the source lines the change
  adds or edits on the head side, so every surviving mutant it reports is new. When the change
  edits or deletes a test, the production modules that test imports are mutated whole on head, and
  a mutant there fails only if the base tests caught it and head's tests no longer do ("This change
  weakened the tests of ..."). Python's mutmut
  works per function, not per line: head reuses the base results for the modules the change did
  not edit and that import no edited module, and runs every other mutant (all of them when a test
  or any other file changed). Go works like TypeScript: head mutates the changed lines, and a
  change that edits or deletes a `_test.go` file mutates that folder's other files whole, failing
  only the mutants the base tests caught. Only mutants that are new on head fail, whichever way the
  results were obtained. `--all` mutates every source file.

### Test environment

Both snapshots are built from git, so a git-ignored file is in neither of them. Tests that read a
`.env` file (usually created with `cp .env.example .env`) fail on both sides with a message such as
`Invalid env provided`, and coverage, CRAP and mutation are skipped. Provide the values in the
environment that runs nitpicker, for example `export VITE_API_URL=http://localhost:3000`
before `nitpicker`; both snapshots inherit it, and Vite and most runners read their `VITE_*` and
other variables from the process environment. In CI, set the same variables on the job.

### A base whose tests fail

A change that repairs a red base is not blocked. A base is red when its tests ran and at least one
named test failed, while the tests of the head pass. The run is then not a tool error in any
preset: the report carries a note (`notes.json`, a `Notes:` section of `report.txt`, one line in
the console summary, a `system-out` element in the JUnit file and a `note` notification in the
SARIF file) and the run is judged as follows.

- The base results of the checks that need passing tests are unknown: changed-branch coverage
  (`changed-branch-coverage`), CRAP (`crap-score-limit`, `crap-coverage-unknown`), mutation
  (`mutant-*`), slow tests (`slow-test`), test console output (`test-console-output`) and the
  coverage and efficiency descriptions (`uncovered-function`, `uncovered-method`, `line-coverage`,
  `test-efficiency`). Every other check (lint, format, types, structure, duplicates, coupling, file
  limits) is compared with the base as usual.
- A finding of those checks on the head is new when its file is added by the change or it sits on a
  line the change adds, edits or deletes from (a CRAP finding: anywhere in a function that has an
  edited or deleted line). Any other one is unchanged and does not fail, so legacy code cannot fail
  merely because the base had no data. An edited function over the CRAP limit therefore fails,
  because there is no base score to hold it against: test it or split it.
- In a build with several modules (Gradle projects, Maven modules) only the modules whose tests
  fail are unknown on the base. The modules whose tests pass are compared with the base as usual.
  A failing root project is unknown only for its own source and test directories, so the modules
  below it keep their comparison; a TypeScript or Python project counts as one module.
- A change that removes tests gets no help from the red base. When a test file loses more lines
  than it gains, or a test file is deleted, every test-dependent result of the head counts as new,
  as it would on a green base, and a `tests-removed` note says so. Test results recorded by your
  test jobs narrow this to the code the removed tests imported (see "Test results recorded by your
  test jobs"). A test that is weakened without
  losing lines cannot be told apart from a repaired one, because the base has no mutation data.
- A base whose tests did not run is not a red base. Code that cannot be loaded (an unresolved
  import in a TypeScript test, a Python collection or syntax error), a project that does not
  compile, a test run that exits non-zero without naming a failing test and a run that times out
  are tool errors on the base too: `tests-not-run` for TypeScript and Python, `gradle-failure` or
  `maven-failure` for Java and Kotlin. A test that fails by timing out is an ordinary failing test
  when the runner names it, so a flaky base counts as red.
- A red head still fails, with exit 1. Its tool error is `tests-failed` in every preset. When base
  and head are both red, both are listed as tool errors. On Java and Kotlin a red head keeps the
  checks that do not need the tests: the failing modules skip JaCoCo and PIT, as on the base, the
  error is a `tests/tests-failed` one per module, and the other findings are compared as usual
  (coverage, CRAP, mutation, slow-test and test-console results of a failing module are neither
  new nor resolved). When
  the base is red too, it is read as a red base.
- A base that does not type-check (`typecheck-failed-skipped`) or whose build fails for any other
  reason is still a tool error.
- Java and Kotlin Gradle builds run both snapshots with `--continue`, so every module's tests run,
  and rerun a red one without the tests of the failing modules (any failing `Test` task counts, not
  only `test`) to read the other checks. A Maven build does not need a rerun: it runs with
  `-Dmaven.test.failure.ignore=true`, so the Surefire and Failsafe reports of a failing module are
  read and only that module skips JaCoCo and PIT.

The base ref is the first match of:

1. `--base <ref>`
2. the pull request target branch from CI (`CHANGE_TARGET`, `GITHUB_BASE_REF`,
   `CI_MERGE_REQUEST_TARGET_BRANCH_NAME`, `SYSTEM_PULLREQUEST_TARGETBRANCH`,
   `BITBUCKET_PR_DESTINATION_BRANCH` or `BUILDKITE_PULL_REQUEST_BASE_BRANCH`)
3. `base` in `nitpicker.config.json` (not `HEAD`, the branch you are on, or its commit)
4. the nearest of three candidates: the remote's default branch (`refs/remotes/<remote>/HEAD`,
   using `upstream` if it exists and `origin` otherwise, or else `origin/main`, then
   `origin/master`), the remote's `integration` branch when it exists, and the branch's upstream
   (`@{upstream}`, unless it is the same branch on a remote, such as `origin/feature` for
   `feature`). The nearest is the candidate that lacks the fewest commits of your branch, which are
   the commits a run reports as new; if that ties, the candidate with the fewest commits of its own
   that your branch lacks is nearer. A tie on both goes to the remote's default branch, then to
   `integration`, then to the upstream. So a branch cut from `integration` is compared with
   `integration`, and the changes `integration` already has are not reported as new. On a checkout
   that is level with `integration`, only uncommitted changes are compared.
5. a local `main`, then `master`, unless you are on one of them

The `Base:` line names the source (`argument`, `ci`, `config`, `remote-head`, `fallback`,
`upstream`, `integration` or `local-branch`), and `nitpicker base` prints the ref it would use. So a new repository
without a remote compares a feature branch with its local `main`. When nothing matches, the error
lists what was missing and the ways out: `--base <ref>`, `"base"` in `nitpicker.config.json`, or
`nitpicker --all` to check the whole project. A repository with no commits needs one first.

In CI, fetch enough history to contain the merge base (for example `fetch-depth: 0`); a shallow
clone fails with [no merge base](troubleshooting.md#no-merge-base). When none of the refs above
exists, the run stops with [no base could be determined](troubleshooting.md#no-base-could-be-determined),
and a named ref the clone lacks with [base ref not found](troubleshooting.md#base-ref-not-found).
Recipes for GitHub Actions (with a composite action), GitLab CI and Jenkins are in
[nitpicker in CI](ci.md).

**Dependencies of the base.** The base is checked out in a temporary worktree. The package
manager's folder is the nearest folder from the project up to the repository root that holds a
lockfile (the project folder itself in a single-package project; the workspace root when the project
is a member). When `package.json`, a lockfile (`package-lock.json`, `npm-shrinkwrap.json`,
`pnpm-lock.yaml`, `yarn.lock`, `bun.lock` or `bun.lockb`), `pnpm-workspace.yaml` or a manager
config (`.npmrc`, `.yarnrc`, `.yarnrc.yml`, `bunfig.toml`) there equals the head's, the base shares
your `node_modules`; the `node_modules` of workspace packages are linked too, with workspace
siblings pointing at the base's copy. Otherwise the base gets its own frozen install with scripts
disabled, run in that folder with the manager the base uses: the `packageManager` field of its
`package.json`, else its lockfile (pnpm, Yarn, Bun, npm, in that order), else npm. The commands,
without the flags that only quiet or speed up the run (`--no-audit`, `--no-fund`,
`--prefer-offline`, `--non-interactive`):

| Manager | Command                                                             |
| ------- | ------------------------------------------------------------------- |
| npm     | `npm ci --ignore-scripts`                                           |
| pnpm    | `pnpm install --frozen-lockfile --ignore-scripts --ignore-pnpmfile` |
| Yarn 1  | `yarn install --frozen-lockfile --ignore-scripts`                   |
| Yarn 2  | `yarn install --immutable --skip-builds`                            |
| Yarn 3+ | `yarn install --immutable --mode=skip-build`                        |
| Bun     | `bun install --frozen-lockfile --ignore-scripts`                    |

The install does not run code from the base's repository: pnpm ignores `.pnpmfile.cjs`, Yarn runs
with `YARN_IGNORE_PATH=1` (it ignores `yarn-path` and `yarnPath` and uses the Yarn that Corepack or
`PATH` provides, not the release committed in the repository), and a base whose `.yarnrc.yml`
lists `plugins` fails with an error, since Yarn runs plugins during an install. A project without a
`packageManager` field uses the version Corepack or `PATH` provides. A missing manager is a tool
error that names how to get it (`corepack enable pnpm` or `npm install --global pnpm`,
`npm install --global bun`; Node.js no longer bundles Corepack from version 25, so install it
first there). A lockfile that does not match its `package.json` fails the frozen install and the
tool error carries the manager's message. Installing the base is not supported on native Windows
(run nitpicker in WSL); [compatibility](compatibility.md#operating-systems) lists the other
Windows limits.

Local packages (`file:`, `link:` and `portal:` dependencies) resolve against the temporary
worktree, so a package outside the repository (`file:../shared-lib`, `file:../nitpicker-0.1.0.tgz`)
or one that is not committed would be missing there. Before the install, nitpicker copies each such
package from your working tree to the matching place next to the worktree, leaving out its
`node_modules` and `.git`, and removes the copies afterwards. The copy is the package as it is now,
not as it was at the base. A package that is not in your working tree either is named in the tool
error. On Node.js 22, npm 10 can stop with `Cannot read properties of null (reading 'edgesOut')`
while it resolves the optional peer dependencies of Vitest 4; the tool error then says to update npm
(`npm install --global npm@11`; see [npm 10 and Vitest 4.1](#npm-10-and-vitest-41)).

### Test results recorded by your test jobs

The TypeScript `coverage` analyzer runs the project's tests on both snapshots. When CI already runs
the whole suite with coverage, often split over several jobs, the gate can read that run instead
of running the suite again: set `NITPICKER_TEST_RESULTS` to a folder that holds the merged
`coverage-final.json` (Istanbul JSON, as `--coverage.reporter=json` writes it) and the Vitest JSON
report as `test-report.json` (`--reporter=json`). A relative folder is read from the project root.
For example, after test shards that each wrote a blob report with coverage:

```bash
npx vitest --merge-reports --coverage --coverage.reporter=json \
  --coverage.reportsDirectory=test-results --reporter=json --outputFile=test-results/test-report.json
NITPICKER_TEST_RESULTS=test-results npx nitpicker --analyzer coverage --analyzer crap
```

- Set `NITPICKER_BASE_TEST_RESULTS` to a folder of the same two files recorded on the merge base,
  for example by the CI run of the target branch, recorded in the same checkout path. The base is
  then compared like a base whose tests ran, so a coverage, CRAP or slow-test finding is new only
  when the base did not have it, a removed test included: a branch only that test covered shows
  as new. The base results must describe the merge base commit; nitpicker does not check that.
- Without `NITPICKER_BASE_TEST_RESULTS` the results describe the head only. The base tests are not
  run, so the base is judged the way a red base is: a coverage, CRAP or slow-test finding is new
  when its file is added by the change or it sits on a line the change adds or edits (see "A base
  whose tests fail"), and the run carries a `tests-not-run-on-base` note instead of a tool error.
- Without base results, a change that removes tests widens the check only to the code they import: a coverage, CRAP,
  mutation, slow-test or test-console finding is also new when its file is one that a removed or
  shrunk test file imports with a relative path (`./`, `../`), directly or through the files it
  imports, read at the base. When one of those test files has no relative import, when a file on
  the way imports through an alias (`#`, `~`, `@/`), a bare `index` with no extension, a
  directory, a computed path or a file outside the project, when a file cannot be read at the
  base, or when the walk passes 4096 files, every test-dependent result of the head counts as new,
  as for a base whose tests ran and failed. The `tests-removed` note
  says which of the two applied. A removed data file under a test folder, such as expected output or
  fixture data (`.json`, `.snap`, `.txt`, `.yml` and the like), widens nothing.
- Record them with the coverage settings nitpicker uses: list every source file in
  `coverage.include`, or a source file that no test loads is missing from the report instead of
  showing as uncovered.
- Record the results in the same checkout path the gate runs in: the paths in both files are moved
  from the checkout into the snapshot nitpicker builds, and other paths are left alone.
- An added or edited test that the results show as too slow is run once more, alone, in the
  checkout itself, so the checkout needs its dependencies installed
  ([slow tests](typescript-strict-preset/slow-tests.md)).
- Results that record a failing test are a `tests-failed` tool error; nitpicker does not run the
  tests again to name them.
- A base that is not run is not cached, so a later run without `NITPICKER_TEST_RESULTS` still runs
  the base tests.

### Console summary

A comparison run prints a short summary, laid out in the order you edit the code. New violations are
grouped by file, and inside a file by the function they are in, from top to bottom, so one edit can
settle everything that is said about a function. Each line ends with the rule, for `nitpicker explain
<rule>`:

- What concerns the code comes first. Findings about its tests (`Tests:`: failed checks of tests, coverage, mutants)
  and its style (`Style:`) follow under their own line, since changing the code first often settles
  them.
- The size, complexity and CRAP findings of one function are joined into one line, because splitting
  the function helps with all of them.
- A rule's advice is printed at its first finding. The later ones leave out what was already said.
- Code outside a function comes directly under the file. nitpicker finds the functions of TypeScript,
  JavaScript, Java and Rust files; in other languages, and without the engine, findings are listed
  under their file by line.
- The `exceptions` entry that accepts a finding is only in `report.txt`, after "If this is intended".

A count per area follows the headline:

```text
Quality gate summary
✖ 5 new enforceable violations
  by area: lint 4 · coverage 1
  src/main/pricing.ts
    price (lines 3-8)
      line 4: No magic number: 3. Name it with a module-level constant. [eslint-lint/nitpicker/no-magic-numbers]
      lines 4, 6: Unsafe member access .qty on an `any` value. Have adapters/ parse it into a typed object. [eslint-lint/@typescript-eslint/no-unsafe-member-access]
      line 5: No magic number: 4. [eslint-lint/nitpicker/no-magic-numbers]
      Tests:
        line 4: Branch coverage is 0.00%; minimum is 95%. Not taken: the true arm of the if at 4:5. Test it, or remove it if it can't happen. [coverage/changed-branch-coverage]
  If a finding is right as it is, the full diagnostics hold the exception to add, after "If this is intended".
Full diagnostics: reports/quality/diff/report.txt
```

The summary keeps to about 8,000 characters, so a tool that cuts off long output usually still shows
all of it. Many tool errors can make it longer, and in a monorepo the limit applies to each project.
When the findings need more, the functions with the most findings about the code are printed, a very
long message is cut short, and one line says how many findings are left out and how to print one
file's: `npx nitpicker show --path <file>`, which reads the last run again. `nitpicker show` with
`--path` or `--rule`, and `--details`, have no such limit.

Findings that are allowed because the base already had them ("still over a limit", "existing lint
findings in edited code") are listed after the violations, at most 10 of each. `--details` prints every finding with its full message instead, the layout
`report.txt`, the JSON reports and SARIF always keep. `--all` takes `--details` too.

### JSON output

`--json` prints one JSON object on stdout instead of the console summary, for agents and scripts.
Progress, warnings and GitHub annotations go to stderr, the reports are written as usual, and the
exit codes stay the same. It works for comparison runs and `--all`. The object is printed on one
line; here it is spread out:

```json
{
  "mode": "diff",
  "status": "failed",
  "exitCode": 1,
  "base": { "ref": "origin/main", "source": "remote-head" },
  "counts": {
    "failing": 2,
    "byArea": { "lint": 1, "coverage": 1 },
    "byLabel": { "maintainability": 1, "tests": 1 },
    "reportOnly": 0,
    "held": 3
  },
  "findings": [
    {
      "tool": "eslint-lint",
      "rule": "nitpicker/no-magic-numbers",
      "path": "src/main/pricing.ts",
      "line": 4,
      "column": 20,
      "message": "No magic number: 3. Name it with a module-level constant.",
      "labels": ["maintainability"],
      "allowedForm": "Name it with a module-level constant.",
      "exception": {
        "rule": "nitpicker/no-magic-numbers",
        "paths": ["src/main/pricing.ts"],
        "reason": "..."
      },
      "helpUri": "https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/typescript-nitpicker.md#eslint-nitpicker-no-magic-numbers"
    },
    {
      "tool": "coverage",
      "rule": "changed-branch-coverage",
      "path": "src/main/pricing.ts",
      "line": 4,
      "message": "Branch coverage is 0.00%; minimum is 95%. Test it, or remove it if it can't happen. Not taken: the true arm of the if at 4:5.",
      "labels": ["tests"],
      "allowedForm": "Test it, or remove it if it can't happen.",
      "exception": {
        "rule": "changed-branch-coverage",
        "paths": ["src/main/pricing.ts"],
        "function": "price",
        "reason": "..."
      },
      "helpUri": "https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/checks.md#coverage-changed-branch-coverage"
    }
  ],
  "toolErrors": [],
  "reports": "/work/shop/reports/quality/diff"
}
```

- `status` is `passed` (exit 0), `failed` (exit 1: failing findings or failing tests) or `error`
  (exit 2: a tool error left the run incomplete). `exitCode` is the exit code of the process, 0
  with `--defer-exit`.
- `findings` lists the failing findings only, in the [priority order](#reports) of `report.txt`, each
  message on one line. When `exception` carries the entry that accepts a finding, the message leaves
  out the sentence that names it; `exceptionList` is set when the entry goes to `python.exceptions`.
  `line`, `column`, `allowedForm`, `exception` and `helpUri` are left out when the finding has none.
  Mutants fold: one entry per function for the mutants no test runs and at
  most three surviving ones, each folded entry marked `"folded": true`, while `counts.failing`
  counts every mutant.
- `counts.byArea` counts the failing findings per area, in the order to fix them, and
  `counts.byLabel` per [label](#labels) (a finding with two labels counts under both). Report-only
  and held findings are counts only; the files in `reports` list them.
- Each finding has `labels`: its kinds first, then any frameworks (see [Labels](#labels)). A run
  narrowed with `--label` adds `labels: { selected, hidden }`, where `hidden` counts the new
  findings it left out.
- `toolErrors` gives each error's `tool`, `snapshot` (`head` or `base`), `rule` when it has one
  (such as failing tests) and `headline`, its first line.
- A comparison run has `base`, `"noChanges": true` when nothing changed since the merge base, and
  `"skippedAll": true` when no analyzer reads the changed files; `skippedAnalyzers` names the
  analyzers a change could not affect.
  `--all` has no `base` and no `counts.held`. A run narrowed with `--analyzer` adds
  `partialRun: { ran, skipped }`.
- A run that stops before it has a result, such as on an unknown argument, prints
  `{"status":"error","exitCode":2,"error":"..."}`.
- `--fix` lists the fixed files on stderr. A shard job prints the result of its shard; the JSON of
  the whole run is not printed by `nitpicker aggregate`, which reads the shard reports. `--help` and
  `--version` print as usual.

The schema is [`spec/json-output.schema.json`](../spec/json-output.schema.json), also exported by
the package as `nitpicker/spec/json-output.schema.json`.

### Reports

A comparison run writes these files to `reports/quality/diff/`:

- `report.txt`: the readable report. It lists the new findings that fail the run first, in
  priority order, then the report-only ones; a metric finding shows its value
  (and its limit, when it has one), and a metric delta is rounded to the precision of the two
  values. The per-tool table lists the analyzers with any count, then one line counts the ones that
  ran clean.
  In priority order, rules that detect one specific defect or design problem come first, by their
  [label](#labels): `bug`, `security`, `performance`, `reliability`, `maintainability`,
  `simplification`, `tests`. Broad pattern rules follow in the same label order: rules that flag a
  risky form wherever it appears (`CheckReturnValue`, `NullAway`, truthiness checks, default time
  zones and locales) and the generic repetition and size limits (clones, repeated string literals,
  file, function and class size). `style` comes last. `nitpicker explain <rule>` says `Order: a broad
pattern rule` for those. Inside each group the order is the one to fix them in: format, type check,
  lint, structure, then tests, coverage, CRAP and mutation.
- `summary.json`: totals, per-tool counts and the fields below.
- `new-findings.json`: the new findings, the ones that count against the change.
- `resolved-findings.json`: findings that were in the base and are gone.
- `changed-metrics.json`: metrics that moved.
- `held-findings.json`: findings that were already there and are no worse than at the base (for
  example a file over a size limit that did not grow); they are allowed, and any increase fails.
- `tool-errors.json`: the tool errors, whatever the exit code.
- `notes.json`: informational notes the run reports but does not fail on, such as a base whose
  tests fail (see "A base whose tests fail" below), or whether Error Prone started for each Java
  source set and why. `report.txt` lists them under `Notes:` and `--json` under `notes`, in
  `--all` runs too.
- `report.junit.xml`: JUnit XML for CI test reports.
- `report.sarif`: SARIF 2.1.0 with the new findings only, the file to upload to code scanning.
- `report-baseline.sarif`: SARIF 2.1.0 with the new and the held findings, each marked with its
  `baselineState`, for tools that read it.
- `codequality.json`: the new findings as a GitLab Code Quality report (see
  [GitLab CI](ci.md#gitlab-ci)).

`summary.json` records `projectPath`, the folder of the project the run checked, from the top of
the repository (`.` for the top itself). The project is the nearest folder with a package.json or
`nitpicker.config.json`, so a run started inside a nested package (an `e2e/` package, a fixture
with its own package.json) checks that package. When it is not the top, `report.txt` names it
in its header (`Project: e2e`), and when it is not the folder the run started in, the console
prints `Project: <path from the current folder>` first, in comparison, `--all` and `--fix` runs.

`--all` has no baseline, so it writes `reports/quality/snapshot/` with `report.txt`, `summary.json`,
`findings.json` (every finding in the checkout), `tool-errors.json`, `report.junit.xml`,
`report.sarif` and `codequality.json`. Its `report.txt` has the same layout: enforceable findings
first, then the descriptive ones with their metric values, and the same per-tool table. The console
prints the same summary layout as a comparison run: findings by file and function, at most ten design
notes, the tool errors, one line for each analyzer with findings and a count of the analyzers that
ran clean, and the path of `report.txt`, which keeps the full list. The one difference: the `style`
rules fold into one line after the others, such as `style: 412 findings from 23 rules, folded (list
them with --label style or --details)`, so a first survey shows what is worth fixing; `--details`, a
`--label` run and a snapshot with only style findings list them in full. The exit codes do not
change.

The summary records every config override, a policy hash and any `notices`. A notice is information that never fails the run, and
`report.txt` lists the same notices. Changed code files that lie outside the roots the preset checks
get one. For TypeScript those are `layout.sourceRoots` and `layout.testRoots` (move the files under a
root or add their folder to `layout.sourceRoots`); for Python, `python.sourceRoots`; for Java and
Kotlin, the build's source sets (`src/<set>/java` or `src/<set>/kotlin` of a module, or a directory
the build file declares). Changed source files in a language the preset does not check get one too,
for example a TypeScript `frontend/` folder in a Gradle build or a `.java` file in a Python project:
the TypeScript and JavaScript presets check `.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs` and
`.cjs`, `python` checks `.py`, `java` checks `.java`, `kotlin` checks `.java`, `.kt` and `.kts`, and
`go` checks `.go`. When the files sit in a folder with its own project file (package.json, a
Python project file, a Gradle or Maven build, `go.mod`), the notice names the `projects` entry that
gates that folder with its own preset. Hidden, dependency, build output, generated and fixture
folders, declaration files, tool configs (`*.config.js`, `*.gradle.kts`) and generated files stay
silent. To leave files unchecked, list them in `exclude`. Choose another directory with
`--output <dir>`.

The console summary shortens mutation findings: the mutants that no test runs print as one entry
per function (with their count and lines), and so do the surviving mutants, with up to three of the
changes as examples. A run with three surviving mutants or fewer prints each one. The headline still counts every mutant, and the reports above list
each one.

Tool errors that read the same once the project root is made relative print as one entry that names
the analyzers and snapshots it covers, for example
`coding-standards, coupling and 10 more (base and head): Cannot find package 'typescript' ...`. Paths
under the project root print relative to it (`./node_modules/nitpicker/package.json`);
`tool-errors.json` keeps the full messages. An analyzer skipped because another one failed shows as
`crap skipped: coverage failed (see above)`, and folds into the failed analyzer's line when both are
listed.

The summary is colored only when standard output is a terminal, so a pipe, a file or an agent's
shell tool gets plain text. `FORCE_COLOR` turns color on anywhere, for CI logs that render it
(`FORCE_COLOR=0` or `false` turns it off), and `NO_COLOR` (any value) always turns it off, even with
`FORCE_COLOR`. A `TERM` of `dumb` also turns it off. Color codes that the tools print, for example in
a failing test's message, are removed from every finding and tool error, so the console summary and
every report are plain text. The `Full diagnostics:` path and the cache folder in the cache line are
printed relative to the current folder when they are inside it, else as absolute paths.

On GitHub Actions the run also writes a job summary and `::error` annotations for the new
enforceable findings (see [Job summary and annotations](ci.md#job-summary-and-annotations)).

#### SARIF

The SARIF files have one run with one result per finding. `ruleId` is `<tool>/<rule>`, `level` is
`error` for an enforceable finding and `note` for a descriptive one, and
`partialFingerprints["nitpickerIdentity/v1"]` is the hash of the finding's comparison key, so a
consumer matches a finding across runs when its line moves. A tool error makes the run's invocation
unsuccessful and adds a notification; a note (such as a red base) adds a `note`-level notification
without changing the outcome. Columns are counted in UTF-16 code units
(`columnKind: "utf16CodeUnits"`), a tab counting as one: nitpicker converts the columns of ruff
(code points), Error Prone (tabs expanded to every eighth column) and Checkstyle (tabs expanded to its
`tabWidth`, 8 unless the project Checkstyle config the run uses sets it). mypy versions count
columns differently, so a mypy finding on a line with non-ASCII text has a line and no column.

| File                    | Run        | Results                                      | `baselineState`    |
| ----------------------- | ---------- | -------------------------------------------- | ------------------ |
| `report.sarif`          | comparison | `new-findings.json`                          | `new`              |
| `report-baseline.sarif` | comparison | `new-findings.json` and `held-findings.json` | `new`, `unchanged` |
| `report.sarif`          | `--all`    | `findings.json`                              | not set            |

GitHub code scanning does not read `baselineState`: every result it receives becomes an open alert.
So `report.sarif` of a comparison holds only the new findings, and the held ones, which the change
is allowed to keep, are only in `report-baseline.sarif`. Fixed findings (`resolved-findings.json`)
are in neither file, since a result is read as a problem in the current code; findings that were in
both snapshots and are not held are in no report file.

A `uri` is relative to the root of the git repository: the folder of the project inside the
repository, then the finding's path, percent-encoded, with `uriBaseId: "%SRCROOT%"` naming the
repository root. A project in `packages/app` reports `packages/app/src/a.ts`, which is how code
scanning matches a result to a file. `originalUriBaseIds` gives `%SRCROOT%` the repository root as a
`file://` URI, so other SARIF viewers can open the files; it is the absolute path of the checkout on
the machine that ran nitpicker, so a SARIF file shared outside it shows where that checkout was.
When nitpicker cannot find the repository root (the `aggregate` command outside a git checkout),
paths stay relative to the project, with no `uriBaseId` and no `originalUriBaseIds`. A finding about
the whole project (no file) points at the project folder, or `.` for a project at the repository
root.

GitHub code scanning rejects an upload whose run has more than 25,000 results or whose file is over
10 MB gzipped. A SARIF file that would pass either limit lists only as many findings as fit, new
findings first (so on a large legacy project `report-baseline.sarif` is the file that gets cut),
and ends its notifications with a `warning` that gives the count and the JSON file that has every
finding.

Upload the comparison file in pull requests with `github/codeql-action/upload-sarif`:

```yaml
- run: npx nitpicker
  working-directory: packages/app
- uses: github/codeql-action/upload-sarif@v4.39.1
  if: always()
  with:
    sarif_file: packages/app/reports/quality/diff/report.sarif
    category: nitpicker-diff
```

Code scanning closes an open alert when a later upload in the same `category` no longer has it, so
give each kind of run its own category: a `--all` upload on the default branch
(`reports/quality/snapshot/report.sarif`) goes in another category, such as `nitpicker-all`, or the
next comparison upload would close the alerts it opened.

`summary.json` always has a `mode` field: `"full"` or `"quick"`. A `--quick` run also adds a `quick`
object to `summary.json`, a `Quick run: ...` line to the console summary and the same line to
`report.txt`. `quick.skipped` lists what the run left out (analyzer names for TypeScript,
JavaScript and Rust, analyzer and check names for Go and Python, tool names for Java and Kotlin): only
checks that this configuration turns on and, with `--analyzer`, that the selected analyzers would
run, and an empty list when there is nothing to skip. `quick.message` is the line itself, for example
`Quick run: skipped coverage, test-console, crap, mutation. Run nitpicker without --quick before you finish.`
`report.junit.xml` carries a `quick` property and one `<skipped>` test case per skipped check, and
`report.sarif` carries the line as a warning in `toolExecutionNotifications` and
`"quick": true` with the skipped list in `invocations[0].properties`, so a CI view that reads only
those files still tells a quick run from a full one. A `--staged` run adds `"staged": true` to
`summary.json` (and a `staged` property to the JUnit and SARIF reports) and prints
`Staged run: the head is the index. ...` under the base line of the console and the head line of
`report.txt`. `overallStatus` and the exit code are decided as for a full run, over the checks that
did run.

Each finding in `new-findings.json` has `tool`, `rule`, `path`, `identity`, `message` and
`classification`, and a `location` when the rule has one. Two things a message says in words are
also fields, so a script or a review tool need not read English: `allowedForm` is what to write
instead (the sentence the message gives for it), and `exception` is the entry the message tells you
to add to `exceptions` (`exceptionList` names the config list that takes it: `exceptions`, or
`python.exceptions` for the Python rules the top-level list does not take). A rule that states no
allowed form apart from the problem has no `allowedForm`, and a finding that cannot be accepted
with an exception (a tool error) has no `exception`. The `reason` in `exception`
is a placeholder: an entry with it is refused until you replace it with the real reason. A failing
finding inside a function has `enclosingFunction`: the `name`, `startLine` and `endLine` of the
outermost function around its line. TypeScript, JavaScript, Java and Rust files need the engine for it,
and Python files a Python 3 on the `PATH`; Go and Kotlin files need nothing. The fields are described in [`spec/findings.schema.json`](../spec/findings.schema.json).

New descriptive findings appear under "Design notes for review (not failing)" in the console.
The summary shows the first sentence, rule and source location for up to ten notes; an overflow count
points to `report.txt` for the rest. Metric values and mutants that need no action (such as those that
do not compile) are only in the report files. These notes never change the exit code. A diff lists only new notes;
`--all` lists the notes in the full snapshot. The report files keep every full message.

## Exit codes

| Code | Meaning                                                                                                                                                                                   |
| ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0    | Completed with no new enforceable findings. A run narrowed with `--analyzer` checked only the analyzers it names, and one narrowed with `--label` listed only findings with those labels. |
| 1    | At least one new enforceable finding (`--all`: any violation), or tests that fail on the head (`--all`: in the checked code), even if a tool also errored.                                |
| 2    | A tool error and no new enforceable findings or failing head tests, invalid arguments, invalid config, or any other failure to decide.                                                    |

A failing test on the head is a problem with the change, not with a tool, so it exits 1 like a
violation, and the console summary leads with it: `✖ 1 test fails; coverage, CRAP and mutation were
skipped. Fix the tests and rerun:` followed by the failing tests. Every preset starts that line the
same way (the count, what the failure skipped, the ask), and lists each failing test the same way:
the test file and line of the failing assertion when the runner's report has them, the test name,
the first line of the failure, and the expected and received values (each cut at 200 characters)
when the report has them and the first line does not already show them:

```
✖ 1 test fails; coverage, CRAP and mutation were skipped. Fix the tests and rerun:
  test/cart.test.ts:12 > cart > totals: AssertionError: expected { Object (total) } to deeply equal { Object (total) }
    expected: { "total": 4, }
    received: { "total": 3, }
```

The location comes from the stack of the failure (Vitest, Jest, Mocha, `node:test`, and JUnit XML
on Gradle and Maven, where it is the class's package folder and the source file name, such as
`demo/CartTest.java:12`), pytest's report, unittest's traceback, or the `file_test.go:12:` prefix of
Go's output. Expected and received come from the runner's error (Vitest, Jest, Mocha, `node:test`)
or from the message of JUnit 4 and 5, AssertJ, Hamcrest, kotlin.test and testify. pytest and
unittest failures show the values in the failure line itself (`assert 3 == 4`, `AssertionError: 3 != 4`),
so they get no separate lines. The console shows ten failing tests for each test run and says how
many more there are; the tool error in `report.txt` lists up to 50.
Tests that fail only on the base are a note (see [A base whose tests fail](#a-base-whose-tests-fail)).

A tool error never counts as a pass. [Troubleshooting](troubleshooting.md) gives the cause and the
fix of each one; a message whose fix takes more than it says links to its entry. When a run has both findings and tool errors it exits 1, and the
tool errors are still listed in the console and reports and recorded in `summary.json`
(`overallStatus` stays `tool-error`). `nitpicker aggregate` applies the same rule, and so does a [monorepo](#monorepos) run across its projects. With `--defer-exit`, a comparison always exits 0 once it has
written its reports; use it only for shard workers that are followed by `nitpicker aggregate`.

A full run can take several minutes. While it runs, nitpicker writes a line to stderr when each
snapshot starts and when an analyzer that took 10 seconds or more finishes, fails or is skipped,
labelled `base` or `head` for the two snapshots (for example
`nitpicker: head eslint-lint done (41s), 3 of 9`, or `skipped (tests failed)` for an analyzer whose
dependency failed); stdout still carries only the final summary. Only one run can work in a project
at a time. A second `nitpicker` started meanwhile prints `nitpicker: another run is in progress in
this project (pid 1234); wait for it to finish.` and exits 2. The lock is a pid file in the
repository's `.git` directory (`nitpicker-run-*.lock`); a lock whose process is gone (or whose id another process now has, where `/proc` shows it) is taken over
automatically. See [another run is in progress](troubleshooting.md#another-run-is-in-progress).

A run also needs a writable checkout and `TMPDIR` with room; see
[The disk is full or read-only](troubleshooting.md#the-disk-is-full-or-read-only).

## Command line

```text
nitpicker [<path>...] [--base <ref>] [--output <dir>] [--all [--fix --rule <tool/rule>] | --fix [--dry-run] [--verify narrow|full]]
          [--analyzer <name>]... [--rule <substring>]... [--label <label>]... [--project <path>]...
          [--jobs <n>] [--details] [--json] [--quick] [--staged]
          [--shard-count <n> --shard-index <i>] [--defer-exit] [--no-cache]
          [--help] [--version]
nitpicker init [--agents-md] [--ci github] [--help]
nitpicker aggregate --input-root <dir> --shard-count <n>
          [--output <dir>] [--policy-root <dir>] [--details]
nitpicker cache publish [--analyzer <name>]...
          [--shard-count <n> --shard-index <i>] [--help]
nitpicker changelog [<version>]
nitpicker base [--base <ref>]
nitpicker doctor [--help]
nitpicker projects [--base <ref>] [--all] [--project <path>]... [--json] [--help]
nitpicker show [--all] [--rule <substring>]... [--path <path>] [--details] [--output <dir>]
nitpicker explain <tool/rule>...
nitpicker rules [--preset <name>] [--tool <name>] [--label <label>]... [--fixable]
```

- `<path>...`: show and gate only the findings in these files or folders; see
  [One file or folder](#one-file-or-folder).
- `--all`: report every finding in the current checkout, with no baseline. Exits 1 on any violation.
  Cannot be combined with `--base`, sharding or `--defer-exit`. It takes `--fix` only together with
  `--rule` (see [Fix one rule everywhere](#fix-one-rule-everywhere)).
- `--fix`: rewrite the changed files in your checkout with the fixers of the preset, using the
  gate's own configs, then run the comparison: ESLint and Prettier for TypeScript and JavaScript;
  `ruff check --fix` (safe fixes, nitpicker's rules only, plus the fixes the preset promoted; see
  `skills/nitpicker-python/SOURCES.md`) and ruff format or black for Python;
  google-java-format or palantir-java-format for Java; ktlint or ktfmt for Kotlin; gofmt, gofumpt
  or goimports for Go (see the Java, Kotlin and Python sections and the
  [Go preset](go-preset.md#format-check-following-the-project)). The TypeScript and JavaScript fixers touch only the changed files
  their check covers: ESLint the files `eslint-lint` lints, Prettier the files `prettier-format`
  checks, so a changed `src/README.md` or a script outside the source and test roots is left as it
  is. Only files whose bytes changed are listed under "Fixed files:", and a
  formatter leaves alone a file that already failed its format check on the base (ktlint, whose
  findings are per line, formats only the code around your change in such a file). ESLint,
  `ruff check --fix`, Prettier and the Python, Java and Kotlin formatters replace a file in one step (a temporary file
  renamed over it), leave alone a file that changed while they ran or is not UTF-8, and do not
  follow symbolic links; each of these is named in a "Fix notes:" line. ESLint, `ruff check --fix`
  and the Python, Java and Kotlin formatters keep CRLF line endings; a file Prettier rewrites gets the line endings of
  the gate's `prettier.endOfLine` convention, as its format check expects. Before the formatter,
  `--fix` applies nitpicker's own fix recipes for the preset (see [Fix recipes](#fix-recipes)); the
  ESLint step applies the fixes of nitpicker's own rules (see [ESLint rule fixes](#eslint-rule-fixes)); and
  lists each finding they fixed under "Fixed findings:". A fixer that fails is reported as a tool
  error; the other fixers and the comparison still run. Only `--all` with `--rule` can be combined
  with it; see [Fix one rule everywhere](#fix-one-rule-everywhere). See
  [Preview and pick fixes](#preview-and-pick-fixes) for `--dry-run` and `--rule`. The Go preset runs its
  formatter only and has no recipes.
- `--verify <narrow|full>`: with `--fix`, how the fixes are checked; see
  [Verify the fixes](#verify-the-fixes). `narrow` is the default.
- `--dry-run`: with `--fix`, write `fix.patch` and `fixes.json` to the output folder and change no
  file (see [Preview and pick fixes](#preview-and-pick-fixes)).
- `--base <ref>`: the ref to compare against.
- `--analyzer <name>`: run only this analyzer and the analyzers it depends on (repeatable). Cannot
  be combined with sharding. A narrowed run says so: the console, `report.txt` and the GitHub step
  summary print `Ran only: <names>. Run nitpicker without --analyzer before you finish.`, and
  `summary.json` records `partialRun: { ran, skipped, message }` (`skipped` lists the analyzers
  left out). Its exit 0 is not a pass. An unknown name exits 2 and leaves the previous reports in
  place.
- `--quick`: run only the fast checks, for a commit hook or an agent's edit loop. It keeps format,
  lint, typecheck, structure, architecture and review rules, and skips the tests and everything built
  on them. For TypeScript and JavaScript the skipped analyzers are `coverage`, `crap`, `mutation` and
  `test-console` (`test-runtime` stays: it is a static dependency check of the tests); for Python
  they are the `tests`, `coverage`, `crap` and `test-runtime` tools and the `mutation` analyzer; for
  Java and Kotlin the `tests`, `jacoco`, `crap`, `pit` and `test-runtime` tools; for Rust the
  `rust-tests` and `mutation` analyzers. Go skips `mutation`, `tests`, `race`, `slow-test`,
  `test-console`, `coverage` and `crap`. It still checks test imports without running the tests.
  The ArchUnit rules still run: Gradle compiles the tests and runs only the `nitpickerArchunit` task, and Maven runs
  `test` with `-Dtest` limited to the ArchUnit classes, so no other test runs. Read the printed list
  rather than assuming it: it names only the checks this configuration turns on. The format check and
  the untyped ESLint rule sets (`prettier-format`, `eslint-errors`, `eslint-logging`,
  `eslint-module-effects`) look only at the changed files on both sides, since their findings depend
  on one file alone; the typed rules (`eslint-lint`), the type check, the dependency, coupling,
  dead-code, duplicates, structure and coding-standards checks still read the whole project. Gradle
  runs with `--build-cache` in every run, quick or full (see
  [Gradle build cache](java-preset/how-it-works.md#build-cache-and-side-by-side-tools)); Maven runs
  the tools of a module side by side in every run too.
  The console summary, `report.txt`, `summary.json`, `report.junit.xml` and `report.sarif` name what
  was skipped, and exit codes keep their meaning, but a quick run is never a pass: run `nitpicker`
  without `--quick` before you finish. `--quick` works with `--base`, `--all`, `--analyzer` (a name
  that quick mode skips is refused) and `--fix`: the fixers run in full on the changed files, then the
  quick comparison runs. Cannot be combined with sharding.
- `--staged`: judge the git index (what the next commit would contain) instead of the working tree.
  Unstaged edits and untracked files are ignored, and the base is still the merge base with the base
  ref. Inside a hook it honours the `GIT_INDEX_FILE` that Git sets. It works with every preset and
  with `--all` (the whole index) and `--quick`. Cannot be combined with `--fix`: fixes land in the
  working tree, so run `nitpicker --fix`, stage the result, then run `nitpicker --staged`.
  `nitpicker.config.json`, the tools' own config files and the installed dependencies are still read
  from the working tree; when one of those config files differs from the index (or is untracked),
  stderr says which, so you can stage it or run without `--staged`. With no base ref to find (no
  `--base`, CI variable, configured `base`, remote base, branch upstream or local `main` or
  `master` to compare with), a staged run compares the index with `HEAD`, which is what the commit
  adds; in a repository with no commit
  yet it stops and asks you to make the first commit without the hook (`git commit --no-verify`) or
  to pass `--base`. nitpicker never passes a `GIT_INDEX_FILE` it inherits to its own git commands, so
  a hook that runs it, with or without `--staged`, leaves the commit's index as it was.
- `--label <label>`: focus the run on findings with this label (repeatable): run only the checks
  that can report it and list only such findings. See [Labels](#labels) for the labels and how they
  combine. A focused run is not a pass: run `nitpicker` without `--label` before you finish. Cannot
  be combined with `--fix` or sharding.
- `--rule <substring>`: list the findings whose rule matches, after the summary (repeatable). It
  filters what is listed, not what runs: every analyzer still runs, so use `--analyzer` to run less.
  With `--fix`, it takes full `tool/rule` names and picks the fixes to apply (see
  [Preview and pick fixes](#preview-and-pick-fixes)).
- `--project <path>`: in a [monorepo](#monorepos), check only this project, whether or not it
  changed (repeatable). It takes the project folder from the top of the monorepo, a folder
  relative to the current one, a package name (the `package.json` `name`, the Python project name,
  the Maven `artifactId` or the Gradle `rootProject.name`), or a quoted glob over folders and names
  (`--project 'packages/*'`). Inside a project it still picks from the whole monorepo. A value
  that matches nothing names the closest projects, and a name and a folder that point at different
  projects are an error. Without a monorepo it is an error.
- `--jobs <n>`: in a [monorepo](#monorepos), run up to `n` of the selected projects at once (see
  [Projects at once](#projects-at-once)). By default the number follows the projects' sizes.
- `--details`: print every new finding with its full message, and every held finding, in the
  console summary (see [Console summary](#console-summary)).
- `--json`: print one compact JSON object on stdout instead of the console summary (see
  [JSON output](#json-output)).
- `--output <dir>`: where reports go. A relative `<dir>` is relative to the project (the directory
  that holds `package.json` or `nitpicker.config.json`), not to the current folder.
- `--shard-count <n>`, `--shard-index <i>` and `--defer-exit`: run one shard of a split run; see
  [Sharding in CI](#sharding-in-ci).
- `--no-cache`: do not read or write the findings cache for this run (local and remote).
- `--help` (or `-h`): print one screen and exit 0: the commands and flags with a one-line
  description, the analyzers `--analyzer` takes in the project a run would check (the preset of its
  `nitpicker.config.json`, `typescript` without one, minus `disable`, plus custom analyzers), the
  exit codes, the report files to read first, a few example runs and a link to this page for the
  installed version. `nitpicker <command> --help` (or `-h`) prints the options of that command.
- `--version`: print the version of the installed nitpicker.

The other commands:

- `nitpicker init [--agents-md] [--ci github]`: set the project up; see
  [Set up with `nitpicker init`](#set-up-with-nitpicker-init). `--agents-md` appends the agent
  snippet to `AGENTS.md` once; `--ci github` writes a GitHub Actions workflow. It never overwrites a
  file: for an existing one that needs a change it prints a diff and exits 1.
- `nitpicker aggregate --input-root <dir> --shard-count <n> [--output <dir>] [--policy-root <dir>]`:
  combine the reports of the shard jobs; see [Sharding in CI](#sharding-in-ci).
- `nitpicker cache publish [--analyzer <name>]... [--shard-count <n> --shard-index <i>]`: analyze
  the committed `HEAD` tree (all analyzers, the named ones, or one shard) and upload its findings to
  the remote cache so later branches reuse them as their base. Requires `NITPICKER_CACHE_URL`; exits
  0 when everything was uploaded and 2 otherwise. It refuses any other option, such as `--rule` or
  `--defer-exit`, with exit 2.
- `nitpicker changelog [<version>]`: print what changed in a version, from the `CHANGELOG.md` that
  ships in the package, with its heading and date. Without a version it prints the installed one;
  `Unreleased` prints the changes not released yet, and a leading `v` is accepted. Exits 2 when the
  changelog has no entry, or an empty one, for that version.
- `nitpicker explain <tool/rule>...`: print what the [rule reference](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/README.md) says about
  each rule: its labels, the presets and analyzers that report it, why it is on, the allowed form where the
  reference has one, and the `nitpicker.config.json` entry that accepts it. Name a rule as a finding prints it
  (`eslint-lint/no-undef`, `pmd/UnusedLocalVariable`), by its bare name (`F401`, or `MagicNumber`
  for detekt's `detekt.style.MagicNumber`), or name a check (`coverage`, `mutation`, `duplicates`)
  to list its rules. A name the reference does not know is reported with the closest rules and
  exits 1.
- `nitpicker rules [--preset <name>] [--tool <name>] [--label <label>]... [--fixable]`: list the
  rules, one line each. It lists the preset of the project's `nitpicker.config.json` (`typescript`
  without a config) and leaves out the rules of analyzers listed in `disable`; `--preset` (or
  `--preset=<name>`) lists another preset in full, `--tool` keeps one tool, `--label` keeps the
  rules with these [labels](#labels), and `--fixable` keeps the rules `--fix` fixes (marked
  `automatic`) or fixes with `--fix --rule` (see [Fix recipes](#fix-recipes)).
- `nitpicker doctor`: check, without running any analyzer, what a run in this folder would find,
  replace or skip: the config, base, engine, findings cache, peer dependencies and the tools of the
  preset, with the [versions](compatibility.md#oldest-versions) it finds. Each line reads `ok`,
  `replaced`, `skipped` or `problem`, and a line that a setting can
  change names it; variables are listed by name only. It exits 2 when there is a problem. In a
  monorepo, run it in a project folder. A project's Maven or Gradle wrapper is found, not started.
  It may download a static build of a tool that a run would download too.
- `nitpicker base [--base <ref>]`: print the base a comparison would use, picked as listed under
  [What it compares](#what-it-compares), so a CI script can fetch it before the run.
- `nitpicker projects`: list the projects of a [monorepo](#monorepos) and the ones a run would
  check, without running them; see [Plan the projects of a run](#plan-the-projects-of-a-run).
- `nitpicker show [--all] [--rule <substring>]... [--path <path>] [--details] [--output <dir>]`:
  print the console summary of the last run again, without running any analyzer. It reads the
  reports of the last comparison in `reports/quality/diff/` (or in `--output`), and with `--all`, or
  when there is no comparison report, those of the last `--all` run in `reports/quality/snapshot/`.
  `--rule` (repeatable), `--path` (a file or folder, relative to the current folder or to the project) and `--details`
  filter and expand the summary as they do for a run. The first line names the run it shows (the
  base, the head commit and the time), and one line warns when the working tree changed since that
  run, which `summary.json` records as `generatedAt` and `workingTree`. Exit codes: 0 when the run
  passed; 1 when it had new enforceable findings, failing tests or a tool error; 2 when there is no
  report to show, with a hint to run `nitpicker` first. Use it to read one rule or one folder of a
  finished run instead of running it again.

A command line nitpicker does not accept stops the run with exit 2 before anything is analyzed; see
[invalid arguments](troubleshooting.md#invalid-arguments).

### Labels

Every rule has labels that say what its findings are about, so you can focus a run on what matters
to you now. A rule has one or more kinds, and a framework label when it is about one:

| Label             | Findings about                                                           |
| ----------------- | ------------------------------------------------------------------------ |
| `bug`             | code that likely behaves wrongly: logic errors, null dereferences, races |
| `security`        | vulnerabilities, injection, weak crypto, secrets, exposed endpoints      |
| `performance`     | wasted work: N+1 queries, I/O in loops, costly collections               |
| `reliability`     | failure handling: timeouts, resource leaks, swallowed errors             |
| `simplification`  | code that can be simpler: redundant or dead code, needless steps         |
| `maintainability` | size, complexity, duplication, coupling, architecture and design         |
| `tests`           | test quality: failing tests, coverage, mutation, assertions              |
| `style`           | formatting, naming, documentation layout and conventions                 |
| `spring`          | Spring and Spring Boot                                                   |
| `react`           | React, JSX and hooks                                                     |
| `persistence`     | JPA, Spring Data, ORMs, SQL and migrations                               |
| `async`           | promises, coroutines, reactive streams and executors                     |

`nitpicker --label performance` runs only the analyzers that have a rule with that label (the
analyzers they depend on, custom analyzers and the ones named with `--analyzer` still run) and lists
only findings with it. The tests, coverage, CRAP and mutation run only when a label you pick covers
them, so `--label bug` alone runs a Java, Kotlin or Python build the way `--quick` does. Kinds
combine with "or" and frameworks narrow them: `--label bug --label performance --label spring` lists
the bug and performance findings about Spring. The gate, exceptions and the reports work as usual
on what is listed, and stderr names the checks the label left out.

A focused run is never a pass. The console, `report.txt` and the GitHub step summary print `Only
findings labeled <labels> (N findings with other labels hidden). Run nitpicker without --label
before you finish.`, and `summary.json` records `labels: { selected, hidden, message }`. Without
`--label`, the console adds `by label: bug 2 · style 5 (focus with --label <label>)` under the area
counts when the failing findings have more than one label. `nitpicker rules --label <label>` lists
the rules with a label, `nitpicker explain` prints them, the SARIF report sets them as
`properties.tags` on each rule, and the JSON reports give each finding its `labels`.

Labels come from the [rule reference](#rule-reference): nitpicker's own rules carry them by hand,
and other tools' rules take them from the tool's own categories (PMD categories, SpotBugs and
Checkstyle groups, detekt rule sets, ruff linters, Error Prone tags) with hand-picked overrides. A
finding with no reference entry falls back to its area: format findings are `style`, type errors
`bug`, the test checks `tests`, and the rest `maintainability`.

### Rule reference

The [rule reference](https://github.com/jhonDoe15/nitpicker/blob/latest/docs/rules/README.md) has one entry for every rule that can fail the gate, for all presets:
the tool and rule id, the presets that report it, why it is on, the allowed form where it has one,
and the exact `exceptions` entry that accepts it. Where the reference has no allowed form of its
own, the entry links to the page the tool keeps for the rule (or to the guide that describes it);
for nitpicker's own PMD rules that the guides do not describe, the entry quotes the message the
finding prints, which names the form to use. The summaries,
reasons and examples of PMD, Error Prone, detekt, ruff and ESLint rules, and the summaries of the
revive, go-critic, modernize, gosec, staticcheck and `go vet` rules, are those tools' own text,
taken from the versions nitpicker pins; SpotBugs and Checkstyle are under the LGPL, so their entries
name the rule and its category and link to the tool's description. The pages are generated from the
rule catalogs with `npm run gen:rules` and committed only on the commit each release tags, so the
link above opens the latest release and an installed version links to its own tag. Report-only
measurements and tool errors are not rules and have no entry.

Each entry has a stable anchor, and the places that show a finding link to it: the SARIF report
sets `helpUri` (and a `shortDescription`) on each rule it lists, `new-findings.json`,
`held-findings.json`, `resolved-findings.json` and, with `--all`, `findings.json` carry an optional
`helpUri` on each finding whose rule has an entry, and `report.txt` ends its findings with a link to
the reference when one of them has an entry. In an installed package the links point at the
release tag of its version (`v<version>`) in the repository named in `package.json`, so they match
the rules that version reports; in a git checkout of nitpicker they point at `main`.

### Findings cache

The findings cache stores the base side of a comparison per analyzer. The key covers the
merge-base commit, project path, analyzer name and version, the analyzer's configuration hash, the
config-file overrides and the head policy (`exclude`, `layout`, `exceptions`, `thresholds`, `react`, `i18n`, `testConsole`, `protocols`, `history`) with the
legacy inventory path, so changing any of them is a miss. A content fingerprint of nitpicker's
package manifest and shipped code and tool configs is computed once per process and included in
the key, so changing rules without a version bump also invalidates old findings. Only clean
reports are stored. When the base is reused, the progress line names the local cache directory
(or the remote cache when there is no local directory); use `--no-cache` to rerun the analysis.

A quick run uses the same cache. The Go, Python, Java and Kotlin analyzers and the custom analyzers
produce different output in quick mode, so their quick entries are keyed apart from full ones: a
quick run never reads a full entry and a full run never reads a quick one. The file-local analyzers
that a quick run limits to the changed files are keyed by that list of files as well. The Java and
Kotlin base entries of a full comparison are keyed by the changed test files, their head contents and
the production files they reach on head, since that base side mutates only what those tests use, so
they do not share entries with `nitpicker cache publish`, which mutates every class. The other
TypeScript and JavaScript analyzers produce the same findings as in a full run, so they share the
full run's entries; both the base and the head of a quick comparison run the same quick set. A quick
run also caches its head side, keyed by the git tree of the captured head (the working tree, or the
index with `--staged`) on top of the merge base, the configuration hash and the head policy: running
`nitpicker --quick` again on unchanged files reuses every analyzer, and an edit runs the head again.
`nitpicker --all --quick` also reuses findings for the same captured tree, configuration and head
policy. It keeps whole-project results separate from comparison results because a comparison can
limit checks to changed files. Its key also covers the installed `node_modules` and `.venv`
packages and, with `history.coChange`, the head commit. It does not cover other inputs outside the
tree, such as a newer advisory database, Cargo or Gradle caches, or files a custom analyzer reads.
Use `--no-cache` to run every selected analyzer again.
A completed full run leaves no head findings for the next run to reuse.

- `NITPICKER_CACHE_DIR`: local cache directory (relative to the project root). Default:
  `node_modules/.cache/nitpicker` when the project has `node_modules`. A workspace member without a
  `node_modules` of its own uses the one its dependencies are installed in, inside the repository,
  under `node_modules/.cache/nitpicker/members/<member path>`. Otherwise the default is
  `nitpicker/cache` in the repository's Git directory (`git rev-parse --git-common-dir`, Git 2.31 or
  newer), which every worktree shares and Git never lists as untracked. That default covers Java, Kotlin, Python and Go projects. When no
  writable folder is found, the run prints one line saying the base side runs every time.
  The Java and Kotlin analyzer version includes the output of `java -version` (from `JAVA_HOME`,
  else the `PATH`), as Python and Go include their interpreter and toolchain versions, so switching
  JDKs is a miss. A Gradle or Maven version that is not pinned in the repository (no wrapper) is not
  in the key; use `--no-cache` after changing it.
- `NITPICKER_CACHE_URL`: remote cache prefix; an entry is `GET`/`PUT` at `<url>/<key>.json`.
  Optional `NITPICKER_CACHE_AUTH_HEADER` and `NITPICKER_CACHE_TIMEOUT_MS`. Comparison runs only
  read the remote; give write credentials only to the job that runs `cache publish` on `main`.
- `NITPICKER_SPOTBUGS_JVM`: any non-blank value keeps SpotBugs running beside nitpicker's engine on Java modules the
  engine covers, for the SpotBugs detectors the engine has not rebuilt. By default no SpotBugs JVM starts there
  and those patterns are not reported, nor anything in Kotlin files next to the Java ones (see [how the Java preset runs](java-preset/how-it-works.md)).
- `NITPICKER_NO_TOOL_HOSTS`: any value turns off the shared tool JVMs a Maven run with two or more
  modules, or a Gradle run with three or more projects, uses (see [tool hosting](troubleshooting.md#tool-hosting-misbehaves)). Each tool then starts
  its own JVM per module, as before. Results are identical; only the time differs.
- `NITPICKER_TOOL_HOSTS`: set by a Maven or Gradle run for the tool processes it starts, to the directory of its
  tool JVMs. Do not set it yourself.
- `NITPICKER_TOOL_HOSTS_TRACE`: a file the run appends one line to for each tool job
  (`hosted <tool>`, `fallback <tool>`, `relative <tool>`, or `off <reason>`), for finding out which
  jobs ran in a shared JVM.
- `NITPICKER_PROCESS_LOG`: a file every Node process of the run appends one JSON line to when it
  exits: its script, package, CPU time, wall time and peak memory. `npm run process-log:summary -- <file>`
  sums the file by script. See [the process log](internals/core.md#process-log-sharedprocessesprocess-log).

See [typescript-single-command.md](typescript-single-command.md) for the full model, and
[a stale or shared cache](troubleshooting.md#a-stale-or-shared-cache) when a cached result looks wrong.

## Commit hooks

`nitpicker --quick --staged` checks what the commit would contain, skips the tests, and finishes in a
fraction of a full run, so it fits a pre-commit hook. A hook blocks the commit when the exit code is
not 0 (new enforceable findings, or a tool error). It does not replace the full gate: run `nitpicker`
before you push, in CI, or from a pre-push hook. Install nitpicker and the project's dependencies
first (`npm install --save-dev nitpicker`); the hook reads the dependencies, `nitpicker.config.json`
and the tools' configs from the working tree. A clone's remote HEAD is the base; set `base` in
`nitpicker.config.json` or add `--base <ref>` to the hook command to pick another, and the base ref
has to exist locally (fetch it). Without any remote base, a staged run compares with `HEAD`. Make
the very first commit of a new repository with `git commit --no-verify`.

nitpicker finds the project from the directory it starts in. Git runs hooks at the repository root,
so for a project in a subfolder (a monorepo package) the hook has to change into it first; the
recipes below show both forms.

The base side of a comparison is cached per merge base, so the first quick run after a fetch, merge
or checkout pays for the base. To pay it before you commit, warm the cache from the hooks that move
the merge base. Git ignores the exit code of these hooks, so they never block a merge or checkout:

```sh
# .husky/post-merge and .husky/post-checkout (or the lefthook/pre-commit equivalents)
npx nitpicker --quick > /dev/null 2>&1 || true
```

The warm-up runs in the foreground, so `git pull` or `git checkout` returns once it is done. Only
one nitpicker runs in a project at a time: when you send the warm-up to the background instead, a
commit made while it runs is refused with `another run is in progress` (exit 2), and you commit again
after it finishes.

### husky

```sh
npm install --save-dev husky
npx husky init
```

`husky init` adds a `prepare` script and a sample `.husky/pre-commit`. Replace its content with:

```sh
npx nitpicker --quick --staged
```

For a project in a subfolder:

```sh
cd packages/app && npx nitpicker --quick --staged
```

### lefthook

```sh
npm install --save-dev lefthook
```

```yaml
# lefthook.yml
pre-commit:
  commands:
    nitpicker:
      run: npx nitpicker --quick --staged
```

For a project in a subfolder, add `root: packages/app/` under `nitpicker:` (lefthook then runs the
command in that folder). Run `npx lefthook install` once to write the Git hook.

### pre-commit

The repository ships a `.pre-commit-hooks.yaml` with two hooks: `nitpicker` (`nitpicker --quick
--staged`, at the `pre-commit` stage) and `nitpicker-full` (`nitpicker`, at the `pre-push` stage).

```yaml
# .pre-commit-config.yaml
repos:
  - repo: https://github.com/jhonDoe15/nitpicker
    rev: v0.1.0 # a release tag of nitpicker
    hooks:
      - id: nitpicker
      - id: nitpicker-full
```

Run `pre-commit install` and, for the full gate, `pre-commit install --hook-type pre-push`. The hooks
use `language: node`, so pre-commit installs nitpicker into its own environment; the project still
needs its own `node_modules`. pre-commit stashes unstaged changes before it runs a hook, which
matches what `--staged` judges anyway. Extra flags such as `--base origin/develop` go under `args:`.

The shipped hooks run at the repository root. For a project in a subfolder, use a local hook that
changes into it and runs the project's own nitpicker:

```yaml
# .pre-commit-config.yaml
repos:
  - repo: local
    hooks:
      - id: nitpicker
        name: nitpicker (quick, staged changes)
        entry: sh -c 'cd packages/app && npx nitpicker --quick --staged'
        language: system
        pass_filenames: false
        always_run: true
        stages: [pre-commit]
```

## Configuration

Optional. Put `nitpicker.config.json` at the project root. An unknown key or a wrong value stops the
run with exit 2; see [invalid configuration](troubleshooting.md#invalid-configuration). The head is
measured with the head's config. The base is measured with the base's own `nitpicker.config.json` when it has one that
differs, widened to what the head reads and tightened to what the head checks: the head's added
source and test roots are added; an `exclude`, `layout.excludedGlobs`, `layout.entryPoints`,
`disable` or `exceptions` entry the head drops is dropped; and each threshold
is the lower of the two sides. Code that was already there stays baselined when a change brings it
under the gate or tightens the policy. A finding is new only if the change added it. With no config on the base, or an identical one, the head's config applies to
both sides; a base config that does not load is ignored the same way. A change to
`nitpicker.config.json` (an added exclude, a higher threshold, a disabled analyzer) takes effect in
the run that makes it, so review a config change as you would a code change.

A `layout.entryPoints` or `python.entryPoints` entry names a file that a command or runtime loads
without an import, such as a script run by path, a worker or a test reporter. The dead-code and
unused-export checks treat it as used, and it may do what a program start does: with
`layout.entryPoints`, module-load effects, process access and service-locator lookups (it counts as
a composition root; the TypeScript and JavaScript presets already detect files that a script, a CI
step, a worker or spawn call with a literal path, a build task, a shebang or a main-module guard
starts, and the Python preset a module with an `if __name__ == "__main__":` block or one that a CI
step or `pyproject.toml` task runs); with `python.entryPoints`, `process-env-access`, `process-stream-access`,
`import-time-effect` and `service-locator-lookup` skip it. Every other check still applies. A file
that a production file under the source roots imports is not an entry point.

An added `nitpicker.legacy.json` entry fails on its own as `baseline-expansion`. Unknown keys and
invalid values are an error (exit 2). Every override is listed in the report and changes the policy
hash, so a weakened check is visible in review. `analyzerTimeoutMinutes` is the exception: a
deadline changes how long an analyzer may run, not what it checks, so it is never listed and leaves
the hash alone.

```json
{
  "$schema": "./node_modules/nitpicker/spec/config.schema.json",
  "base": "origin/develop",
  "preset": "typescript",
  "disable": ["mutation"],
  "thresholds": { "crapLimit": 12 },
  "exclude": ["src/vendor/**"],
  "duplicates": { "skippedFolders": ["dist", "generated", "target"] },
  "layout": {
    "sourceRoots": ["lib"],
    "testRoots": ["spec"],
    "excludedGlobs": ["**/vendor/**"]
  },
  "exceptions": [
    {
      "rule": "nitpicker/preserve-error-cause",
      "paths": ["lib/legacy/**"],
      "reason": "Legacy module until the migration"
    }
  ],
  "react": { "styling": "css-in-js" },
  "analyzers": [
    {
      "name": "house-rules",
      "command": "./scripts/house-rules",
      "args": ["--ci"]
    }
  ],
  "legacyInventory": "config/nitpicker.legacy.json"
}
```

| Key                      | Type                                                                                 | Meaning                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ------------------------ | ------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `$schema`                | string                                                                               | The JSON Schema of this file, for [editor completion and checks](#editor-support). nitpicker ignores it.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `base`                   | string                                                                               | Base ref used when neither `--base` nor a CI target branch is given. It must not follow the commit you are on: `HEAD`, `@`, an expression that resolves through them (`HEAD~0`, `@{0}`), the branch you are on, or a SHA equal to `HEAD` is a config error, because the change would be compared with itself. Another branch such as `origin/main` is accepted even when it points at the commit you are on, so uncommitted work on an up-to-date branch is still checked.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `preset`                 | `"typescript"`, `"javascript"`, `"java"`, `"kotlin"`, `"python"`, `"go"` or `"rust"` | The preset; default `typescript`. `javascript` gates a plain JavaScript project; see [JavaScript preset](#javascript-preset). `java` and `kotlin` gate a Gradle or Maven project, `python` a Python project, `go` a Go module and `rust` a Cargo package or workspace; none of them is auto-detected at run time (`nitpicker init` detects and writes `java`, `kotlin`, `python`, `go` and `rust`). Without `preset`, a project whose source roots hold no TypeScript or JavaScript but that has `pom.xml`, `build.gradle(.kts)` or `settings.gradle(.kts)` (Java, or Kotlin when `.kt` files outnumber `.java` or a build script applies the Kotlin plugin), `go.mod` (Go), `Cargo.toml` (Rust), or `pyproject.toml`, `setup.py` or `setup.cfg` (Python), stops with a config error (exit 2) naming the preset to set. The check is best-effort: files under `resources`, `static`, `public`, `assets`, `webapp` or `wwwroot` folders and `*.min.js` files are bundled assets and do not count as TypeScript or JavaScript; see [Java preset](#java-preset), [Kotlin preset](#kotlin-preset), [Python preset](#python-preset), [Go preset](#go-preset) and [Rust preset](#rust-preset).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `disable`                | string[]                                                                             | Analyzer names to turn off, without duplicates. An unknown name is an error. Disabling an analyzer also turns off every analyzer that depends on it, and a note on stderr names them (`coverage` is needed by `crap` and `test-console`, so `"disable": ["coverage"]` turns off all three; a config written before `test-console` existed keeps working). With `java` and `kotlin`, `"mutation"` is accepted too: it keeps the analyzer and runs it without PIT. With `rust`, `"build"` is accepted too: a source-only run that runs no cargo step and says so in the notices (see the [Rust preset](rust-preset.md#source-only-runs)).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `thresholds`             | object                                                                               | `crapLimit`: a positive number. A function whose CRAP score is at or above it is a finding. The default is 9. TypeScript, JavaScript, Java, Kotlin, Python and Go. Whole numbers for the file limits: `fileLines` (lines per source file, default 300), `testFileLines` (per test file, default 500), `lineLength` (characters per line, default 120; imports, URLs, the text inside string literals, the leading comment block of a file (a license header), lint and formatter directive comments and files with a generated-file header are not counted) and `folderFiles` (source files, and separately test files, directly in one folder, default 6; only code files of the language count, so config and asset folders are never checked, and test files under a `fixtures` folder are skipped, and so are files under a `build/generated` folder, the output of code generation). A file or folder already over a limit on the base fails only when it grows, and a folder moved to a new path is matched to its old path. Every preset, except `lineLength` with Java and Kotlin, where setting it is a config error: nitpicker checks the `.java` files at the width of the Java formatter (100 for google-java-format, 120 for palantir-java-format) or at the width of the project's Checkstyle `LineLength`, and a `java.lineLength` convention pins any width from 10 to 999 (text blocks are not counted), and detekt's `MaxLineLength` checks the Kotlin files. Java, Kotlin and Python only: `unitTestSeconds` (default 5) and `integrationTestSeconds` (default 30), the seconds one test the change adds or edits may take (see slow tests for [Java](java-preset/slow-tests.md) and [Python](python-preset/slow-tests.md)); with another preset they are a config error. Generated sources a build registers (Java, Kotlin) belong in `exclude`. The size thresholds are below the table.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `exclude`                | string[]                                                                             | Globs relative to the project root (`**`, `*`, `?`, `{a,b}`), added to the built-in exclusions: the project-root folders `dist`, `build`, `generated`, `coverage`, `reports` and `target`, and `node_modules` at any depth (a folder such as `src/build/` is analysed). Generated code needs no `exclude`: a file named like generated code (`*.gen.*`, `*.generated.*`, `*.pb.*`, `*_pb.*`, under `__generated__/`) or a tracked code file in one of those root folders counts as generated, skipped by the layout checks and importable from the source roots, when one of its first five lines carries a generator marker such as `// @generated`; any code file counts when its leading comments carry the exact header a known generator writes (OpenAPI Generator's `auto generated by OpenAPI Generator (https://openapi-generator.tech)`, protoc's, Thrift's, or `// Code generated by <tool>. DO NOT EDIT.`). That marker is the allowed form for generated code; without it the file is checked like any other. With the Java and Kotlin presets the one way is the build output: let the generator write under `build/generated/` (Gradle) or `target/generated-sources/` (Maven), which is never analyzed. A file elsewhere counts as generated only through a known generator's header or a `@Generated` annotation naming a known generator. Hand-written `*.d.ts` files under the source roots are linted, and the type check reads their declarations, but it runs with `skipLibCheck`, so it reports no errors inside any `.d.ts` file; coverage, CRAP and mutation skip them. Excluded files are skipped by every analyzer and are absent from the dependency graph. With the Java and Python presets the built-in list does not apply and findings whose path matches a glob are dropped (Python also keeps those files away from ruff and black).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `duplicates`             | object                                                                               | `skippedFolders`: an array of folder names (no slashes, commas, glob characters or leading `!`, no repeats; empty is allowed) that the duplicate-code scan skips at any depth. Every preset. It replaces the built-in list, so name every folder you still want skipped. The built-in lists are the project-root `dist`, `build`, `generated`, `target` for TypeScript and JavaScript (a nested `src/build/` is scanned); `build`, `generated`, `target`, `out` for Java and Kotlin; `build`, `dist`, `tests`, `test`, `migrations` for Python; `testdata`, `vendor` for Go (folders the go tool skips stay skipped). Use it when a real package is called `build`, `dist` or `test`. Dependency, hidden and tool-output folders (`node_modules`, `coverage`, `reports`, `.venv`, `__pycache__` and the like) and the Python test files stay skipped. To skip files, use `exclude`. The base snapshot is scanned with the same list as the head, so changing it never turns an old clone into a new one.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `layout`                 | object                                                                               | The TypeScript and JavaScript presets take every key. `sharedRoots` and `featureRoots` are taken by every preset that runs `shared-used-by-one-feature`, the feature boundary rules (today TypeScript, JavaScript, Java, Kotlin, Python, Go and Rust; the [checks table](../spec/checks.md#custom-rules) says where) or `contract-infrastructure-type` (Java, Kotlin and Python; TypeScript keeps its fixed feature folders for it), and are an error with the others until they run them, except that every preset takes `featureRoots` once `history.coChange` is on (it names the folders whose children `co-change` treats as one module each); the other keys are TypeScript and JavaScript only. `sharedRoots` and `featureRoots`: arrays of folder globs inside the project (a Java or Kotlin package is its folder, such as `**/com/acme/shared`) that `shared-used-by-one-feature` reads, and with the python preset also `feature-internal-import`, `shared-imports-feature` and `feature-cycle` (see [Feature folders](python-preset/feature-folders.md)), and with the Java, Kotlin and Python presets `contract-infrastructure-type`, which keeps persistence handles and web request objects out of a feature's public face (`__init__.py` and the public modules beside it, or the classes directly in the package): a module under a shared root that only one feature reaches is reported, and each folder directly under a feature root is one feature, so a new folder there is a feature without any configuration. A glob that can never match is an error: a leading `./`, a trailing `/`, a regular-expression flag such as `(?i)` (globs match case-sensitively) or an unclosed `{`; `[` and `]` match themselves, so a Next.js route folder such as `src/app/[id]` is written as it is. They default to `<sourceRoot>/main/shared` and `<sourceRoot>/main/features` in the TypeScript and JavaScript presets and to `**/shared` and `**/features` elsewhere; `[]` turns the rule off, except that Java and Kotlin's `contract-infrastructure-type` still checks Spring services, controllers and the feature packages of the Spring root package (see [contract types](java-preset/spring-architecture-rules.md#contract-types)). For `co-change`, `featureRoots` defaults to `**/features` in every preset, which also matches `<sourceRoot>/main/features`. When feature roots nest, a file belongs to the innermost one. A folder a `sharedRoots` glob you configure matches is shared even inside a feature; a default shared root inside a feature folder (a `shared/` folder of one feature) is part of that feature, in every preset. A configured glob that matches no folder is named in a notice on each run. In TypeScript they move only that rule: the import boundary rules keep `<sourceRoot>/main/shared/` and `<sourceRoot>/main/features/`. `sourceRoots` (default `["src"]`) and `testRoots` (default `["test", "tests", "__tests__", "e2e"]`; a missing folder is ignored): non-empty arrays of directories inside the project, with no absolute paths, `..` or globs. `sourceRoots` also takes `"."` (or `"./"`) for a package that keeps its code at the project root: `node_modules`, the built-in output folders (`dist`, `build`, `coverage`, `out`, `reports/quality` and the like), dot folders, the sample and documentation folders `examples`, `example`, `bench`, `benchmark`, `benchmarks` and `docs` (`scripts` is checked), the test roots and test files, and tool config files at the root (`*.config.*`, `.*rc.*`, `Gruntfile`, `Gulpfile`) stay out. `excludedGlobs`: an array of globs that replaces the built-in exclusions (the walks of a workspace skip the `reports/quality` folder of each package either way). `entryPoints`: an array of globs of files that are started or loaded by path (a spawned script, a worker, a config read by another tool) and so are never imported; the dead-code check treats them as entries and the module-load-effects check skips them. A root `e2e/` of Playwright or Cypress specs is linted and type-checked like tests but needs no production import, is never mutated and is not run by the default quality test run (a `testRoots` you list yourself is always run). A Jest project whose root `__tests__/` the quality test run cannot execute lists its own `testRoots` or adds `__tests__/**` to `exclude`. Other keys are an error. The strict preset puts features under `<sourceRoot>/main/features/`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `exceptions`             | object[]                                                                             | The TypeScript, JavaScript, Java and Kotlin presets; with `python`, only for the file and size limits (`file-lines-limit`, `folder-files-limit`, `line-length-limit`, `folder-depth-limit`, `class-methods-limit`, `class-fields-limit` and `inheritance-depth-limit`), `slow-test`, `unused-option`, the [repository checks](#dependency-and-repository-checks) (`committed-env-file`, `committed-private-key`, `committed-binary`, `large-file`, `committed-build-output`, `migration-order`, `migration-hardcoded-name`, `migration-changed`, `migration-not-null`, `test-asserts-a-mock`, `start-schema-push`, `musl-default-allocator`, `only-end-to-end-covered`), the fact rules it runs (`test-console-output`, `shared-used-by-one-feature`, `feature-internal-import`, `shared-imports-feature`, `feature-cycle`, `test-only-export`, `duplicate-definition`, `exported-name-collision`, `sibling-copy-edit`, `near-duplicate`, `doc-comment-content`) and the function rules below, and `co-change`, and `python` has `python.exceptions` for its other rules. Lifts a strict rule for some paths: `{ "rule", "paths", "reason" }`, all required, plus `function` (the name of one function) for `function-lines-limit`, `function-statements-limit`, `function-control-nesting-limit`, `function-parameters-limit`, `function-complexity-limit`, `crap-score-limit`, `crap-coverage-unknown`, `changed-branch-coverage` (required) and the mutants `mutant-survived` and `mutant-nocoverage`, and `name` (one declaration) for the dead-code findings `exports` and `types`; the message of each finding prints the entry, see [Exceptions for rules nitpicker adds](#exceptions-for-rules-nitpicker-adds). `rule` must be a rule the preset configures (with `java` and `go`: the finding as printed, `<tool>/<rule>`; with `kotlin`: one of the one-way rules, see [Kotlin preset](#kotlin-preset)) or one of the file limits `file-lines-limit`, `line-length-limit` and `folder-files-limit` (and the size rules below; the TypeScript preset also takes `component-story-missing` and the reuse rules `shared-used-by-one-feature`, `duplicate-definition`, `sibling-copy-edit`, `near-duplicate`, `exported-name-collision`, `redefined-library-component`, `new-icon-asset`, `list-item-fetch`, `undefined-client-env`, `work-outlives-timeout`, `skipped-request-validation` and `payment-amount-from-request`, the Java and Kotlin presets the reuse rules `duplicate-definition`, `sibling-copy-edit`, `near-duplicate` and `exported-name-collision`, the TypeScript, JavaScript, Java and Rust presets `repeated-format`, `second-library`, (TypeScript and JavaScript only) `helper-copy`, (TypeScript and Java only) `library-copy` and (not Rust) `restated-list`, and a `domain-*` architecture rule, whose `paths` are the importing files); with every preset also the [dependency and repository checks](#dependency-and-repository-checks) (`committed-env-file`, `committed-private-key`, `committed-binary`, `large-file`, `committed-build-output`, `migration-order`, `migration-hardcoded-name`, `migration-changed`, `migration-not-null`, `test-asserts-a-mock`, `start-schema-push`) and the [change history](#change-history) rule `co-change` (with a `<module>/**` glob), and with the TypeScript and JavaScript presets `unused-dependency`, `unlisted-dependency`, `unresolved-import` and `nitpicker/no-dev-dependency-in-production`; `paths` a non-empty glob array, `reason` a non-empty text, and for `unused-dependency`, `unlisted-dependency` and `unresolved-import` an optional `packages` array that limits the exception to those package names (import specifiers for `unresolved-import`). A file matching a file-limit exception is not checked and not counted in its folder; a `folder-files-limit` path may also name the folder itself. Each exception is listed in the report and changes the policy hash. See [The strict preset](#the-strict-preset).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `react`                  | object                                                                               | TypeScript and JavaScript presets. The React rule scope; see [React](#react). `enabled` (`true` or `false`) forces it on or off; without it the scope is on when `react` is in the project's `package.json` `dependencies` or `devDependencies`. `styling` (`"class-names"`, `"css-in-js"`, `"inline-style"` or `"style-sheet"`; inferred from what the source files use when unset) is the one styling approach the project uses. Other keys are an error.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `i18n`                   | object                                                                               | TypeScript preset. The i18n rule scope for `react-intl`; see [Internationalized messages](#internationalized-messages). `enabled` (`true` or `false`) forces it on or off; without it the scope is on when `react-intl` or `@formatjs/intl` is in the head checkout's `package.json` `dependencies` or `devDependencies`. `functionNames` and `componentNames` (string arrays) name wrappers of `formatMessage` and `FormattedMessage` that are checked too. Other keys are an error.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `testConsole`            | object                                                                               | Every preset that runs `test-console-output` (today TypeScript, JavaScript, Java, Kotlin and Python; the [checks table](../spec/checks.md#custom-rules) says where); an error with the others until they run it. The allowlist of the `test-console` check (`test-runtime/test-console-output` on Java and Kotlin, see [java-preset.md](java-preset.md)); see [Console output from tests](#console-output-from-tests) and, for Python, [the Python preset](python-preset/new-console-output-from-tests.md). `allow` is an array of `{ "contains", "paths"?, "reason" }`: `contains` is a message fragment that keeps at least three characters once it is normalized (`404` alone, which becomes `<n>`, is refused), `paths` a non-empty list of test file globs that limits the entry (the same globs that can never match are an error as in `layout`), and `reason` is required. Other keys are an error.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `protocols`              | array                                                                                | Every preset that runs `protocol-contract` (the [checks table](../spec/checks.md#custom-rules) says which); an error with the others. Lifecycle contracts for [Design signals](#design-signals): `[{ "type", "open", "close", "steps"?, "reason"? }]`, `type` a class or interface name, `open` and `close` non-empty lists of member names, `steps` the members that must come after `open`. Other keys are an error.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `python`                 | object                                                                               | Python preset only: `environment`, `formatter`, `testRunner`, `typeChecker` and `sourceRoots` overrides for what nitpicker detects, and `exceptions` (the Python counterpart of `exceptions`); see [Python preset](#python-preset).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `java`                   | object                                                                               | Java and Kotlin presets only. `buildTool`: `"maven"` or `"gradle"`, the build tool of a project that has both a `pom.xml` and a Gradle build; without it Gradle is used, or Maven when `mvnw` exists and `gradlew` does not. It must have its build file (`pom.xml`, or `settings.gradle(.kts)` or `build.gradle(.kts)`). `analyzeGeneratedSources`: `true` runs the tools on generated sources too; by default source roots under the build directory (protobuf, OpenAPI and other generator output) and annotation processor output are left out of PMD, CPD, Checkstyle, the structure metrics and the format check, SpotBugs analyzes only the classes of hand-written sources (generated classes stay on its aux classpath), and Error Prone still compiles generated sources but runs no checks on them. Findings in generated files are dropped either way. `nitpicker init` writes it when both builds exist. `neverReturns`: methods that never return normally (they always throw), as `"<binary class name>.<method name>"` such as `"com.example.web.Responses.fail"`; a call statement to one ends the path, unqualified from a class that extends that class or qualified by its name, on top of the built-in Play 1.x list; it is needed for a helper a subclass inherits or may override. See [Never-returning calls](java-preset/null-branches-that-fall-through.md#never-returning-calls). See [Generated sources](java-preset/generated-sources.md) and [Maven builds](java-preset/maven-builds.md).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `kotlin`                 | object                                                                               | Kotlin preset only. `formatter`: `"ktlint"`, `"ktfmt"` or `"none"`, the format check to run; detected from the build files and `.editorconfig` when absent. `detektConfig`: path of the detekt config inside the project; detected when absent. See [Kotlin preset](#kotlin-preset).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `spring`                 | object                                                                               | Java and Kotlin presets, for Spring projects. `roles`: an object whose `controller`, `service` and `repository` keys each list fully qualified annotation or type names (`"com.example.UseCase"`); a class annotated with one, directly or through a composed annotation, or extending or implementing one, counts in that role for the [Spring architecture rules](java-preset/spring-architecture-rules.md), on top of Spring's own stereotypes. A mapping only adds roles.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `go`                     | object                                                                               | Go preset only. `formatters`: a list of `"gofmt"`, `"gofumpt"` and `"goimports"`, the format check to run; detected from `go.mod` tool directives and the golangci-lint config when absent. `buildTags`: build tags passed as `-tags` to `go vet` and `go test`, for example `["integration"]`. See [Go preset](#go-preset).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `analyzers`              | object[]                                                                             | Custom analyzers; see below.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `customRules`            | string[]                                                                             | TypeScript, JavaScript and Java presets. Rule files (YAML or JSON) or folders of them inside the project, run with the ones in `.nitpicker/rules/`; see [Custom rules](#custom-rules).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `rules`                  | object                                                                               | Settings of single rules, by rule id: `{ "<rule>": { "accept": [...] } }`. See [What a rule accepts](#what-a-rule-accepts).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `analyzerTimeoutMinutes` | object                                                                               | Every preset. Whole minutes each named analyzer may run, built-in or custom; see [Analyzer timeouts](#analyzer-timeouts).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `legacyInventory`        | string                                                                               | Path of the legacy inventory, inside the project. Default `nitpicker.legacy.json`. Every preset; see [Adopting nitpicker on existing code](#adopting-nitpicker-on-existing-code) [Java preset](#java-preset) and [Python preset](#python-preset).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `tools`                  | object                                                                               | Which config each tool uses: `{ "prettier": { "precedence": [...] } }`. See [Your project's tool configs](#your-projects-tool-configs). `jscpd` with every preset except `go` and `rust`, which run no duplicate-code scan yet; `prettier`, `stryker` (see [Mutation testing config](#mutation-testing-config-typescript-and-javascript-presets)), `knip`, `dependency-cruiser`, `eslint` and `typescript` with the TypeScript and JavaScript presets (`{ "eslint": { "engine": "oxlint", "precedence": ["nitpicker"] } }`; see [Lint engine](#lint-engine) and [ESLint configs](#eslint-configs-typescript-and-javascript-presets); `{ "typescript": { "engine": "native" } }`; see [Type check engine](#type-check-engine), `compiler`, see [TypeScript compiler](#typescript-compiler), and `precedence`, see [TypeScript compiler options](#typescript-compiler-options-typescript-and-javascript-presets)), `tests` with the TypeScript and JavaScript presets (`{ "tests": { "runner": "jest" } }`; see [Test runners](#test-runners); `precedence`, see [Test runner configs](#test-runner-configs-typescript-and-javascript-presets)), `pmd`, `checkstyle`, `spotbugs`, `errorprone`, `pit` and `tests` (retries only; see [Test retries in the python, java and kotlin presets](#test-retries-in-the-python-java-and-kotlin-presets)) with `java` and `kotlin`, `ktlint`, `ktfmt` and `detekt` with `kotlin`, and `ruff`, `black`, `pyright`, `mypy`, `mutmut`, `coverage` and `tests` (retries only) with `python`, and `gofumpt` and `goimports` with `go` (their options from the project's golangci-lint config; see [Go preset](#go-preset)); any other name is an error.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `history`                | object                                                                               | Every preset; opt-in analysis of the commit history, see [Change history](#change-history). `coChange`: `true` turns on the `change-history` analyzer, which reports modules that keep changing together (`false` or absent: off). Optional, with `coChange` set (`true`, or `false` to keep them while it is off; without `coChange` they are an error): `commits`, how many recent commits to read (whole number from 20 to 2000, default 300); `minSupport`, the commits two modules must share (whole number, at least 2, default 5); `minConfidence`, the share of the less-changed module's commits that must include the other (above 0, at most 1, default 0.6); `maxCommitFiles`, the most files a commit may touch and still count (whole number from 2 to 100, default 30).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `conventions`            | object                                                                               | Pins a style nitpicker otherwise takes from the project. When two conventions are equally valid, nitpicker counts which one most files use and checks with that: a comparison measures the merge base (so a branch cannot flip it), or the branch when the base has no files of that kind yet; `--all` measures the checkout. A tie, or no file, keeps the default (imports: `wildcard` below 75% `explicit`), as printed. Java and Kotlin presets (Java sources): `"java.formatter"`, `"google"` (google-java-format), `"palantir"` (palantir-java-format) or `"none"` (no Java format check), taken from the pin, else the build file, else a decisive vote of the Java files (at least 10 voting files and 90% of the votes), else `"none"`; `"java.indentation"`, `"2"` (google-java-format), `"4"` (google-java-format `--aosp`; palantir-java-format is always 4) or `"tab"`; `"java.lineLength"`, a whole number of columns from 10 to 999 (`"100"`, `"120"` and `"140"` are the measured ones; it drives `line-length-limit` for Java files; google-java-format wraps at 100 and palantir-java-format at 120, so a pin that disagrees with a pinned or build-declared formatter is a config error, and with a measured one it turns the formatter into `"none"`; with no formatter and no measurable width it is 120); `"java.wildcardImports"` `"explicit"`/`"wildcard"` (wildcard turns off Checkstyle `AvoidStarImport` and Error Prone `WildcardImport`); `"java.testStaticImports"` `"explicit"`/`"wildcard"` (the same for `import static ...*` in test sources only); `"java.assertionHelpers"` and `"kotlin.assertionHelpers"`, a list of method names (a helper is followed when it ends tests that have no other assertion in at least three test files and is defined as a method or function in a test or test-support source whose body calls an assertion or throws; PMD's `UnitTestShouldIncludeAssert` and the Kotlin `test-without-assertion` rule then accept it as an assertion; `[]` pins none). Kotlin and Python presets: the `kotlin.*` and `python.*` ids and values are under [Formatter and detekt configs](#formatter-and-detekt-configs-python-and-kotlin-presets); a project's own tool config sets them only when `tools.<tool>.precedence` lists `"project"`. TypeScript and JavaScript presets (Prettier options): `"prettier.quotes"` `"single"`/`"double"`, `"prettier.semicolons"` `"always"`/`"never"`, `"prettier.indentation"` `"2"`/`"4"`/`"tab"`, `"prettier.printWidth"` `"80"`/`"100"`/`"120"` or any number of columns, `"prettier.trailingCommas"` `"all"`/`"es5"`/`"none"`, `"prettier.arrowParens"` `"always"`/`"avoid"`, `"prettier.bracketSpacing"` `"spaced"`/`"tight"`, `"prettier.endOfLine"` `"lf"`/`"crlf"`, `"prettier.jsonIndentation"` `"2"`/`"4"`/`"tab"` and `"prettier.yamlIndentation"` `"2"`/`"4"` (measured from the JSON and YAML files themselves, only the ones the Prettier check covers: JSON at the project root and under the source and test roots, YAML under the source roots; fixtures and generated files do not count). TypeScript preset only (React): `"prettier.jsxQuotes"` `"double"`/`"single"` (Prettier `jsxSingleQuote`, measured from string attribute values in `.tsx`/`.jsx` files) and `"prettier.bracketSameLine"` `"newLine"`/`"sameLine"` (where the `>` of a multi-line opening tag is, compared with its last attribute); and, beyond Prettier, `"typescript.typeImports"` (TypeScript preset only) `"separate"` (`import type { A }`)/`"inline"` (`import { type A }`), which sets the `consistent-type-imports` fix style; `"typescript.blankLines"` (TypeScript and JavaScript presets) `"padded"`/`"compact"`: whether most files put a blank line at the boundaries `nitpicker/require-readable-spacing` checks (after the imports, between top-level declarations, around multi-line bindings, before control flow, after blocks); a file with at least three such boundaries votes `"padded"` when at least 90% of them have a blank line and `"compact"` otherwise, and `"padded"` is followed only with more than half of the votes; `"padded"` turns that rule on and `"compact"`, the default, turns it off; `"typescript.detachedWorkRunners"` (TypeScript and JavaScript presets), a list of function names that production code may call with `void` and not await: the project's own runner for fire-and-forget work, whose rejection handling `nitpicker/no-unhandled-void-promise` cannot see. It is never measured (`[]` unless pinned), a name matches the function or method by name alone (`["runDetached"]` covers `runDetached(...)` and `tasks.runDetached(...)`); `"typescript.transactions"` (TypeScript and JavaScript presets) `"used"`/`"unused"`: whether the project opens database transactions (measured: any non-test file calling `.transaction(`, `$transaction(`, `.transactional(`, `withTransaction(`, `startTransaction(` or `@Transactional()`), which turns on the multi-table form of `nitpicker/no-unatomic-writes` and `nitpicker/no-check-then-write`; `"typescript.softDeleteFilters"` (TypeScript and JavaScript presets), a list of `table__column` or `table__helper__name` entries: the soft-delete or visibility column or helper that at least 80% of at least five reads of a table apply (measured from non-test source, never needed unless pinned), which `nitpicker/no-unfiltered-soft-delete-read` enforces on a changed read of that table; `"typescript.routeAuth"` (TypeScript and JavaScript presets), a list with `nest__<decorator>[__<option>...]` (the auth decorator shape at least 90% of NestJS handlers declare), `nest__fallback` (guards exist, no majority, no global guard) or `route__<middleware>` (the Express or Fastify auth middleware at least 90% of routes use), which `nitpicker/no-route-without-auth` enforces. The last two are counted in handlers and reads of source files (the layout's source files, tests excluded), and a pin of either is written as plain identifiers with the parts joined by `__`: `asset__deletedAt`, `asset__helper__withDefaultVisibility`, `nest__Authenticated__permission`, `route__requireAuth`; and `"kotlin.detachedWorkRunners"` (Kotlin preset), the same for Kotlin: names of functions whose lambda, or of scopes whose launches, handle the failure of the coroutine they start, which `UnhandledRootCoroutine` then skips (never measured, `[]` unless pinned); and `"typescript.assertionHelpers"` a list of function names (for example `["assertOk", "verifyCalled"]`): a function the project defines in a test file or a `test-support`, `test-utils`, `testing` or `testkit` folder whose body calls `expect` or `assert` (or throws), and that is the last call of a test (`it`, `test` and their `.only`, `.skip`, `.each`, `.for` and similar forms, not hooks or `describe`) containing no `expect` in at least three test files, counts as an assertion for `vitest/expect-expect`, next to `expect`, `assert`, `expectTypeOf` and `assertType`. A pin is a list of plain identifiers (letters, digits, `_`) and replaces the measured list. `"typescript.fileNames"` `"kebab-case"`/`"camelCase"`/`"snake_case"`, the casing `nitpicker/file-name-casing` expects of source and test file names (the part before the first dot, so `foo.min.js` is judged as `foo`). Only files under the source and test roots count; fixtures and generated files neither count nor fail. PascalCase names always pass (components, classes) and cast no vote, as do names that fit every casing (`index`, `utils`, `404`, `fr-CA`), React hook files (a file named `useX` that exports a function or constant named exactly `useX`; `useCase.ts` exporting something else is judged like any other name), Next.js and Remix names (`not-found`, `[id]`, `posts_.$id`, `_app`, `+page`), `*.config.*` files and names with a hash segment (`chunk-3f9a1c2b`). When a folder has at least three other files that vote, their plurality decides for that folder (a tie keeps the project casing); a pin in `conventions` overrides this, so every file follows the pin. |
| `extends`                | string                                                                               | Path of the `.json` config the project builds on, relative to the file that names it and inside the repository, such as `"../nitpicker.shared.json"`. A chain is allowed, a cycle is an error. Each key the project sets replaces the shared value; objects such as `thresholds` merge by their own keys. See [Shared config with `extends`](#shared-config-with-extends).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `projects`               | (string or { "path", "preset"? })[]                                                  | In the config at the top of a monorepo: the project folders (an entry with a `*`, `?` or `{` is a glob for every folder it matches that holds a `package.json`, a Python project file, a `Cargo.toml`, a `go.mod`, a Gradle or Maven build file or a `nitpicker.config.json`), each with an optional `preset` for a folder that has no config of its own. `[]` keeps the repository one project. See [Monorepos](#monorepos).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |

Size thresholds beyond the file limits, all whole numbers that fail only when a change makes the
code worse than the base: `folderDepth` is the folders below `features/<feature>/<layer>/` in
TypeScript and JavaScript (default 1) and the packages below the root package in Java and Kotlin
(default 4); for TypeScript, JavaScript, Java and Kotlin (their `.java` files), `classMethods` (methods per class, default 20),
`classFields` (instance fields per class, default 10) and `inheritanceDepth` (superclasses, default 3). In TypeScript
and JavaScript a class declaration or class expression in the production sources counts: methods and accessors
(static ones too, overload signatures once, the constructor not), instance fields (class fields and constructor
parameter properties, static ones not) and the `extends` chain; a base class outside the project, such as a library
class or a mixin call, ends the chain and counts one level. Their rules
(`folder-depth-limit`, `class-methods-limit`, `class-fields-limit`, `inheritance-depth-limit`) take
`exceptions` like the file limits, and a threshold a preset does not enforce is a config error. Details:
[Java preset](java-preset/class-and-package-size-limits.md).

These are the analyzer names you can pass to `disable` and `--analyzer`.
The built-in set: `eslint-lint`, `eslint-errors`, `eslint-logging`, `eslint-module-effects`,
`entry-points`, `prettier-format`, `typescript-typecheck`, `dependency-architecture`,
`coding-standards`, `coupling`, `test-runtime`, `structure`, `duplicates`, `dead-code`, `coverage`,
`test-console`, `crap` and `mutation`. The Java and Kotlin presets have one analyzer each (`java`, `kotlin`), which `disable` also lets you run without PIT through the name `mutation`; the Python preset has
two, `python` and `mutation`, the Go preset two, `go` and `mutation`, and the Rust preset four, `rust`, `rust-tests`, `mutation` and `rust-dependencies`. Every preset also runs `repository-hygiene`, and `change-history` once `history.coChange` is on.

`eslint-errors`, `eslint-logging` and `eslint-module-effects` are small rule sets for production
source. When `eslint-lint` is part of the same run it carries their rules in its own lint pass, so a
project starts one lint pass instead of four; their findings keep their analyzer name, rule ids and
labels, `disable` and `--analyzer` work as before, and each still runs by itself when `eslint-lint`
is not in the run (`--analyzer eslint-errors`, `"disable": ["eslint-lint"]`, a quick run). If the
`eslint-lint` pass fails, the analyzers it carried fail with it. Inline `eslint-disable` comments
have no effect on their rules either way; use `exceptions`.

### What a rule accepts

Most rules have one answer. Where teams have good reasons to answer differently, a rule can take a setting under
`rules`, by its id. `accept` lists what is enough for it to stay silent, on top of what it always accepts:

```json
{
  "rules": {
    "failed-read-as-empty": { "accept": ["report"] }
  }
}
```

| Rule                   | Presets                | `accept`                                                                                                                                                                                                                      |
| ---------------------- | ---------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `failed-read-as-empty` | TypeScript, JavaScript | `"log"`: a log line about the failure, or a report to an error service, before the empty value. `"report"`: only a report to an error service, such as `Sentry.captureException(error)`; a plain log line is still a finding. |

A log line counts also where a condition decides whether it is written, such as `if (error.status !== 404)`. An empty
value without either is always a finding. A breadcrumb (`Sentry.addBreadcrumb`) or a line for the logs of the service
(`Sentry.logger.info`) counts as a log line, not as a report. A project whose shared config accepts more than it wants
goes back to the default with an empty list, `"accept": []`. When a change makes the setting stricter, the comparison
uses the stricter side for both, so places that were there before are not reported as new. A setting for a rule or a value that is not in this table is a config error.
To leave out single places, use [`exceptions`](#exceptions-for-rules-nitpicker-adds) instead.

A new setting is worth adding only where the strict answer is right for most findings and a project can still have a
good reason for a looser one. It goes into `shared/project-rules/families/rule-choices.mts`; the validator, the JSON Schema and
the engine's `--accept` argument take it from there.

### Editor support

[`spec/config.schema.json`](../spec/config.schema.json) is a JSON Schema (draft-07) for
`nitpicker.config.json`. It is generated from the definitions the validator reads, so the two cannot
drift, and it ships with the package. With a `$schema` line, VS Code, the JetBrains IDEs and any other
editor that reads JSON Schema offer the keys, the allowed values and a description of each, and
underline a misspelled key or a value the run would refuse:

```json
{
  "$schema": "./node_modules/nitpicker/spec/config.schema.json",
  "preset": "typescript"
}
```

A project without `node_modules` (a Java, Kotlin, Python, Go or Rust project that has no `package.json`) points
at the published file instead:

```json
{
  "$schema": "https://raw.githubusercontent.com/jhonDoe15/nitpicker/main/spec/config.schema.json",
  "preset": "java"
}
```

The URL names `main` because no release has the file yet: 0.1.0-rc.1 ships no schema and refuses
`$schema` as an unknown key, so the first release after 0.1.0-rc.1 is the oldest that accepts the line.
From that release on, put its tag in place of `main`
(`https://raw.githubusercontent.com/jhonDoe15/nitpicker/<tag>/spec/config.schema.json`) so the editor
checks against the keys of the version you run; `main` may offer a key that your version does not take
yet.

In an npm workspace, a `nitpicker.config.json` in a package folder points at the copy the root
installed, with one `../` per level up to the root: `"$schema": "../../node_modules/nitpicker/spec/config.schema.json"`
for `packages/web/nitpicker.config.json`. A package that installs nitpicker in its own
`node_modules` keeps `./node_modules/...`. Tools that resolve package exports instead of paths can
use `nitpicker/config.schema.json` or `nitpicker/spec/config.schema.json`, and
`nitpicker/spec/findings.schema.json` is the schema of the findings an analyzer writes.

The schema follows `preset`: it offers only the keys, thresholds, tools, conventions and exception
rules that the chosen preset takes, and flags the others. nitpicker reads and ignores the `$schema`
line: it is not an override and it leaves the policy hash alone.
Run time validation stays the authority. It also checks what a schema cannot express: analyzer names
in `disable`, whether a Python or Checkstyle rule exists, a `{` that is never closed in a glob, how
much of `testConsole.allow[].contains` is left once numbers become `<n>`, and the files of the
project itself.

### React

A TypeScript or JavaScript project with `react` in `dependencies` or `devDependencies` gets a React rule scope on
top of the strict preset: function components only, the rules of hooks and exhaustive dependencies,
no state derived from props or state in an effect, no data fetching or async work in an effect, no
array index (or random value) as a `key`, no mutated state, impure render or nested component, labelled
form fields, no `dangerouslySetInnerHTML`, cleanup for listeners and timers, one styling approach, the
`jsx-a11y` accessibility rules and Testing Library rules for
component tests (query by role, `userEvent` over `fireEvent`, no implementation details). Detection
reads the package.json of the head checkout once and uses the result for both sides, so a pull
request that adds React does not turn the whole project into new findings.
Set `"react": { "enabled": true }` to force the scope on (a monorepo whose manifest is elsewhere) or
`false` to turn it off. `react.styling` picks the approach: `class-names` flags inline `style`
objects of fixed values and CSS-in-JS imports, `css-in-js` flags stylesheet imports and inline
`style` objects of fixed values, `inline-style` flags stylesheet imports and CSS-in-JS imports,
`style-sheet` (React Native) flags everything but `StyleSheet.create` styles and `style` values
computed at runtime. Unset, it is the approach most source files of the head checkout already use
(stylesheet imports and `className`, CSS-in-JS imports, `StyleSheet.create`, inline `style`); only a
project with no styling yet falls back to `package.json` (`css-in-js` for styled-components,
Emotion or another CSS-in-JS library, `style-sheet` for `react-native` or `expo`, else
`class-names`). The React major, the styling approach, whether Testing Library cleans up by itself
(Vitest `globals: true`), the framework files that need a default export (Next.js routes and
metadata files, React Router and Remix route modules, Storybook stories, Expo Router screens) and
the Vite entry are detected from the head checkout too, and React files outside React Native get
the browser globals, with the confusing ones (`event`, `name`, `status`, ...) restricted to
`window.<name>`. A
rule that flags legitimate code is lifted for some paths with an entry in `exceptions` (for example
`react-hooks/exhaustive-deps`); an exception that names a React rule is skipped while the scope is
off, so adding or removing React in a PR does not break either side of the comparison. The rules and
their allowed forms, and the Vite entry point, CSS Module typing and framework file conventions,
are in [The strict preset](typescript-strict-preset/react.md).

### Exceptions for rules nitpicker adds

Every finding of a rule nitpicker adds ends with the entry that accepts it, in the top-level
`exceptions` of every preset. That covers the function size limits (`function-lines-limit`,
`function-statements-limit`, `function-control-nesting-limit`, `function-parameters-limit`, and
`function-complexity-limit` for Java, Kotlin, Python and Go), CRAP
(`crap-score-limit`, `crap-coverage-unknown`), changed-branch coverage (`changed-branch-coverage`),
surviving and uncovered mutants (`mutant-survived`, `mutant-nocoverage`) and `stability-direction`;
a `duplicate-clone` message keeps its sentence naming the files to add to `exclude`, and an
`exceptions` entry for `duplicate-clone` lifts it too. The TypeScript and JavaScript presets add the dead-code findings (`files`,
`exports`, `types`), `public-alternative-bypass`, the coding-standards findings (`public-contract-production-use`,
`runtime-boundary/*`, `callback-protocol/*`) and the dependency-cruiser rules (for example
`no-production-cycles`, `domain-does-not-import-adapters`); every ESLint message ends with its own
entry too, whose `rule` is the ESLint rule id. `no-production-runtime` prints its entry in every preset and
`type-only-production-dependency` in the TypeScript, JavaScript and Python presets (Python: for `python.exceptions`). A TypeScript compiler error (`TS2322`) has no
exception: fix the type error, and a config entry for one is rejected. The entry is the usual
`{ "rule", "paths", "reason" }` with the path of the finding filled in, plus `function` (the
structure, CRAP, coverage and mutation rules) or `name` (unused `exports` and `types`):

```json
{
  "exceptions": [
    {
      "rule": "changed-branch-coverage",
      "paths": ["src/main/payments/retry.ts"],
      "function": "backoff",
      "reason": "The overflow guard cannot be reached from a test."
    }
  ]
}
```

A message prints `"reason":"..."`. That placeholder is for a reviewer to replace,
and a config that keeps it (or `...`) is rejected, so an agent stops and asks a human before it adds
an exception.

- `rule` may also be the finding as it is printed, `<tool>/<rule>`. The tool must be the rule's own:
  `structure/function-lines-limit`, `crap/crap-score-limit`, `coverage/changed-branch-coverage`
  (TypeScript and JavaScript), `jacoco/changed-branch-coverage` (Java and Kotlin),
  `coverage-py/changed-branch-coverage` (Python), `mutation/`, `pit/` or `mutmut/mutant-survived`,
  `duplicates/duplicate-clone`, `coupling/stability-direction`, `dead-code/exports`. Any other prefix
  is a config error (`unknown tool prefix`).
- `paths` are globs relative to the project root: no absolute path and no `..`. A path a message
  prints has its glob characters (`{ } , [ ] * ?`) escaped, so a pasted entry matches exactly its
  own file. An entry whose paths match no file of the project is listed as a note in the console
  summary (not failing), so a stale or mistyped entry shows up.
- `function` is matched exactly against the name the finding prints, and no part of it counts on
  its own: `save` does not accept `Store.save`. The parameter list is ignored, a Java or Kotlin
  `Class::method` reads as `Class.method`, and overloads of one name are accepted together.
  - TypeScript and JavaScript: `Store.save`, `outer.inner`, a binding name for an arrow function or
    function expression (`const arrow = () => {}` is `arrow`), `obj.prop` for an object property,
    `default` for `export default function`, `Store.field` for a class field initializer and
    `Store.<static>` for a static block. A callback with no name is qualified by the function
    around it (`run.<anonymous>`), and the second and later ones of the same function are
    numbered (`run.<anonymous#2>`, `run.<anonymous#3>`, in source order), so an entry never accepts
    a different anonymous function of the file.
    A curried arrow function whose whole body is another function (`(a) => (b) => {...}`) is one
    function under the outer name (`wrap`), not `wrap` plus `wrap.<anonymous>`; when the outer
    function has a body of its own, the returned function is `wrap.<anonymous>` as before. The
    single function takes the statements and nesting of the innermost body and the largest
    parameter list of the chain (each link is called on its own). An existing `function` entry
    (or legacy-inventory entry) for `wrap.<anonymous>` of such a curried arrow no longer matches
    and is not listed as stale (only `paths` are checked), so the finding shows up again under
    the outer name: change the entry to `wrap`.
  - Java: `Calc.classify`, `Calc.<clinit>` for a `static { }` block, `Calc.<init>` for an
    instance initializer block and `Calc.field` for a field initializer (lambdas included).
  - Kotlin: `Boot.<init>` for an `init` block, `Boot.table` for a property initializer that holds a
    block, and a backtick name as the finding prints it, without the backticks (`Calc.adds up`). A
    test name that contains `(` reads as the start of a parameter list, so the message prints the
    name up to it; use a name without a parenthesis in a test that needs an entry.
  - Python: `Service.wide`.
- For the size, CRAP and mutation rules `function` is optional: without it the entry accepts the
  rule for the whole path, with it only for that function. `name` is optional for the unused
  `exports` and `types` and accepts that declaration only. For `changed-branch-coverage`
  `function` is required, and the entry accepts the uncovered branches inside that function only;
  every other branch of the file, and every other tool's finding, is still checked. Branch coverage
  stays enforced by default.
- In TypeScript and JavaScript the fallback of a `??` that can never run needs no test and no entry:
  its left side is a group that every match of a regex literal fills (`match[1] ?? ''`,
  `match.groups?.name ?? ''`), or the first part of a `split` by a fixed separator. The regex and the
  match must be written in the file and the array only read. An optional group, a group in an
  alternation, `match?.[1]` and `split('')` can miss, so their fallbacks still count.
  Branch coverage and the CRAP score count the same arms.
- A branch that is in no function or initializer cannot be named, and its finding points at
  `exclude`, which drops every finding of the file. That is code at the module level of a
  TypeScript, JavaScript or Python file, and a Kotlin property initializer that holds no block.
  Java has none: every branch is in a method, an initializer block or a field initializer.
- In Java and Kotlin one line can be reported by two tools (PMD and SpotBugs, or Error Prone) and
  the gate shows one of them. Each message names the entry for its own tool; once that entry lifts
  it, the other tool's finding for the line shows up with its own entry.
- `duplicate-clone` and `stability-direction` take no `function` or `name`. Their `paths` are the
  path of the finding: the file of a `duplicate-clone` finding in TypeScript, JavaScript and
  Python, the package name in Java and Kotlin (`"paths": ["stable"]`, not
  `src/main/java/stable`), and for `stability-direction` the folder in TypeScript and JavaScript
  and the package's `__init__.py` in Python. A `stability-direction` finding on a feature names
  the feature folder (the feature package in Java and Kotlin) instead (see
  [Stability direction](#stability-direction)).
- `function` or `name` on any other rule is a config error, and so is a blank one. Entries are
  listed in the report's config overrides and change the policy hash, so every accepted finding
  shows up in review. Removing or narrowing an exception in a change never turns the findings it
  lifted into new ones, and adding one in the same change accepts the new finding: the base is
  analysed with only the exception paths that the head also lists.
- Python uses the top-level `exceptions` list for the function rules above (with `function`), its
  file and size limits and the [repository checks](#dependency-and-repository-checks); its ruff,
  type-checker, import-linter (`contract-broken`), duplicate, coupling and one-way rules, each by
  the id the finding prints, take `python.exceptions`, and their messages name the list that takes
  them. Each list rejects the other's rules.

### Internationalized messages

A TypeScript project with `react-intl` or `@formatjs/intl` in `dependencies` or `devDependencies`
gets an i18n rule scope on top of the strict preset, from `eslint-plugin-formatjs`: every message
has a literal `defaultMessage` and a `description` that tells the translator where it appears, no
untranslated text in JSX, placeholders that match their values, valid ICU syntax, `#` in plurals and
messages that are whole sentences. Detection works like the React scope's: `package.json` of the
head checkout, `dependencies` and `devDependencies` (a peer dependency alone does not count), read
once for both sides. Set `"i18n": { "enabled": true }` to force the scope on (a monorepo whose
manifest is elsewhere) or `false` to turn it off, for instance while a project is not translated
yet. The JavaScript preset has no i18n scope, and `i18n` is a config error with it. A project that wraps `formatMessage` or `FormattedMessage` lists the wrappers in
`i18n.functionNames` and `i18n.componentNames` so their messages are checked too. A rule that flags
legitimate code (a brand name in JSX text) is lifted for some paths with an entry in `exceptions`
(`formatjs/no-literal-string-in-jsx`); an exception that names an i18n rule is skipped while the
scope is off, and one that names an i18n rule nitpicker does not run is an error. Story files
(`*.stories.*`, `*.story.*`) are not checked. The rules, the ones left off and why are in
[The strict preset](typescript-strict-preset/internationalized-messages.md).

### Dependency and repository checks

`repository-hygiene` runs for every preset. It reads the files git tracks and fails only what the
change adds; a file already on the base is left alone. Each message names the exception route: an
`exceptions` entry (`rule`, `paths`, `reason`) in `nitpicker.config.json`, for example
`{ "rule": "committed-env-file", "paths": ["e2e/.env.test"], "reason": "Fake values for the test stack" }`.

| Rule                               | Fails when the change adds                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| ---------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `committed-env-file`               | a `.env`, `.env.*`, `.env-*`, `*.env`, `env.<environment>` or `.envrc` file; templates (`.env.example`, `.env.sample`, `.env.template`, `.env.dist`) are fine                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `committed-private-key`            | any text file with a private-key block that holds key material (the `BEGIN` marker alone, as in code that strips the armour, is not reported), or a key file by name (`id_rsa`, `id_ed25519`, `*.p12`, `*.pfx`, `*.jks`, `*.keystore`, `*.ppk`) other than a trust store; not in test or fixture folders                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `committed-binary`                 | an archive or compiled file (`.jar`, `.class`, `.exe`, `.dll`, `.so`, `.zip`, `.tar`, `.tgz`, `.gz`, `.whl`, `.node`, ...) outside test and fixture folders                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `large-file`                       | a file whose committed content is over 1 MB                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `committed-build-output`           | a file in a build output folder: `dist`, `build`, `out`, `coverage` or `target` next to a `package.json`, `build.gradle(.kts)`, `pom.xml` or `pyproject.toml`, or `.next`, `.nuxt`, `storybook-static`, `.turbo` or `.parcel-cache` at any depth; one finding per folder                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `committed-minified-bundle`        | a tracked `.js`, `.mjs`, `.cjs` or `.ts` file of at least 20 KB that looks minified (an average line over 500 characters, or one line holding over 90% of the bytes) and is not in build output, `node_modules`, a vendored folder or a test folder                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `migration-order`                  | a migration whose version sorts before, or equals, the newest migration of its folder on the base branch: Flyway `V<version>__name`, Prisma `migrations/<timestamp>_name/`, and numbered files in a `migrations`, `migration` or `drizzle` folder (TypeORM, Kysely, Knex, Sequelize, MikroORM, Drizzle, golang-migrate, goose); an Alembic revision or a Django migration whose parent already has a child on the base branch, so the history has two heads                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `migration-hardcoded-name`         | a migration file (the layouts above, Liquibase changelogs and other files directly in a `migrations`, `migration`, `migrate` or `drizzle` folder) that qualifies a name with the `public` schema, names a database in `ALTER DATABASE` or a role in `OWNER TO`; one finding per file and form                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `migration-changed`                | a SQL migration the base branch already has that the change edits, or a rename or delete the runner notices                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `migration-not-null`               | a new SQL migration that fails on a PostgreSQL table with rows: a `NOT NULL` column with no default, or `SET NOT NULL` on a column it adds and never fills                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `foreign-key-index`                | a foreign key that a migration or an sqlc schema file adds with no index that starts with its columns (and that no later SQL migration of the same folder drops with its table, column or constraint; renames are followed), or a Prisma relation whose `fields` no `@@index`, `@@unique` or `@@id` of the model starts with; not reported when the project uses MySQL or MariaDB, which index foreign keys themselves                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `field-limit-mismatch`             | a bounded string column (`VARCHAR(n)`, `@Column(length = n)`, Prisma `@db.VarChar(n)`, TypeORM, Drizzle, SQLAlchemy, GORM `size:n`) whose field is bound from a request (in Java and Kotlin, a parameter of a Spring or JAX-RS POST, PUT or PATCH handler, or a `@RequestBody` or `@ModelAttribute` parameter, not in HTTP client interfaces; elsewhere a file of the same language that reads a request body) with no validation bound at or below `n` (a Django model field, DRF serializer field or form field counts its own `max_length`); a validation bound or pattern that admits more than the column holds; or an OpenAPI or JSON Schema bound (`maxLength`, `minLength`, `maximum`, `pattern`) that differs from the validation of the same field                                                                                                                                                  |
| `test-asserts-a-mock`              | a Java test whose every assertion reads what a Mockito mock returns. It reports only a test made of steps it understands: mocks, objects built with `new`, stubbings with fixed values, calls on those and on `@InjectMocks` fields, and assertions. Any other statement or call silences that test. A custom answer, a real-method call, a class that extends another or a mock passed to a helper silences the whole file. Java tests under `src/*test*` only; it needs the engine but no comparison                                                                                                                                                                                                                                                                                                                                                                                                        |
| `start-schema-push`                | a `start`, `prestart`, `serve` or `start:*` script in a `package.json` (not `start:dev`, `start:local`, `start:watch`, `start:debug` or `start:test`), or a script it runs through `npm`, `pnpm`, `yarn`, `bun` or `npm-run-all` (with its `pre` hook), that pushes the ORM schema: `prisma db push`, `prisma migrate dev`/`reset`, `drizzle-kit push`, `typeorm schema:sync`/`schema:drop`, `mikro-orm schema:update`/`create`/`fresh`/`drop` (options between the tool and the command count); apply migrations in the deploy step instead                                                                                                                                                                                                                                                                                                                                                                  |
| `musl-default-allocator`           | a Rust binary crate that runs work on several threads (`rayon`, `threadpool`, `tokio` with the `rt-multi-thread` or `full` feature, or `std::thread::spawn`, `scope` or `Builder` in its own or its path dependencies' sources) and is built for a `*-musl` target (a target such as `x86_64-unknown-linux-musl` in a workflow, Dockerfile, Makefile, justfile, shell script or `package.json` that runs `cargo build`, `cargo zigbuild` or `cross build`, in `.cargo/config.toml`, or a Dockerfile `FROM rust:*-alpine` that runs `cargo build`), with no `#[global_allocator]` in its sources or path dependencies (one under `#[cfg(not(target_env = "musl"))]` does not count). A build line that names crates (`-p`, `--package`, `--bin`, `--manifest-path`) covers only those. musl's allocator takes one lock for every allocation; declare a scalable allocator such as mimalloc for the musl target |
| `lint-check-suppressed-everywhere` | a Checkstyle `<suppress>` that matches every file (`files` of `.`, `.*` or `.+`, no `lines` or `columns`) for a module the project's Checkstyle configuration enables, or a PMD ruleset that includes a rule and excludes every file (`<exclude-pattern>.*</exclude-pattern>`) or sets its `violationSuppressRegex` to `.*`; Java projects                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `pmd-xpath-rule-mistake`           | a project-owned PMD XPath rule that names an element the PMD 7 Java tree has no node type for (it selects nothing), scans from the document root inside a predicate (a `//X` path or `ancestor::CompilationUnit//` in `[...]`; a cheap `/CompilationUnit/X` child path is not reported), or applies a single-item function (`string`, `lower-case`, `starts-with`, `contains`, `matches`, `normalize-space`) or `eq`/`ne` to an unguarded `FormalParameters/FormalParameter`, `ArgumentList/*`, `ClassBody/*` or `Block/*` path (not guarded by `[1]`, `count(...) = 1` or `exactly-one(`); Java projects                                                                                                                                                                                                                                                                                                     |
| `only-end-to-end-covered`          | nothing: it lists lines that only end-to-end tests run, and never fails                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `new-member-hits-default`          | nothing: it lists each `switch`, `if` chain, run of early returns or nested conditional that sends a member the change adds to an enum, a union or a sealed type where nobody wrote for it, and never fails; Java and TypeScript, with a comparison only                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |

An env file that holds only public build-time values (every key starts with `VITE_`, `NEXT_PUBLIC_`,
`NUXT_PUBLIC_`, `EXPO_PUBLIC_`, `PUBLIC_`, `REACT_APP_`, `VUE_APP_` or `GATSBY_`) is fine. Tooling that
projects commit on purpose is never a binary or large file: the Gradle and Maven wrapper jars,
`.yarn/releases`, `.yarn/plugins`, `.yarn/cache` (zero-install), `.pnp.cjs`, `.pnp.loader.mjs` and a
tarball a `package.json` installs with a `file:` spec. Lock files (`package-lock.json`,
`npm-shrinkwrap.json`, `yarn.lock`, `pnpm-lock.yaml`, `bun.lock(b)`, `gradle.lockfile`, `uv.lock`,
`poetry.lock`, `Cargo.lock`, `go.sum` and the like) are never large files, and a file stored with Git
LFS is sized by its pointer.

`migration-changed` and `migration-not-null` run on the engine and also need the
comparison; without an engine binary they report nothing. What `migration-changed` counts depends on the runner:

- Flyway: any edit of a SQL migration but line endings and empty lines, and a rename or delete. A Java or Kotlin
  migration may be edited, because Flyway keeps no checksum for it. `validateOnMigrate=false` and
  `cleanOnValidationError=true` turn the rule off for the module that sets them, and an
  `ignoreMigrationPatterns` entry for `missing` allows deletes. Comment lines and `dev`, `test` and `local`
  profile files are not read as settings.
- Prisma: any edit but line endings, a rename and a delete.
- sqlx: any edit but line endings, a delete, and a rename that changes the version.
- Other folders of numbered SQL files: a change to the statements, and a rename that changes the version.
- Migrations written in TypeScript, JavaScript or Go are not compared.

Removing a whole migration folder and moving a migration under its name are allowed. `migration-not-null`
only reports a table that a migration on the base branch created. `migration-order` compares the head with the base checkout, so it only runs in a comparison and
only reports migrations the change adds. A migration counts as added when its file name (Prisma: its
folder name; Alembic: its revision id) is not in the same folder on the base. The fix is a new version:
create the migration again with the tool, or rename it with the current timestamp; for Alembic and
Django, point it at the latest migration or add a merge migration. Liquibase is not checked, because
the master changelog sets the order, not the file names. `migration-hardcoded-name` reads the
migration files with their comments blanked, and leaves generated output alone: the `public` schema
in a folder with a drizzle-kit `meta/_journal.json` (drizzle-kit writes it into every foreign key)
or an Atlas `atlas.sum`, and the schema and owners in a pg_dump baseline. Like every
`repository-hygiene` rule it fails only what the change adds, so migrations already on the base are
left alone. A project that pins its schema, database or roles on purpose adds an exception for its
migrations folder, as the message shows.

`new-member-hits-default` lists code that a change forgot. When a pull request adds `REFUNDED` to an enum, a
`switch` that named every earlier member and has a `default` compiles without a word and treats the new
member like an unknown one. The rule reads both sides of the comparison and names each such `switch` whose
default is still the same. It stays silent when the default throws, logs or checks exhaustiveness, and when it
cannot tell what the switched value is declared as. Add a case
for the new member, also when the default is right for it, and let the default throw.

`only-end-to-end-covered` lists code that has no cheaper test. It reads the coverage reports your
test layers already write and runs no test itself: set `NITPICKER_TEST_LAYERS` to a folder with
`unit/`, `integration/` and `end-to-end/` subfolders (`unit/` or `integration/` is enough next to
`end-to-end/`), each holding Istanbul `*.json`, LCOV `*.info` or JaCoCo `*.xml` reports of the same
commit. A line is listed when an end-to-end report ran it, a unit or integration report measured
it and none of them ran it. Have the lower layers report files they never load (Vitest
`coverage.include`, c8 `--all`, a JaCoCo report over all classes), or those files are not judged.
A relative folder starts at the project root, so in a monorepo each package has its own.
Other files in the folders, such as `clover.xml` or `coverage-summary.json`, are ignored.
Give every layer that has tests: a missing `integration/` folder makes lines that only integration
tests run look end-to-end only. Test files are left out, as is a report path that does not match
exactly one tracked file. In a comparison only files the change touched are listed. A line listed
here is a candidate, not a proof that a cheaper test can check the same thing.

```bash
NITPICKER_TEST_LAYERS=coverage-layers npx nitpicker
```

`foreign-key-index` reads the migration files (Flyway, Prisma, Liquibase XML, YAML and SQL
changelogs, Alembic, and the SQL in TypeORM, MikroORM, Kysely, Knex and goose migrations, skipping their down part
and `.down.sql` files), and the schema files an sqlc config (`sqlc.yaml`, `sqlc.yml` or `sqlc.json`,
`schema` of each `sql` or `packages` entry: a file, a folder's own `.sql` files or a glob) names, unless its `engine` is `mysql`:
`CREATE TABLE` with `REFERENCES` or `FOREIGN KEY`, `ALTER TABLE ... ADD`, Liquibase
`addForeignKeyConstraint` and column `constraints`, Alembic `create_table`, `add_column` and
`create_foreign_key` (also through `batch_alter_table`). A foreign key counts as indexed when an
index, primary key or unique constraint of the same table, in any migration, starts with its
columns; a composite index that has the column second does not count. The Knex and TypeORM
schema builders (`table.foreign(...)`, `new TableForeignKey(...)`) and table renames are not read,
and Django migrations are left alone because Django indexes its foreign keys. The Prisma schema
(one file or a `prisma/schema/` folder) is checked only when no `migrations` folder sits next to
it or above it (then the migrations are read), and a `mysql` provider only with
`relationMode = "prisma"`. A migration is skipped when the nearest folder above it whose
manifests name a database driver names only MySQL or MariaDB drivers (`mysql2`,
`mysql-connector-j`, `pymysql`, `gorm.io/driver/mysql`, a `jdbc:mysql:` URL and the like), so each
service of a monorepo goes by its own driver; a migration written for MySQL (backquoted names or
`ENGINE=`) and a Liquibase change limited by `dbms` to other databases are skipped too. The fix is a migration that creates the index; a table known to stay small
takes an exception for its migration.

`field-limit-mismatch` reads the bounded string columns (`VARCHAR(n)` and `CHAR(n)` in SQL schema files, Flyway
and Liquibase XML migrations, in file order per folder so a later `ALTER` wins; Alembic `String(n)`; JPA
`@Column(length = n)`; Prisma `@db.VarChar(n)`; TypeORM, MikroORM and Sequelize `length`; Drizzle `varchar`
and `char`; SQLAlchemy, Django and SQLModel; GORM `size:n`), the validation of the same field (Bean Validation
`@Size`, `@Length`, `@Pattern`, `@Digits` and `@Max`, a Spring `Validator` that compares a length with a number,
class-validator, zod, valibot, yup and Joi, pydantic `Field`, `constr` and `StringConstraints`, Go `validate`
and `binding` tags) and the OpenAPI or JSON Schema properties. A pattern counts as a length bound when every
top-level alternative is anchored at both ends and it has no backreference; Bean Validation `@Pattern` matches
the whole value and needs no anchors. Fields are matched by the entity, table or schema name (without `Dto`,
`Request`, `Fields`, `Create`, `Update` and the like, singular) and the field name, and a field with no match
is never reported. The column is reported as unbounded only when an entity or DTO of that name appears in a
file that handles a write request (`@PostMapping`, `@RequestBody`, `@Body()`, `router.post`, `request.json`,
`c.ShouldBindJSON`, ...) outside the test folders, which approximates "written from request input", and a
bound that names a constant is not resolved, so such a field is left alone. A column wider than its validation
is never reported. A generated DTO (the project builds with openapi-generator, oapi-codegen,
datamodel-code-generator, openapi-typescript and the like) uses the spec as its validation. Only a field whose
limits changed is new in a comparison, because the identity holds the column width and the bounds. The fix is
the missing bound (`@Size(max = 30)`, `.max(30)`, `Field(max_length=30)`, `validate:"max=30"`) or one limit
changed to match the others; a field limited by a gateway or a custom validator takes an exception.

A build output folder is fine when what runs from the checkout points into it: a GitHub Action's
`action.yml` (`runs.main`, `pre`, `post`), or the `main`, `module`, `types`, `bin`, `exports` or
`browser` of a `package.json` that is not `private` and has no `prepare` script, so a consumer that
installs it from git gets no build step. Such a library's committed `dist` is therefore never flagged.
A `build`, `out`, `target` or `coverage` folder is also fine when it holds only source, script, config,
doc or icon files (no compiled classes, archives, HTML, source maps, `.d.ts`, minified or hashed
bundles), or when its manifest names a file in it (`"build": "node build/build.js"`). The finding is
reported once per folder on the nearest manifest, so moving the folder with its project keeps it
unchanged; an `exceptions` path of `svc/build`, `svc/build/` or `svc/build/**` lifts it. Files in a
flagged folder are not also reported as binaries or large files.

For the TypeScript and JavaScript presets the `dead-code` analyzer also fails a new `unused-dependency`
(listed in `package.json`, imported or run by nothing), `unlisted-dependency` (imported, not listed) and
`unresolved-import`, and `eslint-lint` fails `nitpicker/no-dev-dependency-in-production` (production
code importing a package that is only in `devDependencies`: move it to `dependencies`). That rule
reads the nearest `package.json` that lists dependencies, skips an app a bundler builds (a Vite,
webpack, Next.js, Rsbuild, Rspack, Astro, Nuxt, SvelteKit, Remix, Vue CLI, Parcel or Angular
config, or a `build` script that runs one, and no `main`, `module`, `exports` or `bin`) and test
support next to the code (`setupTests.*`, `test-utils`, `testing/`, `test-support/`, `__mocks__/`, `*.stories.*`,
`.storybook/`), and reports a `package.json` that is not a JSON object. `nitpicker`,
`vitest`, `@vitest/coverage-v8`, `typescript`, `@types/node`, `jsdom` and `happy-dom` are never
reported as unused, because nitpicker or Vitest loads them by name. A package that the project's own
code loads by a name it works out (`import(name)`, `require.resolve`, `import.meta.resolve`, a path
into `node_modules`) counts as used when the name can be followed to its text: through constants,
name tables, parameters and functions of other files. A tool that loads a package by
name (a plugin in a config file) needs an `unused-dependency` exception for `package.json` that
names the package:
`{ "rule": "unused-dependency", "paths": ["package.json"], "packages": ["prettier-plugin-x"], "reason": "Loaded by .prettierrc" }`.

The Python preset fails a new `unused-dependency`, `unlisted-dependency` and `unresolved-import` the
same way, reading the dependencies from `pyproject.toml`, `Pipfile`, `requirements*.txt` or
`setup.cfg` and the modules from the project and its environment (see
[python-preset.md](python-preset.md)). The Java and Kotlin presets have none of these rules: an import
that does not resolve there fails the compile.

### Change history

`history.coChange` turns on `change-history`, an analyzer that reads the last `commits` commits of the
history (300 by default) and reports modules that keep changing together. It is off until a project
opts in, runs for every preset and never fails: its `co-change` findings are `descriptive`, so they
appear in the reports and never in the failing list. `"coChange": false` switches it off and keeps
any thresholds next to it, so turning it back on is a one-word change.

```json
{ "history": { "coChange": true } }
```

A module is the folder of a production file: the folder that directly holds it or, under a
`layout.featureRoots` folder, the feature folder, whatever the depth below it. `co-change` reads
`featureRoots` in every preset; when it is not set, the default is `**/features` in every preset,
which also matches the TypeScript preset's `<sourceRoot>/main/features`. A module is never paired with
its own parent or child folder (`src/pay` and `src/pay/handlers`).

These files are never modules:

- tests: `test/`, `tests/`, `__tests__/`, `e2e/`, `testdata/`, `__fixtures__/`, `__mocks__/`,
  `androidTest/`, `integrationTest/` and `testFixtures/` at any depth, a test source set such as
  `src/test/`, `src/jvmTest/` or `src/integrationTest/`, a root `fixtures/` or `testing/`,
  `*.test.*`, `*.spec.*`, `test_*.py`, `*_test.py`, `tests.py`, `conftest.py`, `*Test.java`,
  `*IT.java`, `*Tests.kt`, `*Spec.kt`, `*_test.go` and the like, plus `layout.testRoots`. Under a Gradle or
  Maven `src/main/`, only the file name marks a test, so a package named `test` stays production
  code, and a `src/testing/` or `src/fixtures/` package is production code too;
- build and tool files: `*.gradle`, `*.gradle.kts` (`build.gradle.kts`, `settings.gradle.kts`),
  `*.config.{js,mjs,cjs,ts,mts,cts}` (`vite.config.ts`, `jest.config.js`), `.*rc.js` and `setup.py`;
- generated code: a generator header or `@Generated` annotation, `build/`, `out/`, `dist/`,
  `target/`, `generated/`, `__generated__/`, `node_modules/` and `vendor/` at any depth,
  `*.generated.*`, `*.pb.*`, `*_pb2.py`, and the files the TypeScript preset marks as generated;
- declaration files (`*.d.ts`, `*.d.mts`, `*.d.cts`), documents, lockfiles, files directly in the
  project root and files under `exclude`.

Only files with a TypeScript, JavaScript, Python, Java, Kotlin or Go extension count, and a file
counts under the path it has at the end of the history read: a renamed or moved file keeps its
earlier history.

Two modules are reported when both thresholds hold over the commits that count:

| Setting          | Default | Meaning                                                                                                    |
| ---------------- | ------- | ---------------------------------------------------------------------------------------------------------- |
| `minSupport`     | 5       | Commits that edited code in both modules                                                                   |
| `minConfidence`  | 0.6     | Support divided by the commits that changed the less-changed of the two modules                            |
| `maxCommitFiles` | 30      | A commit touching more files than this (formatting runs, mass renames, code drops) is skipped; at most 100 |

A commit counts for a module when it edits a production file of that module; adding a file, renaming
it unchanged or editing only tests and documents is no evidence, and a pair needs edits in both
modules in the same commit. Merge commits are skipped too. The numbers are plain counts, not a
score: nothing infers how deep a module is from line or export counts.

A finding names both modules, the support, the confidence, how many commits were sampled and up to
three example commits. Its path is the first of the two modules in alphabetical order and its
identity is the pair, so counts and commit ids never make an old finding new. Co-change is
correlation, not proof of a design flaw: feature work, migrations, API evolution and coordinated
releases change modules together on purpose. Read a finding as a question:

- Do they share knowledge such as a format, a constant or a schema? Give it one owner.
- Does one module use the internals of the other? Put what it needs behind one smaller interface
  that the other owns. The finding says which way the imports go, see below.
- Do they only ever change as one unit? Merge them into one module.

A pair that is fine as it is takes an `exceptions` entry for `co-change` with a `<module>/**` glob
for either module, for example
`{ "rule": "co-change", "paths": ["src/billing/**"], "reason": "Invoices and billing ship as one release" }`.
Write the glob, not the bare folder: an entry has to match a file of the project, and the stale
exception check reports a bare `src/billing` as matching no file.

#### The same history on both sides

A comparison reads one history for base and head: the last `commits` commits that end at the merge
base. Both runs read that window and resolve modules against the files of the merge base, so
commits the change adds, a dirty working tree and a later commit that pushes an old one out of the
window never move a pair between base and head: a pair that exists is `unchanged`, and only a
change to the policy (`exclude`, `exceptions`, `layout`, `history`) or to a generator header can
create or resolve a finding. A run without a base (`--all`) reads the window that ends at the
checked-out commit. The base result is cached on the merge base and on whether the clone is shallow,
so a shallow run never hands its empty result to a full-history run.

Since a change never shows the pair itself, the summary adds a notice when a change touches a
module and leaves alone a module that changes with it in at least `minConfidence` of the changed
module's commits ("Files you changed in `src/billing` usually change together with `src/invoicing`
(8 of 12 commits, 67%), which this change leaves alone"), with at most three partners for each of
at most three modules. The notice is about the module you changed, so a busy module that only
sometimes changes with a small one is not told about it, and a change that deletes or renames a
partner's files counts as touching it.

Shallow history gives no evidence, which is not a failure. When the repository is a shallow clone, has
fewer than 20 commits (an empty repository has none), is not a git repository, or `git` is not on the
PATH, `change-history` reports nothing and the summary (`--all` runs print it on stderr) carries a
notice with the reason, quoting git's own error when the history cannot be read. In GitHub Actions,
check out with `fetch-depth: 0` to enable it.

The finding also says how the two modules depend on each other, from the imports the language
analyzers already read: `src/billing imports src/invoicing in 3 files`, both directions when they
import each other, or that neither imports the other, in which case what they share (a format, a
constant, a schema) is not visible as a dependency and the first question above is the likely one.
The imports are those between production files: the TypeScript and JavaScript `coupling` analyzer
(the dependency-cruiser graph, with path aliases resolved, and a package-name import of a workspace
package followed to that package's source file, also when its entry is a build output such as
`dist/index.js` with the source under `src/`), the Python facts step (its import scan) and
the Java and Kotlin analyzers (the source references of every module of the Gradle or Maven build).
A file under a `featureRoots` folder counts for its feature, as for the pair itself. The analyzers
collect them only when `history.coChange` is on. When none ran or published imports (the `go` preset,
an analyzer that failed or was turned off with `disable`), the finding says the dependency is
unknown rather than claiming there is none. It says the same when one module imports a workspace
package that holds the other by name and that import does not lead to a source file (an entry nitpicker
cannot map back to source). The direction is evidence for the reading, not a
verdict: an import can be the right shape and still change in step.

Limits: an import that the language analyzer cannot resolve (a dynamic import, reflection,
dependency injection by name) is not seen, so "neither imports the other" means no import nitpicker
found. A module is a folder, so two folders of one component show up as a pair and a flat project has few
modules. The analysis sees only the history it is given, so a squash-merge workflow yields few, large
commits. The head side reads the merge base at the project's head path, so a project whose folder
moved in the change has no head evidence until the move is merged.

### Stability direction

`stability-direction` (the `coupling` check, every preset) fails a new dependency of a package on a
less stable one. Instability is `fanOut / (fanIn + fanOut)`, counting the distinct files on the
other side of the package boundary. In TypeScript and JavaScript the unit outside the features is a
folder, not every directory: a shared root (`<sourceRoot>/main/shared`, or each `layout.sharedRoots`
folder) is one unit, and so is each folder directly under `<sourceRoot>/main` (or under the source
root when there is no `main`), with every folder below it. The composition root
(`composition-root.ts` or a `composition-root/` folder) and the entry files directly in `main` or in
the source root (`main.ts`, `server.ts`) are wiring: their edges count toward the other side's
fan-in but are never reported.

With feature folders (`layout.featureRoots`: `**/features` by default, `<sourceRoot>/main/features`
in the TypeScript and JavaScript presets), a feature is one unit:

- An edge between a feature's public face and its own internals does not count, in either
  direction: a face that builds or re-exports its `adapters` and `domain`, and adapters that
  implement interfaces the face declares. The face is `index.ts` in TypeScript and JavaScript, the
  `__init__.py` and the public modules directly in the folder in Python, and the classes directly in
  the feature package in Java and Kotlin. Its internal layering stays covered by the domain and
  adapter rules.
- An edge between two internal parts of one feature (`domain` to `adapters`) is checked between
  those parts: packages in Java, Kotlin and Python, and the folders directly under the feature
  folder in TypeScript and JavaScript.
- An edge between two features, or between a feature and code outside the features, is measured
  between whole units: a feature's fan-in and fan-out count its files' dependencies across the
  feature boundary, without the ones inside it. New dependents of one feature move only that
  feature's numbers, and a new feature that reuses others through their face is the least stable
  unit. The message names both units and their instabilities:
  `Keep feature dependencies pointing at more stable units: feature src/app/features/loans (instability 0.5) depends on feature src/app/features/fines (instability 0.6667). Depend on the other side's public face, or move the code that joins them into the composition root.`
  Its identity is `package-edge:<source>-><target>`, with the feature folder for a feature (the
  package name in Java and Kotlin) and the package or folder for the other end.

A finding sits on a path of the depending side: the feature folder for a feature, the package's
`__init__.py` in Python, the folder relative to the project in TypeScript and JavaScript, and the
package name in Java and Kotlin. That path is what its `exceptions` entry names. An existing
per-file or per-package `stability-direction` exception for code inside a feature folder stops
matching once the rule measures the feature as one unit: rename it to the feature folder (or the
feature package in Java and Kotlin), or drop it if the feature no longer inverts.

Without feature folders the rule is per package. Instability moves when other code changes, so a
new finding can sit on files the change did not edit. Its message then names the changed files
around it, with their feature or package (at most three of each):
`The change edited none of its files: it moved the numbers through feature src/app/features/fines (src/app/features/fines/adapters/store.py).`
When no changed file is next to it any more (the change removed dependents, or added files that
reach it only through others), the message says the numbers moved through dependencies the change
removed or files it added elsewhere. Neither form adds a second fix. The units around a finding are
kept while the comparison runs (at most ten, the heaviest first, three sample files of each) and are
not written to the report or the cache.

### Console output from tests

The `test-console` check fails a change when the project's tests print `console.error` or
`console.warn` output that the base run did not print. The usual cause is work that outlives a test:
a React "state update on an unmounted component" warning from a timer that survives unmount, a
"unique key" warning from a list that changed, an error logged by a handler that now fails. The
check reads the `coverage` run, so it starts no tests of its own; it costs a reporter or a console
wrapper in that run (one file append per `console.error` or `console.warn` call) and a file read per
side.

The check runs on every test runner nitpicker supports (Vitest, Jest, `node:test` and Mocha, both
presets), with the same rules for each. What it sees is what the test prints through `console.error`,
`console.warn`, `console.trace` and a failed `console.assert`; `silent: true` (Vitest and Jest) does
not hide anything from the check, because it silences the terminal, not the output. A call that the
project itself silences is not seen, because it never prints: Vitest's `onConsoleLog` returning
`false`, a `console.error` replaced by a stub or a Jest spy that does not call through. The check
never changes what a test sees: a test that spawns a process gets that process's own output, and a
test that mocks `fs` does not see the check's writes. How the output is attributed depends on the
runner:

| Runner      | Attributed to      | How it is read                                                          |
| ----------- | ------------------ | ----------------------------------------------------------------------- |
| Vitest      | test file and test | A reporter added to the coverage run.                                   |
| `node:test` | test file and test | The coverage preload wraps the console in each test file process.       |
| Mocha       | test file and test | A `--require` module follows the runner's events, `--parallel` too.     |
| Jest        | test file only     | A reporter reading each file's console buffer (Jest has none per test). |

Output printed while a test file loads, or in a `before`/`after` hook (`beforeAll`/`afterAll`),
belongs to that file, with no test name or with the name of the hook's suite. Output from a hook that
runs around each test (`beforeEach`/`afterEach`) belongs to that test. A message is the same whichever
way it is attributed, because findings are keyed by test file and message, so a Jest finding just does
not name a test.

For Jest the run uses Jest's `default` reporter and nitpicker's console reporter in place of the
`reporters` of the project config, and runs with `silent` and `verbose` off, because Jest buffers
console calls only then; a `silent` project then shows its console output in the run's log. No run
starts the project's own reporters (the slow-test rerun uses `default` alone), as the Vitest, Mocha
and `node:test` runs use only nitpicker's: a reporter's side effects, such as a JUnit file or an
upload, are not wanted from the base and head runs of a check. Jest passes only the first message
argument of `console.assert` on, so an `--import` preload in `NODE_OPTIONS` of the Jest run formats a
failed assertion's string message with the other arguments as Node does:
`console.assert(false, 'bad %s', 'input')` gives `Assertion failed: bad input` on every runner. With
`node:test`, tests of one file that run concurrently can swap the test name. With
`--experimental-test-isolation=none` (every file in the runner's own process) a call belongs to the
file whose test or top-level code started the work (a hook's call to the file that declares the hook),
read from the async resource node:test runs each of them in, and names no test, as with Jest. Work a
file started keeps that file, also when it prints while a later file runs or after the file's tests,
as long as the runner process lives, as with Mocha; Vitest without isolation gives such a timer to
the file running when it fires. Mocha runs every
spec file in one process (one per worker with `--parallel`); a root hook from a `--require` file
belongs to no test file and is not seen, but what the work it started prints while a test runs (a
server it started handling the test's request) belongs to that test, as Vitest without isolation
gives a shared server's output to the running test. A `before` or `after` at the top level of a spec
file is a root hook too, which runs once for the whole run: what it prints belongs to its file, and
what the work it started prints later belongs to whichever test is running then, in any file, so a
timer such a hook leaves running is reported against the test it fires in. With `--parallel` each
file runs alone with its own root hooks, so their work stays with their file. Other work a spec file
started, such as a test's timer or a server from a `describe`'s `before`, keeps that file, also when
it prints while a later file runs or after the run, as long as the process lives: within its file it
names the test running then, outside it the test or suite that started it. A client or pool that a
test creates on first use and later files share keeps that test's file, so start shared work in a
top-level `before` or a fixture instead. A `mochaGlobalSetup`
fixture belongs to no file, like a root hook from a `--require` file, so what a server it started
prints belongs to the test running then; with `--parallel` the fixture runs in the main process,
outside the workers, and is not seen.

It does not see:

- `console.log`, `console.info` and `console.debug`, which go to standard output;
- `process.stderr.write`, `process.emitWarning`, and the output of child processes and worker threads
  a test starts, on every runner (a `worker_threads` Worker prints through its own console, whose
  output the parent receives as a stream);
- output printed after a test file has finished (after its last `after`/`afterAll` hook), such as a
  dangling timer that fires later (Mocha and `node:test` with isolation off, which run several files in
  one process, are the exception above);
  with Jest such a call prints "Cannot log after tests are done", which fails a run in band only when
  it would fail without nitpicker too, and only when Jest's report shows no other failure (a failed
  test or suite, or an obsolete or unwritten snapshot);
- the output of a failing run: `coverage` fails first and `test-console` is skipped, as `crap` is.

Each console call becomes one message. A call is a block that starts at an unindented line, so a
call gives the same message alone or batched with others in one flush. The message is every line of
the block joined by single spaces, except lines with no letter or digit (blank lines, lines that are
only brackets), stack frames and React component stacks (indented lines that start with `at` or
`in`). An object dump or an error with a `[cause]` is compared whole. The text is normalized before
it is compared: a path is replaced by its last segment, the project, temporary and home directories
by `<root>`, `<tmp>` and `<home>`, every number with its unit (`0.766s`, `12 ms`, `3 MB`, `45%`) by
`<n>`, ISO timestamps by `<time>`, `0x` addresses by `<hex>`, UUIDs by `<uuid>`, mixed
letter-and-digit tokens of six or more characters (a random id) by `<id>`, random temporary names (`tmp` and
six or more letters, digits or underscores, as Python makes them, or the six random characters after the last
`-`, `_` or `.` of a name under the temporary directory, as `mkdtemp` makes them) by `<id>`, and runs of spaces by one
space. It is cut at 300 characters.

Three limits follow, and the check accepts them on purpose:

- Numbers become `<n>`, so a status code that changes from 404 to 500 is the same message.
- Paths collapse to their last segment, so the same file name in another directory is the same
  message.
- A random value is tolerated: a message of three or more words matches a message of the base for
  the same test file when exactly one word differs and both versions of that word look like an
  opaque random value. Both must be lowercase letters and digits of five or more characters, and at
  least one must have a run of four consonants, almost no vowels, or letters mixed with digits. A
  capitalized, camelCase or UPPERCASE word, a name in backticks and a word of ordinary text such as
  `key` and `ref` or `List` and `Table` make a new message. Each base message matches at most one
  head message. A random word that looks like ordinary text, such as an id made of letters that
  happen to read as a word, still makes a new message.

The finding is keyed by the test file and the normalized message (with the tolerance above), so
moving a warning to another line, renaming the test or printing it twice does not make it new, and a
message that moves to another test file is new there. The message names the test that printed it.
Three routes: fix the cause, allow a known third-party message in `testConsole.allow`, or lift the
rule for a test file with `exceptions`. `exceptions` lifts files; `allow` lifts one known message
wherever it appears:

```json
{
  "testConsole": {
    "allow": [
      {
        "contains": "ReactDOM.render is no longer supported",
        "reason": "React 17 shim"
      },
      {
        "contains": "waited 250 ms",
        "paths": ["test/legacy/**"],
        "reason": "old suite"
      }
    ]
  },
  "exceptions": [
    {
      "rule": "test-console-output",
      "paths": ["test/flaky.test.ts"],
      "reason": "Retries print a warning"
    }
  ]
}
```

An `allow` entry has `contains`, a fragment that is normalized like a message (so `waited 250 ms`
matches every `waited <n>`) and must keep at least three characters besides spaces and placeholders
(`404` alone, or text that is only colors, is refused), an optional non-empty
`paths` list of test file globs, and a required `reason`. The fragment is matched against the
whole message of a call, so it can match any line of the call. There are no regular expressions.
Both routes apply to the base and the head run. The base run does not need to be clean: only messages
the base did not print can fail.

`"disable": ["test-console"]` turns the check off alone. Disabling `coverage` turns it off too, like `crap`,
so a `disable` list written before the check existed keeps working.

## Design signals

Some design problems are not wrong code, so a rule cannot simply forbid them, but a reviewer wants
to see them. nitpicker reports most of these as design notes: they are listed under "Design notes for
review (not failing)" in the console summary, in the full report and as SARIF notes, and they
never fail the gate. The five at the end of this list do fail. Each note names the code it is about and the smaller contract that would
remove it. The same rules run on every preset whose column in the
[checks table](../spec/checks.md#custom-rules) says so; a language only extracts the facts.

- `context-threading`: a broad project type (5 or more fields) passed whole through two or more
  functions, one in another module, that together read one field of it.
- `forwarding-chain`: two or more forwarding hops in a row across modules that change nothing
  (same parameters in order, same types, result returned as is).
- `disjoint-consumer-groups`: one class whose callers split into separate groups that each use
  fields of their own and share no field or helper. In every group two or more members must call
  other project code, so settings, builders and data classes are left out, and so is a class that
  works only through libraries.
- `data-clump`: the same three or more typed parameters in three or more exported functions of
  two or more modules (coordinates and other numeric kernels are left out, and so are a scanned
  text with its positions and delimiters, such as `code`, `start` and `end`).
- `repeated-policy-decision`: two modules that group the constants of one enum or field the same
  way (`card` and `paypal` as one case), a rule that belongs in one place. At least two of the places
  have to ask a yes or no question (`x == A || x == B`, `matches!`, a `switch` that returns `true` or
  `false`), so a `switch` that has to name every case does not count by itself. In Rust, the constants are
  the variants an or-pattern of a `match` or `matches!` lists; an arm that does nothing or only panics does not count.
- `foreign-state-decision`: two or more functions outside a class with behaviour that branch on
  the same fields of it, a question the class could answer. In Java, Kotlin and
  TypeScript, calling a method on an object the class holds for good (`ctx.index.knows(name)` on a
  `final`, `val` or `readonly` field) is no decision on the class's own state.
- `refused-member` (Java, TypeScript and JavaScript): a member of a project interface that two or
  more implementations only refuse by throwing that it is not supported.
- `pass-through-module` (Java, TypeScript and JavaScript): a class or module whose 3 or more
  public functions only forward to one other class or module of the project, which other code
  already calls directly. In Java, protected and package-private methods count like public ones when
  the methods behind them are at least as open.
- `caller-protocol`: three or more callers that repeat the same steps on one class, which could
  own the whole operation. Steps are calls that directly follow each other. Outside Rust, only
  calls whose results nothing uses count, and a method named like a setter (`setName`) does not.
- `repeated-caller-step` (TypeScript and JavaScript): a function whose callers all do the same one
  thing to its result, such as the same fallback or the same second call, so it could do it itself.
- `unused-result` (TypeScript and JavaScript): a function that builds a value none of its callers
  reads, such as a result with an `error` member that every call drops. A function that returns only a
  function, such as one that hands back an unsubscribe callback, is left out.
- `shallow-module` (Java, Rust, TypeScript and JavaScript): a package (in Rust, a module) whose
  exported interface is about as large as the code behind it, because most of its methods and
  functions hand their parameters on unchanged to another layer (a service that repeats its
  repository). A TypeScript or JavaScript package is a workspace package with the exports of its
  entry files, or else a folder. Read from the engine's code model.
- `parallel-modules` (TypeScript and JavaScript): three or more modules in different folders that
  repeat the same types, constants and functions with renamed or reordered parts, one module
  written again per case.
- `repeated-key-table` (TypeScript and JavaScript): a hand-kept table that misses a name that the
  tables of four or more other modules list, a sign that the names need one registry.
- `repeated-format` (TypeScript, JavaScript, Java and Rust): one regex written in two or more files
  of a package. Each copy can change on its own.
- `restated-list` (TypeScript and Java): a union or list that writes out the same strings as a list
  or enum it could be derived from.
- `repeated-conversion` (Java): a type built from another by hand where a converter already does it.
- `repeated-block` (TypeScript, JavaScript and Java): the same short block of logic written in three
  or more files of a package, too small for the duplicate check. Report-only.
- `repeated-hook-logic` (TypeScript and JavaScript): state, handlers and effects of a React
  component written again in another. One custom hook can hold them.
- `restated-schema` (TypeScript): a type that writes out, field by field, what a zod schema already
  infers.
- `helper-copy` (TypeScript and JavaScript): a small function written again under
  another name, when it can call the original. The finding names which copy to keep.
- `library-copy` (TypeScript and Java): a small function written by hand that a library the package
  already imports provides, such as a loop that splits a list into chunks beside `chunk` of lodash.
- `conflicting-default` (Java): one property or environment variable that one module reads with two
  different literal defaults, such as `@Value("${upload.limit:10}")` and `${upload.limit:100}`.
- `unread-setting` (Java, TypeScript and JavaScript): a setting that is declared and bound, and that
  nothing reads, so setting it does nothing. Java looks at the fields of `@ConfigurationProperties`
  types over the [whole build](java-preset/spring-configuration-files.md); TypeScript and JavaScript
  look at the environment variables that a `createEnv` call or a zod object parsed from
  `process.env` lists, over the whole repository.
- `no-imported-state-change` (TypeScript and JavaScript): a function that changes an object, array or class
  that another module of the same package exports, so every module that uses it depends on who ran first. A
  change while the module loads, in a start-up file, a story, a test or a mock is not reported.
- `second-library` (TypeScript, JavaScript, Java and Rust): a file that imports a second library for
  a job that most of the package does with another one, such as Day.js beside date-fns.
- `list-item-fetch` (TypeScript and JavaScript): a list whose rows each ask TanStack Query or SWR for
  their own entry's data, often several components down, so 100 rows send 100 requests.
- `undefined-client-env` (TypeScript and JavaScript): code that runs in the browser of a Next.js, Vite or Create
  React App and reads an environment variable that the bundler leaves undefined there, often in a shared module
  that a client component imports.
- `server-action-without-auth` (TypeScript and JavaScript): a Next.js server action that updates or deletes the
  record whose id it is given without asking who is signed in, in an app where most writing actions ask. A change
  that the action leaves to a helper is not followed.
- `payment-amount-from-request` (TypeScript and JavaScript): a server handler that charges an amount it takes from
  the request, for something the request shows is bought, without comparing it with a price the server knows, so the
  buyer can change what they pay. Stripe, PayPal, Razorpay and Mercado Pago payments are read. Amounts that the buyer
  may choose, such as donations and top-ups, are left alone.
- `request-without-route` (TypeScript and JavaScript): a request from a Next.js app to an address of its own that
  no route serves, or with a method that the route refuses. Forms, helper objects and `Request` objects are not
  followed.
- `row-change-without-effect` (TypeScript and JavaScript): a change to a Mongoose document or a Sequelize instance
  that the library drops, such as `delete user.password` before the user is sent, or `user.token = token` where the
  model has no `token`. Plain copies, lean and raw rows, and code that does not show what it holds are left alone.
- `unverified-token-trusted` (TypeScript and JavaScript): a token from the caller that is decoded, never verified,
  and then decides who is let in, picks records, goes into a new token or session, or becomes the signed-in user, so
  anyone can write one. Guards and middleware that verify before the handler are followed.
- `query-outside-transaction` (TypeScript and JavaScript): a query inside a database transaction, or a function
  called there, that uses the outer client and not the transaction's, so it is not rolled back with the rest. Audit
  and counter writes, clients that find the transaction by themselves and unclear code are left alone.
- `stale-prop-copy` (TypeScript and JavaScript): a React component that keeps the first value of a prop, in its own
  state, a form library or an input's `defaultValue`, where the parent can pick another record while the component
  stays on screen without a `key` that changes, so an edit form goes on showing, and saving, the first record.
- `overwritten-optional-spread` (TypeScript and JavaScript): two optional spreads in one object that set the same
  key to two halves of one condition, such as the start and the end of a period, so only the last one is left.
- `overwritten-merge` (TypeScript and JavaScript): a value made from `options.headers` or `props.className` that
  `...options` or `{...props}` after it sets again, so what was merged in is thrown away.
- `lossy-json-type` (TypeScript): a value read from JSON whose declared type has a `Date`, `Map`, `Set`, `bigint`,
  `URL` or another thing JSON cannot hold, or a method of a class, and which is then used as one or handed on.
- `failed-read-as-empty` (TypeScript and JavaScript): a read whose failure becomes `[]`, `null` or another empty
  value, where later code takes that for "nothing found": it skips a removal and claims success, makes a second row,
  or replaces what is stored. Throwing on, an answer that says it failed, stopping the work and a typed result are
  all fine; a log line alone is not, unless the project [accepts it](#what-a-rule-accepts).
- `rescanned-stream-text` (TypeScript and JavaScript): a message of a child process, socket or file that is
  searched, copied or parsed again from its start for every chunk, so one long message takes quadratic time.
- `work-outlives-timeout` (TypeScript and JavaScript): work that a timeout only stops waiting for and that then does
  harm, such as a mail that a second try sends again, a query on a connection that is back in its pool, or a client
  that connects late and is never closed.
- `hidden-job-failure` (TypeScript and JavaScript): a queue consumer that only logs, drops or returns the failure
  of its work, so the queue counts the message as done and the work is lost. A consumer that throws, records the
  failure elsewhere or only skips an optional step is left alone. Lambda, Cloudflare and NestJS event consumers are
  found by their written types, so only in TypeScript.
- `unchanged-search-in-loop` (TypeScript and JavaScript): a function that searches a graph or tree is called on every
  turn of a loop, although nothing it reads changes there, so each turn walks the same graph to the same answer.
- `skipped-request-validation` (TypeScript): class-validator rules on a NestJS request class that never
  run, because a nested field lacks `@ValidateNested` or `@Type`, a handler takes a list of the class or a type that
  is gone in the compiled code, or no pipe reaches the handler or the message in its application. JavaScript has no written types to start from.
- `unrounded-cents` (TypeScript and JavaScript): a price multiplied by 100 that is cut off to cents, sent to a
  payment service, kept or compared as cents without rounding. `19.99 * 100` is `1998.9999999999998`, so some
  prices lose a cent or are refused.
- `lost-update` (TypeScript and JavaScript): a stored number that is read, changed in the code and written back,
  such as `data: { credits: user.credits - 1 }`, where nothing in the code or the settings stops a second request from
  reading the same number, so one of the two changes is lost. The rule reads which database, library and version are
  in use, and says why a transaction, lock or version that is there does not help.
- `stored-secret-in-response` (TypeScript and JavaScript): a stored record that goes to the client with its password
  hash, reset token, second-factor secret or refresh token, as in `res.json(await prisma.user.findUnique(...))`. It
  reads which columns the models of Prisma, Drizzle, TypeORM, Mongoose and Sequelize hold, follows the record through
  services, spreads and helpers, and knows the ways of hiding a column that do not work, such as `delete` on a
  Mongoose document.
- `ignored-falsy-value` (TypeScript and JavaScript): a `0`, `false` or empty text that a caller can mean and
  that is treated as not given, as in `if (body.stock)` or `body.price || row.price`, so the request succeeds
  and the old value or a default stays.
- `skipped-month` (TypeScript and JavaScript): a month added to a day that the next month does not have. One
  month after 31 January is 3 March, so a chart of months names one twice and a due date skips February.

These five do fail, because they are not a guess:

- `unread-result-field` (TypeScript and JavaScript): a field of the object a function or hook
  returns that none of its callers reads. Remove it, or handle the failure it reports.
- `needless-parameter` (TypeScript and JavaScript): a parameter no caller chooses, because no call
  passes it or every call passes the same constant that the body branches on. Remove it.
- `repeated-condition` (Java and Rust): one condition on a type of the project written in several files.
  Give the type one method that answers it.
- `mutable-state-escape`: a caller in another module changes the private mutable collection a
  public member returned (`cart.lines().push(item)`), so the owner no longer controls its state.
  Return a copy or a read-only view, or add the operation to the owner.
- `protocol-contract`, for the lifecycles listed in `protocols`: a call of an `open` member without a
  `close` member on every exit (in `finally`, `with`, `use`, try-with-resources or a `using`
  declaration), and a listed step before `open`. The project writes the contract, so the rule never
  guesses a lifecycle from names. A contract on a class or interface also covers its subclasses, so
  an inherited `open` and an overriding `close` count as one lifecycle. A function that returns the
  opened value, or keeps it in a field, hands the lifecycle over and is not reported. Each type is
  listed once:

```json
{
  "protocols": [
    { "type": "Session", "open": ["begin"], "close": ["commit", "rollback"], "steps": ["write"] }
  ]
}
```

A finding that is right but intended takes an `exceptions` entry like any other rule; each message
names it.

### Custom analyzers

Each `analyzers` entry is `{ "name", "command", "args"? }`. The command runs on the base and the
head checkout, with that checkout as its working directory (so `"command": "./scripts/house-rules"`
resolves inside each side). The environment carries `NITPICKER_ANALYZER`, `NITPICKER_PROJECT_ROOT`
and `NITPICKER_SNAPSHOT`. It prints `{"findings": [...]}` on stdout and exits 0. Each finding uses
the built-in finding schema and carries `tool` equal to the entry's `name`. Findings are
fingerprinted and classified exactly like built-in ones. A non-zero exit, invalid JSON or a schema
violation is a tool error. A name must not clash with a built-in analyzer. The command and its
arguments are part of the policy hash. A custom analyzer always runs under `--quick` too, with
`NITPICKER_QUICK=1` in its environment (unset in a full run), so a slow check can do less in a quick
run; its quick results are cached apart from its full ones.

### Custom rules

With the `typescript`, `javascript` and `java` presets, a project can write its own checks as rule
files, one rule per YAML or JSON file, without writing an analyzer: the `.yaml`, `.yml` and `.json` files
under `.nitpicker/rules/`, and the files and folders that `customRules` lists, are rules. A file found in a
folder is read as a rule only when it holds a rule key (such as `id`, `match` or `message`), so a
`package.json` or CI settings kept next to a plugin's source are left out (`check-rules` names them); a
file named directly is always read as a rule. Dot folders, `node_modules` and cache folders marked by a
`CACHEDIR.TAG` file (such as Cargo's `target/`) are not entered. The
format (patterns with `$NAME` and `$$$NAME`, `kind`, `regex`, `has`, `inside`, `where`, ...) is
described in [Writing custom rules](custom-rules.md), with the schema in `spec/custom-rule.schema.json` and a
[cookbook](custom-rules/cookbook/) of rules to copy.

```yaml
id: no-axios-without-timeout
language: typescript
message: 'axios.create($$$ARGS) has no timeout, so a request can hang forever.'
labels: [reliability]
match:
  pattern: axios.create($$$ARGS)
  not: { has: { kind: Property, has: { field: key, regex: ^timeout$ } } }
```

The rules run as the `custom-rules` analyzer, one engine pass over the project's code files for all
of them. A finding's rule is `custom/<id>`, its labels are the rule's `labels` (which must be names
from [labels](#labels)), and `severity: warning` makes it report-only. An `exceptions` entry with
`"rule": "custom/<id>"` lifts it for some paths, like any other rule. The rule files come from the
head checkout and measure the base as well, so a new rule reports only what the change adds. Their
content is part of the policy hash. The `typescript` and `javascript` presets run `typescript` and
`javascript` rules on the project's code files; the `java` preset runs `java` rules on its `.java`
files outside hidden folders, `node_modules`, and `build`, `target`, `out` or `bin` folders above
`src`, with JDK and source types but no build classpath, so
`subtypeOf` does not see what a library class extends. A file a rule cannot read (it does not parse) gets a
report-only `custom-rules/file-not-read` note instead of passing as clean. With `--staged`, a rule
file that is not staged is a tool error that names it, since the run reads rule files from the
index. The `kotlin`, `python` and `go` presets do not read `.nitpicker/rules/`, and say so when the
folder exists. A rule file with a problem, a rule of a language the preset does not run, or a platform without
the engine binary is a tool error of `custom-rules` that names the files, and so is a rule whose
`examples` no longer hold; `nitpicker-engine check-rules <folder>` prints the problems of rule files and
`nitpicker-engine test-rules <folder>` the examples that fail.

### Analyzer timeouts

Each analyzer has a deadline: 5 minutes unless the analyzer sets its own (30 minutes for `python` and `go`,
70 for the Python `mutation` analyzer, two Gradle or Maven commands plus a minute for `java` and
`kotlin`). The TypeScript and JavaScript analyzers whose work grows with the code (`coding-standards`,
`coupling`, `test-runtime`, `structure`, `duplicates`, `dead-code`, `policy-tests` and
`typescript-typecheck`) get 5 minutes plus
2 minutes for each started thousand source files of the project, so a project of 10,000 files gets
25 minutes. An analyzer that runs out of time is a tool error that names this setting. On a large
project, give it more time:

```json
{ "analyzerTimeoutMinutes": { "eslint-lint": 20, "java": 90, "house-rules": 10 } }
```

Each value is a whole number of minutes from 1 to 35791, the longest Node.js timer. A name must be
an analyzer of the preset or a custom analyzer (a disabled one is accepted); another name is a
config error that lists the known ones. The long commands inside the analyzer (the ESLint run, the
Python tools and mutation run, the Go commands, and the Gradle and Maven commands and the tools run on a Maven build)
then get the same deadline in place of their own shorter default. `NITPICKER_GRADLE_TIMEOUT_MINUTES` and
`NITPICKER_MAVEN_TIMEOUT_MINUTES` still set each Gradle or Maven command when they are set.

A timeout is not policy: changing it leaves the policy hash alone, and a pull request that
raises it runs both snapshots with the head's timeouts. A lowered timeout that makes an analyzer
time out is still a tool error (exit 2).

## Monorepos

One run can gate a repository that holds several projects, each with its own preset: a TypeScript
`web/`, a Python `api/` and a Gradle `service/`, for example. Nitpicker runs only the projects your
change touches and combines their results into one summary, one report and one exit code.

### Which runs are monorepo runs

A run fans out to several projects only when the repository says it holds several:

- the `nitpicker.config.json` at the top lists `projects`, or
- the top declares a workspace: `workspaces` in `package.json` (npm, Yarn, Bun),
  `pnpm-workspace.yaml`, or a uv workspace in `pyproject.toml` (`[tool.uv.workspace]`, or
  `workspace = { ... }` under `[tool.uv]`), a Cargo workspace (`[workspace]` in `Cargo.toml`, see
  [Cargo workspaces](rust-preset.md#cargo-workspaces)), an Nx workspace (`nx.json` at the top and a
  `project.json` in each project folder) or an Angular CLI workspace (`angular.json` whose
  `projects` give a folder of their own in `root`), or a Gradle composite build whose top
  `settings.gradle(.kts)` has `includeBuild` folders with Java or Kotlin code (each such build is a
  project; `buildSrc`, `build-logic` and builds with no code are not. The top build joins when its
  settings `include` projects with quoted names, or when Java or Kotlin files in the Git file list,
  outside every folder that is included as a build or has a settings file of its own, lie under a
  `src` folder or a folder with a `build.gradle(.kts)`, so an `include` through helper code is
  covered too. Folders such as `docs`, `fixtures` and `testdata` do not count. A top build that
  joins this way and has no Java or Kotlin project gets a note, not an error. Code that no project
  builds is named on stderr: an included build without a settings file, a build that only an
  included build includes, and, when the top build does not join, other folders with code). Lerna, Turborepo, Rush and package-based Nx
  repositories use npm, pnpm or Yarn workspaces underneath, so they are found the same way. An Nx
  or Angular project needs no `package.json` of its own; its dependencies come from the top.

When the top config names a `preset` and the top holds a project of that language (a `pom.xml`, a
`go.mod`, a `pyproject.toml`), the top stays a project beside the members of a workspace of another
language.

Folders that only look like projects do not make a monorepo. A `package.json` with an
`android/build.gradle`, or a Python package with `examples/*/pyproject.toml`, stays one project and
runs exactly as it would without this feature. Nitpicker prints one line on stderr that names those
folders (Python projects, Gradle and Maven builds, Rust crates and Cargo workspaces, Go modules,
and `package.json` folders with TypeScript or JavaScript sources, at most three of them and a count
of the rest) and shows the `projects` list that
would gate each with its own preset. A folder that the top config's `exclude` covers is left out. To
gate them, list them:

```json
{ "projects": [".", "android", "examples/demo"] }
```

A Gradle or Maven folder, a Python project without a uv workspace and any mix of languages always
need an explicit `projects` list. When the top folder holds no project file at all (a multi-service
repository with `services/orders/pom.xml`, `services/users/build.gradle` and `web/package.json`),
the run stops with exit 2 and prints the `nitpicker.config.json` to create at the top, with a
`{ "path", "preset" }` entry for each project it found.

Where you start the run matters:

- At the top (the folder with `projects` or the workspace declaration), nitpicker gates every
  project. Nitpicker finds that top from a subfolder too: the nearest folder that holds a
  `package.json`, a `nitpicker.config.json` or a uv workspace, or — when none up to the repository
  root does — a Cargo workspace or a Gradle composite build.
- Inside a project of the monorepo (`cd packages/a`, a CI step with `working-directory`, or
  `npm run -w`), nitpicker gates that project alone, with the settings the top config gives it, the
  preset the top gives it and the base of the top config, whether or not the folder has a
  `package.json` of its own. `nitpicker aggregate` and `nitpicker cache publish` started there work on that project with
  the same preset and settings.
- Inside a folder with its own `package.json` or `nitpicker.config.json` that is not one of the
  monorepo's projects, nitpicker gates that folder alone, with its own config only, exactly as
  before.

### Listing the projects

```json
{
  "projects": ["web", "api", { "path": "service", "preset": "java" }, "packages/*"]
}
```

- An entry is a folder relative to the config, or `{ "path", "preset", "expand", "settings" }`. `.`
  names the root itself. `settings` holds config settings for that project, layered over its own
  config (it cannot set `preset`, `projects` or `extends`); they are part of the top config, so
  they are policy of the project like the rest of it.
- An entry whose folder declares a workspace of its own (`workspaces` in its `package.json`,
  `pnpm-workspace.yaml`, a uv or a Cargo workspace) stands for the members of that workspace, the
  same way a workspace at the top does: `frontend` with `frontend/pnpm-workspace.yaml` gates
  `frontend/packages/a` and `frontend/packages/b`, and the folder itself joins only when it has
  sources of its own. The plan line counts them (`3 from frontend/pnpm-workspace.yaml`), a change to
  the workspace's lockfile or `package.json` runs every member, and an entry's `preset` applies to
  each member. `"expand": false` keeps the folder one project.
- An entry with a `*`, `?` or `{` anywhere is a glob. It stands for every folder it matches that
  holds a `package.json`, an Nx `project.json`, a Python project file (`pyproject.toml`,
  `setup.py`, `setup.cfg`,
  `Pipfile` or `requirements.txt`), a `Cargo.toml`, a `go.mod`, a Gradle or Maven build file or a `nitpicker.config.json`. A
  folder inside a match is left out, and so is a module of a Gradle or Maven build: `apps/**` keeps
  `apps/android` one project, however many modules it has. A folder with its own
  `settings.gradle(.kts)` is a build of its own, never a module (so `services/*` matches the
  included builds of a composite), and a Maven folder is a module only when an enclosing `pom.xml`
  lists it in `<modules>` (in any profile).
- Each project reads its own `nitpicker.config.json`. A folder without one needs no file when its
  preset can be detected; the `preset` of an entry declares it. An entry's `preset` that disagrees
  with the project's own config is an error. Only the config at the top may set `projects`.
- The config at the top is the base layer of every other project, merged like a file the project
  `extends` (see below): `exclude`, `exceptions`, `disable`, `thresholds`, `testConsole` and the
  other settings apply to each project unless its own config sets the same key. `projects`,
  `extends`, `preset` and `analyzers` are not passed on (a custom analyzer runs in the folder of
  the project that lists it). Paths in it stay paths from the top: the `exclude` entry
  `packages/a/src/gen/**` reaches `packages/a` as `src/gen/**`, `{packages/a,libs/b}/src/**`
  reaches both as `src/**`, and `packages/a/**` reaches `packages/a` as `**`. A pattern that names
  a project folder itself or a folder above it (`packages/a`, `packages`) matches no file, so it
  reaches no project, and neither does a path in another project. When the top config declares a
  `preset`, a project of another language (a Python project under a TypeScript top) takes nothing
  from it; when it declares none, each project takes every setting its own preset accepts. A change to the
  top config runs every project.
- A project may sit inside another one (`.` and `web`, or `web` and `web/sub`). The outer project's
  run leaves the inner folders out, so each file is gated once.
- One folder may be listed twice with two presets, for a Java build with a TypeScript app inside
  it (JHipster's `src/main/webapp`, Vaadin or Hilla's `src/main/frontend`):

  ```json
  {
    "projects": [
      { "path": ".", "preset": "java" },
      {
        "path": ".",
        "preset": "typescript",
        "settings": { "layout": { "sourceRoots": ["src/main/webapp"] } }
      }
    ]
  }
  ```

  Each entry is a project of its own, named `<folder>@<preset>` (`.@java`, `.@typescript`) in the
  plan, the summary, `--project` and its report folder (`_root@typescript`), with its own run
  lock. A changed file goes to the entry whose preset checks its language (`.java` and
  `.kt` to the JVM entry, script files to the TypeScript entry), a toolchain file to the entry of
  its toolchain (`package.json` to TypeScript, `pom.xml` to Java), and any other file to the first
  entry. The folder's own `nitpicker.config.json` applies to the entry of the preset it declares
  (or to both when it declares none); the other entry takes its settings from `settings`. A
  TypeScript or JavaScript entry without `layout` in its `settings` checks `src/main/webapp`,
  `src/main/frontend` and `frontend`, whichever exist. The repository-wide checks
  (`repository-hygiene`) run in the first entry only, so a committed key or a field limit mismatch
  is reported once.

- A Git submodule is never a project of the repository around it: a `projects` entry or glob that
  names one, or a workspace glob that covers one, is an error, and a changed submodule gets a
  notice (`services/svc is a Git submodule, which this run does not check`) instead of the
  "outside every project" line. Run nitpicker inside the submodule to gate its own changes.
- `"projects": []` keeps the repository one project, whatever it holds.
- Without a list, nitpicker gates the members of the declared workspace and says so
  (`Monorepo: 3 projects detected`). The root joins them when it has a `package.json` and
  TypeScript or JavaScript sources of its own, a `pyproject.toml` with a `[project]` or
  `[tool.poetry]` table, or a `Cargo.toml` with a `[package]`. A uv member is found by any Python project file, `setup.py` included.

A Gradle multi-project build and a Maven reactor are always one project, however many modules they
hold. A build that mixes Java and Kotlin is one project too; declare `"preset": "kotlin"` for it
(detection picks `kotlin` only when `.kt` files outnumber `.java` files). Hidden folders,
`node_modules`, `fixture`, `fixtures`, `vendor`, `third_party`, `test`, `tests`, `docs`, `build`,
`dist`, `target` and `out` are not searched.

### One base for every project

A monorepo run compares every project with one base: `--base`, else the `base` of the top
`nitpicker.config.json`, else the default. The same base picks the changed files. A project config
whose `base` differs from the top one is an error at the top; remove it, or set the same value in
both.

### Which projects run

Nitpicker compares the files changed against the merge base (plus untracked files) and runs:

- every project that contains a changed file (the deepest project wins when projects nest);
- every project that depends on a touched one, where its build tool says so: `package.json`
  dependencies by name, by npm alias (`"ui": "npm:@acme/ui@^1"`) or by `file:`, `link:` and
  `portal:` path, uv `workspace = true` and `path` sources, Poetry path dependencies,
  Cargo `path` dependencies (also through `workspace = true`), Nx
  `implicitDependencies` in `project.json`, a `compilerOptions.paths` alias of the project's
  `tsconfig.json` (its `extends` followed) that the project's sources import and that points into
  another project, a tsconfig project `references` entry, Gradle `includeBuild`, a Maven
  `<parent>` or `<module>` outside the build, and a Maven or Gradle dependency on the coordinates
  another project builds (`groupId:artifactId` of its `pom.xml`, or a static `group` of its Gradle
  build with `rootProject.name` or the folder name; Gradle dependency strings, substitutions and
  version catalog aliases the build uses count). Coordinates that build logic computes are not
  seen. The plan line names the link when it is not a
  package dependency (`depends on libs/ui (tsconfig paths)`,
  `depends on libs/common (com.acme:common)`);
- every project that extends a shared config file that changed (see below);
- every project, when the top `nitpicker.config.json` or a file it extends changed;
- every project whose config has an error, so the error is reported;
- every project of a toolchain whose root file changed at the top of the monorepo: a lockfile or
  `package.json`, `nx.json` or `angular.json` for JavaScript (and a `tsconfig` anywhere outside the
  projects), `pyproject.toml`
  or `uv.lock` for Python, a settings or build file for Java and Kotlin, and `Cargo.toml`,
  `Cargo.lock` or a toolchain, rustfmt, clippy, cargo-deny or `.cargo` config file for Rust. Such a file in a folder
  that is not a project, such as `tools/package.json`, runs nothing. A lockfile
  (`package-lock.json`, `npm-shrinkwrap.json`, `pnpm-lock.yaml`, `yarn.lock` or `uv.lock`) runs
  only the projects whose resolved dependencies changed: nitpicker compares the resolved versions
  of the base and the head lockfile and follows each project's dependencies (its `package.json`,
  or its uv package) through the lockfile, and the plan line names the change
  (`pnpm-lock.yaml: lodash 4.17.20 -> 4.17.21`). `gradle/libs.versions.toml` runs only the Gradle
  projects whose build files use a changed alias (`libs.guava`). A lockfile that cannot be read, a
  lockfile added or removed, a change of no resolved version, or a project without a manifest runs
  every project of the toolchain, as any other toolchain file does.

`--project` (repeatable; a folder, package name or quoted glob, see [Command line](#command-line)) runs exactly the named projects, changed or not. `--all` runs every
project against the whole checkout. `--analyzer <name>` runs the projects that have that analyzer
and is an error when no project has it. Changed files that belong to no project are listed and not
checked. With a `projects` list, a new folder that holds a project file but is not listed gets a
warning on stderr.

```
Monorepo: 3 projects listed in "projects" of nitpicker.config.json.
  run  web (typescript): 1 changed file
  run  api (python): 2 changed files
  skip 1 project: no changed files (--details lists them)
== web (typescript) ==
...
Monorepo summary: 1 failed, 1 passed, 1 skipped (3 projects)
  ✖ web (typescript): 2 new enforceable violations
  ✓ api (python): no new violations
  - 1 project: no changed files (--details lists them)
```

The plan and the summary print one line per project that runs and one line per reason for the
skipped ones; `--details` lists every project, and `summary.json` always does. Projects are listed in
natural order (`p2` before `p10`). A project that fails to run prints its error once, on stderr in
its section and in its `report.txt`; its summary line keeps the first line and names that file.

### Plan the projects of a run

`nitpicker projects` prints every project with its preset, where it comes from (the `projects`
list, a workspace declaration) and whether the change selects it, with the reason. It runs no
analyzer. It takes `--base`, `--all` and `--project` as a run does, and selects the same projects:

```
3 projects detected, 2 selected by the change against origin/main:
  skip packages/docs (typescript; package.json workspaces): no changed files
  run  packages/ui (typescript; package.json workspaces): 1 changed file
  run  packages/web (typescript; package.json workspaces): depends on packages/ui
```

`--json` prints the same as one JSON object: `matrix` holds `{"include": [{"project", "preset"}]}`
for the selected projects, ready for a CI job matrix, and `projects` holds every project with
`path`, `preset`, `origin`, `selected` and `reason`. Outside a monorepo it lists the one project.

To run one CI job per selected project, compute the plan in one job and fan out:

```yaml
jobs:
  plan:
    runs-on: ubuntu-latest
    outputs:
      matrix: ${{ steps.plan.outputs.matrix }}
    steps:
      - uses: actions/checkout@v7.0.1
        with:
          fetch-depth: 0
      - id: plan
        run: echo "matrix=$(npx nitpicker projects --base origin/main --json | jq -c .matrix)" >> "$GITHUB_OUTPUT"
  gate:
    needs: plan
    if: fromJSON(needs.plan.outputs.matrix).include[0] != null
    runs-on: ubuntu-latest
    strategy:
      fail-fast: false
      matrix: ${{ fromJSON(needs.plan.outputs.matrix) }}
    steps:
      - uses: actions/checkout@v7.0.1
        with:
          fetch-depth: 0
      - run: npx nitpicker --base origin/main --project ${{ matrix.project }}
```

### Projects at once

The selected projects run at the same time, sized by how many files each holds, since each project
already runs its own analyzers in parallel: a project of up to 100 files takes one CPU, one of up to
500 files two, and a larger one four, so a workspace of small packages keeps every CPU busy while large
projects still run about a quarter of the CPUs at once. When no two projects fit together, they run one
after another. `--jobs <n>` instead runs up to `n` at once whatever their size; `--jobs 1` runs them one
after another. While they run, stderr shows one progress line per step, labelled with
the project (`nitpicker: [web] head: running 6 analyzers`). Each project's console output is printed
as one block when it finishes, in the order of the plan, so the console reads the same as a run one
project at a time, and the summary and exit code are the same. A project runs in its own process
with its own run lock, report folder and head checkout; the shared Maven and Gradle tool caches are
filled through a staging folder, so two projects filling them at once do not clash. A
programmatic run that passes its own analyzers runs its projects one after another.

The selected projects share one checkout of the base: nitpicker adds one git worktree at the merge
base for the run, and each project reads its base from its own folder inside it. When the base needs
its own install (its lockfile or manifests differ from the working tree's), the first project under a
package-manager root installs it and the others under that root reuse it, one install at a time. A
project that holds another selected project (the root project of a repository with nested projects,
or two presets on one folder) gets a base checkout of its own, since its analyzers would otherwise see
the other project's build output, and so does a Gradle project without its own settings file, whose
build Gradle runs from an enclosing folder.

The same projects share one checkout of the head as well: nitpicker records the working tree as one
commit for the run (the projects would each record the same tree) and adds one git worktree for it,
so a repository's files are checked out once per run instead of once per project. A `--staged` run
and the projects that get a base checkout of their own still check out their own head.

### Reports and exit code

Each project writes its usual reports into `<output>/<project>/` (the root project into `_root/`; a
project folder named `_root` next to a root project is an error). Reports of a project that is no
longer listed are removed. The output folder also gets:

- a combined `summary.json` ([format](internals/core.md#monorepo-summary)) and `report.txt`;
- a combined `report.sarif` and `report-baseline.sarif` with one run per project (category
  `nitpicker/<project>/`) and paths from the repository root, for one code scanning upload;
- a combined `report.junit.xml` with one test suite per project, with paths from the repository root.

```yaml
- run: npx nitpicker --base origin/main
- uses: github/codeql-action/upload-sarif@v4.39.1
  if: always()
  with:
    sarif_file: reports/quality/diff/report.sarif
```

The exit code is 1 if any project has new enforceable violations, else 2 if any project could not complete (it failed to run, or an
analyzer had a tool error), else 0. A project with violations and tool errors is `failed`, and its
line says the run is incomplete; `overallStatus` is `tool-error`. `--defer-exit` reports everything
and exits 0 unless a project could not complete, which still exits 2. A project that fails to run is
reported as an error and the others still run.

### Shared config with `extends`

A project config can extend a shared file:

```json
{ "extends": "../nitpicker.shared.json", "thresholds": { "fileLines": 250 } }
```

`extends` names a `.json` file by a path relative to the file that holds it, inside the repository.
The file may be a symbolic link when it resolves inside the repository. The shared file may extend
another file; a cycle is an error, and so is `"extends": null`. The merge is by top-level key: keys
the project sets replace the shared ones, except that an object (such as `thresholds`) is merged by
its own keys. `extends` and `projects` are not inherited. A validation error names the file it is
in, and a project whose config has an error fails with exit code 2.

Lists replace: a project that sets `exceptions` drops the shared ones, so restate the ones it keeps:

```json
{
  "extends": "../nitpicker.shared.json",
  "exceptions": [
    { "rule": "file-lines-limit", "paths": ["src/tables/**"], "reason": "generated tables" },
    { "rule": "function-lines-limit", "paths": ["src/parser.ts"], "reason": "one state machine" }
  ]
}
```

Paths in a shared file (`exclude`, `layout.sourceRoots`, exception `paths` and the like) resolve
against each project that uses it, not against the shared file's folder.

Both the base and the head side are read with `extends` resolved, and the base side of each project
reads its own copy of the shared file. A change to the shared file runs all of the projects that
use it. The findings cache key reflects the merged config.

### Not for the top of a monorepo

- `--shard-count` is refused at the monorepo root; run one CI job per project with `--project`, or
  shard a project from its own folder.
- `nitpicker aggregate` and `nitpicker cache publish` work on one project: run them in a project
  folder.
- `--json` prints one project's result: read the combined `summary.json` instead, or run `--json`
  in a project folder.
- Path arguments narrow one project. A path in a project folder that has its own `package.json` or
  `nitpicker.config.json` runs that project; a path that belongs to the top folder is refused, so
  choose whole projects with `--project`.
- Each refusal says how to gate the repository as one project instead: `"projects": []` in the top
  `nitpicker.config.json`.
- `--fix` applies to each project that runs.

In CI, check out the full history so the merge base exists, then run one command:

```yaml
- uses: actions/checkout@v7.0.1
  with:
    fetch-depth: 0
- run: npx nitpicker --base origin/main
```

## Preview and pick fixes

`nitpicker --fix --dry-run` runs the fixers as `--fix` does, then puts every file back as it was.
It writes two files to the output folder (`--output`, the folder of the reports) and changes
nothing else:

- `fix.patch`: a unified diff of all the fixes. Paths are relative to the repository root, so
  `git apply <output>/fix.patch` run there gives the tree a real `--fix` gives.
- `fixes.json`: `{ "fixes": [...] }`, one entry per fix with its `finding` (`tool`, `rule`, `path`,
  `line`) and `recipe` for a recipe, or its `tool` for a fixer that rewrites whole files, plus its
  `safety` (`safe` or `review`) and the `files` it touches. A fix that repairs several findings at
  once (the Java extraction of all the copies of two files) lists the others in `alsoFindings`.

`fix.patch` holds file changes only. A fix that untracks a path (the `untrack-committed-files`
recipe) changes the git index, which a patch cannot hold: `fixes.json` lists it, and a real `--fix`
run untracks the path. A dry run leaves the index as it was.

It prints one line per fixed finding, at most 20 of them: `fixes.json` has the rest. The same cap holds for
the "Fixed files", "Fixed findings" and "Fix notes" lists of a `--fix` run; when one is cut, the
full lists are in `fix.log` in the output folder. The comparison that follows runs on the unfixed tree, so the exit
code is the one of a run without `--fix`. `--dry-run` only works with `--fix`. A plain `--fix` run
removes an older `fix.patch`, `fixes.json` and `fix.log` from the output folder.

`nitpicker --fix --rule <tool/rule>` (repeatable) applies only the fixes of the rules you name.
Give the full name, as in the findings (`checkstyle/UpperEll`, `eslint-lint/no-var`, `ruff/F401`).
Naming a rule also allows its `review` recipes, which `--fix` alone never runs. Without `--rule`,
`--fix` is unchanged. With `--rule`, a step that cannot be narrowed to a rule does not run on its
own, so it never rewrites findings you did not name:

- Recipes run for the named rules only.
- ESLint applies the fixes of the named rules in one pass, and the suggestion of a named rule that
  offers exactly one. Name a rule as in the findings (`eslint-lint/<rule>`) or as `eslint/<rule>`.
  With no ESLint rule named, it does not run.
- `ruff check --fix` is limited to the named `ruff/<code>` rules (`--fixable`); with no ruff rule
  named, it does not run.
  A named code that ruff marks unsafe and that the Python preset reviewed (see
  `skills/nitpicker-python/SOURCES.md`) also gets a second pass with `--unsafe-fixes`.
- Formatters run only on the files the selected fixes changed, so a file nothing fixed is not
  reformatted, unless you name the rule of the formatter the project uses. Then it formats the
  changed files. The rules are `prettier-format/prettier/prettier`, `ruff-format/format`,
  `black/format`, `google-java-format/format`, `palantir-java-format/format`, `ktfmt/format`,
  `gofmt/format`, `gofumpt/format`, `goimports/format` and `rustfmt/format`. ktlint reports each of
  its rules by its own name and cannot be narrowed to one, so naming a `ktlint` rule alone does not
  run it.

Combine both to preview one rule: `nitpicker --fix --dry-run --rule checkstyle/UpperEll`.

### Fix one rule everywhere

`nitpicker --fix --all --rule <tool/rule>` fixes one rule in every file of the project, not only in
the files you changed. A bare `--fix --all` is refused, so a project-wide rewrite is always one
named rule and one diff you can review. Then the normal run of `--all` reports what is left. A
fixer or inventory error in this run is a tool error of that `--all` run (exit 2), not only a line
on stderr.

- The fixers take every project file they cover. Recipes see all of them, and a recipe that works
  on one file may edit any of them.
- Formatters do not skip files that were unformatted on the base. They still run only on the files
  the selected fixes changed, unless you name the rule of the formatter the project uses: then they
  run on every file the format check reports. For Java and Kotlin that is every file under a
  `src/<name>/java` or `src/<name>/kotlin` folder or a declared source root.
- Only the fixes of the named rules apply, as with `--fix --rule`.
- Findings that the legacy inventory (`nitpicker.legacy.json`) allows are fixed too. After the fix
  and the verification, the allowance of the fixed rule is lowered by the number of findings fixed
  in that file, and an entry that reaches 0 is removed. It is never raised. When several sites of
  the file match the rule, a fix does not say which one it removed, so their allowances stay and a
  note says so. Fix notes list each
  change. If the fixer of a rule does not report how many findings it fixed (ESLint, ruff), the
  allowance stays as it is and a note says so.
- `--dry-run` includes the inventory change in `fix.patch`. `--verify` works as with `--fix`.

Example: `nitpicker --fix --all --rule checkstyle/UpperEll`.

## Fix recipes

A fix recipe rewrites the code a single rule flags, where one rewrite is correct in every case the
rule reports. Recipes run with `--fix` on the changed files, before the formatter, so they never
format. Each listed finding reads `<path>:<line> <tool>/<rule> (<recipe>)`. A recipe marked `review`
runs only when `--fix --rule` names one of its rules.

| Preset                 | Rule                                                                                                                                                                                                                                                                                                                                                                                                                                                         | Recipe                                                                                                               | What it does                                                                                                                                                                                                                                                                                                     |
| ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| java, kotlin           | `structure/near-duplicate` (copies in one class, or in two files of one folder; in Kotlin, copies in one class or file)                                                                                                                                                                                                                                                                                                                                      | `java-extract-near-duplicate`                                                                                        | extracts the shared method of a proved copy and calls it from both copies (review)                                                                                                                                                                                                                               |
| java, kotlin           | `structure/near-duplicate` (a run shared by two methods of a class, or two Kotlin functions of a file)                                                                                                                                                                                                                                                                                                                                                       | `java-extract-partial-run`                                                                                           | extracts the shared statements of a `partial-run` pair into a method and calls it from both (review)                                                                                                                                                                                                             |
| python                 | `structure/near-duplicate` (copies in one file or one class)                                                                                                                                                                                                                                                                                                                                                                                                 | `python-extract-near-duplicate`                                                                                      | extracts the shared function of a proved copy and calls it from both copies; a differing string, number or boolean literal becomes a parameter (review)                                                                                                                                                          |
| python                 | `structure/near-duplicate` (a run shared by two functions or methods of a file)                                                                                                                                                                                                                                                                                                                                                                              | `python-extract-partial-run`                                                                                         | extracts the shared statements of a `partial-run` pair into a function and calls it from both (review)                                                                                                                                                                                                           |
| typescript             | `structure/near-duplicate` (copies in one file)                                                                                                                                                                                                                                                                                                                                                                                                              | `typescript-extract-near-duplicate`                                                                                  | extracts the shared function of a proved copy and calls it from both copies; a differing string or number literal becomes a parameter typed with the union of both literals, or their base type (with a note) when the union does not compile                                                                    |
| typescript             | `structure/near-duplicate` (a run shared by two functions of a file)                                                                                                                                                                                                                                                                                                                                                                                         | `typescript-extract-partial-run`                                                                                     | extracts the shared statements of a `partial-run` pair into a function and calls it from both (review)                                                                                                                                                                                                           |
| java, kotlin           | `structure/shorter-condition`                                                                                                                                                                                                                                                                                                                                                                                                                                | `jvm-shorter-condition`                                                                                              | writes the shorter form the finding names in place of the condition (review)                                                                                                                                                                                                                                     |
| java, kotlin           | `structure/duplicate-branch` (switch cases and `when` entries)                                                                                                                                                                                                                                                                                                                                                                                               | `jvm-merge-switch-labels`                                                                                            | merges the labels of cases with the same body into the first case (review)                                                                                                                                                                                                                                       |
| java                   | `pmd/StaticForwardingWrapper`                                                                                                                                                                                                                                                                                                                                                                                                                                | `java-static-forwarding-wrapper`                                                                                     | `review`: points the callers of a private or package-private static method that only passes its parameters on at the target in another class of the project, and deletes the wrapper; leaves what it cannot prove (see below)                                                                                    |
| java                   | `pmd/CompatibilityShim`                                                                                                                                                                                                                                                                                                                                                                                                                                      | `java-compatibility-shim`                                                                                            | `review`: points the callers of a private or package-private `@Deprecated` static method that only forwards to a sibling method at that method, and deletes the deprecated one with its Javadoc; leaves what it cannot prove (see below)                                                                         |
| java                   | `pmd/HttpWithoutTimeout`                                                                                                                                                                                                                                                                                                                                                                                                                                     | `java-http-without-timeout`                                                                                          | `review`: adds a ten-second deadline to a `java.net.http` request or client, a JAX-RS `ClientBuilder` and an `HttpURLConnection` that has none; leaves an Apache client and a builder kept in a variable                                                                                                         |
| java                   | `test-runtime/test-not-run`                                                                                                                                                                                                                                                                                                                                                                                                                                  | `java-unrun-tests`                                                                                                   | `review`: renames a `*IT` class of a Maven module without Failsafe so that Surefire collects it; registers a `Test` task in the Gradle build file for a source set that no task runs                                                                                                                             |
| java                   | `checkstyle/UpperEll`                                                                                                                                                                                                                                                                                                                                                                                                                                        | `java-upper-ell`                                                                                                     | turns the `l` suffix of a `long` literal into `L`, outside strings, text blocks and comments                                                                                                                                                                                                                     |
| java                   | `pmd/CatchLogWithoutException`                                                                                                                                                                                                                                                                                                                                                                                                                               | `java-catch-log-without-exception`                                                                                   | adds the caught exception as the last argument of the log call; leaves a call that already wraps the exception, a `java.util.logging` `warning` or `severe` call, and one that ends in a comment                                                                                                                 |
| java                   | `pmd/CommentedOutCode`                                                                                                                                                                                                                                                                                                                                                                                                                                       | `java-commented-out-code`                                                                                            | deletes the lines of commented-out code, from its first code line to the end of the comment, and keeps a sentence above it; leaves prose, Javadoc, licence headers, tool directives such as `CHECKSTYLE:OFF`, `NOSONAR` or `@formatter:off`, a lone call or assignment, and a comment that mixes code with prose |
| kotlin                 | `detekt/detekt.style.NewLineAtEndOfFile`                                                                                                                                                                                                                                                                                                                                                                                                                     | `kotlin-final-newline`                                                                                               | ends a file with a line break, CRLF when the file uses CRLF                                                                                                                                                                                                                                                      |
| java, kotlin           | `errorprone/<Check>` for the checks in [Error Prone fixes](#error-prone-fixes)                                                                                                                                                                                                                                                                                                                                                                               | `java-error-prone-safe`, `java-error-prone-review`                                                                   | applies the fix Error Prone suggests, to the changed lines of `.java` files                                                                                                                                                                                                                                      |
| java, kotlin           | `pmd/<Rule>` for the rules in [Fix-only Error Prone checks](#fix-only-error-prone-checks)                                                                                                                                                                                                                                                                                                                                                                    | `java-source-safe`, `java-source-review`                                                                             | applies the rewrite of a check nitpicker ships, to the changed lines of `.java` files                                                                                                                                                                                                                            |
| kotlin                 | detekt `UseRequire`, `UseCheckOrError`, `UseRequireNotNull`, `UseCheckNotNull`, `MayBeConst` (private properties; the others are `review`), `ModifierOrder`, `OptionalAbstractKeyword`, `ExplicitItLambdaParameter`, `UnnecessaryLet`, `VarCouldBeVal` and the empty class, finally, init and default constructor rules                                                                                                                                      | `kotlin-use-require`, `kotlin-may-be-const` and the other `kotlin-*` recipes in `skills/nitpicker-kotlin/SOURCES.md` | rewrites the Kotlin text the rule flags                                                                                                                                                                                                                                                                          |
| kotlin                 | `catch-log-without-exception`, `CommentedOutCode`, `GeneratedOnHandWrittenCode`, `FocusedTest`, `ValidationAnnotationTarget`                                                                                                                                                                                                                                                                                                                                 | `kotlin-catch-log-without-exception` and its siblings                                                                | passes the exception to the logger, deletes commented-out code, drops the marker or focus, writes `@field:`                                                                                                                                                                                                      |
| kotlin                 | `LogStringConcatenation`, `MayBeConst` on non-private properties, `UseIsNullOrEmpty`, `UseOrEmpty`, `UnusedPrivateProperty`, `UnusedPrivateMember`, `ExplicitGarbageCollectionCall`, `JvmSyntheticOnHandWrittenCode`, `MutationIgnoreMarker`, `SortForExtreme` (the `first()` forms only when the build files declare Kotlin 1.7 or later), `PlainTextRegex`, `SpringDataNoSaveInLoop`, `SleepInsteadOfDelay`, `EntityLoadedForExistence` (`findById` forms) | `kotlin-use-is-null-or-empty` and its siblings                                                                       | `review`, `SortForExtreme`, `PlainTextRegex`, `SpringDataNoSaveInLoop` recipes: they run only when their rule is selected, because the text does not prove them                                                                                                                                                  |
| kotlin                 | `test-runtime/test-not-run`                                                                                                                                                                                                                                                                                                                                                                                                                                  | `kotlin-unrun-test-rename`                                                                                           | `review` recipe: renames a Kotlin `IT` test class and its file to `Test` in a Maven build that configures neither Failsafe nor Surefire, so Surefire collects it; Gradle builds, taken names and referenced classes stay                                                                                         |
| kotlin                 | `kotlin-source/HttpWithoutTimeout`                                                                                                                                                                                                                                                                                                                                                                                                                           | `kotlin-http-timeout`                                                                                                | `review` recipe: adds a ten-second timeout to a java.net.http request, a JAX-RS client builder or an HttpURLConnection in a local variable; a connection held in a property and other clients stay                                                                                                               |
| kotlin                 | `pmd/StaticForwardingWrapper`                                                                                                                                                                                                                                                                                                                                                                                                                                | `kotlin-forwarding-wrapper`                                                                                          | `review` recipe: points the callers of a top-level function that only passes its parameters to a same-signature function at the target and deletes the wrapper; stays when Java code calls it, a caller names arguments, or the wrapper has an annotation or another overload                                    |
| kotlin                 | `kotlin-source/CompatibilityShim`                                                                                                                                                                                                                                                                                                                                                                                                                            | `kotlin-compatibility-shim`                                                                                          | `review` recipe: moves the users of a type alias to its target, or the callers of a deprecated function that only forwards its parameters, and deletes the shim; stays when Java code, a clashing name, named arguments or extra behaviour are involved                                                          |
| kotlin                 | `pmd/RetryInTest`                                                                                                                                                                                                                                                                                                                                                                                                                                            | `kotlin-retry-in-test`                                                                                               | `review` recipe: turns a Pioneer or rerunner retry annotation into a plain JUnit test, drops the TestNG `retryAnalyzer` argument and the Kotest `retries` setting; retry analyzer classes and multi-line values stay                                                                                             |
| python                 | `python-rules/catch-log-without-exception`                                                                                                                                                                                                                                                                                                                                                                                                                   | `python-exc-info`                                                                                                    | adds `exc_info=True` to a standard-library `logging` call in an `except` handler (safe)                                                                                                                                                                                                                          |
| python                 | `python-rules/falsy-default`                                                                                                                                                                                                                                                                                                                                                                                                                                 | `python-falsy-default`                                                                                               | rewrites `x or d` to `x if x is not None else d` and `x if x else d` to `x if x is not None else d` (review)                                                                                                                                                                                                     |
| python                 | `python-rules/frozen-dataclass`                                                                                                                                                                                                                                                                                                                                                                                                                              | `python-frozen-dataclass`                                                                                            | adds `frozen=True` to a `@dataclass` with no bases, no subclass and no assigned field (review)                                                                                                                                                                                                                   |
| python                 | `python-rules/http-without-timeout`                                                                                                                                                                                                                                                                                                                                                                                                                          | `python-http-timeout`                                                                                                | adds `timeout=10`, or replaces `timeout=None`, on a client, session or pool method call (review)                                                                                                                                                                                                                 |
| python                 | `python-rules/shell-command`                                                                                                                                                                                                                                                                                                                                                                                                                                 | `python-shell-arguments`                                                                                             | turns a literal `["sh", "-c", "cmd"]` or `asyncio.create_subprocess_shell("cmd")` without shell syntax into an argument list (review)                                                                                                                                                                            |
| python                 | `python-rules/tls-verification-off`                                                                                                                                                                                                                                                                                                                                                                                                                          | `python-tls-verification`                                                                                            | drops a literal `verify=False` or `ssl=False` keyword (review)                                                                                                                                                                                                                                                   |
| python                 | `python-rules/unsafe-deserialization`                                                                                                                                                                                                                                                                                                                                                                                                                        | `python-safe-load`                                                                                                   | turns `yaml.unsafe_load` and `yaml.full_load` (and the `_all` forms) into `yaml.safe_load` (review)                                                                                                                                                                                                              |
| python                 | `python-rules/uncollected-tests`                                                                                                                                                                                                                                                                                                                                                                                                                             | `python-collected-test-name`                                                                                         | renames the file to `test_<name>.py` or the first collected pattern, unless that name exists (review)                                                                                                                                                                                                            |
| python                 | `mutmut/mutant-ignored`                                                                                                                                                                                                                                                                                                                                                                                                                                      | `python-mutmut-pragma`                                                                                               | removes `# pragma: no mutate` comments from production code (review)                                                                                                                                                                                                                                             |
| python                 | `python-rules/forwarding-wrapper`                                                                                                                                                                                                                                                                                                                                                                                                                            | `python-forwarding-wrapper`                                                                                          | points every caller at the wrapped function and deletes the wrapper, when every caller is found by name in the project; callers outside the project are not seen (review)                                                                                                                                        |
| python                 | `python-rules/unused-option`                                                                                                                                                                                                                                                                                                                                                                                                                                 | `python-unused-option`                                                                                               | removes a defaulted parameter no caller passes, and inlines a literal default the body reads; callers outside the project are not seen (review)                                                                                                                                                                  |
| python                 | `python-rules/retry-in-test`                                                                                                                                                                                                                                                                                                                                                                                                                                 | `python-test-retry`                                                                                                  | removes `@pytest.mark.flaky` and `@flaky` from a test function, unless `@flaky` asks for more than one passing run; a module-level mark, a marker added at run time and a decorator that spreads its arguments stay                                                                                              |
| python                 | `python-rules/retry-in-test`                                                                                                                                                                                                                                                                                                                                                                                                                                 | `python-test-retry-library`                                                                                          | removes a `tenacity`, `backoff`, `stamina`, `retry` or `retrying` decorator from a test function, which can change a test that polls until a service is ready (review)                                                                                                                                           |
| python                 | `python-rules/compatibility-shim`                                                                                                                                                                                                                                                                                                                                                                                                                            | `python-compatibility-alias`                                                                                         | points every caller at the class or function an alias (`Old = New`) names and deletes the alias, when every caller is found by name in the project; callers outside the project are not seen (review)                                                                                                            |
| python                 | `python-rules/test-helper-in-source`                                                                                                                                                                                                                                                                                                                                                                                                                         | `python-test-helper-location`                                                                                        | moves a test helper module (`testing.py`, `fixtures.py`, a `testing/` folder) into `tests/support/` (adding an empty `__init__.py` there when it is missing) and updates the imports of the tests, when the project has an importable `tests` package and no production code imports the helper (review)         |
| python                 | `mypy/unused-ignore`                                                                                                                                                                                                                                                                                                                                                                                                                                         | `python-unused-ignore`                                                                                               | drops the `# type: ignore` comment, or the unused codes in its brackets; runs mypy when this rule is selected (review: mypy judges the ignore for this interpreter and platform only)                                                                                                                            |
| java, kotlin           | `spring/ddl-auto`, `open-in-view`, `error-details`, `actuator-exposure`, `risky-startup-flags`, `unsafe-diagnostics`, `literal-secret`, `active-profile`                                                                                                                                                                                                                                                                                                     | `spring-<rule>`                                                                                                      | edits the one setting in `application*.properties` and `application*.yml` under `src/main/resources`, and nothing else in the file (review fix)                                                                                                                                                                  |
| java, kotlin           | `spring/missing-enable`                                                                                                                                                                                                                                                                                                                                                                                                                                      | `spring-missing-enable`                                                                                              | adds the missing `@Enable...` annotation and its import to the `@SpringBootApplication` class (review fix)                                                                                                                                                                                                       |
| typescript             | `eslint/nitpicker/no-comments`                                                                                                                                                                                                                                                                                                                                                                                                                               | `typescript-restating-doc-comment`                                                                                   | deletes the lines of an exported JSDoc comment that only restates the name of its declaration or type member                                                                                                                                                                                                     |
| typescript, javascript | `eslint/no-empty-static-block`                                                                                                                                                                                                                                                                                                                                                                                                                               | `typescript-no-empty-static-block`                                                                                   | deletes an empty `static {}` block, which never runs anything                                                                                                                                                                                                                                                    |
| typescript, javascript | `eslint/no-useless-concat`                                                                                                                                                                                                                                                                                                                                                                                                                                   | `typescript-no-useless-concat`                                                                                       | joins two adjacent string literals into one in the quote style of the first; leaves a template with expressions, a line continuation, a comment between them, or a join that would make a directive                                                                                                              |
| typescript, javascript | `eslint/no-useless-catch`                                                                                                                                                                                                                                                                                                                                                                                                                                    | `typescript-no-useless-catch`                                                                                        | drops a catch that only rethrows; without a `finally` the try block's statements take its place, kept in a plain block when a name they declare is used outside it                                                                                                                                               |
| typescript, javascript | `eslint/no-useless-call`                                                                                                                                                                                                                                                                                                                                                                                                                                     | `typescript-no-useless-call`                                                                                         | `review`: calls the function directly (`run(value)`, `store.add(value)`, `apply` with an array literal spread as arguments), trusting that `.call` is the function's own; leaves `null` as `this`, a receiver that is not a plain name or `this` (reading it twice may run a getter) and an optional chain       |
| typescript, javascript | `eslint/no-duplicate-imports`                                                                                                                                                                                                                                                                                                                                                                                                                                | `typescript-no-duplicate-imports`                                                                                    | merges the specifiers of a later import into the first import of the module and deletes the later one; leaves a namespace import, two default names, different attributes and a comment inside an import                                                                                                         |
| javascript             | `eslint/no-unreachable`                                                                                                                                                                                                                                                                                                                                                                                                                                      | `typescript-no-unreachable`                                                                                          | deletes the statements after a `return`, `throw`, `break` or `continue`, keeping the name of a `var` as `var name;`; leaves a `let`, `const`, `class` or block function used from reachable code, a comment, and imports or exports                                                                              |
| typescript, javascript | `eslint/no-useless-assignment`                                                                                                                                                                                                                                                                                                                                                                                                                               | `typescript-no-useless-assignment`                                                                                   | `review`: deletes a dead assignment statement or drops a dead initializer when the value has no effects (a literal, a name, a function, or an array or object of those); leaves a call, `new` or `await` with a note                                                                                             |
| java                   | `facts/doc-comment-content`                                                                                                                                                                                                                                                                                                                                                                                                                                  | `java-restating-doc-comment`                                                                                         | deletes the lines of a Javadoc comment in a main source set that only restates the name of its declaration                                                                                                                                                                                                       |
| kotlin                 | `facts/doc-comment-content`                                                                                                                                                                                                                                                                                                                                                                                                                                  | `kotlin-restating-doc-comment`                                                                                       | the same for KDoc, and for Javadoc in the Java files of the project                                                                                                                                                                                                                                              |
| python                 | `facts/doc-comment-content`                                                                                                                                                                                                                                                                                                                                                                                                                                  | `python-restating-docstring`                                                                                         | deletes the lines of a docstring that only restates the name of its function or class, or turns a docstring that is the whole body into `pass`                                                                                                                                                                   |
| python                 | `ruff/ERA001`                                                                                                                                                                                                                                                                                                                                                                                                                                                | `python-commented-out-code`                                                                                          | deletes the comment lines ruff reports as commented-out code and keeps a sentence above them; leaves docstrings, licence, shebang and encoding headers, tool directives (`noqa`, `type:`, `pragma`, `fmt:`, `pyright:`, `mypy:`, `ruff:`, `isort:`, `pylint:`), trailing comments and a line that may be prose   |

Shorter conditions. `jvm-shorter-condition` writes the form that `structure/shorter-condition`
names in place of the condition, in Java and Kotlin functions, and puts it in parentheses where an
operator wraps it. It leaves a condition that holds a comment, a condition whose text appears twice
on its line, and generated sources. It is a `review` recipe: the shorter form evaluates fewer
operands, so a dropped operand that could throw (unboxing a `null` `Boolean`, a call with a side
effect) no longer runs.

Switch labels. `jvm-merge-switch-labels` handles the `structure/duplicate-branch` findings on
switch cases with the same body. It adds the labels of the later cases to the first one and removes
the later cases: `case 1: case 3:` for Java colon cases, `case 1, 3 ->` for arrow cases and
`1, 3 ->` for a Kotlin `when` with a subject. It leaves a case that falls through or that a falling
case enters, a case that declares a local, pattern labels, guards, `null`, `default` and `else`,
cases with comments, and Kotlin entries that are not next to each other (their conditions are tested
in order) or that test a type (the body may rely on the smart cast). It is a `review` recipe, as the
merged case may be one that was meant to differ.

Forwarding wrappers and compatibility shims. `java-static-forwarding-wrapper` and
`java-compatibility-shim` change every caller in the project to the method the wrapper or the
deprecated method forwards to, then delete it (with its Javadoc). They run over the Java sources of
the whole project, not only the changed files, and rewrite only when each use of the name is a call
they can place: `Owner.name(...)` and the unqualified calls inside the owner. The target has to be a
static method of a class of the project that is the only one of its name, with the same parameter
types and return type and no `throws` clause, and the callers have to be allowed to see it (the
fix adds the import of its class where a caller lacks one). Both are `review` recipes, since a
public or protected method may have callers outside the project, and are left as is in that case.

HTTP deadlines. `java-http-without-timeout` adds a fixed ten-second deadline to the calls that
`pmd/HttpWithoutTimeout` reports in a main source set, for `java.net.http`, `HttpURLConnection`
and the JAX-RS `ClientBuilder`. It writes `java.time.Duration` and `java.util.concurrent.TimeUnit` in
full, so no import can shadow a class. It is a `review` recipe because a deadline changes what
a slow server does to the caller; choose another duration by editing the call afterwards.

Tests that no runner collects. `java-unrun-tests` fixes `test-runtime/test-not-run` in two ways.
Maven: a class named `*IT`, `IT*` or `*ITCase` in a module that has no Failsafe configuration (no
`pom.xml` of the project mentions Failsafe or Surefire) is renamed to `<Name>IntegrationTest`, which
Surefire collects; it stays when another file names the class, or the new name is taken. Gradle: a
test source set that no `Test` task runs gets a `Test` task in the `build.gradle` or
`build.gradle.kts` of its module, wired into `check`, when that build file declares the source set;
a build file that already registers a task of that name, declares `testing` suites or runs TestNG is
left as is. It runs only with `--fix --rule test-runtime/test-not-run`, which also lets the fix edit
the build file.

Near-duplicate extraction. The `near-duplicate` recipes handle a `same` or `parameterizable` pair
whose copies sit in one file (TypeScript, JavaScript), in one class (Java), or in two files of one
folder (Java, see below). The first copy becomes
the shared function: a module-level function after the first copy, or a private method (static when
it reads no instance state). Both bodies become one call, and each signature stays. Differing
literals become parameters named after what they flow into. Any other differing value is passed as
an arrow function (TypeScript and JavaScript) so it is evaluated where it was. In Java a differing
call or name read becomes a `Supplier` parameter (`IntSupplier`, `LongSupplier`, `DoubleSupplier` or
`BooleanSupplier` for those primitives) that the shared method calls where the copy evaluated it,
when its type is written where it flows: a declared local, a `return` or an `if` condition. A
differing type becomes a type parameter (`<T>`, then `<U>` and so on) of the shared function. The
TypeScript recipe passes the types at each call (`shared<string>(items)`); Java infers them. Java
extracts the methods of two anonymous classes of one class into a private static method of the
enclosing class. A constructor that differs (`new URL(text)` against `new URI(text)`) becomes a method
reference (`URL::new`) of a small functional interface that declares the exceptions the constructor throws,
and a catch clause that differs keeps its place and takes the exception class as a parameter. For two
files of one Java package the shared method goes into a new package-private class beside them, named
after the words their class names share, and the second copy's own comments stay above its call.
TypeScript and JavaScript copies in two files are left alone, because the import each file needs
depends on the module system and the path rules of the project. A recipe leaves the
finding as it is, and prints why in a "Fix notes:" line, when: a differing value reads a
variable the copies write, a copy reads `this` or a variable of an enclosing scope (TypeScript,
JavaScript), the helper name is taken, the copies differ in exceptions, the copies differ in a type
that a type parameter cannot stand for (a type in a cast, in an `instanceof` or in a class literal,
a type that names a generic class or a primitive, or code that calls a method on a value of that
type or passes it to a call, in Java; any type that the compiler rejects as a type parameter in
TypeScript), a differing Java expression reads a local of the copied code, sits in a `final` local,
a loop condition, a `try` block, a lambda or a nested class, or a method that throws, or has no
declared type where it flows (a hole that appears with two declared types gets one parameter for
each), an anonymous class reads instance state of the enclosing class, declares more than methods,
or sits in a generic method or next to a local type, a copy takes part in more than one pair, a
string or template literal spans lines (TypeScript, JavaScript), a differing literal sits where Java
needs a constant (a `case` label, a `final` local, a sum that is narrowed), Java cannot tell whether
the code needs instance state (a name that a superclass may declare, a call with a static and an
instance overload), or the copies differ in a way a parameter cannot carry, or a pair in two Java
files uses state of its class that the new class cannot reach or has no free class name. A pair in
two Java files of one folder and one package is extracted into a new package-private class. A pair
in two TypeScript files, in two Java folders, in two packages, in generated sources (`build/`,
`target/`, `out/`, `generated-sources/`), or in two classes other than anonymous classes of one
class, is not looked at. The
TypeScript recipe also checks the result with the compiler before it writes. The Java recipes do
not compile the result, so they are `review` recipes, and so is the TypeScript partial-run recipe,
whose closures and aliasing a type check cannot prove. A file that uses CRLF keeps CRLF. Go has no
extraction recipe.

Partial-run extraction. The `partial-run` recipes handle a pair that shares a run of three or more
statements, in two functions of one file or two methods of one class. The shared run becomes a
function placed after the first of the two. Each copy of the run becomes one call. The inputs of the
function are the variables the run reads and declared before it, and the values the copies differ in.
The one value the code after the run uses is returned, and a run that ends with `return` becomes a
returned call. A recipe leaves the finding as it is when the run returns early on some paths,
defines more than one value that the code after it uses, writes a variable declared before it, jumps
out of itself, awaits or yields, declares a function, a class or a `var`, sits in a Java `try` with a
`catch`, throws other exceptions in the two copies, calls code that may change a variable the run
reads through a closure (TypeScript, JavaScript), or builds a closure over a `let` the run declares
(TypeScript, JavaScript). It also declines for the reasons of the
whole-copy recipes above (a name in use, comments, `this`, copies in more than one pair). Signatures,
parameters and return types of the two functions may differ.

The TypeScript, Java and Kotlin recipes are safe: `--fix` runs them with no further choice. The Python
recipe is a review recipe, because a docstring is the `__doc__` of its object: `--fix --rule
facts/doc-comment-content` runs it. The Go preset has no recipes. A doc comment is left alone when it shares its line with code, when an
`exceptions` entry for `doc-comment-content` covers its file, and in the places where the rule does
not look (tests, and for Python anything outside the production modules).

Python extraction. The two Python recipes are `review` recipes and look at one file at a time, never at
test files. Two functions of one module, or two methods of one class, whose parameters are plain
positional ones (no `*args`, `**kwargs`, keyword-only or positional-only parameters; defaults and
annotations are accepted, and annotations are copied) share a function named `_shared_` and the first
copy's name, placed after the first copy, as a module function or, for two methods, as a method. Both
copies must be plain functions or both `async`. A differing string, number or boolean literal becomes a
parameter, except inside an f-string or an annotation. A partial run is a run of whole statements of the
function body; at most one value it defines is used after it, and that value is always assigned in the
run. The recipes leave a pair as it is when a copy has a decorator, a nested function or class,
`global`, `nonlocal`, `yield`, an import, `super()` or `locals()`, when a run assigns a variable
declared before it, awaits, returns or has an async comprehension, when a comment of the second copy
would be dropped, or when the copies are in two files. For two methods they also decline when the first
parameter is not named `self`, when a method is `__new__`, `__init_subclass__` or `__class_getitem__`,
when the class is a protocol, and when a subclass in the project defines a member with the name of the
shared method.

Kotlin extraction. The same two recipes handle `.kt` files. Two functions of one class, one `object`
or one file, with plain parameters (no defaults, `vararg` or annotations), a declared return type
(a block body without one returns `Unit`) and the same `suspend` modifier, share a `private` function
placed after the first copy, as a member or at the top level. A differing string, character, boolean
or `Int`, `Long`, `Double` or `Float` literal assigned to a local becomes a parameter; a literal in any
other place that needs a number is left. A partial run is a run of whole statements of the function
body. The values it reads must be parameters or locals with a written type that is not nullable, and
the one value it defines and the code after it uses needs a written type. The recipes leave a pair as
it is when a copy has an annotation, type parameters, a receiver, `inline`, `tailrec` or `external`, sits
in an interface, declares a local function, class or object or calls `super`, when the copies read
differently named outer values or call differently named functions, when a run assigns a variable
declared before it, or when the copies are in two files.

The rule reference says what `--fix` does about each rule, in a "Fix" line that `nitpicker explain`
prints too: `automatic` (a safe recipe, or a fixer that runs under `--fix`: ESLint rules that
declare a fix, Prettier, ruff safe fixes and the formatters), `with --fix --rule` (a recipe that needs a
review and runs only when you name the rule) or `none`. The line is computed from the recipes and the fixers, so it cannot drift: a
test fails when the generated reference does not match them. An ESLint or ruff fix does not
cover every case a rule reports. Checkstyle layout rules are not listed as fixed: with a Java
formatter they are suppressed, and without one `--fix` does not format.

TypeScript and JavaScript run three more fixers on the changed files, before ESLint's own fixes and
the formatter. Each one reads the rules it fixes from `--fix --rule`; with no rule selected it applies
only what is listed as safe. Every decision is recorded in
[`skills/nitpicker-typescript/SOURCES.md`](../skills/nitpicker-typescript/SOURCES.md).

| Preset                 | Rule                                                        | Fixer               | What it does                                                                                                                                                                                                   |
| ---------------------- | ----------------------------------------------------------- | ------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| typescript, javascript | `eslint-lint/<rule>` of a rule that only offers suggestions | ESLint suggestion   | applies the suggestion when the rule offers exactly one; a rule that offers two or more is left alone                                                                                                          |
| typescript, javascript | `typescript-typecheck/TS<code>`                             | TypeScript code fix | applies the language service's fix for an allowlisted error code, such as a missing `override` (safe) or a missing import, an unused declaration, a missing `await` (review)                                   |
| typescript, javascript | `dead-code/unused-dependency`                               | knip `--fix`        | removes an unused dependency from a changed `package.json`. A package that an exception names for one of them, or that code loads by a computed name, stays in all of them; without the engine none is removed |
| typescript, javascript | `dead-code/exports`, `dead-code/types`                      | knip `--fix`        | removes the `export` keyword of an unused export or type, only when `--rule` selects it; the declaration stays, so it may then be reported as unused                                                           |
| typescript, javascript | `dead-code/files`                                           | knip `--fix`        | deletes an unused changed file, only when `--rule dead-code/files` selects it                                                                                                                                  |

A fix marked review changes behaviour on purpose, so it runs only when its rule is selected with
`--rule`. knip runs on a temporary copy of the project, and only edits to changed files are written
back, through the same checked write as the recipes. A `package.json` edit keeps its indentation.

Review recipes can be wrong for a project, so `--fix` runs them only when you select their rule with
`--rule <tool/rule>`:

| Preset                 | Rule                                                                                                           | Recipe                                             | What it does                                                                                                                                                                                    |
| ---------------------- | -------------------------------------------------------------------------------------------------------------- | -------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| all                    | `repository-hygiene/committed-env-file`, `committed-build-output`, `committed-binary`, `committed-private-key` | `untrack-committed-files`                          | untracks the file or folder with `git rm --cached` and adds an anchored line to the `.gitignore` of the project (created when missing, line endings kept, no duplicate); the working copy stays |
| python                 | `dependencies/unused-dependency`                                                                               | `python-dependencies`                              | removes the dependency from `pyproject.toml` (PEP 621 `[project] dependencies`, or Poetry `[tool.poetry.dependencies]`)                                                                         |
| python                 | `dependencies/unlisted-dependency`                                                                             | `python-dependencies`                              | adds `name>=<installed version>` to `pyproject.toml`: the project dependencies, or the uv `dev` group, `[tool.uv] dev-dependencies` or the Poetry dev table when only tests import it           |
| python                 | `dependencies/no-dev-dependency-in-production`                                                                 | `python-dependencies`                              | moves the entry from the development group to the project dependencies as it was written                                                                                                        |
| typescript, javascript | `eslint/nitpicker/no-default-export`                                                                           | `typescript-no-default-export`                     | turns the default export into a named export (the declared name, or the file name for an anonymous one) and rewrites every importer                                                             |
| typescript, javascript | `eslint/nitpicker/file-name-casing`                                                                            | `typescript-file-name-casing`                      | renames the file to the expected casing and rewrites every import path, the file's own relative imports included                                                                                |
| typescript, javascript | `eslint/nitpicker/naming-convention`                                                                           | `typescript-naming-convention`                     | renames the identifier to the casing the rule names, in every file that refers to it                                                                                                            |
| typescript, javascript | `eslint/nitpicker/no-compatibility-shim`                                                                       | `typescript-no-compatibility-shim`                 | deletes the second exported name and points its importers at the canonical name                                                                                                                 |
| typescript, javascript | `eslint/nitpicker/no-test-helpers-in-source`                                                                   | `typescript-no-test-helpers-in-source`             | moves the helper to `test-support/` under the test root, or beside the code in a colocated layout                                                                                               |
| typescript, javascript | `eslint/nitpicker/no-uncollected-tests`                                                                        | `typescript-no-uncollected-tests`                  | renames the file to `<name>.test.<ext>`                                                                                                                                                         |
| typescript, javascript | `eslint/nitpicker/no-external-executables-in-unit-tests`                                                       | `typescript-no-external-executables-in-unit-tests` | moves the unit test into the integration folder of the test root                                                                                                                                |
| typescript, javascript | `coupling/shared-used-by-one-feature`                                                                          | `typescript-shared-used-by-one-feature`            | moves the shared module into the one feature that imports it                                                                                                                                    |
| typescript, javascript | `entry-points/public-alternative-bypass`                                                                       | `typescript-public-alternative-bypass`             | imports from the entry point and adds the export there when it is missing                                                                                                                       |
| typescript, javascript | `dependency-architecture/feature-internals-only-through-index`                                                 | `typescript-feature-internals-only-through-index`  | imports from the feature index and adds the export there when it is missing                                                                                                                     |
| typescript, javascript | `structure/duplicate-definition`                                                                               | `typescript-duplicate-definition`                  | keeps the exported copy (else the first), exports it if needed, and imports it in the other module, keeping the name exported there                                                             |
| typescript, javascript | `structure/exported-name-collision`                                                                            | `typescript-exported-name-collision`               | aliases one import with `as` to the next free name                                                                                                                                              |
| typescript, javascript | `eslint/nitpicker/no-forwarding-wrapper`                                                                       | `typescript-no-forwarding-wrapper`                 | points callers at the target and deletes the wrapper                                                                                                                                            |
| typescript, javascript | `structure/unused-prop`                                                                                        | `typescript-unused-prop`                           | drops the property from the type and the destructuring                                                                                                                                          |
| typescript, javascript | `structure/unused-option`                                                                                      | `typescript-unused-option`                         | drops the property from the type and the destructuring                                                                                                                                          |
| typescript, javascript | `dead-code/test-only-export`                                                                                   | `typescript-test-only-export`                      | moves the declaration to test support and repoints test imports                                                                                                                                 |
| typescript, javascript | `eslint/nitpicker/no-dev-dependency-in-production`                                                             | `typescript-no-dev-dependency-in-production`       | moves the package from `devDependencies` to `dependencies` with the same range and formatting; reinstall afterwards to refresh the lockfile                                                     |

The installed version is read with `importlib.metadata` in the interpreter the Python checks use. When
it cannot be read, needs a newer Python than the `requires-python` of `pyproject.toml` allows (checked when the
`packaging` module is installed), or `pyproject.toml` has no list to edit, the dependency is left alone and a "Fix
notes:" line names it. Other manifests (`requirements.txt`, `setup.py`, `Pipfile`) are not edited.

`--fix` never commits and never stages a file. The one thing it does to the git index is the untracking
above: `git rm --cached` on the path of a finding of those four rules (the removal stays staged), run
after the `.gitignore` edit succeeds and with literal path matching, so no other index entry changes. A
`committed-private-key` fix untracks the file but is not listed as fixed: a "Fix notes:" line says the
key has to be rotated, because it stays in the history.

A recipe edits a file only when it still holds the bytes the recipe read (a recipe that lists a
file of its own, such as `.gitignore` or `pyproject.toml`, may edit that file as well). A file that changed in the
meantime is left as it is and named in a "Fix notes:" line. When two fixes overlap, the later one is
skipped and planned again on the new text. Recipes repeat until nothing changes, up to three passes,
and a fix still left after that is named in a "Fix notes:" line. A recipe that fails is reported as
a tool error, and the other recipes still run.

The Python recipes run the rule script in the project's Python environment over the file texts, so
they flag what the rules flag and convert the positions to text offsets in UTF-16 units. A recipe
declines, with a "Fix notes:" line, when it cannot prove the rewrite: dynamic or spread arguments,
an existing keyword of the same name, comments inside the edited span, or a logger that is not the
standard library's. Recipes marked review run only when you select their rule.

### Verify the fixes

A recipe can be wrong in a case its author did not foresee. After the fixers have run, `--fix`
checks every recipe that applied a fix:

1. It runs again the analyzers that report the fixed rules, plus the one that compiles or type
   checks the project (`typescript-typecheck` for TypeScript, the build for Java and Kotlin, the
   type checker of the preset for Python). The analyzers are found from the tools they report, and
   they run in the `--quick` profile, so no tests, coverage or mutation run. The findings are
   compared by tool, rule and file with the ones the same analyzers give for the files before the
   fix.
2. A recipe is rolled back when its finding is still there, when it adds a finding in a file it
   touched, or when it adds a compile or type error. A new finding that is only a simplification
   (labelled `simplification` and nothing else, such as `errorprone/UnnecessaryParentheses` after
   a pattern match) does not roll the recipe back: the fix surfaced it, and it is reported as usual.
   A new compile or type error in a file that no recipe touched rolls back every recipe, as
   nitpicker cannot tell which one caused it.
3. A rolled back recipe gets its files back as they were before `--fix`, and a "Fix notes:" line
   names the recipe, its files and the reason: `--fix rolled back <recipe> (<files>): <reason>`.
   Two recipes that touched the same file are rolled back together. A recipe that edits one file at
   a time (every Error Prone and Kotlin source recipe) is judged per file, so only the files it
   broke are rolled back. The other recipes stay applied, and the comparison runs on the tree that
   is left. The files of a rolled back recipe are not
   formatted either, and they are not listed under "Fixed files:" or "Fixed findings:".
4. When nitpicker can tell which fixes of a rolled back file are to blame, it runs the fixers once
   more without them and verifies again, so one bad fix does not undo the other fixes of the file.
   The fixes to blame are the ones of a rule that is still reported, and the ones that edited the
   lines a new finding is reported on (layout changes of a formatter are ignored for this). A
   "Fix notes:" line names each fix that was left out:
   `--fix left out the fix of <file>:<line> <tool>/<rule>: <reason>`.
   The file is rolled back whole, as in step 3, when a new finding sits on a line no fix edited,
   when every fix of the file is to blame, when a recipe that edits several files touched it, or
   when the second verification fails too. The second run happens at most once and only after a
   rollback, and it costs one more fixer run and one more verification.

When no recipe fixed anything, nothing is verified. When the analyzers fail, or none reports the
fixed rules, every fix stays and a "Fix notes:" line says that the fixes were not verified.
Formatters and plain `eslint --fix` output are trusted and are not rolled back by themselves. The one
exception is a suggestion applied with `--rule` (see [ESLint rule fixes](#eslint-rule-fixes)): each file
it changed is verified as the recipe `eslint-suggestion <rules> <file>`, so a type error or a finding of
that rule that is still there rolls the file back. `--fix --dry-run` verifies too, so the plan only lists the fixes that would stay.

`nitpicker --fix --verify full` runs the whole gate instead (the analyzers you selected, tests and
mutation testing included) and uses the same rules. In it a new `tests` finding anywhere rolls
every recipe back too. It takes as long as a normal run.

The TypeScript project recipes read the whole project, not only the changed files, because a rename
or a move has to reach every importer. They use the TypeScript language service of the installed
`typescript` package (`findRenameLocations` and `getEditsForFileRename`) over the file texts the run
read, so planning does not write. Each flags what its rule flags: the recipe runs the rule's own
check on the file. A recipe declines, with a "Fix notes:" line, and leaves the finding when it
cannot prove the rewrite:

- a `import()` or `require()` with a path that is computed, or one that loads the module in a way
  that names its exports at run time (for a default export or a rename);
- a string that names the module path, such as `vi.mock('./file')`;
- a namespace import that is read with a computed key, and a default export that is re-exported as
  a default;
- a target path that is taken, or an importer that `--fix` does not cover;
- a module that `package.json` names as an entry point, that a `.vue`, `.svelte`, `.astro`, `.md` or
  `.mdx` file may import, or that a string names, such as `vi.mock('./greet.js')`;
- a module that another module re-exports as a namespace (`export * as name`);
- a change that would add a compiler error to a file it touches or to a file that imports one of
  them (the plan is checked on a second copy of the project before it is accepted).

The import and duplicate recipes also decline when the new import would add a cycle, or when an
entry point lacks the export and the import is a default or a namespace import. The package recipe
changes `package.json` only, in place, keeping its indentation and key order.

A move or a rename changes the module path that other code, and other repositories, may import, so
all of these recipes are `review`. `dead-code/files` is not a recipe of its own: the knip step above
deletes an unused file when `--fix --rule dead-code/files` selects it, and keeps the file, with a
"Fix notes:" line, when a computed `import()` or a string path could still load it. The other
decisions are in `skills/nitpicker-typescript/SOURCES.md`.

### Fixes in the reports

A new finding that a file-scope recipe of the preset covers carries a `fix` in `new-findings.json`:
`{ recipe, safety, path, sha256, textLength, edits }`. This holds for every preset with recipes
(TypeScript, JavaScript, Java, Kotlin and Python); the Go preset has none. A finding fixed by a
project-scope recipe (a rename, a move, a change in another file), by a formatter, or by ESLint,
ruff, knip or Error Prone themselves has no `fix` field: `--fix --dry-run` shows those. The edits use the engine's
shape (`replace` with `start` and `end` offsets in UTF-16 code units, or `write` of the whole file)
and are only a plan: nitpicker writes no file for them. Apply them only when `path` still has the
`sha256` given. A fix that touches more than one file has `recipe` and `safety` only. When several
findings of one rule sit on one line, each gets its own fix, in the order of their columns; when
the recipe does not give one fix for each of them, none of them gets a `fix`. An analyzer that
already knows the edit may set `fix` on its finding, and nitpicker keeps it.

In `report.sarif` and `report-baseline.sarif`, the result of such a finding has `fixes[]` with
`artifactChanges[].replacements[]`: a `deletedRegion` with `charOffset` and `charLength`, and the
`insertedContent.text`. Editors and code review tools can offer it as one click.

## ESLint rule fixes

With the TypeScript and JavaScript presets, `--fix` also applies the fixes of nitpicker's own ESLint
rules, in the same ESLint step as the rest. A fix is offered only when one rewrite is correct in every
case the rule reports. When nitpicker cannot prove the rewrite is safe (a computed key, a spread, a
dynamic callee, a comment inside the text it would replace, a name that is not in scope), it leaves the
finding as it is. No fix adds a comment.

In the source and test scopes where `nitpicker/no-comments` runs, ESLint's `noInlineConfig` is on, so an
`eslint-disable` comment disables nothing there: the finding under it is live, `--fix` applies its fix,
and `nitpicker/no-comments` removes the comment (with `--fix --rule` and no `no-comments`, the fix applies and the comment stays).

| Rule                                                 | Kind   | What it does                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| ---------------------------------------------------- | ------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `nitpicker/no-comments`                              | safe   | deletes the comment, and its whole line when it is alone on it; keeps JSDoc that carries types                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `nitpicker/preserve-error-cause`                     | safe   | adds `{ cause: error }` to the wrapper call; leaves a catch without a binding                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `nitpicker/structured-catch-logging`                 | safe   | turns `logger.error('message', error)` into `logger.error({ err: error }, 'message')`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `nitpicker/no-unused-dom-environment`                | safe   | changes a `@vitest-environment` or `@jest-environment` directive to `node`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `nitpicker/no-test-retry`                            | safe   | removes the retry option or the `jest.retryTimes` and `this.retries` call                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `nitpicker/bounded-container-teardown`               | safe   | writes `teardownContainer(container)` when that function is in scope                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `nitpicker/container-pause-requires-finally-unpause` | safe   | wraps the work between `pause()` and `unpause()` in `withPausedContainer` when that function is in scope                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `nitpicker/fake-timers-require-restore`              | safe   | adds an `afterEach` that restores the timers, stubbed globals or stubbed environment                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `nitpicker/test-tsconfig-pins-lib-and-types`         | safe   | adds `types: []` and `lib: ['ES2022']` to a literal `compilerOptions`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `nitpicker/hermetic-git-in-tests`                    | safe   | adds `GIT_CONFIG_GLOBAL` and `GIT_CONFIG_NOSYSTEM` to the `env` of the git call and unsets `GIT_` variables inherited through `process.env`                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `nitpicker/no-wasted-collection-step`                | safe   | safe: spread fallbacks and copies, length tests, `flatMap`, `some`; review: `await` in `Promise.all`, `Promise.all([p])`                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `nitpicker/no-accumulating-spread`                   | safe   | safe: `Object.fromEntries`, `map` or `flatMap` for a `reduce` that spreads its accumulator; review: `push` in a loop                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `nitpicker/no-accumulator-concat`                    | safe   | safe: `flatMap` for a `reduce` that concatenates onto its accumulator; review: `push` for `x = x.concat(y)` in a loop                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `nitpicker/require-readable-spacing`                 | safe   | inserts a blank line above the statement, and above a comment attached to it; never removes one                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `nitpicker/no-costly-collection-form`                | review | writes a `Set` for an array used as a set, a `Map` or `Set` built once for a keyed lookup, `reduce` for a sort to an end                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `nitpicker/no-falsy-default`                         | review | writes `??` for `\|\|` or for `x ? x : fallback`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `nitpicker/require-http-timeout`                     | review | adds `signal: AbortSignal.timeout(10000)` to `fetch` and `timeout: 10000` to `axios.<method>`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `nitpicker/require-test-process-timeout`             | review | adds `timeout` (the test declaration ceiling, 10000 ms by default) to `spawnSync`, `execSync` and `execFileSync`                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `nitpicker/no-raised-test-timeout`                   | review | removes the raised timeout so the default applies                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `nitpicker/no-disabled-tls-verification`             | review | removes the option or assignment that turns verification off                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `nitpicker/no-shell-string-command`                  | review | turns a plain command template into an `execFile` call with an argument array, or drops `shell: true`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `nitpicker/reusable-object-per-call`                 | review | moves an `Intl` formatter with literal arguments to a module constant; `DateTimeFormat` only with a literal `timeZone`                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `nitpicker/no-sync-node-api-in-async`                | review | awaits the promise twin of a sync `fs` or `fs-extra` call (`access` for `existsSync`) made directly in an async function                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `nitpicker/unbounded-fan-out`                        | review | adds `{ concurrency: 8 }` to `pMap`; bounds `Promise.all` or `allSettled` over `map` with p-map or p-limit                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `nitpicker/unbounded-reactive-fan-out`               | review | adds a concurrency limit of 8 to `mergeMap`, `flatMap`, `mergeAll` and `merge` with trailing spread; replaces `Infinity`                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `nitpicker/no-io-in-loop`                            | review | batches a per-item TypeORM `findOneBy` or `findOne` (one `In` query) and Prisma `findUnique` or `findFirst` (one `findMany`) per 500 keys before the loop, read back from a `Map`; per-item list lookups (`find`, `findBy`, `findMany`) are grouped by key the same way when the result is only read; a per-key ioredis or node-redis `get` becomes one `mget` or `mGet` per 500 keys; a per-item TypeORM `delete` or `update` with fixed data becomes one statement per 500 keys; an unused TypeORM `insert` or Prisma `create` per item becomes `insert(rows)` or `createMany` per 100 rows |
| `nitpicker/no-whole-rows-for-one-value`              | review | adds a one-field `select` to Prisma `findFirst` and `findUnique` yes or no checks; writes TypeORM `exists` or `existsBy`                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `nitpicker/no-in-memory-query`                       | review | writes `count` or `countBy` for a TypeORM or Prisma find whose `.length` is read; keeps `where` only                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `nitpicker/no-lazy-relation-in-loop`                 | review | adds the lazy relation to the `relations` of the TypeORM `find` that loaded the items; declines `select`, spreads                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `nitpicker/no-multiple-collection-joins`             | review | sets `strategy: select-in` (MikroORM), `relationLoadStrategy: query` (TypeORM) or `separate: true` on hasMany includes                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `nitpicker/no-orm-query-logging`                     | review | turns off query logging, keeping error and warning output, for TypeORM, Sequelize, MikroORM, Prisma and Drizzle                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `nitpicker/no-unindexed-foreign-key`                 | review | adds @Index() (TypeORM) or index: true (MikroORM) to a many-to-one relation; skipped with migration signals                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |

A `safe` rule has an ESLint fix, so `--fix` applies it. A `review` rule changes behaviour on purpose, so it
offers its rewrite as an ESLint suggestion, which plain `--fix` never applies. When a run selects the rule
(`--fix --rule eslint-lint/<rule>`), the fix, or the one suggestion of a `review` rule, is applied to the changed
files, and the other ESLint rules are not fixed in that run. ESLint reruns on the files it changed until no
selected fix applies, at most 10 passes, so fixes whose ranges overlap are all applied; a "Fix notes:" line says when
the cap was hit. Prettier runs after ESLint as usual. Safe fixes assume arrays have no holes, as TypeScript's types do.
A suggestion applied this way is verified like a recipe: for each file the run reports the rules it applied
as `eslint-lint` findings, and [Verify the fixes](#verify-the-fixes) reruns `eslint-lint` and the type check
on the file and rolls it back when a rule's finding is still there or a compile error is new.

`nitpicker/structured-catch-logging` is configured in the logging check, not in the `eslint-lint` check, so
`--fix` also loads the rules of the logging check for the production files it covers. Its fix is applied
like the others; the logging check's other rule, `nitpicker/no-production-console`, has no fix.

### Error Prone fixes

Error Prone suggests a fix for about 370 of its checks. With `--fix` on a Gradle or Maven project,
nitpicker compiles the project once more with the settings the gate compiles with (the init script
on Gradle, the compiler arguments on Maven) plus `-XepPatchChecks` and `-XepPatchLocation`, into a
folder of its own, never in place. Error Prone writes its suggested fixes as a patch. nitpicker
keeps the hunks that touch a line you changed and applies them as checked edits: a hunk whose old
lines are no longer in the file is skipped. Files you did not change stay byte-identical. The step
covers the `.java` files of Java and Kotlin projects. A compile that fails is a `error-prone-fix`
tool error, and the other fixers still run.

A plain `--fix` applies the checks on the safe list: fixes that keep behaviour and match the form
the preset asks for. The other checks are on the review list and run only when a run selects their rule, for example
`errorprone/ClassCanBeStatic`: their fix changes behaviour on purpose, changes a
public signature, or touches several places that must change together. The lists and the reasons
are in `skills/nitpicker-java/SOURCES.md`.

### Fix-only Error Prone checks

PMD ships no fixes. For some of its rules nitpicker ships its own Error Prone checks, in
`languages/java/gradle/errorprone/fix-checks/`. They only fix: the finding still comes from PMD,
and a fix is reported under that rule, for example `pmd/PreserveStackTrace`. nitpicker compiles
them against the pinned Error Prone when it runs the patch compile above, so they cost no extra
compile, and they never run in the gate. Each check edits one file, so none renames a public symbol.

`pmd/UseStandardCharsets`, `pmd/SpringComposedMapping`, `pmd/SpringRestController`,
`pmd/LogStringConcatenation`, `pmd/UseCollectionIsEmpty`, `pmd/SimplifyBooleanReturns`,
`pmd/SimplifiedTernary`, `pmd/SimplifyBooleanExpressions`, `pmd/CollapsibleIfStatements`,
`pmd/UselessStringValueOf` and `spotbugs/DMI_RANDOM_USED_ONLY_ONCE` are on the safe list. The others
(`pmd/LiteralsFirstInComparisons`, `pmd/PreserveStackTrace`, `pmd/SpringConstructorInjection`, `pmd/DetachedTestCase`,
`pmd/RetryInTest`, `pmd/MutationIgnoreMarker`, `pmd/GeneratedOnHandWrittenCode`, `pmd/SpringDataNoSaveInLoop`, `pmd/SpringDataBatchOfOne`, `effects/EntityLoadedForExistence`, `pmd/ListUsedAsSet`, `pmd/LinearLookupInLoop`, `pmd/ReusableObjectPerCall`, `spotbugs/IIL_PREPARE_STATEMENT_IN_LOOP`, `pmd/UseEnumCollections`, `pmd/SortForExtreme`, `pmd/PlainTextRegex`, `pmd/DoNotCallGarbageCollectionExplicitly`) change what the
code does or what the tests measure, so they run only when a run selects their rule. When two
fixes sit within a few lines of each other, Error Prone writes one hunk and nitpicker reports it
under the nearest rule. Each fix reports the lines it edits, so a fix that edits several places,
such as a loop whose saves are collected into one `saveAll` or a field added far from the call that
uses it, is applied whole or not at all, also when only one of its lines changed. A fix nested in
the statement of another fix stays a fix of its own. Which rules have a check, and why the others do not, is in
`skills/nitpicker-java/SOURCES.md`.

## Java preset

Set `"preset": "java"` in `nitpicker.config.json` to gate a Gradle or Maven project the same way: PMD,
SpotBugs (with the find-sec-bugs security detectors), Error Prone (with NullAway), google-java-format and JaCoCo run on the merge base and on head (through
`languages/java/gradle/nitpicker.init.gradle`, shipped in this package; the consumer build is not edited), and only
new enforceable findings fail. Exit codes, console summary, `new-findings.json`, `report.sarif`
and `report.junit.xml` are the same as for TypeScript. If Gradle fails on either snapshot, the
failure is reported as a `java/gradle-failure` tool error (exit 2 when there are no new findings), never thrown;
failing tests on the head are a `java/tests-failed` tool error instead (exit 1). A head that does not compile
reports each javac or Error Prone error as a `build/compile-error` finding at its file and line (exit 1),
plus a `java/compile-failed-skipped` notice that the other checks did not run; a base that does not
compile stays a `gradle-failure` or `maven-failure` tool error. The tool error keeps the cause (the
compiler errors and the innermost lines of Gradle's "What went wrong") and ends with the path of the full
build log, `logs/<preset>-<base|head>-gradle.log` in the report folder, which the next run clears.
An error in nitpicker's own Java analyzer code, not in the build, is a `java/internal-error` tool error
instead (see "An analyzer crashes" in the troubleshooting page).
A project whose root has a `pom.xml` and no Gradle build file (or both, with `mvnw` and no `gradlew`,
or `"java": { "buildTool": "maven" }` in the config) is built with Maven 3.6.3 or newer instead, with the same tools, versions and findings, one module
at a time (findings carry the module path); a Maven failure is a `java/maven-failure` tool error
naming the cause, and a failing test on the head is a `tests/tests-failed` one for its module (exit 1;
the other checks still run; a base whose tests fail is a note, see "A base whose tests fail"). Maven runs through `mvnw` when the project has
one, else `mvn` from the PATH; `NITPICKER_MAVEN=<command>` overrides both. See
[Maven builds](java-preset/maven-builds.md).

With `--fix`, the changed `.java` files are rewritten with the formatter the gate checks them
with, the one the run names under "Following this project's conventions": google-java-format
1.35.0 (`--aosp` for the 4-space style) or palantir-java-format 2.90.0, or the release a Spotless
step pins (`palantirJavaFormat("2.90.0")`, with its `formatJavadoc` and `reflowLongStrings` options;
see the [Java preset style notes](java-preset/style.md)). The convention is `"none"` when
`conventions` pins `"java.formatter"` to it, and also when nitpicker detects it: an Eclipse or
Prettier formatter step in Spotless, build files that contradict each other, measured evidence that
the code follows no supported formatter, or no formatter signal at all (no build file names one and
the Java files give no decisive vote). Then no Java file is rewritten and the run prints a "Fix
notes:" line saying so and how to pin a formatter. `--fix` does not run Spotless or fmt-maven-plugin: license
headers, import order and a formatter version other than the pinned one stay with the project's own
task.

Only the files the gate's format check covers are rewritten: files in a module's source sets (the
conventional `src/<set>/java` and `src/<set>/kotlin` folders and the source directories the build
files declare), the same rule as the "outside the build's source sets" notice. Build scripts,
folders such as `tools/` or `src/test/resources`, build output and generated sources are left
alone. A file that is not UTF-8 text is left as it is, with a "Fix notes:" line. The formatter jars
are resolved through a small build nitpicker writes under `~/.cache/nitpicker` (Maven: the same
tool cache the gate uses; Gradle: a throwaway build run with the project's wrapper or `gradle`, so
the project's build is never evaluated and does not have to compile), and reused on later runs while
the jars exist. Maven resolves them through your `settings.xml`, mirrors included. The Gradle build
copies the repositories the project declares (the `dependencyResolutionManagement` repositories of
`settings.gradle(.kts)`, and the top-level, `allprojects` or `subprojects` repositories of the root
`build.gradle(.kts)`) and the project's `gradle.properties`, so a company mirror and its credential
properties apply; with no declared repository it uses Maven Central. Your Gradle user home
(`~/.gradle/gradle.properties`, `~/.gradle/init.d`) applies as for any build. When resolution fails,
the tool error names the build and the files its repositories came from.

Needs Java 21. Gradle is run through the project's own wrapper (`gradlew`, `gradlew.bat` on Windows) when the
project root has one (run with `sh` when it is not executable), else `gradle` from the PATH; `NITPICKER_GRADLE=<command>` overrides both.
Config keys with this preset: `base`, `disable` (`"mutation"` turns PIT off on the base and the head, for a project whose PIT run is too slow; see [PIT fails or times out](troubleshooting.md#pit-fails-or-times-out)), `java` (`buildTool`), `analyzers`, `analyzerTimeoutMinutes`, and the keys shared with the other
presets, `thresholds` (`crapLimit`, `fileLines`, `testFileLines`, `folderFiles`, `folderDepth`,
`classMethods`, `classFields`, `inheritanceDepth`, `unitTestSeconds` and `integrationTestSeconds`),
`exclude` (findings under the globs are dropped; a duplicate is dropped when a glob matches either file of the pair), `duplicates` (the folders the duplicate scan skips), `exceptions`, `legacyInventory`, `conventions`, `spring` (role mappings for the Spring architecture rules) and `history` (see [Change history](#change-history)).
A Java exception names the finding as printed, `<tool>/<rule>` (for example
`pmd/UnusedPrivateField`), or a size rule (`file-lines-limit`,
`line-length-limit`, `folder-files-limit`, `folder-depth-limit`, `class-methods-limit`,
`class-fields-limit`, `inheritance-depth-limit`) or `slow-test` (`test-runtime/slow-test` is read as the same rule), and drops it under its `paths` on both snapshots. The
inventory has the same format as
the TypeScript one, `{ "sites": [{ "file", "rule", "source", "count" }] }`, where `source` is the
finding's `identity` as printed in `new-findings.json`: up to `count` occurrences of that site are
baselined, and raising a `count` (or adding a site) on head over the base fails as
`baseline-expansion`. `react` and `i18n` describe React and message libraries, have no Java meaning, and stay a config
error with this preset. `layout` takes `sharedRoots` and `featureRoots`, which `shared-used-by-one-feature` and `archunit/contract-infrastructure-type` read (see
[Reuse rules](java-preset/reuse-rules.md)); its TypeScript source-folder keys are an error.
`testConsole.allow` applies to the console output of the JUnit tests. `tools` takes `pmd`, `checkstyle`, `spotbugs`, `errorprone` and `pit`; see
[Your project's tool configs](#your-projects-tool-configs). `exceptions` takes a finding as printed
(`pmd/UnusedPrivateField`) or a rule nitpicker adds; see
[Exceptions for rules nitpicker adds](#exceptions-for-rules-nitpicker-adds). Details:
[java-preset.md](java-preset.md).

Troubleshooting: the failures this preset meets are listed in the
[Java preset guide](java-preset/troubleshooting.md).

## Kotlin preset

Set `"preset": "kotlin"` for a Gradle project with Kotlin JVM modules or a Maven project that applies
`kotlin-maven-plugin`, including modules that mix Java and Kotlin. Kotlin Multiplatform and Android modules of a Gradle
build get the source checks, the format check and, for a Multiplatform JVM target, detekt, the kotlinc lint, tests,
coverage, CRAP and mutation testing (see [Known limits](kotlin-preset/known-limits.md)). The build tool is detected, as for
the Java preset, and `"java": { "buildTool": "maven" | "gradle" }` picks one when both exist. It runs everything the Java preset runs on the Java sources, plus detekt and a
format check (ktlint or ktfmt, whichever the project uses, and none for a project that uses
neither; `"kotlin": { "formatter": "ktfmt" }` overrides the detection) on the Kotlin sources,
JaCoCo coverage and changed-branch coverage for both (a changed Kotlin branch that no test takes
fails; a line the compiler generated branches for is ignored), and the structure limits, CRAP,
duplicates and package stability checks on Kotlin code. PIT also mutates the Kotlin classes and
their new surviving or uncovered mutants fail like Java ones, after a filter that leaves out the
mutants of code the Kotlin compiler generated (the PSI program that reads the Kotlin sources writes
the facts the filter needs). The project's
detekt config is found in the usual places or set with `"kotlin": { "detektConfig": "path" }`. Config keys, Gradle
or Maven requirements, exit codes and the Gradle-failure or Maven-failure tool error are those of the Java preset, with the
analyzer named `kotlin`. Details: [kotlin-preset.md](kotlin-preset.md).

With `--fix`, the changed `.kt` files in the build's source sets are rewritten with the formatter the
check uses, the pinned ktlint 1.8.0 or ktfmt 0.64 with the same style and `.editorconfig` handling,
under the same scope rules as Java files (build scripts such as `build.gradle.kts`, which the check
does not cover, are left alone). A file the formatter cannot parse is left as it is and named in a
"Fix notes:" line; the other files are still formatted. When no Kotlin formatter is found, the run
prints a "Fix notes:" line saying so. In a file that already failed the check on the base, ktlint
reports each unformatted line, so the gate flags the lines your change touched: there `--fix` keeps
only the ktlint changes that meet a changed line (and the lines they move, such as a sorted import)
and leaves the rest of the file as it was. ktfmt and the Java formatters check whole files, so such
a file is left as it is. A file with CRLF line endings keeps them, although ktlint writes LF.

The preset also narrows Kotlin to one way of writing the common many-ways spots, with detekt rules
of its own that the project's detekt config cannot switch off: `!!` and unsafe casts of nullable
values, the scope functions `run`, `with` and `also` (`let` and `apply` stay), `GlobalScope` and
`runBlocking`, a broad `catch` of `Exception` or `Throwable` (`TooGenericExceptionCaught`), and plain
classes that only hold data. Every message names the allowed form. Test sources are linted by detekt,
ktlint and ktfmt like the main sources, and these rules apply in them too.
A project's own `ForbiddenMethodCall.methods` entries in its `detekt.yml` (for example
`java.lang.Thread.sleep`) are added to the preset's four calls and never replace them; an entry that is not a
method name with an optional parameter list is ignored. `init` blocks, lambdas and property initializers that
branch are measured like functions, under the names `Class.<init>`, `Class.function.<lambda>` and `Class.property`;
a legacy one that is over a limit is held like any function, and a project that must keep one drops its
file with `exclude`.
Inline `@Suppress` of any detekt or ktlint rule fails (Kotlin compiler warnings may be suppressed). Where a rule flags legitimate code, add an `exceptions`
entry with the same shape as TypeScript's, for example
`{ "rule": "detekt.style.ForbiddenMethodCall", "paths": ["src/main/kotlin/app/Main.kt"], "reason": "The entry point blocks on its coroutine." }`.

Troubleshooting: the failures this preset meets are listed in the
[Kotlin preset guide](kotlin-preset/troubleshooting.md).

## Go preset

Set `"preset": "go"` for a Go module (`go.mod` at the project root). It needs Go on the `PATH` and
runs the project's own toolchain: a format check with the formatter the project uses (gofmt,
gofumpt or goimports, detected from `go.mod` tool directives and the golangci-lint config, or set
with `"go": { "formatters": ["gofumpt"] }`; gofmt when there is no signal), `go vet` (compile
errors are `build/compile-error` findings, vet diagnostics `vet/<analyzer>`), `go test -json` over
every package (failing tests are a tool error, plus `no-tests-ran` and the shared slow-test
limits), changed-branch coverage and CRAP from the test run's coverage profile, mutation testing
of the changed lines (the `mutation` analyzer, which `"disable": ["mutation"]` turns off), the
structure, type, file and folder limits from a small `go/ast` program that ships with nitpicker,
duplicate code (jscpd and the renamed-clone pass), package stability direction,
`shared-used-by-one-feature` and `test-only-export` over the same program's facts, unreachable
functions (`deadcode`, for a module with a `main` package) and `go mod tidy -diff` for unused and
unlisted requirements. Tools nitpicker pins (gofumpt, goimports, deadcode) are built once into
`~/.cache/nitpicker`; a `tool` directive in the project's `go.mod` for the same tool wins.
Build tags for the tests go in `"go": { "buildTags": ["integration"] }`. Exceptions name a finding
as printed, `{ "rule": "vet/printf", "paths": ["shop/label.go"], "reason": "..." }`, or a shared
rule. Details: [go-preset.md](go-preset.md).

Troubleshooting: the failures this preset meets are listed in the
[Go preset guide](go-preset/troubleshooting.md).

## Rust preset

Set `"preset": "rust"` for a Cargo package or workspace (`Cargo.toml` at the project root). It runs
the project's own toolchain (`cargo`, `cargo clippy` and `cargo fmt` must work in the project
folder; a `rust-toolchain.toml` picks the version) and installs nothing. One analyzer, `rust`, runs
`cargo fmt --check` with the project's `rustfmt.toml` (`rustfmt/format`), then one `cargo clippy
--all-targets` build whose compile errors are `build/compile-error` findings, whose compiler
warnings are `rustc/<lint>` and whose lints are `clippy/<lint>`: `clippy::all` and
`clippy::pedantic` minus the lints that [the Rust preset](rust-preset.md#pedantic-lints-turned-off)
lists as off, plus the restriction lints that pick one way (`unwrap_used` and `expect_used` outside
tests, `let_underscore_must_use`, `dbg_macro`, `todo`, `print_stdout` and `print_stderr` outside
entry points, `mem_forget`, `allow_attributes_without_reason`). The shared file, line and folder
limits apply; lines of `#[cfg(test)]` modules and `#[test]` functions do not count toward a file's
300 production lines. A second analyzer, `rust-tests`, runs the tests once under cargo-llvm-cov
(with cargo-nextest when it is installed, which also times each test): failing tests, the coverage
gate (branches on a nightly toolchain, code regions on stable) and CRAP. `mutation` runs `cargo
mutants --in-diff` on the changed lines, and `rust-dependencies` runs cargo-deny (advisories, yanked
crates, git and unknown registry sources, duplicate versions; the project's own `deny.toml` wins)
and cargo-machete (`dependencies/unused-dependency`). These cargo tools are not bundled; a missing
one is a tool error that names its install command. Exceptions name a finding as printed, `{ "rule":
"clippy/unwrap_used", "paths": ["src/cli.rs"], "reason": "..." }` or `cargo-deny/<code>`, or a
shared rule. Details, and the lint list with a reason for each: [rust-preset.md](rust-preset.md).

## JavaScript preset

Set `"preset": "javascript"` to gate a project of plain `.js`, `.mjs` and `.cjs` files with the same
checks, rules and exit codes as the TypeScript preset; the keys `layout`, `exceptions` and `tools` work the same.
It is never applied unless declared: `nitpicker init` writes it for a project with JavaScript sources and no
TypeScript, and a run without a preset on such a project prints a hint to stderr. CI needs what the TypeScript preset needs
([nitpicker in CI](ci.md#toolchains-by-preset)). Types are written as JSDoc and checked by TypeScript with `allowJs` and
`checkJs`: nitpicker generates the tsconfig, layered over your `tsconfig.json` or `jsconfig.json` when you
have one. `typescript` and the project's test runner (Vitest with `@vitest/coverage-v8`, Jest,
`node:test` or Mocha) are peers as for TypeScript.

The `$schema` line of [Editor support](#editor-support) offers this preset's keys only: it flags
`i18n` and the class thresholds that only Java, Kotlin and Python take, and accepts the
JavaScript conventions.

What the preset does not support:

- **Test runner.** Both presets run and lint the tests with the project's runner: Vitest, Jest,
  `node:test` or Mocha (coverage, CRAP, mutation, console output and the test lint rules).
- **CommonJS tests.** Production code may be CommonJS. A Vitest test file must `import` Vitest,
  because `require('vitest')` fails at run time, so import `.cjs` production code from an ESM test,
  as the fixture does. Jest, `node:test` and Mocha run CommonJS tests as they are.
- **`.tsx`.** No analyzer reads a `.tsx` file in a JavaScript project, so one under the source or test
  roots is a config error (exit 2) rather than a green gate that checks nothing. Use the TypeScript
  preset, or list those files in `exclude`. `.jsx` files are part of the project, and a project with
  `react` in `dependencies` or `devDependencies` (or `"react": { "enabled": true }`) gets the same
  [React](#react) rule scope as a TypeScript one, with the same `react` keys. The one React rule that needs
  type information stays off: `react-x/no-leaked-conditional-rendering`. JSX event handlers get the
  same relaxed `@typescript-eslint/no-confusing-void-expression` and `no-misused-promises` options as in
  TypeScript.

TypeScript files are part of a JavaScript project, so a project can migrate one file at a time:
`.ts`, `.mts` and `.cts` files get the full TypeScript rules of the strict preset (`as`, `enum` and
`interface` stay banned there) and are checked by Prettier, jscpd and the other analyzers like `.js`
files. A directory must not hold `x.js` and `x.ts` side by side: TypeScript drops the `.js` from the project.

Rules that police TypeScript syntax become their JSDoc form in `.js`, `.mjs` and `.cjs` files; every other
rule is identical:

| TypeScript rule                             | JavaScript preset                                                                                                                                                                                                      |
| ------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| no `as`, `<T>value`, `!`                    | no JSDoc cast `/** @type {T} */ (value)` (`@type {const}` is allowed); there is no `!`                                                                                                                                 |
| no `any`                                    | no `any`, `*` or a bare `?` in a JSDoc type                                                                                                                                                                            |
| no `null`                                   | no `null` literal, and no `null`, `?T` or `T?` in a JSDoc type                                                                                                                                                         |
| no `enum`, `namespace`, `interface`         | not expressible; a JSDoc tag outside the list below is an error                                                                                                                                                        |
| no `unknown` in parameter or property types | no `unknown` in `@param`, `@property` or `@prop`, and none inside an object type or function parameter of `@returns`, `@return`, `@type`, `@typedef`, `@satisfies` or `@this`                                          |
| no handwritten type guard                   | no `@returns {x is T}` or `asserts`                                                                                                                                                                                    |
| no comments                                 | JSDoc holds types only, with no prose: `@param`, `@property` (`@prop`), `@typedef`, `@returns` (`@return`), `@type`, `@satisfies`, `@extends` (`@augments`), `@this`, `@callback`, `@template`, `@import`, `@overload` |
| `import type`, `type` over `interface`      | dropped (no such syntax)                                                                                                                                                                                               |
| no `require()`                              | allowed: `@typescript-eslint/no-require-imports` is dropped, and `test-must-use-production-runtime` counts a `require()` of production code                                                                            |
| no property assignment in `domain/`         | `module.exports = ...`, `module.exports.x = ...` and `exports.x = ...` are allowed                                                                                                                                     |
| module load effects                         | `module.exports = ...` and `exports.x = ...` are not effects                                                                                                                                                           |

A JSDoc tag or form the rules reject (`@throws`, `@private`, a `?T` from a legacy API) is reported with the
exception route: an entry for `nitpicker/no-comments` in `exceptions` lifts the JSDoc checks for the
paths it names, together with everything else that rule reports there (prose comments and coverage or
mutation ignore comments), so keep its `paths` narrow. In `domain/`, destructure a `require()` (`const { basename } = require('node:path')`):
the module object itself is a mutable value.

The code rules (`const`, `for...of`, named exports, no recursion, the layout and the `domain/` and
`adapters/` rules) apply as written in [The strict preset](#the-strict-preset), with `.js`, `.mjs` and `.cjs`
in place of `.ts`: a component's public file is `index.js`, `index.mjs` or `index.cjs` (or `index.ts` while
migrating), the composition root is `composition-root.mjs` (or `main`/`server`), and Prettier, duplicates,
dead-code and `--fix` cover all of them. `no-var`, `prefer-const`, `prefer-rest-params` and `prefer-spread`
are enforced, which typescript-eslint turns on only for TypeScript files. A small project that follows all of
this is kept in `languages/javascript/preset/fixtures/js-clean`, and its tests assert that `nitpicker --all`
reports no enforceable findings for it.

CRAP is measured on `.js`, `.mjs`, `.cjs`, `.ts`, `.mts` and `.cts` files, the same way as on TypeScript ones.

Troubleshooting: the failures this preset meets are listed in the
[TypeScript and JavaScript preset guide](typescript-strict-preset/troubleshooting.md).

## Python preset

Set `"preset": "python"` in `nitpicker.config.json` to gate a Python project the same way: ruff, a
format check (ruff format or black, whichever the project uses), a strict type check (mypy or
pyright or basedpyright, whichever the project uses), a few small checks of nitpicker's own, the test suite under
coverage.py, function size limits (lines, statements, control nesting, parameters) and the CRAP
score (cyclomatic complexity computed from Python's own syntax tree, plus per-function coverage; nothing extra to install) run on the merge base and on head, inside the project's own environment, and only new
enforceable findings fail. Exit codes, console summary, `new-findings.json`, `report.sarif` and
`report.junit.xml` are the same as for TypeScript. If a tool fails on either snapshot (no
environment, failing tests, a crashing tool; failing tests on the base alone are only a note, see
[A base whose tests fail](#a-base-whose-tests-fail)), the failure is reported as a tool error of the
analyzer that ran it, never thrown: `python` for `ruff-failed`, `format-failed`, `tests-failed`,
`coverage-failed`, `types-failed`, `rules-failed`, `structure-failed`, `test-runtime-failed`, `design-failed` or a plain one when the environment is missing, and `mutation` for
`mutation-failed` (exit 2 when there are no new findings; failing head tests exit 1). A mutation failure keeps the lint,
format and coverage findings, and mutation testing is skipped when the `python` analyzer had a tool
error.

`--fix` runs inside that environment, on the changed `.py`, `.pyi` and `.ipynb` files, the files
the gate's ruff and format checks cover: `ruff check --fix` with nitpicker's selected rules and
ruff's safe fixes, one file at a time over stdin so that nitpicker writes the result the same safe
way it writes formatter output, then the formatter the run names (ruff format or black) with the
options of the "Format with ..." command. `ruff check --fix` honours `# noqa` comments, so code you suppressed is
never deleted (the gate's check ignores them, but only on the lines you change). Like ESLint on
TypeScript, it fixes the whole changed file, not only the changed lines. Notebooks go to Black too,
which formats them, as the gate checks them, only when its `jupyter` extra (`black[jupyter]`) is
installed; without it a "Fix notes:" line names the notebooks it skipped. A file that does not
parse, or is not UTF-8 text, is left as it is, and a file that already failed the format check on
the base is not reformatted (Python indentation is code, so nitpicker does not format parts of it).
A fixer that fails is reported as a tool error that names the missing or failing binary.

The environment is detected: `uv.lock` (also the one of a uv workspace above a member) runs the
tools with `uv run --no-sync`, `poetry.lock` uses the environment poetry reports, a `Pipfile` the one `pipenv --venv` reports,
`[tool.hatch.envs]` in `pyproject.toml` (or a `hatch.toml`) the one `hatch env find` reports,
an `environment.yml` its `prefix` or the conda environment `conda env list` finds under its
`name`, a `.venv/` directory is used as is, otherwise (an activated conda environment included) the tools come from the `PATH`; `python.environment` can also be
an absolute virtualenv directory. The environment has to exist already (`uv sync`, `poetry install`, or your CI's
install step) and needs `coverage`, a type checker (`mypy`, `pyright` or `basedpyright`) and the project's test runner (pytest, Django or nose2), and `mutmut` and `pytest` unless mutation is disabled (mutmut runs every suite with pytest, which also runs `unittest` and nose2 tests; a Django project also needs `pytest-django`); `ruff` (or `black`) may come
from the `PATH`. The base snapshot runs against the same environment with its own sources first on
`PYTHONPATH`, so an editable install does not make base tests exercise head code.

Mutation testing is the `mutation` analyzer and runs mutmut 3.x after the `python` analyzer: a new
surviving or uncovered mutant fails (`mutant-survived`, `mutant-nocoverage`), there is no score
gate, and mutants that survived on the base stay baselined. `"disable": ["mutation"]` turns it off
(disabling `python` turns `mutation` off too, because `mutation` depends on it), and it is also what to do
when mutmut cannot be installed. A project's own `[tool.mutmut]` is used as it is; without one
nitpicker mutates the source roots, skipping test files and the `exclude` globs. A mutant that no
test can tell from the original (an equivalent mutant) is lifted with an `exceptions` entry
for `mutant-survived` and the `function` (the message prints it), or by listing the path in `exclude`, which drops its findings; code hidden
with `# pragma: no mutate` or a `do_not_mutate` in your `[tool.mutmut]` is reported as
`mutant-ignored`, whatever `tools.mutmut` says. mutmut needs
`fork`, so on native Windows the analyzer is skipped with a note: run nitpicker in WSL. Add
`mutants/` to your ignore file. See [python-preset.md](python-preset.md).

Config keys with this preset: `base`, `disable` (`python` and `mutation` are the analyzer names), `analyzers`, `analyzerTimeoutMinutes`, `thresholds` (`crapLimit`), `exclude` (findings
under the globs are dropped), `legacyInventory` (same format as the Java one; `source` is the
finding's `identity`), `history` (see [Change history](#change-history)) and `python`, whose keys all override a detection: `environment` (`"uv"`,
`"poetry"`, `"path"` or a virtualenv directory in the project), `formatter` (`"ruff"` or
`"black"`), `testRunner` (`"pytest"`, `"unittest"`, `"django"` for `manage.py test` or `"nose2"`; detected from the project),
`typeChecker` (`"mypy"`, `"pyright"` or `"basedpyright"`), `importLinter` (`true` or `false`; by default the import-linter
contracts run when the project configures them) and `sourceRoots` (default `src`, else the top-level
packages). The gate also reports new duplicates (`duplicates/duplicate-clone`), package coupling
(`coupling/stability-direction`; an import under `if TYPE_CHECKING:` is never the reported dependency, though it still counts toward instability), package and module cycles (`coupling/package-cycle`, `coupling/no-production-cycles`), imports from outside the source roots (`coupling/no-import-outside-roots`), the feature folder rules (`coupling/feature-internal-import`, `coupling/shared-imports-feature`, `coupling/feature-cycle`, `coupling/shared-used-by-one-feature`; see [Feature folders](python-preset/feature-folders.md)) and broken import-linter contracts (`import-linter/contract-broken`);
their messages name the file to add to `exclude` when the repetition or dependency is intended (a duplicate names both files of the pair, and an `exclude` or exception that matches either one lifts it, so excluding an old or generated file also hides a clone between it and a new file).
`testConsole` is the allowlist of `test-console-output`, which the Python preset runs on what its tests print
(see [the Python preset](python-preset/new-console-output-from-tests.md)); `layout` takes only `sharedRoots` and
`featureRoots`, for the feature folder rules the preset runs (see [the Python preset](python-preset/feature-folders.md)). The top-level `exceptions` is accepted only for
the file and size limits, the function rules, `unused-option`, the
[dependency and repository checks](#dependency-and-repository-checks) and the shared fact rules the preset reports
(see [the Python preset](python-preset/configuration.md#exceptions) for the list).

The one-way rules (pathlib, f-strings, no mutable defaults, no bare `except`, no `except` that only passes, continues, returns or assigns a constant, no `contextlib.suppress(Exception)`, no
`import *`, logging instead of `print` with the logger the project declares, frozen dataclasses,
the project's validation library (pydantic by default) only in `adapters/`, enums
instead of string constants, a caught exception passed to the logger, and an assertion in every test) and the strict type check name the allowed form in every failure
message. Inline `# type: ignore`, `# noqa`, `# pyright: ignore` and `# fmt: off` are findings themselves, and so are `@no_type_check`, `if not TYPE_CHECKING:` and a `.pyi` beside its `.py`. A project's own mypy, pyright or basedpyright config cannot weaken the check unless `tools.mypy` or `tools.pyright` lists `"project"`. The way out of a finding that flags legitimate code (including a comment, with the rule `no-inline-suppression`) is `python.exceptions`; a rule id that nitpicker does not report is a config error. Code
that is legitimately outside a rule is lifted with `python.exceptions`, the Python counterpart of
`exceptions` and of the same shape (`rule`, `paths`, `reason`, all required):

```json
{
  "preset": "python",
  "python": {
    "exceptions": [
      {
        "rule": "PERF203",
        "paths": ["src/importers/**"],
        "reason": "Each row is validated on its own and a bad row must not stop the rest."
      }
    ]
  }
}
```

`rule` is the id printed in the finding; `exclude` drops every finding under a path instead. The rules most likely to flag code that is right for its place are `PERF203` (`try` in a loop) and `F401` (an `__init__.py` that re-exports). A command-line tool writes through a `TextIO` parameter that its entry point fills with `sys.stdout`, so it needs no exception for `print`. Inline `# pragma: no cover` and `# pragma: no branch` are not honored either. Changed-branch coverage (`coverage-py`, from the branch data of the same coverage.py
run) fails an untested branch on a changed line, as for Java: `if`, `while`, `for` and `match`
arms are judged, an untested `except` handler is not. Of the project's own coverage configuration
only `concurrency`, `patch` and `plugins`, which the run needs, are read until `tools.coverage` opts it in (see
[Type checker and mutation configs](#type-checker-and-mutation-configs-python-preset)): nitpicker's
rcfile measures branches, skips test files and excludes only
`if TYPE_CHECKING:`, `if __name__ == "__main__":`, `@overload`, `raise NotImplementedError`, a
function whose body is `...` right after the colon of its signature (`Protocol` and abstract method
stubs) and a `case _:` arm whose only statement is `assert_never(subject)` on the next line. A
`match` over every member of an enum or union ends with that arm: without it, the jump out of the
`match` when no case matches is an untaken branch. An `assert_never` anywhere else is counted.
A branch that cannot be tested is accepted for one function with an `exceptions` entry for `changed-branch-coverage` that names the function, which keeps every other finding of the file (see [Exceptions for rules nitpicker adds](#exceptions-for-rules-nitpicker-adds)); `exclude` lifts the whole file. A change that leaves the project with no test at all fails as `python/no-tests-ran`. Details: [python-preset.md](python-preset.md).

Troubleshooting: the failures this preset meets are listed in the
[Python preset guide](python-preset/troubleshooting.md).

## The strict preset

The `typescript` preset is strict, and it is the only TypeScript preset: there is no lax mode and no
`preset: "strict"` value. It allows one way to write each construct and fails every other with a
message that names the allowed form. Existing violations are baselined by the differential gate;
new and touched code must comply.

- **Everywhere in production code**: `type`, never `interface` (except in `declare module` and
  `declare global` augmentations and global declaration files without imports or exports); no
  `enum` or `namespace`; classes only as `Error` subclasses; named functions use the `function`
  keyword (arrow functions only as callbacks); named exports only (config files and
  `declare module` blocks may default-export); early returns, no `else` after a
  branch that always leaves (report-only after `throw`, `continue` and `break`), no nested ternaries; `switch` over a union handles every case; no `as` (except
  `as const`), `any`, non-null `!`, `<Type>value`, or `null` (except strict comparison and
  as an object field or array element in the data passed to `JSON.stringify`, or its replacer); no comments except doc comments on exported API, no inline lint disables, no `@ts-ignore`,
  `@ts-expect-error` or `@ts-nocheck`; `for...of` is the only loop (no `for(;;)`, `for...in`,
  `while`, `do...while` or `forEach`), no growing accumulator spread into its own next value
  (`xs.reduce((acc, x) => ({ ...acc, [x.id]: x }), {})` or `out = [...out, x]` in a loop: build the
  result in one pass with `Object.fromEntries`, `new Map`, `flatMap` or `map`, or `Object.groupBy`
  with `lib` `ES2024`; a fixed-key object or a literal `.slice` bound is not reported),
  `async`/`await` with no `.then()/.catch()/.finally()` chains
  and no floating promises, and `===`/`!==` only. Config files are exempt from the loop and chain
  bans.
- **Tests** follow the same construct bans: `for...of` is the only loop (use `it.each` for one test
  per case), no `forEach`, no `.then()/.catch()/.finally()` chains, and no `as` (except `as const`)
  or `<Type>value`. `nitpicker/no-assertion-in-loop` rejects an assertion inside any loop or
  iterating callback of a test (also in a same-file helper that a test calls), because an empty
  collection passes without asserting: assert the whole collection, write a parameterized test, or
  use the loop only to build data. A loop that always runs at least once (a `for` with a literal
  start and bound, `Array.from({ length: 3 })` or `do ... while`) is not reported.
  `nitpicker/no-partial-output-assertion` also rejects `toMatchObject` and
  `expect.objectContaining`, `expect.stringContaining` and `expect.arrayContaining` inside
  `toEqual`/`toStrictEqual`, `toMatch` with a string or an unanchored pattern, and the same
  fragments under `node:test` and Chai (`assert.ok(text.includes('x'))`,
  `assert.partialDeepStrictEqual`, `expect(x).to.include('x')`, `containSubset`): assert the whole
  value. Assertions must pin the value: `toBeDefined`, `toBeTruthy`, `toBeFalsy`, `not.toBeNull`,
  `not.toBeUndefined`, a bare `toHaveBeenCalled()`, `toThrow()` without a message and `expect(true)`
  are rejected, and so are their spellings `nitpicker/no-weak-assertion` finds: `not.toBe(null)`, a
  length checked only to be above 0, and `toHaveBeenCalledWith` given only `expect.anything()` or
  `expect.any(Type)`. Tests do not use inline lint disables, `@ts-*` or coverage and mutation ignore
  comments; keep no mutable `let` shared between tests; write `it.each` instead of three copies of a
  test; restore fake timers in `afterEach`; leave out `it.todo`, `fails`, `skipIf(true)`, the real
  clock and `Math.random`, and the network in unit tests. A file that defines tests but is not named
  `*.test.*` never runs, and a setup file may not import production code.
- **Layout**: features live in `src/main/features/<name>/` and are imported only through their
  `index.ts`; shared code does not import features; features do not import the composition root
  (`src/main/composition-root.ts`); no import cycles; objects are constructed only in the
  composition root, which only wires features and has no `if`, `?:`, `switch`, `??` or `?.`; no
  module-level `let`.
- **`features/<name>/domain/`** is pure: `const` only, no mutation, readonly types, no loops,
  `forEach`, `reduceRight` or `reduce` without an initial value (use `map`, `filter`, `flatMap`,
  `reduce` with an initial value, `Object.fromEntries`, `Object.groupBy`), no
  classes, no `throw` (return a discriminated union), no `unknown` in parameter or property types
  (it receives parsed, typed values), and no imports of `adapters/`,
  Node I/O, network or database clients, loggers or module state.
- **`features/<name>/adapters/`** does the I/O: throw only `Error` subclasses that keep `cause`, no
  silent catch (rethrow with `{ cause }` or return the caught value in the failure result), and
  parse untrusted input once at the boundary with a schema library, validating every field
  (no `z.unknown()` or `z.any()` fields in `z.object`). The library is the one in your
  `package.json` (zod, valibot, yup, joi, io-ts, arktype, class-validator, ajv, typebox,
  superstruct, runtypes, typia, effect or valita); with none installed the messages name
  [zod](https://zod.dev), an expectation of the preset, not a dependency of nitpicker. The
  catch-logging rule follows the project's logger the same way. See
  [Libraries follow the project](typescript-strict-preset/inside-adapters.md#libraries-follow-the-project).
- **All production code** has no recursion: a function that calls itself is flagged (use `map`,
  `flatMap` and friends, or a `for...of` loop for a retry outside `domain/`).
- **Touched code**: a strict-rule finding that exists on the base stays baselined while its file's
  edited lines are elsewhere. When a change edits the line a strict-rule finding sits on, or adds
  the file, the finding counts as new and fails the run, and its message says so (the base already
  had it; leave the line as it was, or bring it up to the rule). A line whose only change is what
  a formatter does (whitespace, line breaks, quote style, trailing commas, semicolons), or that git
  shows as deleted and re-added because code was inserted above it, is not an edited line; a
  reformat into another form (an added or removed bracket pair) still is. When
  several findings share a message in a file, the one on the added or edited line is the new one.
  Pure renames and moves stay baselined.
  Findings of descriptive metrics (CRAP, duplication, coupling) keep their delta logic.
  Prettier works the same way: it reports one finding per unformatted region, located at the
  region's first line, so a legacy unformatted file stays baselined until a change edits a line
  inside such a region. An unformatted new file or newly unformatted lines fail the run.
- **Exceptions**: a team that cannot adopt a rule yet adds an entry to `exceptions` in
  `nitpicker.config.json`. It is the only way out; inline disables are errors. Because
  `no-restricted-syntax` is one rule, an exception for it lifts all the syntax bans for those paths;
  default exports, `null` and promise chains have their own rules (`nitpicker/no-default-export`,
  `nitpicker/no-null`, `nitpicker/no-promise-chain`) so a framework convention lifts only one of them.
  When upgrading, an existing `no-restricted-syntax` exception no longer lifts those three bans or
  the UI framework ban in `domain/`: add an entry for `nitpicker/no-default-export`,
  `nitpicker/no-null`, `nitpicker/no-promise-chain` or `nitpicker/no-ui-framework-in-domain` with
  the same paths.
- **Layout overrides**: `layout.sourceRoots` moves the whole structure (`<root>/main/features/...`).
- **Imports stay inside the roots**: production code imports only from files under
  `layout.sourceRoots` (plus packages, `.json` files and files carrying a generator marker, see
  `exclude` under [Configuration](#configuration)). An import of another project folder, including
  build output such as `dist/`, `build/` or `target/`, fails with a message naming the allowed form
  first: move the imported code under a source root, or add its folder to `layout.sourceRoots` so
  the gate checks it.
- **`/* eslint-env */`**: ESLint no longer supports the comment. It is reported as one lint finding
  on the file instead of stopping the lint analyzers.

A small project that follows all of this is kept in `languages/typescript/preset/fixtures/strict-clean` of the nitpicker
repository, and its tests assert that `nitpicker --all` reports no enforceable findings for it.

### Upgrading from the earlier rules

Strict replaced the earlier ESLint rules in a single release. Unless the base carries its own
`nitpicker.config.json`, nitpicker analyzes the base checkout with the head's policy, so the
existing violations appear on both sides and stay baselined; the
policy hash changes. Violations on lines your changes touch fail, so adoption is gradual and driven
by ordinary edits. Add an `exceptions` entry for a rule you cannot adopt yet.

### Your TypeScript and Vitest configs

nitpicker builds on the project's own configs, so type checking and tests see the project as its
own tools do:

- **Type checking** extends the project's `tsconfig.json` when there is one, or the nearest parent
  `tsconfig.json` in the repository whose `include` reaches the project. Without either, it uses
  nitpicker's own config, which sets `jsx: "react-jsx"` and takes `jsx`, `jsxImportSource` and `lib`
  from the nearest parent `tsconfig.json` that does not include the project, so a package of `.tsx`
  files keeps the JSX and DOM settings of its folder. When the tests run on Vitest, a `vitest.config.*`,
  `vite.config.*` or `vitest.workspace.*` file in the project folder or a parent folder of the
  repository sets `globals: true`, and the project's config does not list `vitest/globals` in
  `types`, the type check adds Vitest's `globals.d.ts` as a root file, so tests that use `describe`,
  `test` and `expect` without importing them are checked against Vitest's types; `types` itself is
  left alone. For a package without its own tsconfig, the ambient files the parent tsconfig loads
  outside the package (`.d.ts` files that are global scripts or hold a `declare global`,
  `declare module '...'` or `export as namespace` statement, and other files with a top-level
  `declare global` or `declare module` block, such as a test setup file that declares a global mock;
  a `.d.ts` that only imports and exports declares nothing global and is left out) are added as root files, as the
  repository's own `tsc` sees them; diagnostics inside those files are not reported. A run that
  checks several projects at once leaves out those that cannot change the package's errors, when nitpicker's engine
  answers its type checks, such as a file that only augments a
  module the package does not load. The project keeps its
  `jsx`, `paths`, module resolution and other settings, and nitpicker adds its policy flags on top
  (`strict`, `noImplicitReturns`, `noFallthroughCasesInSwitch`, `noUncheckedIndexedAccess`,
  `useUnknownInCatchVariables` and the
  rest of the strict family) plus `noEmit`, `noCheck: false` and `skipLibCheck`. Where the project's tsconfig sets one
  of these options itself, it wins only with `tools.typescript.precedence` listing `"project"` first
  (see [TypeScript compiler options](#typescript-compiler-options-typescript-and-javascript-presets)). TypeScript projects also get
  `exactOptionalPropertyTypes`, `noPropertyAccessFromIndexSignature` and `noUncheckedSideEffectImports`
  (JavaScript projects do not); their errors name the allowed form (`env['PORT']`,
  `title?: string | undefined`). The files checked are the source and test roots, and the files the
  project's own tsconfig lists as root files (`include` and `files`, or the referenced config of a solution
  tsconfig), so the global types those files bring in (Node's `process` through an `import 'node:path'` in a
  benchmark, say) apply to the source files as they do under the project's own `tsc`. Root files outside
  the source and test roots are context only: their own diagnostics are not reported. Because `noEmit`
  is set, `.js` files that the project's tsconfig includes no longer fail with TS5055; they get the
  JavaScript lint rules, `no-var` and `prefer-const` among them, and the type-aware `no-unsafe-*`,
  `restrict-plus-operands` and `restrict-template-expressions` rules (these seven, and
  `no-unnecessary-condition`, which reads the same inferred types, run on a
  JavaScript file only where the tsconfig that covers it sets `checkJs`: without it most values in
  the file are `any` and the rules would only report missing types), so code a change adds to an
  existing `.js` file is held to the types it can see. A new `.js`, `.mjs`, `.cjs` or `.jsx` file
  under the source or test roots of a TypeScript project (one with a `tsconfig.json` at the root or
  in a package, or a config such a `tsconfig.json` references) fails as
  `javascript-in-typescript-project`: write it as `.ts` or `.tsx`. Only an exception for the rule
  lifts it; `layout.entryPoints` do not. Files under a `fixtures/` or `__fixtures__/` folder in a
  test location are test inputs and are not checked, and neither are files outside the roots (root
  config files).
- **Mutation testing** type-checks mutants with the same policy flags, so a mutant such as
  `rows[0]?.text` to `rows[0].text` is discarded as a compile error instead of surviving. The
  flags are only added when the project already type-checks with them; otherwise mutants are checked
  with the project's `tsconfig.json` as it is.
- **Coverage and mutation tests** load the project's `vitest.config.*` or `vite.config.*` (the
  first found, `.ts`, `.mts`, `.cts`, `.js`, `.mjs` or `.cjs`). Its environment, setup files,
  aliases and plugins apply. The options that decide whether a run passes are fixed by nitpicker
  whatever the project sets: no config-level retries (the coverage, CRAP and test-console runs can
  opt into them with `tools.tests.precedence`, mutation runs never retry; see
  [Test runner configs](#test-runner-configs-typescript-and-javascript-presets)), no `bail`, no
  `.only`, no passing without tests, test and hook timeouts of 10 s, unhandled errors fail the run,
  and snapshots are never written (a snapshot
  must be committed, or the test fails). `vi.stubEnv` and `vi.stubGlobal` are undone after each
  test. nitpicker adds the `*.test.*` and `*.spec.*` files under the source and
  test roots, ignores the project's `test.dir`, and owns the coverage settings, so the project's
  coverage thresholds never decide nitpicker's findings. A workspace member (a folder listed by the
  `workspaces` of a `package.json` or by a `pnpm-workspace.yaml`) without a config of its own uses the
  config at the workspace root, as `vitest` run from that root would: its aliases, plugins, `globals`
  and setup files (resolved from the root) apply, while the tests run are the member's own, not the
  root config's `include` or `projects`.

Without a project `tsconfig.json` or Vitest config, nitpicker uses its own defaults.

### Test timeout tiers

With the TypeScript or JavaScript preset, `tools.tests.timeouts` sets finite execution deadlines
and permitted timeout declarations. Each field inherits independently, in this order:

1. nitpicker's packaged defaults;
2. `languages[subjectLanguage]`;
3. repository `defaults`;
4. the integration floor, for a test file the preset classifies as integration or end-to-end;
5. the matching named `projects` entry.

The integration floor raises a limit that the earlier steps left lower and never lowers one: the test
and hook execution deadlines and declaration ceilings of an integration or end-to-end test file are at
least 180 seconds for a test and 300 seconds for a hook, with no entry in `tools.tests.timeouts`. A
file is one of those when its name has an `.e2e.` or `.integration.` part (`orders.e2e.test.ts`), when
it sits at any depth under a folder named `e2e`, `integration` or ending in `-e2e` (the hook helpers
in such a folder included), or under the `e2e` test root. Names such as `.it.` or `.int.` and folders
such as `system` or `functional` do not count, so renaming a slow unit test does not raise its limit.
Every other test keeps the unit limits, so a slow unit test stays a finding. `projects` entries still set longer or
shorter limits for the files they name. Mocha, Jest and `node:test` have one deadline for tests and hooks, so a run of integration files gets the larger of the two (300 seconds).

```json
{
  "tools": {
    "tests": {
      "timeouts": {
        "languages": {
          "java": {
            "testDeclarationCeilingMs": 180000,
            "hookDeclarationCeilingMs": 300000
          }
        },
        "defaults": { "testTimeoutMs": 30000, "hookTimeoutMs": 30000 },
        "projects": {
          "java-e2e": {
            "language": "java",
            "include": ["tests/jvm/**/*.test.mjs"],
            "testTimeoutMs": 180000,
            "hookTimeoutMs": 300000
          }
        }
      }
    }
  }
}
```

The subject language is explicit: a Vitest `.mjs` test that builds a Java project can select the
Java tier while ordinary JavaScript tests keep their normal limits. `include` contains nonempty
project-relative glob patterns using `**`, `*`, `?` and `{a,b}`. A file matching multiple named
projects is an error; nitpicker never silently chooses the first or largest allowance. Moving a
test inside its named suite keeps the same bounded policy. These entries do not disable the
timeout rule or exempt files from it.

`testTimeoutMs` and `hookTimeoutMs` control execution. `testDeclarationCeilingMs` and
`hookDeclarationCeilingMs` limit explicit declarations in tests and hooks. All values are positive
whole milliseconds. Without these settings, execution retains the existing runner behavior:
the JavaScript adapters allow 10 seconds plus the larger observed-runtime budget, normally
40 seconds, and preserve native hook settings. Declaration ceilings remain 10 seconds for unit tests
(180 and 300 seconds for integration and end-to-end test files, see above). An omitted
hook deadline keeps the runner's hook default. A permitted declaration ceiling and a runner's
execution deadline serve different purposes and need not be equal.

The existing `thresholds.unitTestSeconds` and `thresholds.integrationTestSeconds` remain
observed-performance budgets, normally 5 and 30 seconds. They produce slow-test findings and are
not timeout declaration ceilings. A shard's total execution time is also separate: it can contain
several cases and shared builds. Give shared build hooks their own measured allowance rather
than raising every unit test's limit.

Vitest applies the resolved deadlines per file while retaining project setup and coverage.
Inline projects and external project configuration files, directories and globs are supported;
external references are expanded into inline projects before applying deadlines. Unresolved or
unsupported project entries fail rather than silently leaving those projects unconfigured.
Other JavaScript runners reject scoped or independent hook settings they cannot faithfully
represent. Native Gradle/Maven/pytest execution settings
are separate integrations; this option currently belongs to the JavaScript test harness.

### Your project's tool configs

By default every tool runs with nitpicker's own config, so the project's settings can't loosen the
gate. When a project already has a config it wants to keep, `tools` in `nitpicker.config.json`
sets the precedence for that tool. It lists `"project"` and `"nitpicker"`, highest first:

```json
{ "tools": { "prettier": { "precedence": ["project", "nitpicker"] } } }
```

| `precedence`               | Config used                                                          |
| -------------------------- | -------------------------------------------------------------------- |
| `["nitpicker"]` (default)  | nitpicker's only                                                     |
| `["project"]`              | the project's, with the measured conventions under it                |
| `["project", "nitpicker"]` | both merged; the project's value wins where both set the same option |
| `["nitpicker", "project"]` | both merged; nitpicker's value wins where both set the same option   |

Stryker's config has its own section, [Mutation testing config](#mutation-testing-config-typescript-and-javascript-presets).

For Prettier, "the project's config" is what Prettier itself resolves for each file
(`.prettierrc*`, `prettier.config.*`, the `prettier` key in `package.json`, and `.editorconfig`),
and the project's `.prettierignore` applies too. The version is still the one nitpicker pins. The
project's config is read from the head checkout and applies to both sides of the comparison, so
editing it never turns unchanged code into new findings; `--fix` formats
with the same merged config. The setting is listed under "Config overrides" in the report.

Merging is key by key. The project's config replaces only the options it sets; every option it
leaves out keeps the value from the next layer. With `["project", "nitpicker"]` that next layer is
nitpicker's own, whose options under `conventions` are measured from the project's files (the
project's Prettier config is never what they are measured from), so a project config that only sets
`semi: false` still gets the measured quote style, indentation and width. Listing only `"project"`
works the same way without nitpicker's other options: the convention options the project's config
omits take the measured (or pinned, or default) choice, and any other option it omits is Prettier's
own default. Without a `tools` entry the same measured conventions apply on their own, so a project
written with double quotes or without semicolons isn't told to switch. The code options apply to
code files. JSON and YAML take only their own indentation conventions (`useTabs` and `tabWidth`,
measured from the JSON and YAML files); quote style never applies to them, and no print width is
measured from data files, because a YAML or JSON file says nothing about it unless a value is long
enough to wrap. Everything else keeps nitpicker's settings when `"nitpicker"` is listed, and the
project's config alone (plus those two options) under `["project"]`. A `.editorconfig` counts as
the project's Prettier config, so it is read only when `precedence` lists `"project"`.

The `dead-code` check adds two kinds of entries to knip's. A path in `package.json` `main`, `module`,
`types`, `bin` or `exports` that points into build output (`dist/utils.js`, `build/esm/index.d.ts`) is an
entry point published to users: the source it is built from is never reported as unused. A path there that
names a TypeScript source itself (`./src/ast/index.ts`, also under a custom condition) is an entry as it is,
and a package with an `exports` map counts as public to the test-only export check even when it is
`private`, since its workspace siblings import it through that map. An export that only tests of such a
private package use is therefore no longer reported as test-only
([#3808](https://github.com/jhonDoe15/nitpicker/issues/3808)). The source comes
from the `outDir` (or `declarationDir`) and `rootDir` of `tsconfig.json` or `tsconfig.build.json` when they
name them; otherwise it is found by name only, by dropping the output folder (`dist`, `build`, `lib`, `esm`
and the like) and trying each source root (`src/utils.ts`). A folder under the project, outside the
source and test roots, with its own `package.json` (a documentation site, an example app) is a package of
its own with its own tooling, so its files are left out of the root project's dead-code check. A package
folder that contains a source or test root, or is one (every folder when a root is `.`), is never left out,
whether or not the workspace list names it. Neither is a package that has a source or test root folder of its
own (`packages/lib/src`) or that your knip config lists under `workspaces`.

The `entry` (or `input`) paths of a `webpack`, `rspack` or `vite` config at the project root, and
`index`, `main`, `root` and `entry` files directly under a source root, are application entries as well,
also when knip cannot load the bundler config itself. Such a file that nothing runs is no longer reported
as unused; this is a known difference from knip
([#3784](https://github.com/jhonDoe15/nitpicker/issues/3784)).

In a workspace, a file that another workspace package imports by a subpath of this package's name
(`@acme/lib/fetchUsername` from `apps/web`, outside its tests) is an entry of this package's run, since
the run of one package does not see the code of the others. So is the file that such an import reaches by a
relative path (`../lib/src/date`) or by an alias from the `paths` of that package's own `tsconfig.json`
([#6207](https://github.com/jhonDoe15/nitpicker/issues/6207)). Its exports all count as used, where knip
analysing the whole workspace at once would still report the ones nobody imports.

Files that production code loads by a path it makes at run time are entries too, where knip reports them as
unused ([#6208](https://github.com/jhonDoe15/nitpicker/issues/6208)):

- `import()` or `require()` of a path with a fixed start: ``import(`./jobs/${name}.ts`)`` uses the files directly
  in `jobs` and the `index` file of each folder in it, and a path that can go deeper
  (``import(`./jobs/${group}/${name}`)``) uses the subfolders as well;
- names from `readdir`, `readdirSync` or a glob call that are imported from the same folder, also when the folder is
  joined with `path.join`, `path.resolve` or `new URL` to `__dirname`, `import.meta.dirname` or `import.meta.url`;
- a path that the code makes of fixed parts, or of the names in a written list: ``import(`./jobs/${name}.ts`)`` in
  `for (const name of ['mail'])` uses `jobs/mail.ts` only
  ([#6309](https://github.com/jhonDoe15/nitpicker/issues/6309));
- the folder of an `import.meta.glob` (Vite) or `require.context` (webpack) call;
- the folder that a call passes to a function, a method or a constructor of the project that loads the folder it
  gets, alone or as a property of an object, also when another module exports it under a new name;
- `migrations-path`, `seeders-path`, `models-path` and `config` of `.sequelizerc`.

A loader that is itself unused, or that is a test, uses nothing, and a folder that is only listed or read as text
is not loaded. Names that the code keeps for an ending without code (`.filter((f) => f.endsWith('.json'))`) use no
code files; the same condition in an `if` is not read. Patterns count by their folder and what they leave open, not
file by file. A written list counts as complete until the same module changes it; a function that gets the list and
adds to it is not seen. A folder that a constant or a function of another module holds, or that a method gets through a
parameter typed as a class, is not followed. When the code does not say which folder it is (`import(name)` with a name from outside), the files are
still reported: name them in `layout.entryPoints`. This part needs the engine; without it, a note says that
the search did not run.

A package a tool config file (`vitest.config.ts`, `oxlint.config.ts`, `.eslintrc.js` and the like) uses
is not an `unlisted-dependency` when the workspace root (the nearest folder above the project with a
`workspaces` field or `pnpm-workspace.yaml`), or a `package.json` between it and the project, lists it:
such configs often call a shared helper of the root, whose plugins the root installs. knip reports them
against the package; this is a known difference
([#3885](https://github.com/jhonDoe15/nitpicker/issues/3885)). Source files are checked as before.

Tests, stories, `__mocks__` folders and test setup files (`setupTests.ts`, `jest.setup.ts` and the like) are
entries too, matched by the layout's test patterns, so a file that only they use is not an unused file
(the test-only export check still reports it). knip finds tests only through the plugin of a test runner
it detects in `package.json`; this is a known difference that also covers runners it does not detect.
Files under `fixtures/`, `__fixtures__/` and `testdata/` are inputs of tests and are never reported as
unused files, also when no test reads them any more
([#3777](https://github.com/jhonDoe15/nitpicker/issues/3777)).

With the `typescript` and `javascript` presets, `knip` (the dead-code check) takes the project's knip
config: the first of `knip.json`, `knip.jsonc`, `.knip.json`, `.knip.jsonc`, `knip.ts`, `knip.js`,
`knip.config.ts` and `knip.config.js`, laid over the `knip` key in `package.json` the way knip itself
reads them. A JSON or JSONC config is read as data. A TypeScript or JavaScript config is code: opting
in runs it, with the knip version nitpicker pins, in the head checkout, as the project's own tests and
scripts already do. It runs once when the run starts, only while `dead-code` is enabled, without the CI output variables (`GITHUB_OUTPUT`, `GITHUB_ENV` and
the like), and is stopped after a minute. What it prints is ignored. One that exports a function is
called with no options; regular expressions (in `ignoreDependencies` and the like) are kept; any other
value that is not plain data (a function, a `Set`, a `Date`) is a tool error that names its key, such
as `ignoreDependencies[0]`. `compilers`, `syncCompilers` and `asyncCompilers` are left out, at the top
level and in each workspace, since the dead-code check reads only JavaScript and TypeScript files. A
config file, or a `package.json`, that resolves outside the project through a symlink is a tool error.
Without the opt-in neither the file nor the `package.json` key is read, not even the keys knip would
merge in on its own (a `package.json` that does not parse but names `knip` fails the check rather
than letting knip read the key), and the run prints `Ignoring knip.json; opt in with ...`. Naming
`"project"` without a config, or with one knip cannot load, makes the dead-code check a tool error
that says which.

The layers merge key by key:

| Keys                                                                                                 | Merge                                                                                                                                                               |
| ---------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `entry`                                                                                              | the project's entry files are added to nitpicker's, so a file a host or script loads stops being reported as unused; negated (`!`) entries are not used             |
| `project`                                                                                            | nitpicker's source and test roots; the project's negated patterns (`!src/generated/**`) are added, its other patterns are not                                       |
| `ignore`, `ignoreFiles`, `ignoreDependencies`, `ignoreBinaries`, `ignoreMembers`, `ignoreUnresolved` | added to nitpicker's                                                                                                                                                |
| `ignoreWorkspaces`, `ignoreIssues`                                                                   | added to nitpicker's                                                                                                                                                |
| `rules`, `include`, `exclude`, `ignoreExportsUsedInFile`, `includeEntryExports`, `cycles`, `tags`    | the project's value under `["project"]` and `["project", "nitpicker"]`; nitpicker's (every issue type knip reports by default) under `["nitpicker", "project"]`     |
| `paths` and plugin settings (`"vitest": { "entry": [...] }`, `"eslint": false`)                      | the project's where nitpicker sets none; where both set one, the first layer's; the production run that finds test-only exports still switches the test runners off |
| `workspaces`                                                                                         | the `"."` entry is merged as the root config; the other workspaces keep the project's settings                                                                      |
| `$schema`, `treatConfigHintsAsErrors`, `treatTagHintsAsErrors`, `compilers`                          | nitpicker's                                                                                                                                                         |

So the project config can change which files are checked under every ordering: added entries, negated
`project` patterns, `ignore`, `ignoreFiles`, `ignoreWorkspaces`, plugin entries and nested workspaces
all take files or workspaces out of the report. nitpicker's own entries, roots and ignores always stay.
`["project"]` and `["project", "nitpicker"]` are the same here. The config is read from the head
checkout and applies to both sides of the comparison when both opt in; a base that does not opt in
keeps nitpicker's config. Its evaluated content is part of the cache key.
For `jscpd` (the duplicate-code check, every preset), the project's config is `.jscpd.json` at the
project root, read from the head checkout for both sides of the comparison. Without the opt-in the
run says the file is ignored and how to opt in. Only its detection options apply:

- `minTokens`, `minLines` and `maxLines` (the longest file scanned) take whole numbers of 1 or more.
- `maxSize` (the largest file scanned) takes a size string such as `"100kb"`.
- `mode` takes `strict`, `mild` or `weak`. jscpd 5 reads `skipComments` only from its command line, so
  `"skipComments": true` applies as `"mode": "weak"` (the mode that skips comments) when the file sets
  no `mode`; it has no effect when nitpicker's `mild` wins.
- `ignore` takes file globs such as `"src/legacy/**"`; a bare folder name matches nothing.
- `ignorePattern` takes regular expressions for code to skip, not paths.
- `ignoreCase` takes `true` or `false`.

The project's value wins over nitpicker's (`minTokens: 50`, `minLines: 5`, `mode: "mild"`) where both
set an option, unless `"nitpicker"` comes first; with only `["project"]` an option the file leaves out
takes jscpd's own default. Its `ignore` globs are added to nitpicker's, never replace them. Everything
else stays nitpicker's: which folders and formats are scanned, the report, and the threshold, so a
project `threshold` cannot fail the run. The check for copies with renamed names keeps its own
minimums (100 tokens, 5 lines) unless the project's are higher. Naming `"project"` without the file,
with a file that is not a JSON object, or with a value of the wrong type stops the run with an error
naming the file and the option. When the head drops the opt-in, the base is measured with nitpicker's settings
too.

`dependency-cruiser` (the `dependency-architecture` check, and the dependency graph the coupling,
test-runtime and entry-points checks read) takes the first of `.dependency-cruiser.json`,
`.dependency-cruiser.js`, `.dependency-cruiser.cjs`, `.dependency-cruiser.mjs`,
`.dependency-cruiser.ts`, `.dependency-cruiser.cts` and `.dependency-cruiser.mts`, the order
dependency-cruiser searches them. A JSON config without `extends` is read as data. Any other config is
evaluated with the dependency-cruiser version nitpicker pins, its `extends` followed: a script config
is code, and opting in runs it in the head checkout the way the knip config runs (once when the run
starts, only while one of the graph checks is enabled,
without the CI output variables, stopped after a minute, its output ignored). An `extends` target or
a local `require`/`import` of the config that resolves outside the repository, through `..` or a
symlink, is a tool error. Regular expressions are kept and read as their source where nitpicker joins
patterns; any other value that is not plain data is a tool error that names its key. A
`webpackConfig` or `babelConfig` `fileName` resolves against the head checkout. Without the opt-in the
file is not read and the run prints `Ignoring .dependency-cruiser.js; opt in with ...`. Naming
`"project"` without the file, or with one that does not load, makes `dependency-architecture` a tool
error that says which; the coupling, test-runtime and entry-points checks then read the graph without
the project config.

- **Rules.** The `forbidden`, `required` and `allowed` rules of both configs run together. A project
  rule with the name of a nitpicker rule (`no-production-cycles`, `no-production-to-test` and the
  others nitpicker reports) is laid over it: under `["project"]` and `["project", "nitpicker"]` the
  project's properties win, so `{ "name": "no-production-cycles", "severity": "warn" }` reports cycles
  without failing; under `["nitpicker", "project"]` nitpicker's properties win and the project only adds
  what nitpicker's rule leaves unset, such as a `comment`. Unnamed rules are added as written.
  A violation's severity decides the finding, as for nitpicker's own rules: `error` fails the change
  when it is new, `warn` and `info` are reported without failing, and `ignore` reports nothing. A
  rule's `comment` is added to the message, and a module rule (`no-orphans`, a `required` rule) reads
  `<file> breaks the <rule> rule`.
- **Options.** The project's options are laid over nitpicker's in precedence order, so its
  resolution settings (`webpackConfig`, `babelConfig`, `combinedDependencies`, `exoticRequireStrings`,
  `enhancedResolveOptions` apart from `extensions`, and the like) apply. The project's `exclude` and
  `doNotFollow` paths are added to nitpicker's. What decides which files and dependencies are read
  and how the report comes back stays nitpicker's: `tsConfig`, `tsPreCompilationDeps`,
  `preserveSymlinks`, `moduleSystems`, `includeOnly`, `focus`, `reaches`, `collapse`, `maxDepth`,
  `extraExtensionsToScan`, `skipAnalysisNotInRules`, `baseDir`, `cache`, `outputType` and the other
  reporter settings.

`["project"]` and `["project", "nitpicker"]` are the same here, since nitpicker's rules always run.
The project config changes which files and dependencies are checked under every ordering: its
`exclude` and `doNotFollow` paths take files out of the graph, and a rule it lays over a nitpicker rule
of the same name can lower that rule's severity. The evaluated config applies to both sides of the
comparison when both opt in, and a base that does not opt in keeps nitpicker's config; it is part of
the cache key, so an edit of a file it `extends` or requires invalidates cached results too.

With the `java` and `kotlin` presets the tools with a config file are `pmd` (the project's `config/pmd/ruleset.xml`) and
`checkstyle` (the project's `config/checkstyle/checkstyle.xml`); `spotbugs`, `errorprone` and `pit` take the settings the build declares (see
[Settings the build declares](#settings-the-build-declares-java-and-kotlin-presets)). Both files are read from the head
checkout, and naming `"project"` without the file is a tool error. Without a `tools` entry these files
are not used. Listing `"project"` never drops a nitpicker rule, with Gradle or Maven and for the Kotlin
preset's Java files: `["project"]` and `["project", "nitpicker"]` both lay the project's file over
nitpicker's, and only what the project sets changes (`["nitpicker", "project"]` lets nitpicker's value win where both
set one).

- **PMD** runs nitpicker's ruleset and the project's together. A rule the project names on its own, such as
  `<rule ref="category/java/errorprone.xml/AvoidLiteralsInIfCondition">`, or defines inline, is laid over
  nitpicker's definition of that rule: the project's priority, message and each property it names win, and
  every property it leaves unset keeps nitpicker's value (not PMD's default). The project's ruleset-level
  `exclude-pattern`s apply to the rules it brings. A whole-category reference such as
  `<rule ref="category/java/errorprone.xml"/>` enables the rules of the category that nitpicker does not run
  (including those nitpicker leaves out of the category), minus the `<exclude name>`s in the project's own
  reference; it cannot switch a nitpicker rule off. A rule nitpicker lacks (performance, security, codestyle,
  your own XPath rules) is added as written. The measured `java.assertionHelpers` stay in
  `extraAssertMethodNames` unless the project sets that property itself.
- **Checkstyle** merges the two configs module by module. When nitpicker has one module of a name, the
  project's module of that name merges into it, whatever the ids; with several (`RightCurly` with ids), the
  project's `id` picks the copy, and a module with no id merges into all of them. A merged module keeps
  nitpicker's properties and takes the project's value for each property the project sets; a module in only
  one config stays; the project's `SuppressionFilter`s run next to nitpicker's, and its inline suppression
  filters (`SuppressWarningsFilter`, `SuppressionCommentFilter`, `SuppressWithPlainTextCommentFilter` and the
  like) are removed, as in nitpicker's own config. The merged config runs on the Checkstyle version nitpicker
  pins, not the project's own, and the project's `${config_loc}` points at its config folder in the head
  checkout, on Gradle and Maven and for the base snapshot too.

#### Settings the build declares (java and kotlin presets)

Some tools keep their settings in the build instead of a file of their own. For these, "the
project's config" is what the build files declare for the tool's own Gradle or Maven plugin: every
`build.gradle(.kts)` of the project and its `buildSrc` or `build-logic` convention plugins, and every
`pom.xml` (`<plugins>` and `<pluginManagement>`, with `${...}` properties of the POMs in the
repository resolved). nitpicker reads them as text from the head checkout, the way it reads the ktfmt
style a build names, and does not run the project's plugin: the forms in the table are the ones read,
and a value written another way (a variable, a list built in code) is not read. A setting inside a
condition (`if`, `when`, `else`, `onlyIf`) is not applied, and the run names it; the build files of a
git submodule are not read. Settings declared in several build files are combined and apply to every
module of the project, so an exclude filter declared by one module drops matching findings in all of
them. The settings apply to both sides of the comparison, so editing them
never turns unchanged code into new findings. Listing `"project"` when
the build declares none of them, or with a filter file that is missing, is not valid XML or cannot be
resolved to a file in the project (a link that leads outside it included), is a tool error. Without the opt-in the run prints one line such
as `Ignoring the SpotBugs settings in build.gradle; opt in with "tools": { "spotbugs": { "precedence": ["project", "nitpicker"] } }`,
and with it, one line naming the settings it left out.

| Tool         | Read when `precedence` lists `"project"`                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | Merge                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `spotbugs`   | Gradle: `excludeFilter`, `effort` and `reportLevel` in a `spotbugs { }` block, `spotbugsMain` or `withType(SpotBugsTask)` (not the test tasks). Maven: `excludeFilterFile` (one file or a comma-separated list), `effort` and `threshold` of `spotbugs-maven-plugin`                                                                                                                                                                                                                                                | Every exclude filter is added to the run under any ordering that lists `"project"`. A higher effort (`more`, `max`) or a lower threshold (`low`, `exp`) wins with `["project"]` and `["project", "nitpicker"]`; with `["nitpicker", "project"]` nitpicker's `default` effort and `medium` threshold stay. The highest effort and the lowest threshold the build files declare are used.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `errorprone` | Gradle (`net.ltgt.errorprone`): `disable`, `enable`, `warn`, `error`, `check`, `option`, `excludedPaths`, `disableWarningsInGeneratedCode`, `ignoreSuppressionAnnotations` and `errorproneArgs` in an `options.errorprone` block, the `nullaway { }` extension (`annotatedPackages`, `excludedFieldAnnotations` and the other NullAway options), and `-Xep` flags in `options.compilerArgs`. Maven: the `-Xep` flags after `-Xplugin:ErrorProne` in `compilerArgs` or `compilerArgument` of `maven-compiler-plugin` | The flags are laid over nitpicker's and every finding stays enforceable. A check the project turns on runs under every ordering, and one that nitpicker turns off runs only with `"project"` first. Check options (`-XepOpt:`) apply under every ordering. Of NullAway's options only those that add findings apply (`CheckOptionalEmptiness`, `CheckContracts`, `AcknowledgeRestrictiveAnnotations`, `AcknowledgeAndroidRecent`, `ExhaustiveOverride` and `JSpecifyMode` set to `true`, `CheckOptionalEmptinessCustomClasses`, `CustomNullableAnnotations`), and its `ExcludedFieldAnnotations`, `ExternalInitAnnotations` and `CustomInitializerAnnotations` are added to nitpicker's lists. `excludedPaths` (several are joined) applies under every ordering when it is a valid pattern that leaves the `src/main` sources checked; `ignoreSuppressionAnnotations` and `allSuggestionsAsWarnings` only with `"project"` first. |
| `pit`        | Gradle (`info.solidsoft.pitest`): `mutators`, `excludedClasses`, `excludedMethods`, `excludedTestClasses`, `avoidCallsTo`, `jvmArgs`, `timeoutConstInMillis`, `timeoutFactor` and `threads` of the `pitest { }` block. Maven: the same settings of `pitest-maven` (`timeoutConstant`, and `argLine` as JVM arguments)                                                                                                                                                                                               | `excludedClasses`, `excludedMethods`, `excludedTestClasses`, `avoidCallsTo` (added to PIT's logging classes) and `jvmArgs` are added under every ordering that lists `"project"`. A longer timeout than PIT's defaults (4000 ms, factor 1.25) applies under every ordering. `mutators` are added to PIT's default mutators, and `threads` replace nitpicker's thread per tool slot, with `"project"` first; with `["nitpicker", "project"]` both stay nitpicker's.                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |

nitpicker never applies a declared setting that would drop findings of the checks it runs: for
SpotBugs a lower effort, a higher threshold, an `includeFilter`, `onlyAnalyze`, `visitors`,
`omitVisitors` or a baseline file; for Error Prone a check turned off (`disable`, `-Xep:Name:OFF`),
NullAway's severity, a name that is no check of the pinned Error Prone, the packages nitpicker measures
from the classes (`NullAway:AnnotatedPackages`, `CheckReturnValue:Packages`), every other NullAway
option (such as `UnannotatedSubPackages`, `ExcludedClasses`, `SuppressionNameAliases`,
`KnownInitializers` or `CastToNonNullMethod`), an `excludedPaths` pattern that matches `src/main`
sources or is not a valid pattern, `disableWarningsInGeneratedCode` (an `@Generated` annotation on
hand-written code would hide its findings), `allDisabledChecksAsWarnings` (Error Prone lets it override explicit
`OFF` flags, so it would turn back on the checks nitpicker turns off, and NullAway in test code),
`disableAllChecks`, `disableAllWarnings`, `enabled = false` and the patching flags; for PIT a mutator
removal (`-NAME`, also inside a comma list), an exclusion that matches everything (`*`, `**`, `.*`),
a JVM argument with a comma (PIT splits its list on commas), a number that is not a plain literal, a
shorter timeout (a mutant that times out counts as killed), and the settings that
decide what is mutated and reported (`targetClasses`, `targetTests`, `features`, groups, output
formats, thresholds, `maxMutationsPerClass`, `skipFailingTests`, history files; nitpicker's own single retry with
`--skipFailingTests` after tests fail without mutation is described under
[PIT fails or times out](troubleshooting.md#pit-fails-or-times-out)). An exclude filter is applied because it is the project's own
list of reviewed suppressions, as the project's Checkstyle `SuppressionFilter` files are: it names
what it drops. Error Prone's `excludedPaths` is applied for
the same reason, and so are PIT's excluded classes, methods and test classes. To lift a single finding without
opting in, add an `exceptions` entry for it (`spotbugs/EI_EXPOSE_REP`, `errorprone/Var` and so on).

These tools of the java and kotlin presets have no project config to opt into. The formatters
(google-java-format, palantir-java-format) take no config: the style follows the conventions and
what the build declares, see [Java preset](#java-preset). JaCoCo's include and exclude lists are not
read: JaCoCo only measures coverage for the CRAP and changed-code coverage checks, and a class left out
of the report would leave those checks without data, the same loophole `GeneratedOnHandWrittenCode`
closes for `@Generated` (the init script resets the project's JaCoCo filters, and the Maven report reads
every class). ArchUnit runs the project's own rule
classes with its own `archunit.properties`, so the project's config already applies. The CRAP,
structure, coupling, Spring, test-runtime and slow-test checks are nitpicker's own analyses with
their limits in `nitpicker.config.json`.

#### ESLint configs (typescript and javascript presets)

With the `typescript` and `javascript` presets the tool is `eslint`, and the project's config is its flat
config: the first of `eslint.config.js`, `.mjs`, `.cjs`, `.ts`, `.mts` and `.cts` at the project root, the
file ESLint itself would load. It is read from the head checkout and applies to both sides of the
comparison. A TypeScript config loads through the `jiti` package (version 2 or later) the project
installs, as ESLint requires; without one, nitpicker uses a `jiti` installed next to it if there is one,
and otherwise the ESLint analyzers fail with a message asking for `jiti`. A config that is a symbolic
link to a file inside the repository is read through the link; one that points outside the repository is
an error.

The head policy keeps a digest of what the config reads, so the findings cache sees a change of any
of it:

- the config and every local file it imports (relative `import`, `export ... from`, `import()` and
  `require`), followed through the repository, so a monorepo's shared `../eslint-rules.mjs` counts; a
  local import outside the repository is an error;
- every file a string literal in those files names relative to the file or to the project root, such
  as the `.gitignore` handed to `includeIgnoreFile` (`package.json` and `tsconfig*.json` excepted);
- the installed version of each package those files import by name, such as a plugin or a shared
  config; a workspace package inside the repository counts by its `package.json` and its entry file,
  followed like a local file.

Not covered: a file read through a computed path (a template string with `${}`, a path built from
variables, a glob), environment variables, and the dependencies of an imported package beyond that
package's version.

Naming `"project"` without the file, or with one that does not load, does not export a flat config array
or object, or has an entry key ESLint does not know (`Unexpected key "default" found`, as for a CommonJS
config that wraps its array in `module.exports = { default: [...] }`), is a tool error of the ESLint analyzers. Without the opt-in the run
prints, once at the start, `Ignoring eslint.config.mjs; opt in with "tools": { "eslint": { "precedence":
["project", "nitpicker"] } }`, keeping any other `tools.eslint` key in the snippet. Both
[lint engines](#lint-engine) run the same layered config: oxlint gets the project's options for the rules
it has its own port of, and plugins oxlint lacks run inside oxlint through the original ESLint plugin, as
nitpicker's own do.

Flat configs concatenate and the later entry wins for each rule, so the layer listed first goes last.
Only these parts of each entry of the project's config apply:

| Part of an entry                                                                    | How it applies                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ----------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `rules` for a rule nitpicker's config turns on                                      | With `"project"` first, the setting applies only to files nitpicker runs the rule on (the entry's `files` and nitpicker's both have to match), and `"off"` or `0` is dropped. `no-restricted-syntax`, `no-restricted-globals` and `no-restricted-properties` add the project's entries to nitpicker's; a `max-*` or `complexity` limit takes the lower of the two; a severity alone keeps nitpicker's options; any other options replace nitpicker's. With `["nitpicker", "project"]` they are not used. The engine runs nitpicker's own rules and has to know their options: with a selector of the project's own for `no-null`, `no-default-export` or `no-promise-chain`, or with `types` or the `unused` modifier for `naming-convention`, the lint stops with an error that names the rule. |
| other `rules`, including ones nitpicker only turns off                              | Added in `eslint-lint`, `"off"` included. `eslint-errors`, `eslint-logging` and `eslint-module-effects` take only the project's settings for the rules they run, and a `nitpicker/*` rule is never added where nitpicker does not run it.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `plugins`                                                                           | Added for those rules. A namespace nitpicker defines (`@typescript-eslint`, `vitest`, `nitpicker` and the like) keeps nitpicker's plugin, so the project's rules of that namespace run on nitpicker's version of it.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `settings`                                                                          | Merged with nitpicker's, except a key nitpicker sets or one in a namespace nitpicker owns (a `nitpicker*` key, a plugin name nitpicker defines such as `react`, or `import/...` for its `import` plugin), which is dropped.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `languageOptions.globals`                                                           | Merged with nitpicker's, the higher layer winning.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| global `ignores` (an entry with only `ignores`, `name` and `basePath`)              | Added to nitpicker's. A negated (`!`) pattern is dropped, so it cannot bring back a file nitpicker ignores.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `files`, `ignores`, `basePath` and `name` of the other entries                      | Scope the entry, as in ESLint (`basePath` is folded into the patterns).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `languageOptions` other than `globals`, `linterOptions`, `processor` and `language` | Ignored. nitpicker's parser and type information, its lock on inline configuration (`noInlineConfig` for source files) and its report of unused disable directives stay.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |

An `eslint-disable` comment that suppresses nothing is reported once as `eslint/unused-disable-directive`,
not once per ESLint analyzer: a directive counts as unused only when every ESLint analyzer that lints its
file found nothing for it to suppress, so a directive that `coding-standards` needs is
not reported by `eslint-lint`. A directive in a file with locked inline configuration is reported
once as `eslint/inline-config-disabled`, by `eslint-lint` when it ran. This holds for the `oxlint` and `eslint` engines and in the JavaScript
preset.
An `eslint-enable` comment with no `eslint-disable` before it is reported once the same way, as
`eslint/unused-enable-directive`. Any other ESLint message that names no rule is kept as
`eslint/unattributed-message` rather than failing the analyzer.

So, as for PMD, listing `"project"` never switches a nitpicker rule off, and `["project"]` is the same as
`["project", "nitpicker"]`. A rule is lifted for some paths with an `exceptions` entry, the one reviewed
route; with `"project"` listed that includes a rule only the project's config adds (`no-alert`, say), and
an exception also wins over the project's setting for its rule. Which files are linted stays nitpicker's
(the source and test roots, `exclude`): the project's config can only ignore more. Options are the one
way the project can weaken a nitpicker rule (`allowEmptyCatch` for `no-empty`, `args: "none"` for
`no-unused-vars`); its ignores, globals, settings and added rules apply with nitpicker first too. The
rules run on the ESLint version nitpicker pins, so a core rule the project names must exist
in it.

#### Formatter and detekt configs (python and kotlin presets)

The format checks and detekt follow the project's code, not its tool configs, so a setting in
`[tool.ruff]`, `[tool.black]`, `.editorconfig`, a ktfmt style in the build or a `detekt.yml` cannot
loosen the gate. A project whose ruff or black config set the line length or quote style, whose
`.editorconfig` set ktlint properties, or whose `detekt.yml` set rules is checked with the measured
conventions (and detekt's defaults) until it opts in. The run prints, once at the start, the exact
command that formats the code the way nitpicker checks it (`Format with ruff: ruff format ...`), and
one line per ignored config, such as `Ignoring [tool.ruff] in pyproject.toml except
lint.flake8-pytest-style; opt in with "tools": { "ruff": { "precedence": ["project", "nitpicker"] } }`. Each format finding asks for `nitpicker --fix`, which formats the changed files with that formatter.

| Tool     | Default (isolated)                                                                                 | Read when `precedence` lists `"project"`                                                                                    |
| -------- | -------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| `ruff`   | `ruff format --isolated` with `--line-length`, `format.quote-style`, `indent-width`/`indent-style` | `.ruff.toml`, `ruff.toml` or `pyproject.toml` (first found, from the project up to the repository root, following `extend`) |
| `black`  | `--config` to an empty file with `--line-length`, `--skip-string-normalization`                    | `[tool.black]` in the nearest `pyproject.toml` (black stops there, with or without the table)                               |
| `ktlint` | runs on a copy of the sources under its own `.editorconfig` (`root = true`)                        | every `.editorconfig` under the project and above it up to the repository root                                              |
| `ktfmt`  | `--meta-style` or `--kotlinlang-style` from `kotlin.indentation`, no editorconfig                  | the style the build names (`kotlinLangStyle()`, `googleStyle()`) and `--enable-editorconfig`                                |
| `detekt` | detekt's defaults and nitpicker's rules                                                            | the project's `detekt.yml` (also when `kotlin.detektConfig` names one), laid over the defaults                              |

Listing `"project"` makes the project's value win for the options it sets, and the measured
conventions (or the pins) fill the rest; `["project", "nitpicker"]` and `["project"]` are the same
here. When an opted-in project value overrides a pin in `nitpicker.config.json`, the conventions line
says so. `["nitpicker", "project"]` lets the conventions win where they have a value; it is accepted
for `ruff` and `detekt` and a config error for `ktlint` and `ktfmt` (both read their
`.editorconfig` first) and `black` (no flag switches string normalization back on), which must list
`"project"` first. The files are read from the head checkout and apply to both sides of the
comparison; they are part of the cache key, so editing one invalidates cached results. A project
listed without its file is a tool error for `ruff`, `black`, `ktlint` and `detekt`, and the message
says to create the file or remove `"project"` from `tools.<tool>.precedence`. A project folder with
more than 1000 such files stops with [too many style files](troubleshooting.md#too-many-style-files).

Without the opt-in, ruff and black still keep the project's scope: its `exclude`, `extend-exclude`
and `force-exclude` (paths resolved against the config file) and its `target-version` or
`requires-python`, so a project-excluded generated file gets no format finding and both formatters
infer the same target. The other keys the project sets (`skip-magic-trailing-comma`, `line-ending`,
`docstring-code-format`, `preview`) take effect only with the opt-in.

`tools.ruff` covers `ruff check` too. Without the opt-in the lint runs nitpicker's rules with
nitpicker's options, whatever `[tool.ruff.lint]` sets, and the run prints the `Ignoring [tool.ruff]`
line also when black is the formatter. Listing `"project"` merges the config the format check reads
(the same file and `extend` chain) with nitpicker's:

- **Rules.** The rules the project's `select`, `extend-select`, `ignore` and `extend-ignore` resolve
  to run next to nitpicker's. ruff itself resolves them (`ruff check --show-settings --config
<project file>`), so the `extend` chain, the more specific selector winning, the pydocstyle
  `convention` and the codes ruff redirects (`TCH` to `TC`, `TRY200` to `B904`) count the way the
  project's own ruff counts them. As with PMD, listing `"project"` never drops a
  nitpicker rule: an `ignore` or `per-file-ignores` entry that names one is dropped for that rule,
  and `python.exceptions` (which then accepts any ruff code) is the way to lift a nitpicker rule
  for some paths. A rule nitpicker leaves off on purpose (its own `ignore`, such as `B008`) runs when
  the project selects it with `["project", "nitpicker"]` or `["project"]`, and stays off with
  `["nitpicker", "project"]`.
- **Per-file ignores.** `per-file-ignores` and `extend-per-file-ignores`, as ruff resolves them
  (redirected codes included), apply to the rules the project adds.
- **Options.** With `["project", "nitpicker"]` or `["project"]` the rule settings
  (`[tool.ruff.lint.isort]`, `pydocstyle`, `pep8-naming`, the `flake8-*` tables and the like) and
  lint keys such as `dummy-variable-rgx`, `typing-modules` and `preview` merge key by key, the
  project's value winning where both set one and a list both set joined (nitpicker's
  `pep8-naming.ignore-names` keeps the unittest names next to the project's); `indent-width`,
  `builtins`, `src`, `namespace-packages`, `preview`, `target-version` and
  `per-file-target-version` come from the project. The run prints which of those options reach the
  rules nitpicker runs, such as `ruff check: the project's dummy-variable-rgx, pep8-naming replace
nitpicker's for its own rules`. With `["nitpicker", "project"]` nitpicker's values win, lists
  included: the project's top-level lint keys and the option tables of the linters nitpicker runs
  (`pep8-naming`, `flake8-bandit`, `flake8-unused-arguments` and the like) are left out, so
  `dummy-variable-rgx = ".*"` or `ignore-names = ["*"]` cannot silence a nitpicker rule; the
  tables of linters only the project selects (`pydocstyle`, `isort`) still apply. `target-version`,
  `per-file-target-version`, `builtins` and `preview` stay nitpicker's (the project's preview rules
  then do not run), and only the layout keys `src`, `namespace-packages` and `indent-width` come
  from the project.
- **Line length.** The rules that depend on it (`SIM108` does not suggest a ternary that would not
  fit) check against the followed `python.lineLength`, passed as `--line-length` in every ordering
  and with either formatter, the way the format check does. The project's `line-length` is used
  instead only when it is listed first and its value agrees with the followed one, or when the
  conventions follow none; without the opt-in, or with `["nitpicker", "project"]`, the lint uses
  the followed value (88 when none is followed).
- **Scope.** The project's `exclude`, `extend-exclude` and `lint.exclude` are added to nitpicker's
  `exclude` (ruff's default excludes stay); `include`, `extend-include`, `respect-gitignore`,
  `force-exclude` and the fix, cache and output settings stay nitpicker's.

Paths in the project config are resolved against the folder of the file that sets them, in the
checkout being checked. The `[tool.ruff.lint.flake8-pytest-style]` options are read with or without
the opt-in, from the head checkout for both sides (see the
[Python preset](python-preset.md)). The merged config is written to the report folder as
`nitpicker-ruff-layered.toml`; listing `"project"` with a ruff whose `ruff check --show-settings`
cannot resolve the project config is a tool error.

The ids and values: `"kotlin.indentation"` `"2"`/`"4"` (ktfmt `meta`/`kotlinlang`, and ktlint `indent_size`; unlike
`java.indentation` it has no default: with no clear majority the tools keep their own, ktfmt Meta and
ktlint 4), `"kotlin.trailingCommas"` `"always"`/`"never"` (ktlint only), `"kotlin.wildcardImports"`
`"explicit"`/`"wildcard"` (ktlint `no-wildcard-imports` and detekt `WildcardImport`), `"kotlin.lineLength"`
`"100"`/`"120"`/`"140"` or any number of columns (ktlint `max_line_length`, ktfmt `--max-width` and detekt `MaxLineLength`; no default, so with no
clear majority each tool keeps its own width), `"python.quotes"`
`"double"`/`"single"` (ruff format; black keeps single quotes as written, so it accepts both),
`"python.lineLength"` `"79"`/`"88"`/`"100"`/`"120"` or any number of columns (ruff format and black) and `"python.indentation"`
`"4"`/`"2"`/`"tab"` (ruff format only). A convention the formatter in use cannot apply is not measured
or printed, and pinning it is a config error. The run prints the source of each convention it follows: the files it measured, the pin in
`nitpicker.config.json`, or your tool config.

Which formatter applies which convention:

| Convention               | ruff format | black                                 | ktlint | ktfmt                     | detekt |
| ------------------------ | ----------- | ------------------------------------- | ------ | ------------------------- | ------ |
| `python.quotes`          | yes         | yes (single: keeps quotes as written) | -      | -                         | -      |
| `python.lineLength`      | yes         | yes                                   | -      | -                         | -      |
| `python.indentation`     | yes         | no (black always indents 4)           | -      | -                         | -      |
| `kotlin.indentation`     | -           | -                                     | yes    | yes (`meta`/`kotlinlang`) | -      |
| `kotlin.trailingCommas`  | -           | -                                     | yes    | no (always adds them)     | -      |
| `kotlin.wildcardImports` | -           | -                                     | yes    | -                         | yes    |
| `kotlin.lineLength`      | -           | -                                     | yes    | yes (`--max-width`)       | yes    |

#### Type checker and mutation configs (python preset)

The type checkers, mutmut and coverage.py follow the same rule as the formatters: their strictness and scope
are nitpicker's, so a project config cannot weaken the gate. By default only what the tool needs to
find the code and the packages is read, and the run prints one line per ignored config, such as
`Ignoring [tool.pyright] in pyproject.toml except its environment keys; opt in with "tools": { "pyright": { "precedence": ["project", "nitpicker"] } }`.

| Tool       | Read without the opt-in                                                                                                                                                                                                                                                | Read when `precedence` lists `"project"`                                                                                                                                                                                        |
| ---------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `pyright`  | `venv`, `venvPath`, `pythonVersion`, `pythonPlatform`, `stubPath`, `typeshedPath`, `extraPaths`, and the `root`, `extraPaths`, `pythonVersion` and `pythonPlatform` of `executionEnvironments`                                                                         | every key of `pyrightconfig.json` (or `[tool.pyright]`/`[tool.basedpyright]`, following `extends`) over nitpicker's strict settings                                                                                             |
| `mypy`     | `plugins`, `mypy_path`, `python_version`, the namespace and typeshed options, and the `ignore_missing_imports` and `follow_imports` of sections for modules the project does not own (own: found under the source roots and `mypy_path`, as `.py`, `.pyi` or `-stubs`) | every option and per-module section of `mypy.ini`, `.mypy.ini`, `[tool.mypy]` or `setup.cfg`, over `strict = true`                                                                                                              |
| `mutmut`   | `also_copy`, the process isolation options, and the source paths when `python.sourceRoots` is `.`; nitpicker writes `source_paths` and `do_not_mutate` (tests and `exclude`)                                                                                           | every key of `[tool.mutmut]` or `[mutmut]` over nitpicker's; the test files and the `exclude` globs stay in `do_not_mutate`                                                                                                     |
| `coverage` | `concurrency`, `patch` and `plugins`, which the run needs; nitpicker writes `source`, `branch = True`, the test files in `omit`, its `exclude_lines` and an empty `partial_branches`                                                                                   | `exclude_lines`, `exclude_also`, `partial_branches`, `partial_also` and the `omit` of the run and report sections added to nitpicker's, and `timid`, `cover_pylib`, `dynamic_context`, `sigterm`, `disable_warnings` and `core` |

`tools.pyright` covers `pyright` and `basedpyright` alike (there is no `tools.basedpyright`). With the
opt-in a key the project sets overrides nitpicker's and every key it leaves out stays strict, so a
project that only sets `pythonVersion` is still checked in strict mode. The `include` and `exclude`
lists and the `extraPaths` are merged with nitpicker's, so its source roots and `exclude` globs still
apply. `["nitpicker", "project"]` keeps the unlisted behavior: only the keys in the left column are
read. Without the opt-in, mypy sections for the project's own modules (`[mypy-shop.*]` with
`ignore_errors`, `follow_imports = skip` and the like) and sections whose pattern starts with `*` are
dropped, since they silence the code under test; sections for third-party modules are kept. A project
listed without its config, or with one that cannot be parsed, is a tool error. The files are read from
the head checkout and are part of the cache key (pyright's `extends` chain included); their source
paths are resolved against the checkout being checked, and pyright also looks in the parent
directories up to the repository root. The project's mypy `exclude` is kept as written and nitpicker's
is added with `--exclude`. mutmut's notice is printed only when the project's table has keys it
ignores.

`tools.coverage` covers the coverage.py settings of the test step: the first of `.coveragerc`, the
`[coverage:*]` sections of `setup.cfg` or `tox.ini`, and `[tool.coverage]` in `pyproject.toml` that
has coverage settings, the order coverage.py reads them in. `source`, `include`, `branch`,
`parallel`, `data_file`, `relative_files`, `[paths]` and the report settings (`fail_under`,
`show_missing`, the output sections) stay nitpicker's with any `precedence`. With the project listed
first its exclusion regexes and `omit` patterns add to nitpicker's, so a project that lists
`pragma: no cover` gets that pragma back (nitpicker's own list leaves it out);
`["nitpicker", "project"]` takes only the run options in the right column and keeps nitpicker's
exclusions and omits. The run options must be values coverage.py takes (`timid`, `cover_pylib` and
`sigterm` true or false, `core` one of `ctrace`, `pytrace` and `sysmon`, `dynamic_context`
`test_function`, `disable_warnings` warning names); any other value is a tool error, so a value
cannot add lines to the rcfile nitpicker writes. Its notice is printed only when the config sets one
of the keys in the right column, `omit` included. The opted-in config is read from the head checkout
for both sides, with `omit` resolved against the checkout being checked.

import-linter has no `tools` entry: its contracts are the project's own, and nitpicker has none to
merge them with. They run as written in each snapshot, read the way import-linter reads them (the
first of `setup.cfg` and `.importlinter` with an `[importlinter]` section, then
`[tool.importlinter]`; never `tox.ini`), unless `python.importLinter` is `false`.

#### Mutation testing config (typescript and javascript presets)

Stryker runs with nitpicker's config, and the project's `stryker.config.*` or `.stryker.conf.*` is not
read. Unless `mutation` is in `disable`, a project that has one gets the notice `Ignoring
stryker.config.json; opt in with "tools": { "stryker": { "precedence": ["project", "nitpicker"] } }` at
the start of the run. With the opt-in, nitpicker reads the first regular file Stryker itself would find
(`stryker.conf.json`, `.js`, `.mjs` and `.cjs`, then `stryker.config.*`, then the same names with a
leading dot; a directory with such a name is skipped). A JavaScript config is imported once with Node in
the head checkout, in a child process that is stopped after 30 seconds, whose output is capped at
10 MB, and that does not get the CI job summary variable; only the JSON values of its default export are
kept, and whatever the config prints is ignored. While `mutation` is in `disable`, the head policy
does not read it. The merge is shallow, key by key:

| Stryker option                                                                                                                                                                                                                                                                                                                  | With the opt-in                                                                                                                                                                                                                                                                                  |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `mutator` (`excludedMutations`, `plugins`), `ignoreStatic`, `timeoutMS`, `timeoutFactor`, `dryRunTimeoutMinutes`, `concurrency`, `maxTestRunnerReuse`, `disableBail`, `warnings`                                                                                                                                                | the project's value; with `["nitpicker", "project"]` nitpicker's where it sets one (`timeoutMS` and `timeoutFactor` with Jest); a `timeoutMS`, `timeoutFactor` or `dryRunTimeoutMinutes` is never lower than nitpicker's value, or Stryker's default (5000, 1.5 and 5) where nitpicker sets none |
| `vitest.related` (Vitest only; the Vitest config file stays nitpicker's)                                                                                                                                                                                                                                                        | `true` limits Stryker's initial run to the test files that import a mutated module, instead of the whole suite (nitpicker's default is `false`); only with `["project", "nitpicker"]`, since nitpicker sets it                                                                                   |
| `testRunnerNodeArgs`, `checkerNodeArgs`                                                                                                                                                                                                                                                                                         | added after nitpicker's                                                                                                                                                                                                                                                                          |
| `ignorePatterns`                                                                                                                                                                                                                                                                                                                | added before nitpicker's, so nitpicker's own entries still apply                                                                                                                                                                                                                                 |
| `mutate`, `testRunner` and the runner options, `checkers`, `tsconfigFile`, `typescriptChecker`, `disableTypeChecks`, `coverageAnalysis`, `plugins`, `appendPlugins`, `ignorers`, `reporters` and the reporter options, `thresholds`, `tempDirName`, `inPlace`, `incremental`, `buildCommand`, `logLevel` and every other option | nitpicker's; the project's value is ignored                                                                                                                                                                                                                                                      |

`vitest.related: false` is the default because a test that reaches a module only through a spawned process or a dynamic `import()` is not "related" to it in Vitest's graph, so `true` can leave such mutants uncovered and report them as `NoCoverage`. On a large project the whole-suite initial run is the main cost of a mutation run, so a project whose tests import what they test can set `true`; measure it on a few recent changes first, since a widely imported module still pulls in much of the suite.

Everything Stryker needs to run and to report stays nitpicker's, so `["project"]` and
`["project", "nitpicker"]` are the same. A project cannot lower a timeout, because a short one turns
survivors into `Timeout` results that count as caught. The mutants the project's
`mutator.excludedMutations` hides, and with `ignoreStatic` the static mutants Stryker skips, are left
out of the findings, using the config Stryker was actually given, and only when the mutant's reason is
Stryker's own (`Ignored because of excluded mutation "<mutator>"` or the static one); a mutant a
`Stryker disable` comment hides is still an enforceable `mutant-ignored` finding, even when its mutator
is excluded. The project's `thresholds` never fail the run: the gate fails for surviving mutants in
changed code, not for a score. `ignorers` and plugins are not read because the reason an ignorer gives
cannot be told apart from an ignore comment's, and `buildCommand` is not because the coverage run does
not build either. The file is read from the head checkout and applies to both sides of the comparison,
and when the head drops the opt-in the base is run with nitpicker's settings too; the keys nitpicker
reads are part of the head policy, so editing them invalidates cached results. Naming `"project"`
without a config, or with one that cannot be read (invalid JSON, a module that throws, ends the process,
does not finish loading or does not export an object, a list option that is not a list of strings, a
timeout that is not a number of 0 or more, a `mutator` that is not an object, a file that links outside
the project), is a tool error of the `mutation` analyzer.

#### TypeScript compiler options (typescript and javascript presets)

The type check always extends the project's `tsconfig.json` (with the JavaScript preset, a
`jsconfig.json` when there is no `tsconfig.json`; for a solution config, one referenced config), so
its `paths`, `jsx`, module resolution and other settings apply without an opt-in. A solution config
(`"files": []` plus `references`, also through nested solution configs) resolves to the referenced
config that covers the most source and test files, then the most test files, then the first in
reference order, so test files keep their test-runner `types` and `jsx`. The `types` (and `lib`) of
the other referenced configs are merged in, and `rootDir`, `composite`, `outDir` and `tsBuildInfoFile`
are not inherited, so production files keep what they need. When the chosen config has a `rootDir`, files outside it (such as a root `vitest.config.ts`) are left out of the check and the note says so. The run prints one line, such as
`TypeScript: solution tsconfig.json resolved to tsconfig.spec.json (it includes the test files; types merged from tsconfig.build.json)`,
to say which config it used. What `tools.typescript.precedence` decides is who wins for nitpicker's strict options:
`strict` and its family (`noImplicitAny`, `strictNullChecks`, `strictFunctionTypes`,
`strictBindCallApply`, `strictPropertyInitialization`, `noImplicitThis`,
`useUnknownInCatchVariables`, `alwaysStrict`), `noImplicitReturns`, `noFallthroughCasesInSwitch`,
`noUncheckedIndexedAccess`, `forceConsistentCasingInFileNames` and, with the TypeScript preset,
`exactOptionalPropertyTypes`, `noPropertyAccessFromIndexSignature` and `noUncheckedSideEffectImports`.

| `precedence`                              | Strict options                                                                                             |
| ----------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| `["nitpicker"]` (default)                 | nitpicker's values, whatever the tsconfig sets                                                             |
| `["nitpicker", "project"]`                | nitpicker's values; the tsconfig is not read for them (see below)                                          |
| `["project"]`, `["project", "nitpicker"]` | the value the tsconfig sets explicitly (following `extends`) wins; every option it leaves out stays strict |

So a tsconfig that sets only `"noUncheckedIndexedAccess": false` is still checked with every other
strict option. A `strict` the tsconfig sets also decides the members of its family that it leaves
out, as in TypeScript (except `alwaysStrict`, which TypeScript deprecates turning off), and with `strictNullChecks` off `strictPropertyInitialization` and
`exactOptionalPropertyTypes` are turned off too unless the tsconfig sets them, because TypeScript
rejects them without it. `noEmit`, `noCheck`, `skipLibCheck`, `allowJs` and `checkJs`, the files
checked and the excludes stay nitpicker's with every ordering: a tsconfig that sets `noCheck: true`,
which would switch type checking off, is checked anyway, and `skipLibCheck` is on, which also covers
`skipDefaultLibCheck`. Both type check engines and the mutation checker's tsconfig use the same
values, and so do the type-aware lint rules, which read the same config. The values are read from the
head checkout and apply to both sides of the comparison (a base whose tsconfig is still strict is
checked with the head's values), and they are part of the head policy.

With `["nitpicker", "project"]` nitpicker wins every option the tsconfig could set here, so the
tsconfig is not read for them: a missing or unreadable tsconfig is no error of this setting. Whichever ordering is used, the project's other options (`target`,
`paths`, `lib`, `include` and so on) reach the type check through `extends`.

With `"project"` first, naming it without a tsconfig, or with one TypeScript cannot read (invalid
JSON, a missing `extends` target, an option the TypeScript version in use does not know), is a tool
error of the analyzers that use the type check config. The message names the compiler, as in
`tsconfig.json cannot be read by TypeScript 6.0.3: Cannot read file ...`, and a tsconfig that a
symlink moves out of the project is rejected with `must stay inside the project`.

Without the opt-in (the default or an explicit `["nitpicker"]`), a tsconfig that relaxes one of these
options gets the notice `Ignoring strict: false, noUncheckedIndexedAccess: false in tsconfig.json; opt
in with "tools": { "typescript": { "precedence": ["project", "nitpicker"] } }`; when the tsconfig
cannot be read the report says `Could not check the tsconfig for relaxed strict options: ...` instead.
`precedence` cannot be combined with `tools.typescript.project`, which already keeps the selected
config's options as written (see [TypeScript project config](#typescript-project-config)).

#### Test runner configs (typescript and javascript presets)

The coverage, CRAP and test-console runs use the project's own test runner and its config, because
the tests need its setup to run at all. What nitpicker reads from that config without an opt-in, and
what it sets over it whatever the config says:

| Runner      | Read without the opt-in                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | Set by nitpicker                                                                                                                                                                                                                                                                |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Vitest      | the first `vitest.config.*` or `vite.config.*`: environment, setup files, aliases, plugins, `include` (nitpicker's patterns are added only when the config has no `projects` and no `include`; a project's own `include` or `projects` replaces the layout and test-root patterns, so `layout.testRoots: ["spec"]` with `include: ["src/**/*.test.ts"]` does not run `spec`), `exclude` (nitpicker's are added), `projects`, and, while `tools.tests.timeouts` is not set, a `hookTimeout` or an inline project's `testTimeout` above 10 s | `retry: 0`, `allowOnly: false`, `restoreMocks: true`, `bail: 0`, `passWithNoTests: false`, `dangerouslyIgnoreUnhandledErrors: false`, no snapshot writes, the test timeout, `dir`, the reporters, the worker count and the whole `coverage` block                               |
| Jest        | the config Jest itself resolves (`jest.config.*`, the `jest` key in `package.json`, or the test script's `--config`): transforms, environment, setup files, module mapping, `projects`, `testMatch`, `testPathIgnorePatterns` and `bail`                                                                                                                                                                                                                                                                                                   | `--ci`, `--restoreMocks`, `--passWithNoTests` (a run with no test is reported on its own), `--testTimeout`, the worker count, the JSON report, and the coverage options: the babel provider, `collectCoverageFrom` and no thresholds                                            |
| Mocha       | `.mocharc.*` or the `mocha` key in `package.json` (`require`, `ui`, `extension`, `node-option` and the rest), and the test script's options                                                                                                                                                                                                                                                                                                                                                                                                | the test files, `--timeout`, `--retries 0`, `--no-bail`, `--no-forbid-only`, the JSON reporter and V8 coverage; the script's `--bail`, `--forbid-only`, `--reporter`, `--timeout`, `--retries` and watch options are dropped, and so are the rc file's `bail` and `forbid-only` |
| `node:test` | no config file; the test script's options                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | the test files, the reporter, `--test-timeout`, `--test-concurrency` and V8 coverage; the script's `--test-only`, watch, reporter, timeout, concurrency, shard, coverage and snapshot-update options are dropped                                                                |

Coverage never follows the project's config: its include, its exclusions and its thresholds would decide
what nitpicker measures, and an absolute threshold says nothing about the change under review. Code a
project does not want measured goes in `exclude` (see [Configuration](#configuration)). Test timeouts have
their own setting, `tools.tests.timeouts` (see [Test timeout tiers](#test-timeout-tiers)).

`tools.tests.precedence` decides one thing: whether the retries set in the test runner's config apply.
Without the opt-in, a test that fails once fails the run as far as config-level retries in Vitest and
Mocha go. Retries set in test code (a per-test `{ retry }`, `vi.setConfig`, `jest.retryTimes`, Mocha's
`this.retries`) are not controlled by this setting: they are reported in every preset
(`nitpicker/no-test-retry`, Java and Kotlin `RetryInTest`, Python `retry-in-test`).

| `precedence`                              | Retries                                                                                                                                                                                                                                                            |
| ----------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `["nitpicker"]` (default)                 | none: nitpicker sets `retry: 0` (Vitest) and `--retries 0` (Mocha), whatever the config says                                                                                                                                                                       |
| `["nitpicker", "project"]`                | the same: nitpicker always wins, so the config is not read or run, and it is not an error if it is missing or broken                                                                                                                                               |
| `["project"]`, `["project", "nitpicker"]` | Vitest's root `test.retry` (a count up to 10, or `{ count, delay, condition }` with a delay up to 10 s and a RegExp condition without flags), or Mocha's `retries` (0 to 10), as the config sets them; the base keeps `retry: 0` unless its own config opts in too |

Vitest reads the root `test.retry` only. It is passed on the command line, so it applies to every
project; a `test.retry` inside an inline `test.projects` entry is ignored, with the notice `Ignoring
test.retry of the Vitest project "unit" in vitest.config.ts; with the opt-in only test.retry of the root
config applies, to every project` (projects loaded from their own config files are not read). A
function `condition` is rejected, since only a RegExp can be passed on to Vitest. Mocha's `retries` is
what Mocha resolves from the rc file it would use (`.mocharc.cjs`, `.js`, `.mjs`, `.yaml`, `.yml`,
`.jsonc` or `.json`, the first one found), the `mocha` key in `package.json`, or the `--config` and
`--package` of the test script; a `--retries` in the script is dropped as before. The rc file's `bail` and
`forbid-only` are switched off like the script's.

Jest has no retry option in its config (`jest.retryTimes` is called from test code) and `node:test` has no
config file, so listing `"project"` first with either runner is a tool error that says to remove it. The
value is read from the head checkout and applies to both sides when the base opts in too. The config is loaded in
a child process with a timeout (30 s) and an output cap (10 MB): a Vitest config is loaded with vite, a
Mocha config with Mocha's own option loader, and a config that ends the process, prints too much or does
not finish is a tool error of the test runs. Naming `"project"` without the runner's config, with one that
cannot be loaded, or with a retry above the caps or that is not a whole number is a tool error too.
Mutation runs never retry, so a mutant is killed by its first failing test.

Without the opt-in, the config of the runner that runs the tests gets the notice `Ignoring test.retry in
vitest.config.ts; opt in with "tools": { "tests": { "precedence": ["project", "nitpicker"] } }` (or `retries in
.mocharc.yml`, `retries in package.json "mocha"`) when its retry is above 0. Jest and `node:test` projects get
none, since there is nothing to opt into.

#### Test retries in the python, java and kotlin presets

`tools.tests.precedence` takes the same opt-in with these presets, for the retries the build or the
pytest config sets, and nothing else. Without it nothing changes: reruns are off and a test that passes
only on a later attempt is a failing test. With `["project"]` or `["project", "nitpicker"]` the count
the project sets applies, and a test that failed and then passed on a retry of that kind passes;
`["nitpicker", "project"]` keeps retries off. Retries in test code (`@RepeatedTest` with a rerun,
`@Retry`, `@pytest.mark.flaky`, a retry loop) stay reported by `retry-in-test` and `RetryInTest`, and a
`flaky`-marked pytest test still counts as failed.

| Build  | Read from the head checkout                                                                                                                                  | Applied as                                                                                                                                          |
| ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| pytest | `reruns`, `reruns_delay` (pytest-rerunfailures) and `retries`, `retry_delay` (pytest-retry) in the pytest config or its `addopts`, up to 10 retries and 60 s | `-o reruns=N`, `-o retries=N` and the delays, for the plugins that are installed; `NITPICKER_CONFIG_RETRIES=1` tells the timing check to stand down |
| Gradle | `maxRetries` of the `org.gradle.test-retry` plugin or Develocity's `testRetry`, in `build.gradle` or `build.gradle.kts`, up to 10                            | the init script sets `maxRetries` to the value instead of 0; `failOnPassedAfterRetry` is only forced when it is 0                                   |
| Maven  | `rerunFailingTestsCount` of `maven-surefire-plugin` and `maven-failsafe-plugin` in the POM configuration or `properties`, up to 10                           | `-Dsurefire.rerunFailingTestsCount` and `-Dfailsafe.rerunFailingTestsCount` get the value, and `flakyFailure` and `flakyError` cases pass           |

Kotlin on Gradle and on Maven follow the Java rows. The count is not per module: the highest value any build file of the project declares applies to every module (a module that sets fewer retries gets the highest one too, and a module that sets none gets it as well), and the policy review names the build file the changed value is declared in. The value is read from the head checkout and applies
to both sides when the base opts in too; a base that does not opt in keeps no retries. A conditional
Gradle setting, a count above 10 or one that is not a literal whole number is a tool error that names the
file. Without the opt-in the run prints `Ignoring maxRetries in build.gradle; opt in with "tools": {
"tests": { "precedence": ["project", "nitpicker"] } }` (or `rerunFailingTestsCount in pom.xml`, `reruns in
pytest.ini`). Go has no test retry setting, so it takes no opt-in.

#### Tools without a `precedence`

Every name `tools` accepts takes a `precedence`. A tool nitpicker runs that is not listed there has
no project config to layer, or one that is already covered by another entry, for these reasons:

| Tools                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | Why there is no `precedence`                                                                                                                                                                                                                             |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `oxlint`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | The lint engine, chosen with "tools.eslint.engine"; "tools.eslint.precedence" layers the project's ESLint config on both engines                                                                                                                         |
| `vitest`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | A test runner, covered by "tools.tests.precedence" (retries) and "tools.tests.runner"                                                                                                                                                                    |
| `basedpyright`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | A variant of the type checker covered by "tools.pyright.precedence", which reads its tables too                                                                                                                                                          |
| `coverage-py`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | Covered by "tools.coverage.precedence"                                                                                                                                                                                                                   |
| `import-linter`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | Its contracts are the project's own and nitpicker has none to merge them with; they run as written                                                                                                                                                       |
| `archunit`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | Its rules are the project's own test classes, run as written, and nitpicker has none to merge them with                                                                                                                                                  |
| `revive`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | Runs as a library with one fixed setting per configurable rule, so a project revive.toml is not read; an exception with a reason (the "revive/<rule>" finding) is the route for code that is right                                                       |
| `gosec`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | Runs every rule with fixed limits, so a project .gosec.json or #nosec comment is not read; an exception with a reason (the "gosec/<rule>" finding) is the route for code that is right                                                                   |
| `ruff-format`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | The format check of ruff, covered by "tools.ruff.precedence"                                                                                                                                                                                             |
| `test-console`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | Reads the console output of the test run, which has no config of its own; the run follows "tools.tests.precedence"                                                                                                                                       |
| `jacoco`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | Nitpicker's init script applies its own JaCoCo agent and report; the coverage numbers feed the changed-line checks, so a project's report settings cannot be layered without moving them                                                                 |
| `google-java-format`, `palantir-java-format`                                                                                                                                                                                                                                                                                                                                                                                                                                                       | The formatter is followed from the build file as a layout convention (see "conventions" with "java.formatter"), not as a config file                                                                                                                     |
| `javac`, `kotlinc`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | Compiles with the compiler flags nitpicker sets; the build file decides the language level only                                                                                                                                                          |
| `forbiddenapis`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | Nitpicker's own signature lists; there is no project config of the same kind                                                                                                                                                                             |
| `spring`, `dependencies`, `kotlin-source`, `effects`, `crap`, `structure`, `coupling`, `facts`, `test-runtime`, `repository-hygiene`, `change-history`, `entry-points`, `coding-standards`, `go-rules`, `python-rules`                                                                                                                                                                                                                                                                             | Nitpicker's own analyzer: it has no tool config file of the project to read, so there is nothing to layer                                                                                                                                                |
| `mutation`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | Covered by "tools.stryker.precedence" with the TypeScript and JavaScript presets; the Go mutation runner is nitpicker's own                                                                                                                              |
| `coverage`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | The test runner's coverage report, produced with nitpicker's options so the changed-line checks can read it                                                                                                                                              |
| `dead-code`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | Covered by "tools.knip.precedence"                                                                                                                                                                                                                       |
| `dependency-architecture`                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | Covered by "tools.dependency-cruiser.precedence"                                                                                                                                                                                                         |
| `duplicates`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | Covered by "tools.jscpd.precedence"                                                                                                                                                                                                                      |
| `deadcode`, `errcheck`, `modernize`, `bodyclose`, `rowserrcheck`, `sqlclosecheck`, `noctx`, `errorlint`, `nilerr`, `nilnil`, `errname`, `contextcheck`, `containedctx`, `fatcontext`, `exhaustive`, `recvcheck`, `durationcheck`, `makezero`, `reassign`, `unconvert`, `wastedassign`, `thelper`, `tparallel`, `testifylint`, `usetesting`, `asciicheck`, `bidichk`, `gocheckcompilerdirectives`, `canonicalheader`, `musttag`, `perfsprint`, `usestdlibvars`, `sloglint`, `spancheck`, `gocritic` | Runs from the linter program nitpicker pins with its own checks enabled; the project's golangci-lint selection would switch checks off, so only the formatter options and the staticcheck checks are read (see "gofumpt", "goimports" and "staticcheck") |
| `vet`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | Go vet runs as the toolchain ships it, with the build tags from "go.buildTags"                                                                                                                                                                           |
| `rustfmt`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | Runs as the project's toolchain ships it and reads the project's own rustfmt.toml, so the project's settings always apply                                                                                                                                |
| `clippy`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | Runs with the preset's lint set on the command line; the project's clippy.toml settings (such as disallowed-methods) still apply, and an exception with a reason (the "clippy/<lint>" finding) is the route for code that is right                       |
| `rustc`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | The compiler's own warnings from the same build as clippy; an exception with a reason (the "rustc/<lint>" finding) is the route for code that is right                                                                                                   |
| `build`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | The compile errors of the clippy build; code that does not compile has no setting                                                                                                                                                                        |

### Lint engine

The lint analyzers apply nitpicker's ESLint policy, but by default they run it on
[oxlint](https://oxc.rs), which is several times faster. Rules oxlint has its own port of run
natively, type-aware rules run on its TypeScript 7 checker, and every other rule (nitpicker's own,
and plugins oxlint lacks) runs inside oxlint through the original ESLint plugin. The few type-aware
plugin rules oxlint cannot run still run on ESLint, for those rules only. A project config opted in
with `tools.eslint.precedence` is layered the same way on both engines; see
[ESLint configs](#eslint-configs-typescript-and-javascript-presets).

oxlint also has rules of its own that no ESLint plugin provides. nitpicker runs none of them:
oxlint's native-only rules, including whole categories such as `perf` or `pedantic`, stay off.

Findings match ESLint's with these known differences:

- Type-aware rules see the project through TypeScript 7, so a rule such as
  `@typescript-eslint/unbound-method` can find a few cases TypeScript 6 missed.
  TypeScript 7 removed some compiler options, so oxlint gets a copy of the lint config with those
  unset (TypeScript 7's defaults apply), `rootDir` unset, `isolatedDeclarations` off, and `types` that
  are not installed and options TypeScript 6 does not know left out, and `es2026` read as `esnext`.
  A config error oxlint still reports fails the analyzer; see
  [The TypeScript config cannot be read](troubleshooting.md#the-typescript-config-cannot-be-read).
- A disable comment for a rule the analyzer does not run is reported as unused, where ESLint
  reports that the rule definition was not found.
- Rules oxlint has its own port of word some messages differently, and a few report a different
  column. Switching engines therefore shows those findings as new once.
- Files and folders whose names start with a dot are not linted.

To run the policy on ESLint itself, set the engine:

```json
{ "tools": { "eslint": { "engine": "eslint" } } }
```

### Type-aware linter

oxlint runs the lint rules that need types in a second program. By default that is the linter inside
tsrs, the [TypeScript compiler](#typescript-compiler) nitpicker installs. On 24 Backstage packages it took
about 70% less CPU time than tsgolint, the program that ran these rules before. To go back to tsgolint:

```json
{ "tools": { "eslint": { "typedLinter": "tsgolint" } } }
```

`"typescript": { "compiler": "tsgo" }` under `tools` goes back as well, for the type check too.

tsrs is a release candidate; nitpicker pins its exact version. Its findings differ a little, because it
follows newer releases of tsgolint than the one nitpicker installs. On those packages 75 of about 11,100
findings were new and 23 were gone. One difference is known to be wrong: `no-unnecessary-type-assertion`
misses a cast that does nothing on a call of a generic function.

By itself, `no-deprecated` in this linter reports `computed` in `use({ type: 'member', computed: true })`
even when only the type with `type: 'enum'` deprecates it. nitpicker's engine finds these keys and drops
the reports, so that a key is reported only when every type the object can be deprecates it.
Where the engine or a `tsconfig.json` is missing, or the engine does not get the types of every
file, tsgolint stays the default.

On Windows, and when no tsrs is installed or none can start, tsgolint runs. With `"typedLinter": "tsrs"` the
notes of the report say so, and the linter inside tsrs then runs with either `compiler` and without the
engine too. When the tsrs linter starts and then fails, the run stops with an error. The setting has no
effect with `"engine": "eslint"`.

### Type check engine

The `typescript-typecheck` analyzer type checks with TypeScript 7, the native compiler, which is
much faster than TypeScript 5 and 6. nitpicker installs and pins TypeScript 7 itself. When the
config uses an option TypeScript 7 removed, the check runs with the closest setting TypeScript 7
has, as the type-aware lint rules do: `baseUrl` becomes `paths` entries relative to it plus a `"*"`
entry for bare imports, `target: "ES5"` becomes `ES2015`, and `moduleResolution: "node"` or
`"classic"`, `esModuleInterop: false`, `allowSyntheticDefaultImports: false`, `alwaysStrict: false`
and `downlevelIteration` are unset, so TypeScript 7's defaults apply, except that `"node"` still
ignores the `exports` and `imports` of a package. The type check, but not the lint rules, also
accepts calls of an `import * as` namespace that are only errors with `esModuleInterop`, when the
project has it off. In a project below
TypeScript 6, the type check and the type-aware lint rules keep these defaults of its own `tsc`:
without `types`, every installed `@types` package is loaded; without `module` and with no `target` or
one below ES2015, `export =` and `import x = require()` are accepted (`module: "preserve"`); and
without `target`, unless `module` is a `node` kind, class fields are assigned rather than defined;
with CommonJS modules and no `moduleResolution`, imports resolve as with `"node"`; and an installed
`@typescript/lib-*` package replaces the library it is named after.
Other defaults that TypeScript 6 changed are TypeScript 7's, and the strict options stay nitpicker's (see
[TypeScript compiler options](#typescript-compiler-options-typescript-and-javascript-presets)). A run uses the project's own
`typescript` package instead, as before, when the config sets an option TypeScript 7 cannot express
(`module` `AMD`, `UMD` or `System`, `outFile`) or no longer knows, or when TypeScript 7's compiler is
not installed for the platform. The report does not say which engine a run used; set the engine to
choose one.

Projects on TypeScript 5.0 and newer are supported. TypeScript older than 5.7 cannot read what
nitpicker asks of it, so for those projects nitpicker's analyzers use its own TypeScript 6.0, as for
TypeScript 7, which needs Node.js 22.19 or newer. The project's tests keep the project's TypeScript.
On an older Node.js the oldest supported TypeScript is 5.7. The mutation checker runs on TypeScript 6.0 with the
defaults of the older compiler and without the options it removed.
The type check uses TypeScript 7 semantics, so it can report errors that the project's own older
`tsc` does not. A tsconfig with an option TypeScript 5.5 removed (`importsNotUsedAsValues`,
`preserveValueImports`, `suppressImplicitAnyIndexErrors` and the like) is type checked with the
project's own TypeScript, where `noUncheckedSideEffectImports` is not checked. The type-aware lint
rules read it without those options.

Projects on TypeScript 7 (the native compiler) are supported. TypeScript 7's npm package has no
JavaScript API, which nitpicker's analyzers and typescript-eslint read source files with, so on such
a project nitpicker reads them with its own TypeScript 6.0, the JavaScript release that matches
TypeScript 7's behavior, and redirects `typescript` to it in the processes it starts. That needs
Node.js 22.19 or newer. The type check still runs on the project's own TypeScript 7 with the
`project` engine, and an option it removed is reported as the project's compiler reports it.

The redirect applies only to modules loaded from a `node_modules` package, so the project's own
code and tests, including the test runs nitpicker starts for coverage and mutation, keep getting the
project's TypeScript 7; a dependency they load that reads `typescript` gets TypeScript 6.0's API. A
project with no `typescript` installed is read and type checked with nitpicker's own TypeScript.

Findings match the project's own TypeScript, with the same messages, positions and symbols, except:

- TypeScript adds "Did you mean ...?" to a limited number of unknown-name errors. TypeScript 7
  checks files on several checkers, each with its own limit, so it adds the suggestion to more of
  them.
- A misspelled compiler option close to a real one is TS5025 ("Did you mean ...?") on TypeScript 5
  and 6 and TS5023 on TypeScript 7.
- A "file is in the program because" note names the include pattern or `files` entry that
  matched, where the project's TypeScript says "Root file specified for compilation".
- A few messages are worded differently, such as "No overload matches this call" details and
  paths in `/// <reference path>` errors, and an unbuilt project reference is read from its
  sources instead of being reported as not built.
- TypeScript 7 lists the members of a union or an object type in another order in some messages.
- On a config with an option TypeScript 7 removed, the replacement settings resolve some imports
  differently: a workspace package whose `types` or `main` points at a build output that does not
  exist yet is not found (TS2307) where `moduleResolution: "node"` fell back to the package's
  `index.ts`, and files outside the config's folder that TypeScript 7 now type checks are reported
  as outside `rootDir` (TS6059).

Switching engines therefore shows those findings as new once. Paths inside messages are relative
to the project, so they are the same on both sides of the comparison.

Some diagnostics are left out on purpose, as known differences from `tsc`, because they report code
that is correct once another error is fixed or that only matters to a build that emits files:

- In a file with an unresolved import (TS2307, TS2305, TS2792 or TS7016), the errors that follow
  from the lost types are not reported: implicit `any` parameters (TS7006, TS7031), values of type
  `unknown` (TS18046) and unused `@ts-expect-error` directives (TS2578). The unresolved import is
  reported, and the rest comes back once it resolves.
- On a config with `declaration`, an exported value whose inferred type cannot be named without a
  reference into another package's `node_modules` (TS2742, TS2883, and the "has or is using name
  ... from external module ... but cannot be named" errors TS4023, TS4026, TS4029, TS4038, TS4041,
  TS4050, TS4053, TS4058, TS4061, TS4068, TS4071, TS4076, TS4095, TS4098 and TS4108) is not reported. These errors depend on how the packages are
  installed and only matter to a build that writes `.d.ts` files; nitpicker never emits. Other
  declaration errors, such as those of `isolatedDeclarations`, stay reported.
- A file outside the project's `rootDir` (TS6059) is not reported: `rootDir` only steers where
  emitted files go, and the test and tool files that put such files in the check come from
  nitpicker's include list, which `tsc -p` on the project's own config never sees. `rootDir` and
  `outDir` stay set, because module resolution maps a package's `exports` that point at the build
  output back to the sources through them; the generated config unsets `composite` and
  `tsBuildInfoFile`.

Config diagnostics, such as a removed or unknown compiler option, are reported against the
project's own config, the one nitpicker's type check config extends (`tsconfig.json`,
`jsconfig.json` in a JavaScript project, the config `tools.typescript.project` names, or the
referenced config of a solution `tsconfig.json`), so an exception can name that path. A project without one gets
nitpicker's own config, `languages/typescript/preset/defaults/tsconfig.quality.json`, as the path.
An unknown option is reported at its line in the config that sets it, and the type check still runs,
as `tsc` does; other option diagnostics are reported on the file, without a line. Any other config
error, such as broken JSON or an `extends` that names a missing file, stops the analyzer, and the
message names the project's config.

Both sides of the comparison are type checked with the TypeScript of the current checkout, so their
findings come from the same compiler. On a branch that upgrades TypeScript, the base is checked
with the new version too: an option it removed or a check it changed shows up on both sides and is
not reported as new, even though the base's own compiler never reported it.

To always type check with the project's own TypeScript, set the engine:

```json
{ "tools": { "typescript": { "engine": "project" } } }
```

The engine also picks the compiler that type-checks surviving and uncovered mutants after Stryker
finishes (mutants killed by tests are never type-checked). With `native`, surviving mutants are
checked with nitpicker's own TypeScript 7, in both comparison and full (`--all`) runs, including
configs with `references` and under Deno. It falls back to incremental TypeScript 6 under the same
conditions as the type check. Both compilers find the same compile errors, so the choice changes
how long mutation takes, not its findings.

### TypeScript compiler

With the `native` engine, the type check and the type-aware checks on nitpicker's engine run tsrs,
a Rust port of TypeScript 7 that pins one TypeScript version and answers exactly like it, with
less CPU and memory. nitpicker installs `tsrs@7.1.0-rc.3` as a
dependency, which pins TypeScript 7.1.1-rc, the version nitpicker's engine speaks. To run
TypeScript 7 (`tsgo`) instead:

```json
{ "tools": { "typescript": { "compiler": "tsgo" } } }
```

Without a `compiler` setting, nitpicker uses tsgo when no tsrs binary is installed for the
platform or none starts (tsrs publishes Windows, macOS and Linux builds for x64 and arm64, glibc and
musl; the glibc build needs glibc 2.34, and on an older glibc nitpicker uses the static musl build
(downloaded when it is not installed), then tsgo, and prints one line saying so). Set
`TSRS_BINARY` to a tsrs executable to use that file instead (nitpicker then uses only that file,
and uses tsgo when it does not exist). A tsrs that pins another TypeScript version is refused by the engine. A comparison of a change
checks its base with the compiler the head names, and cached results are keyed on the tsrs build.

With `"compiler": "tsrs"` and no usable tsrs, the type check stops with an error that says what to
install. Without a compiler, here or when no TypeScript 7 compiler is installed, the lint of
TypeScript files stops with an error that names nitpicker's own rules that need types; the engine's
other type-aware checks run without types. The type check uses `compiler` only with the `native` engine; the engine's type-aware
checks use it with either engine. Surviving-mutant type checks keep TypeScript 7 (`tsgo`). The
type-aware lint rules that oxlint runs follow `"compiler": "tsgo"` too, unless
[a setting of their own](#type-aware-linter) names their linter.

### TypeScript project config

To use your project's own type scope and compiler options for type checking and mutation
testing's survivor type check, explicitly select a config in `nitpicker.config.json`:

```json
{ "tools": { "typescript": { "project": "tsconfig.json" } } }
```

The path must name a JSON config file inside the project, relative to its root. Nested configs
and their `extends` are supported. Each snapshot reads its own copy of that config. Its options,
`files`, `include` and `exclude` are retained; nitpicker adds its configured `exclude` patterns
and sets `noEmit: true` and `noCheck: false`. Imported files and explicit `files` entries follow TypeScript's usual
exclusion semantics. The preset does not add strictness, JavaScript inputs or DOM libraries to
an explicitly selected config. A missing config is an error, without a preset fallback. Because the
selected config's options are used as written, `project` cannot be combined with
`tools.typescript.precedence`.

`project` selects the config independently of `engine`, so both keys can be set together. With
no `project`, nitpicker keeps its strict preset and automatic root tsconfig/jsconfig layering.
Other analyzers still enforce nitpicker's rules and source/test layout.

Troubleshooting: the failures this preset meets are listed in the
[TypeScript and JavaScript preset guide](typescript-strict-preset/troubleshooting.md).

## Test runners

Coverage, CRAP and mutation run the project's tests with the runner the project already uses:
Vitest, Jest, `node:test` or Mocha. nitpicker goes through these steps in order and takes the runner
from the first step that names one. When a step names more than one runner (a `test` script running
two, a Jest config next to a `test:unit` script running Vitest, as many test files for each, or two
runner dependencies), coverage, CRAP and mutation stop with exit 2 before any check runs, naming
each runner with its evidence, until `tools.tests.runner` chooses one. A run without them goes on:
the test-file lint rules follow the runner the later steps favour among the ones named (else the
first one named), and a notice says which until `tools.tests.runner` chooses.

1. `tools.tests.runner` in `nitpicker.config.json`: `"vitest"`, `"jest"`, `"node"` or `"mocha"`.
2. The runner the `test` script in `package.json` calls, following the scripts it runs:
   `npm run <name>` (also with `--silent` or `-s`), `npm test`, `yarn <name>`, `yarn run <name>`,
   `pnpm <name>`, `pnpm run <name>`, `bun run <name>`, and the scripts `run-s`, `run-p` and
   `npm-run-all` run, name globs such as `test:*` included. `react-scripts test`, `craco test`,
   `react-app-rewired test` and `rescripts test` are Jest, `ts-mocha` is Mocha with `ts-node`, and
   `tsx --test` is `node:test` with the `tsx` loader.
3. The runners the other `test*` scripts call, together with the runners' config files:
   `vitest.config.*` or `vitest.workspace.*`, `jest.config.*` or a `jest` key in `package.json`,
   `.mocharc.*` or a `mocha` key in `package.json`.
4. The runner the test files import: `vitest`, `@jest/globals`, `mocha` or `node:test`. The runner
   most test files import wins; each test file counts once, however often it imports the runner.
   The test files here are the files under the test roots, the source roots' `*.test.*`,
   `*.spec.*` and `__tests__/` files, and the files any runner's default patterns match, so a
   `test/greeting.js` counts.
5. The runner in `dependencies` or `devDependencies`. `ts-jest`, `babel-jest`, `@jest/globals`,
   `react-scripts`, `@craco/craco`, `react-app-rewired` and `@rescripts/cli` count as Jest.
6. Vitest.

In a comparison the base snapshot runs its tests with its own runner: its `tools.tests.runner`, else
the head's, else what the base checkout alone shows through the same steps. When the base commit
uses another runner, its tests run with that runner, and with the test files that runner finds in
the base checkout, if it is installed in the project; when it is not, coverage
and CRAP are not compared on that change and nitpicker says so. The `test-only-export` check leaves
out the `jest*` and `vitest*` config files and `.mocharc.*`, whichever runner the project uses.

From the script nitpicker also takes the environment variables (`NODE_ENV=test`, also through
`cross-env`), the Node options before the runner (`node --import tsx --test`) and the runner's own
options (`--config`, `--require`, test file patterns). It drops the options it sets itself (watch
mode, coverage, reporters, timeouts and worker counts) and Jest's options that run only some of the
tests (`--shard`, `-t`, `--findRelatedTests`, `--onlyChanged`, `--changedSince`, `--lastCommit`,
`--onlyFailures`); `--selectProjects` stays. Steps the script runs before the tests, such as
`tsc && jest`, are not run: a failing test run names them so you can run them first. Tests use the resolved named-project timeout (10 000 ms by default) and run at most 4 files at once (Mocha, and Jest with `--runInBand`, run them one
after another), and they must pass for coverage, CRAP and mutation to run.

- **Vitest** loads the project's `vitest.config.*` or `vite.config.*` (the first found, `.ts`,
  `.mts`, `.cts`, `.js`, `.mjs` or `.cjs`). Its environment, setup files, aliases and plugins
  apply. nitpicker runs the `*.test.*` and `*.spec.*` files under the source and test roots,
  ignores the project's `test.dir`, and restores mocks after every test. A Vitest project needs
  `@vitest/coverage-v8` at its Vitest version.
- **Jest** runs with the project's Jest config, so its `testMatch`, `roots`, transforms and
  environment decide which files run and how. nitpicker collects coverage from the source roots
  with Jest's Babel coverage provider, relative to the config's `rootDir` (such as NestJS's
  `"rootDir": "src"`), and restores mocks after every test (`--restoreMocks`). A config whose
  projects cover none of the source files is a tool error. `react-scripts test`, `craco test`,
  `react-app-rewired test` and `rescripts test` run through the project's installed
  `react-scripts`, `@craco/craco`, `react-app-rewired` or `@rescripts/cli`, and mutation uses
  Stryker's Create React App support or the craco Jest config.
  Mutation uses Stryker's Jest runner, with the test transform's own type check turned off
  (`ts-jest` would reject the instrumented code); the TypeScript checker still type checks each
  mutant.
- **`node:test`** runs `node --test` with the script's test patterns (Node's default patterns when
  the script names none) and the test files under the test roots. TypeScript tests run with Node's
  type stripping (Node's transform mode for enums, namespaces and parameter properties), or with
  the loader the script names, such as `tsx` or `ts-node/register`. Each test file runs once. A
  failing `before` hook shows its error on the tests it cancelled. nitpicker preloads a module that
  restores, after each test, the doubles that test and its `beforeEach` hooks made with the shared
  `mock`; doubles a `before` hook made stay until the suite restores them. The preload leaves the
  processes a test forks alone. Mutation uses Stryker's tap runner, with the same preload.
- **Mocha** runs with the project's `.mocharc.*`, the script's options and specs, and the test
  files under the test roots. Loaders such as `ts-node/register` and `tsx` work in-process and in
  the child process Mocha starts for Node options. A test file that fails to load is reported as
  that file failing. When the project has sinon, a root hook plugin nitpicker adds restores, after
  each test, the sinon doubles (clocks from `sinon.useFakeTimers()` included) that test and its
  `beforeEach` hooks made; doubles a `before` hook made stay until the suite calls
  `sinon.restore()`. Mutation uses Stryker's Mocha runner with the options Mocha itself merges
  from the script, `.mocharc.*` and `package.json`; Stryker's Mocha runner supports Mocha up to 12,
  so on a newer Mocha mutation is skipped with a notice while coverage and CRAP still run.

For `node:test` and Mocha, nitpicker reads coverage from V8 (`NODE_V8_COVERAGE`) and maps it to
branches the way Vitest's coverage does, so a finding names the same `if`, `?:` or `??` arm. When a
loader rewrote a file, nitpicker records the code that ran and maps it back through the loader's
source map; a loader that writes no source map is a tool error. Coverage from child processes and
workers is merged. A `ts-node` target below ES2022 is raised to ES2022 for the coverage run (class
field semantics kept), so `??` and `?.` are not counted as extra branches. A `.tsx` file no test
loaded is not reported.

Lint follows the runner too: test files get the same strictness under every runner, through
`@vitest/eslint-plugin` for Vitest and `eslint-plugin-jest`'s structural rules for Jest (`jest/`),
`node:test` (`node-test/`) and Mocha (`mocha/`). nitpicker's own test rules know each runner's
mocks, fake timers and timeouts, and their messages name that runner's API. Type checks use the
runner's globals (`@types/jest` or `@types/mocha` when installed). When a Jest or Mocha project has
not installed them, the type check does not report the errors the runner's globals cause in test
files (`describe` or `expect` not found), and a notice names the package to install.

Which files are tests follows the runner as well. When an analyzer of the preset runs, nitpicker
reads the runner's test file patterns from the head checkout and records them in the head policy as
`tools.tests.testFiles`, so the policy hash includes them; a base snapshot that runs another runner
reads that runner's patterns from the base checkout. The project's Vite, Jest and Mocha configs
load in a child process. When one cannot be read, nitpicker takes the runner's default patterns and
says so in a notice.

- **Vitest**: `*.test.*` and `*.spec.*`, plus the config's `test.include` and `test.exclude`.
- **Jest**: the config's `testMatch`, `testRegex` and `testPathIgnorePatterns`, read with
  `jest --showConfig` through the test script's options (`--config`) and its launcher
  (`react-scripts test`, `craco test`, `react-app-rewired test`, `rescripts test`), so a Create
  React App or craco project is read with the config those tools build; else Jest's defaults,
  `__tests__/` and `*.test.*`/`*.spec.*`. Each project's matches count under its `roots` only,
  and a project whose `runner` does not run tests (`jest-runner-eslint`, `jest-runner-tsc`) adds
  none.
- **`node:test`**: the patterns the `node --test` script names, else Node's defaults: `*.test.*`,
  `*-test.*`, `*_test.*`, `test-*.*`, `test.*` and every file under a `test/` folder.
- **Mocha**: the spec of the script, `.mocharc.*` or `package.json`, else `test/*.{js,cjs,mjs}`.

A file under the source roots that matches those patterns is a test, not production code: the test
lint rules apply to it, coverage, CRAP and mutation leave it out, the test-runtime analysis times it,
and the dependency architecture rules treat it as a test (a colocated `greet-test.js` in `domain/`
is not held to the domain rules, and production code may not import it). The message of
`nitpicker/test-must-use-production-runtime` names the runner's naming when it sends a shared
helper to a file that is not a test. Globs are matched as globs. A Jest config that finds its tests
only through `testRegex` is matched against the project's files, and the tools that take globs or
paths (ESLint, dependency-cruiser) get the matching files by their literal paths.

With Jest, `node:test` and Mocha any file under the test roots counts as a test when nitpicker
decides whether coverage runs; with Vitest only `*.test.*` and `*.spec.*` files do. A runner that
runs no test while nitpicker sees test files is a tool error that names one of them.

Which tests run in the DOM follows the runner too. Vitest's `environment` and Jest's
`testEnvironment` (read through the same `jest --showConfig`, project by project) set the default,
and a `@vitest-environment` or `@jest-environment` comment sets it for one file. Mocha and
`node:test` read no environment comment: a test file runs in the DOM when the setup that runs
before every test file registers a global DOM, that is `global-jsdom`, `jsdom-global` or
`@happy-dom/global-registrator` (or a local setup file that imports one) in Mocha's `require`
(the script or `.mocharc.*`) or in the `--import` and `--require` options of the `node --test`
script. `nitpicker/no-unused-dom-environment` reports a test file that runs in a DOM but never uses
it. Under Vitest and Jest its message asks for a `node` environment comment, or a `node` default
with the DOM comment on the DOM tests; under Mocha and `node:test` it asks to take the registration
out of that setup and import it at the top of the test files that use the DOM, or to move those
files to a separate Mocha or `node --test` run that registers it, and a test file that imports a
registrar itself but never uses the DOM is told to remove the import. In a project without React,
the production files the DOM tests import (followed through relative imports) get the browser
globals, with the confusing ones (`event`, `name`, `status`, ...) restricted to `window.<name>`
outside `domain/`, as in a React project; production code no DOM test reaches, such as a Node
server, does not, so its use of `document` is still reported. When a test runs in a DOM, the type
check adds the DOM lib to the shipped tsconfig, or to a project tsconfig whose `lib` leaves it out.

## Adopting nitpicker on existing code

Because only new findings fail, most analyzers need no preparation. The `coding-standards` analyzer
is stricter: it fails on every violation of its rules unless an inventory lists the site. To adopt
nitpicker without fixing everything first:

1. Run `npx nitpicker --all` at the project root to list the violations present now.
2. Record the `coding-standards` sites in `nitpicker.legacy.json` at the project root, as
   `{ "sites": [{ "file", "rule", "source", "count" }] }`, and commit it. To keep it elsewhere, set
   `"legacyInventory"` in `nitpicker.config.json` to a path inside the project.
3. Only the listed sites, up to their `count`, are allowed. A new or extra occurrence is a new
   finding.
4. When a site is fixed, remove it from the inventory so it cannot come back. Do not add new code
   to the inventory.

The inventory is read from the head commit and applied to both sides, and its content is part of
the policy hash.

You can also relax the gate while you adopt it: `disable` analyzers you are not ready for,
`exclude` vendored code (generated code needs only its generator marker), and set `layout` if your
sources are not under `src/`. Each
of these is visible in the report. Remove them as the codebase improves.

## Container images

The repository's `Dockerfile` builds one image per preset family, so the gate runs in any CI without
installing a toolchain on the host. Every image has Node 24, Git, nitpicker installed from source as
`nitpicker` (the entrypoint), Corepack (pnpm and Yarn, downloaded on first use), Bun 1.4.2 for the
base's dependency install, and `/work` as the working directory. The images are published for
`linux/amd64` and `linux/arm64`: every tag is a multi-arch manifest, so Docker on Apple Silicon or
on an arm64 CI runner pulls the native image without emulation. Each variant is built and
smoke-tested on a native runner of both architectures before it is published.

| Image (target) | Presets                | Adds to the base                                                          | Size         |
| -------------- | ---------------------- | ------------------------------------------------------------------------- | ------------ |
| `typescript`   | typescript, javascript | nothing; the default target                                               | about 1.2 GB |
| `jvm`          | java, kotlin           | Temurin JDK 21, Maven 3.9 and Gradle 8.14 (for projects without wrappers) | about 1.9 GB |
| `python`       | python                 | uv, CPython 3.13 managed by uv, and Poetry                                | about 1.5 GB |
| `all`          | every preset           | everything above                                                          | about 2.3 GB |

The first release after the images were added publishes them, and every release after it, to
GitHub Container Registry as `ghcr.io/jhondoe15/nitpicker:<version>-<target>` (for example
`:0.2.0-jvm`); the TypeScript image is also `:<version>`, and a stable release moves
`:latest-<target>` and `:latest`. Until the package is made public they can be pulled only after
`docker login ghcr.io`. To build one yourself, from the repository root:

```sh
docker build --target jvm -t nitpicker:jvm .
docker run --rm -v "$PWD":/work nitpicker:jvm            # same as: npx nitpicker
docker run --rm -v "$PWD":/work nitpicker:jvm --base origin/main --output reports/quality/diff
```

Mount your project at `/work`. The image marks `/work` as a Git `safe.directory`, so a checkout
owned by another user works. Arguments after the image name are nitpicker's arguments and the exit
codes are the same (0, 1, 2). The project's history must contain the merge base (`fetch-depth: 0` in
`actions/checkout`), and `--base` names it as it does outside a container.

Run the container as yourself with `--user "$(id -u):$(id -g)"`, so that the reports and anything
the container installs in the checkout belong to you rather than to root. Any user works, with or
without a passwd entry: the home directory (`/home/nitpicker`), the Corepack cache and the uv Python
directory are writable for everyone, and Gradle and Maven keep their caches in that home directory
whoever runs them. Mount a directory at `/home/nitpicker` to keep the npm, pnpm, Yarn, Bun, uv,
Poetry, Gradle and Maven caches between runs; a host directory you own works with `--user`. The
examples below leave out `--user` and the cache mount for brevity.

The gate needs network access: the base's dependency install runs the project's package manager,
and the Java and Kotlin tools come from Maven Central and the Gradle plugin portal on first use.
Credentials for a private registry reach the container only if you pass them: environment variables
that the project's `.npmrc` reads (`-e NODE_AUTH_TOKEN`), uv's and Poetry's index variables, or a
file mounted into the home directory (`-v ~/.npmrc:/home/nitpicker/.npmrc:ro`,
`/home/nitpicker/.m2/settings.xml`, `/home/nitpicker/.gradle/gradle.properties`).

What each project provides:

- **TypeScript and JavaScript.** Dependencies installed in `node_modules` (`vitest`,
  `@vitest/coverage-v8` and `typescript` are resolved from the project, as with `npx`). Install them
  in the image, with the package manager the project uses (`--user` makes them yours):

  ```sh
  docker run --rm --user "$(id -u):$(id -g)" -v "$PWD":/work --entrypoint npm nitpicker:typescript ci
  # pnpm: --entrypoint pnpm nitpicker:typescript install --frozen-lockfile
  # Yarn: --entrypoint yarn nitpicker:typescript install --immutable (Yarn 1: --frozen-lockfile)
  # Bun:  --entrypoint bun nitpicker:typescript install --frozen-lockfile
  ```

  A `node_modules` installed on the host works only when the host and the image have the same
  operating system and architecture (a Linux x86-64 host with the amd64 image, a Linux arm64 host
  with the arm64 image): on macOS or Windows, or on another architecture, its native packages
  (esbuild, Rollup, SWC) are built for the host and fail in the container. A project that pins another Bun than 1.4.2 needs its own image.

- **Java and Kotlin.** A `nitpicker.config.json` with the preset. Gradle runs through the project's
  `gradlew` and Maven through its `mvnw` when it has them, else through the image's `gradle` and
  `mvn`; the JDK is `JAVA_HOME`. The Gradle wrapper downloads its distribution from
  `services.gradle.org` on first use, so allow that host too.
- **Python.** A `nitpicker.config.json` with the preset, and the project's environment created
  before the gate runs, as the [Python preset](python-preset/the-projects-own-environment.md)
  requires. Create it in the image, so that its interpreter exists there:
  `docker run --rm -v "$PWD":/work --entrypoint uv nitpicker:python sync`, or `poetry install`
  with `--entrypoint poetry` (the image sets `POETRY_VIRTUALENVS_IN_PROJECT=true`, so Poetry keeps
  the environment in the checkout's `.venv` instead of the container's home directory), then run the
  gate. The `.venv` points at the image's Python, so the host cannot use it. A project that asks for
  another Python than 3.13 (`.python-version`, `requires-python`) makes uv download it into
  `/opt/python` inside the container, where it is gone when the container exits and the `.venv`
  breaks. Then either create the environment and run the gate in one container
  (`--entrypoint sh nitpicker:python -c 'uv sync && nitpicker'`), keep `/opt/python` in a volume
  named after the image version for both runs (`-v nitpicker-python-<version>:/opt/python`; the
  volume hides the image's own `/opt/python` once it exists, so do not reuse it across versions), or
  build an image `FROM` this one that runs `uv python install <version>`. pipenv, PDM, Hatch and
  conda are not in the image; build one `FROM` it that installs the manager your project uses.

The images have no C compiler or build tools, so a dependency that builds native code at install
time (an npm addon without a prebuilt binary, a Python package without a wheel for Linux x86-64)
fails to install, and the JVM images have only JDK 21, so a Gradle or Maven toolchain that asks for
another JDK fails. Build an image `FROM` the one you use that adds them, for example with
`apt-get install build-essential`.

GitHub Actions, for a TypeScript project:

```yaml
jobs:
  nitpicker:
    runs-on: ubuntu-latest
    env:
      IMAGE: ghcr.io/jhondoe15/nitpicker:<version>
    steps:
      - uses: actions/checkout@v7.0.1
        with:
          fetch-depth: 0
      - run: docker run --rm --user "$(id -u):$(id -g)" -v "$PWD":/work --entrypoint npm "$IMAGE" ci
      - run: >-
          docker run --rm --user "$(id -u):$(id -g)" -v "$PWD":/work
          -e CI -e GITHUB_BASE_REF "$IMAGE"
```

`--user` runs the container as the runner's user, so later steps (an artifact upload, a cache save)
can read and remove what it wrote.

For a Python project, create the environment and run the gate in one container (the `.venv` it
leaves also serves a later run of the same image):

```yaml
- run: >-
    docker run --rm --user "$(id -u):$(id -g)" -v "$PWD":/work
    -e CI -e GITHUB_BASE_REF
    --entrypoint sh ghcr.io/jhondoe15/nitpicker:<version>-python -c 'uv sync && nitpicker'
```

For a Java or Kotlin project, with the Gradle and Maven caches kept between runs in a host
directory mounted as the home directory:

```yaml
- uses: actions/cache@v6.1.0
  with:
    path: ~/nitpicker-home
    key: nitpicker-home-${{ hashFiles('**/*.gradle*', '**/gradle-wrapper.properties', '**/pom.xml') }}
    restore-keys: nitpicker-home-
- run: mkdir -p ~/nitpicker-home
- run: >-
    docker run --rm --user "$(id -u):$(id -g)" -v "$PWD":/work -v ~/nitpicker-home:/home/nitpicker
    -e CI -e GITHUB_BASE_REF
    ghcr.io/jhondoe15/nitpicker:<version>-jvm
```

## Sharding in CI

Split the analyzers over parallel jobs, then combine the results. Every shard must see the same
commits and the same config.

```sh
# in each of N parallel jobs (index 0 to N-1)
npx nitpicker --shard-count 3 --shard-index "$INDEX" --defer-exit --output "shards/$INDEX"

# after collecting every shard's output directory under one root (shards/0, shards/1, ...)
npx nitpicker aggregate --input-root shards --shard-count 3
```

- `--shard-count` and `--shard-index` go together. Analyzers that depend on each other are kept in
  the same shard, so the count cannot exceed the number of independent analyzer groups.
- `--defer-exit` lets each shard exit 0 after writing its reports, so a failing shard does not hide
  the others. The gate is the `aggregate` step.
- `nitpicker aggregate` validates that every shard ran the expected analyzers on the same
  commits, merges the reports and applies the same exit codes as a normal run: 0, 1 or 2. A
  missing or inconsistent shard is a tool error (exit 2). It reads the same
  `nitpicker.config.json`, writes to `reports/quality/diff/combined` unless `--output` is given,
  and takes the policy from the head commit recorded in the shards (or from `--policy-root`).
  Analyzer versions include the runtime for Java and Kotlin (the JDK), Python and Go, so run the
  aggregate job with the same toolchain as the shards.
- On Linux the Python rule script checks files in `NITPICKER_MAX_PARALLEL` worker processes. When
  the variable is unset it uses 3 on four or more CPUs and 2 on fewer. It never uses more than the
  CPUs it is pinned to (a CPU quota of a container is not read). Each worker adds memory.
- The Python steps after linting, formatting and the tests, such as the type check, run beside the
  rule script, one at a time, unless `NITPICKER_MAX_PARALLEL` is 1, or is unset on a machine with
  one CPU.
- Set `NITPICKER_MAX_PARALLEL` to a positive integer to cap how many analyzers run at once within
  one job. It also sizes the heap of every built-in Node analyzer (and of the Node tools it starts,
  ESLint among them): three quarters of the memory less 1.5 GB for each other analyzer that can run at
  once, unless `NODE_OPTIONS` already sets `--max-old-space-size`, and a 64 MB young generation
  (`--max-semi-space-size=64`, which cuts garbage collection time on large programs) unless
  `NODE_OPTIONS` already sets one. The built-in TypeScript analyzers also carry a memory estimate for
  their whole process tree (the TypeScript API servers and linters they start included): a base per
  process, for the type check, the structure checks and the lint pass also a program floor when the
  project or a covering ancestor has a `tsconfig.json`, and a part that grows with the source files
  the program reaches, which are the project's own, the folders its `tsconfig.json` reaches through
  path mappings and project references, and the installed workspace packages it depends on (only the
  runtime and peer dependencies of those packages). When the run's shared typed server holds the
  program, a type check reserves no floor, unless its config has `baseUrl` or an option TypeScript 7
  removed, or `tools.typescript.project` is set or `tools.typescript.engine` is `project`. The sizes
  are measured with tsrs, the default compiler. The same checks reserve more, up to about four times
  as much, when the run uses tsgo, when a type check uses the project's own compiler, or when the
  config has an option that only an older TypeScript takes (`module: "amd"`, `outFile`). An analyzer starts
  only when its estimate fits in the run's budget beside the ones already running: 90% of the memory,
  lowered to what is
  available when the run starts if other programs hold some of it (another run, an IDE, a dev
  server), and never below half of that 90%. Available memory is read on Linux (inside the container's
  limit) and Windows; macOS keeps the full budget. The Java tool JVMs, their number and their heap
  shares, are sized from the same part of the memory. One whose estimate is larger than the budget
  runs alone, so a large project runs fewer of them at once instead of running out of memory. When
  `--all` checks several workspace projects at once, they share that one budget. An analyzer whose
  estimate is larger than the shared heap gets a heap of its estimate, up to three quarters of the
  memory, so one that runs alone can use the machine. A light analyzer runs in a shared Node host
  when its own process needs at most 600 MB. The count is the
  base and the project's own source files, not those of the folders and packages the program reaches,
  for the lint pass, the coding standards, a project without a `tsconfig.json`, and the type check and
  structure checks, whose programs child processes normally compile.
