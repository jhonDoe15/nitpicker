# Troubleshooting

This page covers the failures that are not findings about your code: a run that exits 2, a tool that
cannot start, a base that cannot be analyzed. Each entry gives the symptom, the cause and the fix.
A message whose fix takes more than it says ends with a link to its entry; one that already says what
to do has no link, and its entry is here to find by the message's text. The link follows the version
you run: an installed package links to this page at its release tag (`blob/v<version>`), and a
checkout of the repository links to `main`. `nitpicker doctor` shows before a run which tools are
found, replaced or missing. Findings about your code are explained in [Usage](usage.md) and the
preset guides instead.

- [Reading a failed run](#reading-a-failed-run)
- [Arguments, configuration and project](#arguments-configuration-and-project)
- [Git and the base](#git-and-the-base)
- [Runs, analyzers and caches](#runs-analyzers-and-caches)
- [Tests](#tests)
- [TypeScript and JavaScript](#typescript-and-javascript)
- [Python](#python)
- [Go](#go)
- [Java and Kotlin](#java-and-kotlin)
- [Platforms](#platforms)

## Reading a failed run

### Exit code 2 and tool errors

**Symptom.** `nitpicker` exits 2, and the console summary lists `tool error` lines, each as
`<analyzer> (<base or head>): <message>`. Or the run stops at once with `nitpicker failed: <message>`
on stderr and no reports.

**Cause.** Exit 2 means nitpicker could not decide, which is never a pass. Either an analyzer or one of
its tools failed (a tool error), or the run failed before it could analyze anything (invalid arguments,
invalid configuration, no Git repository). A tool error is the tool's failure, not a finding about your
change. Findings still fail the run first: with a new enforceable finding the exit code is 1 and the
tool errors are listed next to it. Each tool error names the snapshot it happened on: `head` is your
checkout and `base` is the merge base.

**Fix.**

1. Read the message. Many say what to do; the others carry a link to the entry on this page that
   names the cause.
2. When a message has no link, find its text in the entries below, or read the full text in
   `reports/quality/diff/tool-errors.json` (the console cuts long messages at about 300 characters).
   `summary.json` records `overallStatus: "tool-error"`.
3. Fix the cause and run again. `--analyzer <name>` reruns only the analyzer that failed (it cannot be
   combined with sharding), which is quicker than a full run.
4. A tool error on `base` that your change did not cause (the base's tests fail, the base does not
   install) cannot be fixed in your change. Move to a base that works, or compare with another ref
   using `--base <ref>`.

## Arguments, configuration and project

### Invalid arguments

**Symptom.** `nitpicker failed: Unknown argument: --foo`, `--base requires a value`,
`--fix --all rewrites the whole project, so it needs the rule to fix`, `--all cannot be combined with --base`,
`NITPICKER_ENGINE is "...", which is not a file`, `The temporary folder "..." is not a folder`,
`--shard-count and --shard-index must be provided together`,
`NITPICKER_MAX_PARALLEL must be a positive integer`, `Unknown cache command`, and similar. Exit code 2.

**Cause.** The command line or an environment variable nitpicker reads has a form it does not accept.
Nothing was analyzed.

**Fix.** Run `nitpicker --help` for the accepted forms, or read the
[command line reference](usage.md#command-line). The combinations that are refused:

- `--all` cannot be combined with `--base`, sharding or `--defer-exit`, and `--fix --all` needs `--rule <tool/rule>`.
- `--shard-count` and `--shard-index` go together, and `--analyzer` cannot be combined with them.
- `--shard-count` cannot exceed the number of independent analyzer groups, and `--shard-index` must be
  a whole number from 0 to `--shard-count` minus 1.
- `NITPICKER_MAX_PARALLEL` is a positive whole number.
- `NITPICKER_ENGINE` is the path of an engine binary, `off`, or unset.
- `TMPDIR` (`TEMP` on Windows), when set, is a folder that exists.

### Invalid configuration

**Symptom.** `nitpicker.config.json is not valid JSON: ...`, or a message that starts with
`nitpicker.config.json:` such as `unknown threshold "x"`, `"thresholds.crapLimit" must be a positive
number`, `analyzers entry "x" clashes with another analyzer name`, or `"base" cannot be ...`.
Exit code 2.

A config under a name that is not read, such as `nitpicker.config.jsonc` or `.nitpickerrc`, is
reported as `<name> is not read`: rename it to `nitpicker.config.json`, which is plain JSON.

**Cause.** The config file is read before anything runs, and any unknown key, wrong type or value, or
key that the chosen preset does not support is an error. A key is never ignored silently.

**Fix.** Edit `nitpicker.config.json` as the message says. The message names the key and the accepted
values; the [configuration reference](usage.md#configuration) lists every key and which presets take it.
A `base` that names the commit you are on is refused because the change would be compared with itself:
name a branch such as `origin/main`.

### Not a Git repository

**Symptom.** `<directory> is not inside a Git repository that git can read (or git is not installed)`,
followed by `git said:` and git's own message when git printed one.

**Cause.** nitpicker compares your change with its merge base, so the project must be inside a Git
checkout that git agrees to read, and `git` must be on the `PATH`. The most common reasons are a
source archive without `.git`, a container build that copies the files but not the history, a CI job
that runs before the checkout step, and a checkout owned by another user, which git refuses to read
(`detected dubious ownership in repository`).

**Fix.**

- Run nitpicker inside a checkout, and install Git where it runs. Every run needs the repository,
  `--all` included.
- In a container, mount or copy the `.git` directory.
- For `dubious ownership`, the checkout belongs to another user, as in containers and CI runners that
  mount the workspace. Mark it as safe for the user that runs nitpicker:
  `git config --global --add safe.directory <path>`, with the path git prints.

### No project found

**Symptom.** `No package.json or nitpicker.config.json found between <directory> and repository root
<root>`.

**Cause.** The project is the nearest directory, from where you ran nitpicker up to the repository
root, that holds a `package.json`, a `nitpicker.config.json` or a uv workspace, or else a Cargo workspace or a Gradle
composite build. None exists on that path. A Java,
Kotlin, Python or Go project often has no `package.json`.

**Fix.** Run nitpicker from inside the project, or create the config with its preset at the project
root: `{"preset": "java"}` (or `"kotlin"`, `"python"`, `"go"`, `"javascript"`, `"typescript"`). In a repository
with several projects, run nitpicker once in each project directory.

## Git and the base

### No base could be determined

**Symptom.** `No base found: <what is missing>, and <where you are>.` followed by `Pass --base <ref>, set "base" in nitpicker.config.json,`
and `or run nitpicker --all to check the whole project.` The first part names what is missing: no remote, no origin or
upstream remote, or no origin/main or origin/master. Or `"base" is <ref>, the commit you are
on, so the change would be compared with itself`.

**Cause.** nitpicker takes the first of `--base`, the pull request target branch from CI
(`CHANGE_TARGET`, `GITHUB_BASE_REF`, `CI_MERGE_REQUEST_TARGET_BRANCH_NAME`) and `base` in the config.
Otherwise it takes the nearest of three: the default branch of the `upstream` remote when there is one
(else of `origin`, or else `origin/main` and `origin/master`), the remote's `integration` branch, and
the branch's upstream ([usage](usage.md) describes the rule). None exists in this clone, for example
a fresh `git init` with no remote, or a CI checkout that fetched one branch only. A configured `base`
that equals `HEAD`, the branch you are on, or its commit is refused.

**Fix.** Pass the branch to compare with: `npx nitpicker --base origin/main`. In CI, fetch the target
branch (`fetch-depth: 0` in GitHub Actions) so that `origin/<branch>` exists, or set `base` in
`nitpicker.config.json`. See [the base ref](usage.md#what-it-compares).

### Base ref not found

**Symptom.** `Cannot resolve base ref "origin/main". Run <command> and retry.`, where the command is
the fetch that brings the ref in, such as `git fetch origin main` (`git fetch --unshallow origin main`
in a shallow clone).

**Cause.** The ref exists in the config or on the command line, but not in this clone. A shallow or
single-branch clone, a mistyped name, or a remote that was never fetched all look like this.

**Fix.** Fetch it: `git fetch origin main` (the name must match, so `origin/main` needs the remote
`origin` and the branch `main`). In CI, check out with full history, or at least fetch the target
branch. Check the spelling with `git branch -a`.

### No merge base

**Symptom.** `Cannot find a merge base between HEAD and "origin/main". Run \`git fetch --unshallow
'origin' 'main'\` and retry.`(a plain`git fetch` command when the clone is not shallow).

**Cause.** The base ref and `HEAD` are both there, but the history that connects them is not. This is
the signature of a shallow clone: CI systems fetch only the last commit (or a few) by default, so the
common ancestor is not in the clone. It also happens when the two branches share no history at all.

**Fix.** Run the command the message prints; it unshallows the clone when it is shallow, and fetches
the base branch otherwise. In GitHub Actions, set `fetch-depth: 0` on `actions/checkout`. In other CI
systems, set the clone depth to full or to more commits than the branch has diverged by. If the
branches share no history, compare against a ref they do share with `--base`.

### Too many style files

**Symptom.** `Found 1234 style files under <project>, more than the 1000 that nitpicker copies from the
merge base: run it from a narrower project folder`.

**Cause.** When a tool's `precedence` lists `"project"` (see
[your project's tool configs](usage.md#your-projects-tool-configs)), the Kotlin and Python presets read
the project's formatter and linter settings (`.editorconfig`, `ruff.toml`, `pyproject.toml`,
`setup.cfg`, `detekt.yml`, Gradle build files and similar) from the merge base, so that a change cannot
loosen them. nitpicker copies at most 1000 such files into a temporary folder, and the project folder
holds more, usually because it is the whole repository of a large monorepo.

**Fix.** Run nitpicker from the project's own folder rather than the repository root, so that only its
files count, or remove stray copies of those files, such as vendored dependencies.

## Runs, analyzers and caches

### Another run is in progress

**Symptom.** `nitpicker: another run is in progress in this project (pid 1234); wait for it to
finish.` Exit code 2. Or `Could not take the lock <path>`.

**Cause.** Only one run can work in a project at a time, because the runs write the same report folder
and share temporary state. The first run writes its process id to
`.git/nitpicker-run-<hash>.lock`, or `.git/worktrees/<name>/nitpicker-run-<hash>.lock` in a linked
worktree (the path `git rev-parse --git-path` reports, so each worktree has its own lock). A second run that finds the lock held by a live process exits at once. A lock whose
process is gone is taken over automatically, so a crashed run does not block the next one. Linux also
records when the process started, so a process that reuses the id does not hold the lock.

**Fix.** Wait for the other run to finish, then run again. If no nitpicker run exists, the process id in
the lock now belongs to an unrelated process (possible where there is no `/proc`, as on macOS and
Windows), so delete the lock file (`nitpicker-run-*.lock` in that folder) and run again.
Separate checkouts and separate worktrees do not block each other.

### The disk is full or read-only

**Symptom.** `nitpicker failed: ENOSPC ...`, `EROFS ...` or `EACCES ...`, followed by one line that
names the file.

**Cause.** A run writes into the repository (its `.git` folder, the reports and the findings cache) and
into `TMPDIR`, where it checks out both sides of the comparison.

**Fix.** Free space on the disk the line names, or point `TMPDIR` and `NITPICKER_CACHE_DIR` at one with
room. Run on a writable checkout. For a permission error, give the files back to the user who runs the
gate (a run as `root` in a container leaves files of `root`).

### An analyzer times out

**Symptom.** `<analyzer> timed out after 300000 ms`, `<tool> timed out after 25 minutes`, `ESLint timed
out after ... ms` or `Gradle did not finish within 15 minutes`, or a tool error from Maven that says
it was stopped.

**Cause.** Every analyzer runs under a time budget, so a hung tool cannot block the run forever. The
default is 5 minutes for an analyzer; analyzers that run a whole build or a test suite have more (the
Python analyzer 30 minutes, Python mutation testing 70, a Gradle or Maven command 15 each). The usual
reasons are an overloaded machine (a CI runner shared with other jobs, several runs in parallel), a
test suite that waits on the network, or a project larger than the budget allows.

**Fix.**

- Run it again on an idle machine first, to rule out contention. `NITPICKER_MAX_PARALLEL` caps how
  many analyzers run at once and how many type checkers the lint opens, which helps on a small runner.
- Split the work: `--shard-count`/`--shard-index` over parallel jobs, followed by `nitpicker aggregate`,
  as described in [sharding](usage.md#sharding-in-ci).
- For Gradle, `NITPICKER_GRADLE_TIMEOUT_MINUTES` raises the budget (see
  [Gradle or Maven times out](#gradle-or-maven-times-out)). The budgets of the other analyzers are
  fixed.

### An analyzer crashes

**Symptom.** `<analyzer> crashed with exit 1: ...`, `crashed with signal SIGKILL`, `<analyzer> did not
produce valid JSON`, `<analyzer> exceeded the analyzer output limit`, `<analyzer> emitted a finding for
unexpected tool <tool>`, `Hygiene check failed: ...` or `History check failed: ...`, `<analyzer> reported a finding
that nitpicker cannot check, left out of the result; its other findings are kept`, or an `internal-error`
tool error of the `java` (or `kotlin`) analyzer: `Internal error in the java analyzer: ...`, or
`Internal error in the kotlin analyzer, so its <checks> checks did not run: ...`.

**Cause.** Analyzers run as child processes that report findings as JSON. This message means the
process died, was killed (an out-of-memory kill shows as `SIGKILL`), printed something that is not a
findings report, or printed too much. For a custom analyzer from the `analyzers` key, the cause is
usually the command itself: a non-zero exit, text on stdout besides the JSON, or findings that do not
match the finding schema (`tool` must equal the entry's `name`). An `internal-error` of the Java or
Kotlin analyzer means the build ran but nitpicker's own code failed on it, often while reading a tool
report the build left empty or cut off. When one group of Kotlin checks fails like this, a run over the
whole project (`--all`) still lists the findings of the other checks. A comparison with a base compares
no Kotlin findings until the error is gone. Either way the run has a tool error. A crash outside these groups, such as while
the build's reports are read, still replaces every Kotlin finding with one internal error.

An analyzer's findings report may be up to 384 MB (its error output 128 MB). The Java and Kotlin
analyzers stay under it on their own: when a very large module produces more than 256 MB, they leave out the
findings of their largest rules, report the rest, and add one `output-limit` tool error that names the
rules and counts that were left out.

**Fix.** The message ends with the process's own output; start there. A run plans for the memory
that is available when it starts, so memory taken later by another program is not counted: close it,
or lower the number of analyzers at once. For an out-of-memory kill, give the
job more memory or run fewer analyzers at once with `NITPICKER_MAX_PARALLEL`. When two or more analyzers
of one run are killed with `SIGKILL`, the run adds one `memory` tool error that names them and gives the
measured peak and the limit (from the cgroup's `memory.peak` and `memory.max`, or `memory.max_usage_in_bytes`
and `memory.limit_in_bytes` on cgroup v1, else the machine total); each killed analyzer still has its own
error, which then points to that report. Every Node analyzer, ESLint
included, gets a heap of three quarters of the memory less 1.5 GB for each other analyzer that can run beside
it (never less than Node's default, and at least its own memory estimate on a large project), so `<analyzer> ran out of memory` means that share was too small: lower
`NITPICKER_MAX_PARALLEL`, or set `NODE_OPTIONS=--max-old-space-size=<MB>`, which nitpicker then leaves as
it is. For a custom analyzer, run
its `command` in the checkout by hand and check that it prints only `{"findings": [...]}` and exits 0.
See [custom analyzers](usage.md#custom-analyzers). If a built-in analyzer crashes on a simple project,
please open an issue with the message and the project's tool versions.

### A rule crashes

**Symptom.** A `rule-crashed` tool error: `` `<rule>` crashed on <functions> (<error>), so it did not
check that code ``, or ``The engine crashed on `<file>` in <passes> (<error>), so checks that read this
file may be missing from this report``.

**Cause.** A bug in nitpicker: a rule that compares functions (`near-duplicate`, `decided-condition`,
`duplicate-branch`, `result-slip`, `integer-slip` or `shorter-condition`) threw on a form of code it
does not handle. Only the named functions went unchecked by that rule; its other findings and the other
rules are reported. When the crash is not tied to one function, the whole rule checked nothing, and the
error says so. An engine crash names the file and the engine pass: whatever that pass reads from the file
is missing, unless another tool checked the file instead. An engine crash has no exception.

A comparison with a base reports only the head's crashes as errors. When only the base crashed, a note says
so, and findings of that rule there that the change did not edit are not counted as new.

**Fix.** Please open an issue with the message and, if you can, the function. To get a passing run until
it is fixed, add an exception for that rule on the file. An error for a whole rule, or for an engine crash,
cannot be excepted.

### A run crashes or stops partway

**Symptom.** A tool error named `analyzer-scheduler` after a long run, such as
`Analyzer scheduler timed out after <n> ms` or `Analyzer scheduler stopped by SIGTERM`, with each
analyzer that was still running reported as `<analyzer> was stopped with the analyzer scheduler`, or
a crash such as a `RangeError` (Maximum call stack size exceeded) followed by `at` lines and
`This is a bug in nitpicker, not in the project.` On the rerun:
`nitpicker: head: 3 analyzers resumed from an unfinished run (<folder>; use --no-cache to rerun)`.

**Cause.** The analyzer scheduler runs inside the nitpicker process (in a monorepo, inside the project
worker), and each analyzer is its own child process. Each analyzer that finishes writes its report to
the cache folder at once, so when the run crashes, runs out of memory, passes its deadline or is stopped
with Ctrl-C (or its terminal closes), the run still reports the findings of the analyzers that finished and lists the scheduler failure as a
tool error (exit code 2). The head side of a full comparison and a full `--all` run keep these reports in
`resume/` inside the cache folder until a run finishes, so the next run on the same working tree only
runs the analyzers that did not finish. A crash with `at` lines is a defect in nitpicker itself, not in
the project: the lines say where it happened.

**Fix.**

- Run again without changing files to continue where the run stopped. Any edit starts the head side
  over, because the reports belong to the tree they were made from.
- Use `--no-cache` for a run that starts from scratch and keeps nothing.
- Report a crash with `at` lines at https://github.com/jhonDoe15/nitpicker/issues, including those lines.

### A stale or shared cache

**Symptom.** A finding appears or disappears between runs without a change that explains it, two
machines disagree about the base, or a result looks like the old configuration. With a remote cache:
`NITPICKER_CACHE_URL ignored: it must be an http(s) URL.` or
`NITPICKER_CACHE_AUTH_HEADER ignored: expected "Name: value".`

**Cause.** The base side of a comparison is cached per analyzer, keyed by the merge-base commit, the
project path, the analyzer name and version, the analyzer's configuration hash and the head policy. The
quick modes (`--quick` and `--all --quick`) also reuse head reports for the same captured Git tree.
Full runs only reuse head reports from an interrupted run
on the same tree (see [A run crashes or stops partway](#a-run-crashes-or-stops-partway)). The key does not cover everything the base result depends on: project files that
only feed the head policy (for example a `tsconfig.json` changed on the head branch) and the versions of
the dependencies the project installed are not part of it. A cache directory shared between checkouts
with different dependencies, or a remote cache written by a job with another toolchain, can therefore
hand back a result that the current environment would not produce. Only clean reports are stored, so a failed analysis is never cached. A remote cache that
errors, times out (5 seconds per request by default) or returns a bad entry is treated as a miss, and
is not contacted again in that run, so it cannot change the result of the gate, only its speed. It
prints one warning, `the remote findings cache at <host> could not be used`. Requests go through
`HTTPS_PROXY` or `HTTP_PROXY` (and respect `NO_PROXY`) on Node 22.21 or later and on Node 24; older
versions connect directly.

**Fix.**

- Run once with `--no-cache` to see the uncached result. It reads and writes neither the local nor the
  remote cache.
- To clear the local cache, delete the directory: `node_modules/.cache/nitpicker`, or the folder
  `NITPICKER_CACHE_DIR` names (relative to the project root).
- Do not share `NITPICKER_CACHE_DIR` between checkouts that install different dependencies.
- For a remote cache, give pull request jobs read access only, and publish from one job on `main` with
  `nitpicker cache publish`. Check that `NITPICKER_CACHE_URL` starts with `http://` or `https://`, and
  that `NITPICKER_CACHE_AUTH_HEADER` is a whole header line such as `Authorization: Bearer <token>`.
  `NITPICKER_CACHE_TIMEOUT_MS` raises the 5 second request limit for a slow store.

### The cache folder cannot be written

**Symptom.** `the findings cache folder <folder> cannot be written (...), so results are not saved in it`.

**Cause.** The cache folder, by default `node_modules/.cache/nitpicker`, is read-only, belongs to
another user, or has a file in its path. The run is complete and its findings are unaffected, but the
next run analyzes again.

**Fix.** Set `NITPICKER_CACHE_DIR` to a folder the run can write, or fix the folder's permissions.

### Cache publish fails

**Symptom.** `nitpicker cache publish requires NITPICKER_CACHE_URL`, or the command prints
`Not published: <analyzer> (analysis failed)` or `(upload failed)` and exits 2.

**Cause.** `nitpicker cache publish` analyzes the committed `HEAD` tree and uploads one entry per
analyzer to the remote cache, so later branches reuse them as their base. It exits 0 only when every
selected analyzer was uploaded. `analysis failed` means the analyzer had a tool error on that commit
(only clean reports are cached), `upload failed` means the store refused or did not answer: a missing
or wrong credential, a read-only token, a proxy that does not accept `PUT`, or the 5 second request
limit.

**Fix.** Set `NITPICKER_CACHE_URL` to the store's prefix (an entry is written with `PUT` to
`<url>/<key>.json`) and `NITPICKER_CACHE_AUTH_HEADER` to write credentials, in the one job that
publishes. For an analysis failure, run `nitpicker --all` on that commit to see the tool error. Publish
only on `main`; a pull request job does not need to write, and the gate never depends on the cache.

### Shard aggregation fails

**Symptom.** `Quality shard aggregation failed: ...` from `nitpicker aggregate`, for example
`Quality shard 2 could not read summary.json`, `Quality shard 1 expected analyzers ... but reported ...`,
`Quality shard 1 has stale policy for <analyzer>` or `Quality shard 1 head sha does not match shard 0`.
Exit code 2, and the combined report folder is left empty.

**Cause.** `nitpicker aggregate` checks that every shard ran the expected analyzers, on the same
commits, with the same configuration, before it merges them, and any mismatch is an error rather
than a partial result. The usual causes are a shard job that failed or was cancelled before it wrote
its reports, shards that were collected under the wrong folder names, shard jobs started from
different commits or with different config files, and a different `--shard-count` in the aggregate step
than in the shards.

**Fix.**

- Each shard's output must be in `<input-root>/<index>` for index 0 to count minus 1, as
  `npx nitpicker --shard-count 3 --shard-index "$INDEX" --defer-exit --output "shards/$INDEX"` writes it.
  Download all of them into one folder before the aggregate step.
- Run the aggregate step even when a shard job failed: `--defer-exit` makes the shards exit 0 so that
  their reports exist, and the aggregate step is the gate.
- Make every shard check out the same commit and use the same `nitpicker.config.json`, and pass the same
  `--shard-count` to `nitpicker aggregate`.
- Re-run the shard whose report is missing or stale.

### Fixers fail

**Symptom.** With `--fix`, the summary lists a tool error for `eslint-fix` or `prettier-fix`, and some
files are not fixed.

**Cause.** `--fix` runs ESLint and Prettier fixes on the changed files with nitpicker's own configs,
then runs the comparison. A fixer fails when the tool crashes or cannot process a file, for example
because of a syntax error. A failed fixer does not stop the other fixer or the comparison; it is a
tool error, so the run cannot exit 0.

**Fix.** Read the message for the file and the error, fix the file by hand and run `--fix` again.
Without `--fix`, the lint and format analyzers report the same files.

Stopping `--fix` with Ctrl-C, SIGTERM or SIGHUP, or a fix tool or build that ends because of one of
these, stops the fix step: the files `--fix` had changed in the project it was fixing are put back. A
file you edited while it ran is left as it is and named. In a run of several projects, a project
whose fix step had finished keeps its fixes. nitpicker says so (`--fix was stopped before it finished`
or `--fix stopped: <step> was interrupted`). A signal that reaches only nitpicker takes effect when the
running tool ends.

### A project tool config is missing or broken

**Symptom.** `"tools.pmd.precedence" lists "project" but <file> is missing`, `The mypy config <file>
could not be parsed`, `<file> is not valid TOML`, `"kotlin.detektConfig" is <path>, which does not
exist`, or the same for Checkstyle, ktlint, ktfmt, Prettier, ruff and pyright.

**Cause.** You opted in to your project's own config for a tool with
`"tools": { "<tool>": { "precedence": ["project", "nitpicker"] } }` (or set `kotlin.detektConfig`), and
the file nitpicker looks for does not exist in that snapshot or cannot be parsed. An opt-in with nothing
to read is an error rather than a silent fallback, because a missing config would otherwise make the
check weaker without notice. On the base snapshot a missing detekt config is ignored, so adding one in
your change is fine.

**Fix.** Create the file where the message says it searched, fix its syntax, or remove `"project"` from
that tool's `precedence`. See [your project's tool configs](usage.md#your-projects-tool-configs) for the
file names each tool reads.

## Tests

### Tests fail

**Symptom.** A tool error on `head` that lists the failing tests: `<n> tests fail; <what was skipped>. Fix the tests and rerun:` with the rule `tests-failed` (or `tests-not-run` when a
test file could not even load) on TypeScript, JavaScript and Python, or `<n> tests fail<in module>; coverage, CRAP and mutation were skipped there, the other checks ran. Fix the tests and rerun:` as the `tests/tests-failed` of each failing Java or Kotlin module. The analyzers that need the
tests (coverage, CRAP, console output, mutation testing) are skipped (`skipped (tests failed)`). Exit
code 2 when there is no new finding.

**Cause.** Coverage, CRAP and mutation testing need the project's own test suite to pass, because
their results come from running it. The suite failed on your checkout (a failing test, a test file
that cannot be imported, a runner that cannot start), so nothing derived from it can be trusted.

**Fix.** Run the project's tests the way nitpicker does and fix the failure: for TypeScript and
JavaScript, the runner's own command with coverage (`vitest run --coverage`, `jest --coverage`); for
Python, the project's test runner under `coverage run`; for Java and Kotlin, `./gradlew test` or
`mvn test`. The message shows the first failures, with the runner's output.

When a test file fails to load with a message that reads like missing configuration (`Invalid env`, a
missing environment variable), the message ends with a hint. The cause is usually a git-ignored file such as `.env`: both
snapshots are built from git, so ignored files are not in them. Export the variables in the
environment that runs nitpicker; both snapshots inherit it (see
[Test environment](usage.md#test-environment)). Mutation testing then reports `mutation skipped`
instead of a second error.

### Tests fail on the base

**Symptom.** A note, not a tool error: `Tests fail on the base:` (or `Tests fail on the base in
<module>:`) followed by the failing tests, or `mutation skipped: the base commit fails its own tests, so
its mutants are unknown there`. A base whose tests did not run is a tool error labeled `base`: a
`tests-not-run` error such as `vitest exited 1 without naming a failing test` or `without a readable
test report` on TypeScript, JavaScript and Python, or the `gradle-failure` or `maven-failure` of Java
and Kotlin.

**Cause.** The base is red: its tests ran and at least one named test failed. The results that need
passing tests (coverage, CRAP, mutation testing, slow tests, test console output) are unknown on the
base, so a finding of those checks on the head counts as new only in a file your change adds or on a
line it adds, edits or deletes from. When the base tests did not run at all (a load, collection or
compile failure, a non-zero exit that names no test, a timeout), there is nothing to compare with.

**Fix.** A red base does not block your change, but a finding of those checks in code you edit still
fails, because there is no base result to hold it against: test that code or split it. A change that
removes tests gets no help from the red base, and a `tests-removed` note says so. When the base tests
did not run, rebase or merge the base branch once it is green, or compare against a passing ref with
`--base <ref>`; if the failure is flaky, rerun. If the base fails on missing configuration (`Invalid env`), the
cause is an ignored `.env` file that the base checkout does not have: export the variables in the
environment that runs nitpicker (see [Test environment](usage.md#test-environment)). `nitpicker --all` has no baseline. See
[A base whose tests fail](usage.md#a-base-whose-tests-fail).

### The test runner ran no tests

**Symptom.** `vitest ran no tests, but nitpicker sees test files such as src/a.test.ts. Make the
project's vitest config find them, or set "tools.tests.runner" in nitpicker.config.json to the runner
they are written for.`

**Cause.** nitpicker found files that look like tests, but the runner it chose ran none. Either the
runner's config (`include`, `testMatch`, `testRegex`, a Vitest workspace or projects list) does not
match those files, or nitpicker picked a different runner than the one the files are written for. The
runner is decided from `tools.tests.runner` in the config, else the project's `test` scripts, else a
`vitest.config`, `jest.config` or `.mocharc` file, else the installed packages, else Vitest.

**Fix.** Make the project's runner config match the test files, or set the runner:
`{"tools": {"tests": {"runner": "jest"}}}` (`vitest`, `jest`, `mocha` or `node` for `node:test`).

### The base does not type check

**Symptom.** `mutation skipped: the base commit does not type-check, so its mutants cannot be compared.
Fix the base first; a missing @types/node is the usual cause.`

**Cause.** Mutation testing runs Stryker's TypeScript checker on both snapshots. On the base it failed
the dry-run compile, so the base's mutants cannot be compared with yours. The base is often
type-correct only with the dependencies of the head, and a missing `@types/node` is the usual cause.
The head variant of the message (`the project does not type-check under the mutation checker
configuration`) says the head failed instead; the `typescript-typecheck` findings show what.

**Fix.** For the head, make the project type check under its own `tsconfig`; declare `@types/node` (and
any other `@types/*` package the code needs) as dev dependencies. The base is a past commit, so a fix
on the head applies to later bases only: rebase onto a base that type checks, or pass `--base <ref>`.

### A test runner is not installed

**Symptom.** `The test script runs "react-scripts test", but react-scripts is not installed in <dir>`,
the same for `craco`, or `Mocha is not installed in <dir>, so its tests cannot be mutated.`

**Cause.** The runner nitpicker found in the project's `test` script is not in the project's
`node_modules`: the dependencies are not installed, or the script names a launcher the project does
not depend on.

**Fix.** Install the project's dependencies before running nitpicker, or set `tools.tests.runner` to
the runner your tests use.

### Jest collects no coverage

**Symptom.** `Jest collected no coverage for the project's source files, such as src/a.ts. Jest only
instruments files inside the rootDir of the config that runs the test (the global rootDir is <dir>).`

**Cause.** Jest reports coverage only for files under the `rootDir` of the configuration that runs the
tests. A `rootDir` that points at a sub-folder, a `projects` list whose entries use their own
`rootDir`, or a config in another package leaves the project's sources outside every instrumented root.

**Fix.** Make the Jest config, or each of its `projects`, use a `rootDir` that contains the source
files (`rootDir: '.'` at the project root is the usual choice).

### Test timeouts need Vitest

**Symptom.** `This test runner cannot set hook deadlines. Use Vitest for configured hook timeouts.` or
`This test runner uses one test and hook deadline. Use Vitest for projects with different timeout
scopes.`

**Cause.** `tools.tests.timeouts` sets test and hook deadlines per project and language
([test timeout tiers](usage.md#test-timeout-tiers)). Only Vitest can apply different deadlines to
different files, or a separate hook deadline. The other runners take one deadline for the whole run.

**Fix.** With Jest, Mocha or `node:test`, use the same `testTimeoutMs` for every tier the selected test
files fall in, and no separate `hookTimeoutMs` (or the same value), or run the tests with Vitest.

## TypeScript and JavaScript

### A peer tool is missing

**Symptom.** `Required tool vitest is not installed from <dir>. Install vitest ^3.2.0 || ^4.1.11 || ^5.0.0 as a
dev dependency of the project.` (for Vitest followed by a hint about npm 10); the same for `jest`, `mocha`, `@vitest/coverage-v8`, `@types/node` or
`typescript` (`Install typescript >=5.0 as a dev dependency`); `vite is not installed at or above <dir>` or
`vite could not be resolved from the project`; or `Cannot find package 'vitest' imported from <file>`
(Node's `ERR_MODULE_NOT_FOUND`) when `node_modules` exists but does not have the package.

**Cause.** nitpicker ships its own ESLint, Prettier, dependency-cruiser, knip, jscpd and Stryker, but it
uses the project's test runner, coverage provider and TypeScript so that the results match the
project. Those are peer dependencies, and the one the tool needs is not installed in the project.
TypeScript 7 is supported: nitpicker reads its sources with a bundled JavaScript API and type checks
with the project's own compiler.

**Fix.** Install what the message names as a dev dependency of the project, in the version range it
shows: `npm install --save-dev vitest @vitest/coverage-v8 typescript @types/node` is the usual set (add
`jest` or `mocha` if that is your runner). See [Install](usage.md#install). If npm 10 stopped with
`Cannot read properties of null (reading 'edgesOut')` while installing Vitest 4.1, see
[npm 10 and Vitest 4.1](usage.md#npm-10-and-vitest-41).

### No source files under the source roots

**Symptom.** The run exits 2 with the `source-roots` tool error `No TypeScript or JavaScript files under
<roots>; nothing was analyzed. Set "layout.sourceRoots" (...)`. It appears on every run, full or comparison.
`nitpicker init` prints the same sentence instead of "No TypeScript or JavaScript sources under src yet".

**Cause.** The TypeScript or JavaScript preset found no source file under `layout.sourceRoots` (default
`src`) and no test file under `layout.testRoots`, so the code analyzers had nothing to check. A
workspace root whose code sits in `packages/*/src` is the usual case. The message lists up to three
folders that hold TypeScript or JavaScript files (package `src` folders, or top-level folders),
skipping dependency folders, build output, hidden folders and ignored files.

**Fix.** Set `layout.sourceRoots` in `nitpicker.config.json` to the folders that hold the code, for
example `{ "preset": "typescript", "layout": { "sourceRoots": ["packages", "excalidraw-app"] } }`.

### Dependencies are not installed

**Symptom.** `Dependencies are not installed: <dir>/node_modules is missing. Run `npm install` in
<dir> first.`

**Cause.** The head checkout has no `node_modules` folder, so nothing can run in it. A fresh clone or
a CI job that skipped the install step looks like this.

**Fix.** Run the package manager's install in the folder the message names (the project folder, or the
workspace root when the project is a workspace member). In CI, add the install step before nitpicker.

### Installing the base dependencies fails

**Symptom.** `Failed to install merge-base dependencies with npm: ...` followed by the package manager's
own output.

**Cause.** When the base's `package.json`, lockfile or package manager config differs from the head's,
the base cannot share your `node_modules` and gets its own frozen install, with scripts disabled
(`npm ci --ignore-scripts` and the equivalents for pnpm, Yarn and Bun). It failed: the lockfile does not
match its `package.json` on the base, the registry is unreachable or needs credentials, the install ran
out of its 4 minute budget (`timed out after 4 minutes`), or it printed more output than nitpicker
keeps. Nothing from your checkout is installed on the base.

`the base has no lockfile (...)` means the base commit does not carry the lockfile of its package
manager: commit it to the base branch.

**Fix.** Read the package manager's message after the colon. A lockfile mismatch or an unknown version
is a problem of the base commit; registry, proxy and credential settings are those of your environment
and of the base's own `.npmrc`. No install is needed when the base's `package.json`, lockfile and
manager config equal the head's, as they do after a rebase onto the base branch when your change does
not touch dependencies. See [dependencies of the base](usage.md#what-it-compares).

### The package manager is not installed

**Symptom.** `Failed to install merge-base dependencies: this project uses pnpm, which is not
installed.` followed by how to install it, such as `npm install --global corepack && corepack enable
pnpm` or `npm install --global pnpm` (or the Yarn and Bun equivalents).

**Cause.** The base needs its own install and the manager it uses (the `packageManager` field of the
base's `package.json`, else its lockfile) is not on the `PATH`. Node.js 25 and newer no longer bundle
Corepack, so `corepack enable` needs Corepack installed first.

**Fix.** Install the manager the message names with the command it shows.

### Unsupported Yarn setup

**Symptom.** `Dependencies are not installed: .../node_modules is missing. Yarn Plug'n'Play is not
supported: set `nodeLinker: node-modules` in .yarnrc.yml`, `the install created no node_modules folder`,
or `Failed to install merge-base dependencies: the base's .yarnrc.yml lists Yarn plugins, which are
JavaScript files that Yarn runs during an install, and nitpicker does not run repository code there`.

**Cause.** nitpicker reads and runs tools from `node_modules`, so a Yarn Berry project that uses
Plug'n'Play (no `node_modules`) cannot be analyzed. A base whose `.yarnrc.yml` lists `plugins` is
refused too, because Yarn would run the repository's own code during the install.

**Fix.** Set `nodeLinker: node-modules` in `.yarnrc.yml` and run `yarn install`. For plugins, remove
them from the base, or make the base's `package.json` and lockfile equal to the head's so that no
install is needed.

With Yarn 2 to 4.17, `yarn add -D nitpicker` can fail with
`ENOENT ... lstat '/node_modules/typescript/lib/_tsc.js'`: that Yarn cannot apply its built-in patch
to TypeScript 7.1, which one of nitpicker's dependencies accepts. Upgrade Yarn to 4.18 or newer, or
add `"resolutions": { "typescript": "6.0.3" }` to `package.json`, which also sets your own project's
TypeScript to 6.0.3.

### The lint or type-check engine cannot run

**Symptom.** `The type-aware lint rules need @oxlint-tsgolint/linux-x64, which is not installed`, or a
lint or type-check failure that ends with `Set "tools": { "eslint": { "engine": "eslint" } } in
nitpicker.config.json to lint with ESLint instead.` or `... "typescript": { "engine": "project" } ...`.
Also `TypeScript 7 type check failed: ...`.

**Cause.** By default the lint analyzers run on oxlint and the type check on the native TypeScript 7
compiler, both of which ship a platform-specific binary as an optional dependency. The binary for your
operating system and CPU is not installed (an install with `--no-optional`, `npm install` on a different
platform than the one that runs nitpicker, or a lockfile written elsewhere), or the engine failed on
the project.

**Fix.** Reinstall nitpicker's dependencies on the machine that runs it (and without
`--omit=optional`). Or choose the other engine in `nitpicker.config.json`:

- for lint, `{"tools": {"eslint": {"engine": "eslint"}}}`;
- for the type check, `{"tools": {"typescript": {"engine": "project"}}}`.

Switching engines reports the differences between them as new once; see
[Lint engine](usage.md#lint-engine).

### A project package does not support this ESLint

**Symptom.** `@typescript-eslint/utils 8.46.2 cannot run with ESLint 10 (it supports eslint ^8.57.0 || ^9.0.0). Update it, or the package that depends on it, to a version that supports ESLint 10.`
It replaces the raw `TypeError` that the package throws while the project's ESLint config loads.

**Cause.** nitpicker loads your ESLint config with its own ESLint, so the config's plugins run on that
version. A package in the config chain declares a peer range for `eslint` that does not include it, and
fails to load. Switching to `"engine": "eslint"` loads the same chain and fails the same way.

**Fix.** Update the named package, or the package that depends on it, to a version that supports the
ESLint major in the message, then reinstall.

### The TypeScript config cannot be read

**Symptom.** `The TypeScript config could not be read: ...`, a TypeScript diagnostic such as
`error TS5083: Cannot read file '.../tsconfig.json'` or `error TS5057`, or `oxlint rejected the
tsconfig nitpicker derives from the project tsconfig, so it ran no type-aware lint rule: ...`.

**Cause.** The `tsconfig.json` (or the file `tools.typescript.project` names) is missing, is not valid JSON with comments, or names an option TypeScript rejects. The
type-aware lint rules run on TypeScript 7, which rejects some options older TypeScript versions
accept; nitpicker adjusts the ones it knows (`rootDir`, `isolatedDeclarations`, removed options,
`types` that are not installed), and any other error stops the lint analyzer rather than letting it
report without its type-aware rules. Options only TypeScript 7 knows, such as `checkers`, are left
out of the config for the tools that still use TypeScript 6, and `es2026` in `target` or `lib`
becomes `esnext` there.

A tsconfig in the `extends` chain that does not exist yet, such as the one SvelteKit or Nuxt
generates, does not stop the oxlint lint (ESLint, `"engine": "eslint"`, still stops): the rules that need no types run, and the run is reported as
incomplete with the missing file. The analyzers that resolve imports or check types still
fail on it, and say the same. Generate it (`svelte-kit sync`, `nuxt prepare`) and run again.

**Fix.** Fix the config the diagnostic names. `npx tsc --noEmit -p <config>` shows the same error.
If you set `tools.typescript.project`, the path is relative to the project root and must be a JSON
file inside the project. See [TypeScript project config](usage.md#typescript-project-config). When
your own `tsc` accepts the config but oxlint rejects it, report it, and lint with ESLint meanwhile:
`{"tools": {"eslint": {"engine": "eslint"}}}`.

### Mutation testing is skipped for this runner

**Symptom.** `mutation skipped: Stryker's Mocha runner (@stryker-mutator/mocha-runner 10) supports Mocha
up to 12, and this project uses Mocha 13. Coverage and CRAP still run; use Mocha 12 to get mutation
testing.` Mutation testing is skipped and the run cannot exit 0.

**Cause.** Mutation testing runs through a Stryker runner for each test runner, and the Mocha runner
supports Mocha up to the version the message names.

**Fix.** Use a Mocha version it supports, or turn mutation testing off for the project with
`"disable": ["mutation"]`.

### A TypeScript or JavaScript tool fails

**Symptom.** A tool error of a TypeScript or JavaScript analyzer that starts with
`Quality area adapter failed:`, `Static quality adapter failed:`, `ESLint differential adapter
failed:` or `Entry-point differential adapter failed:`, such as `prettier exited with 2: ...`,
`ESLint exited with 2: ...`, `vitest exited 1 without naming a failing test` or `jest exited 1
without a readable test report: ...`. The tools are ESLint, Prettier, `tsc`, dependency-cruiser,
knip, jscpd, Stryker and the test runner.

**Cause.** A tool exited with a status that is neither success nor "findings found", so there is no
usable result. Typical reasons are a project config the tool rejects (a broken ESLint, Prettier,
Jest or Vitest config, or a `tsconfig.json` with an unknown option), a file the tool cannot parse,
a test runner that crashed before it wrote its report (a setup file that throws, a worker that ran
out of memory), or a tool version that does not match the config.

A file Prettier cannot parse does not fail the formatting check: it is one descriptive
`prettier/file-not-parsed` finding on that file, and every other file is still checked. List a file
that is not meant to parse (several JSON documents in one `.json` file, a template) in
`.prettierignore`.

A tool that was killed by a signal reads `ESLint was killed by SIGKILL (usually the out-of-memory
killer; ...)` instead of an exit status. Warnings the tool printed at startup (Node's `(node:NNN)
...Warning` lines) are left out of the message, so they are not mistaken for the cause. Run fewer jobs
at once with `NITPICKER_MAX_PARALLEL` or give the job more memory.

**Fix.** The message ends with the tool's own output: run the same tool in the project
(`npx prettier --check .`, `npx eslint .`, `npx tsc --noEmit`, the project's test command with
coverage) and fix what it reports. When only nitpicker fails, rerun the analyzer alone with
`--analyzer <name>` to see its full output in `reports/quality/diff/tool-errors.json`. When the
tool timed out, see [An analyzer times out](#an-analyzer-times-out).

## Python

### The Python environment cannot be found

**Symptom.** `uv has no environment at <dir>/.venv: run \`uv sync\` first`, `poetry has no environment for
<dir>: run \`poetry install\` first`, `pipenv has no virtualenv for <dir>`, `hatch has no environment
for <dir>`, `hatch has not created its environment at <dir>`, `conda has no environment named <name>`,
`No conda environment at <dir>`, `No Python environment at <dir> (<dir>/bin does not exist): create it,
or set "python.environment"`, `No <kind> environment found for <dir>`, `poetry is not installed, so its
environment for <dir> cannot be found`, or `poetry could not run for <dir>` (or pipenv, hatch or conda). The tool error has the
rule `environment-failed`.

**Cause.** The Python tools run inside the environment your project already has, detected from its
files in a fixed order (`python.environment` first, then `uv.lock`, `poetry.lock`, a `Pipfile`, hatch,
conda, a `.venv/` directory, and finally the `PATH`). nitpicker never creates or syncs your
environment. The environment its detection picked does not exist yet, or its manager is not installed.

**Fix.** Create the environment the way your project does (`uv sync`, `poetry install`,
`pipenv install --dev`, `hatch env create`, or `python -m venv .venv`), in CI before nitpicker runs.
Or point nitpicker at an environment with `python.environment` in `nitpicker.config.json`: `uv`, `poetry`,
`pipenv`, `hatch`, `conda`, `path` (the tools on the `PATH`), or a virtualenv directory. See
[the project's own environment](python-preset/the-projects-own-environment.md).

### A Python tool is missing

**Symptom.** `ruff was not found in the uv environment: install it there (for example as a dev
dependency), or set "python.environment" to the environment that has it`, and the same for `coverage`,
`mypy`, `pyright`, `pytest`, `mutmut` or `black`. For the test runner:
`pytest is used by this project but cannot be imported in the <name> environment`,
`<runner> runs the tests of this project but is not installed in the <name> environment`, or
`the tests run with Django's manage.py test, but there is no manage.py at <path>`.

**Cause.** The environment was found, but a tool nitpicker needs is not in it and not on the `PATH`.
`coverage`, the type checker and the test runner must be in the project's environment because they
import its code; `mutmut` and `pytest` are needed for mutation testing.

**Fix.** Add the tool as a dev dependency and install (`uv add --dev coverage`, `poetry add --group dev
coverage`, `pip install coverage`). Or set `python.environment` to an environment that has it. If you
do not want mutation testing, `"disable": ["mutation"]` removes the need for `mutmut`. When the runner
nitpicker detected is not the one the tests use, set `python.testRunner` (`pytest`, `unittest`,
`django` or `nose2`); a Django project needs its `manage.py` at the project root or one folder below.

### The base needs its own Python environment

**Symptom.** `uv sync --frozen --no-install-project --no-install-workspace failed for the base snapshot
<dir> (exit 1): ...`, `uv is not installed` with the reason `the base snapshot has other dependencies than
the head, so it needs an environment of its own`, or `<lock> of the base installs local packages, whose setup code
the base environment must not run`. The rule is `environment-failed` on `base`.

**Cause.** When the dependency files of the base differ from the head's (a lock file, `requirements*.txt`
or the dependency tables of `pyproject.toml`), the base would import head's packages, so nitpicker builds
a separate `.venv` in the base's work tree with the project's own tool (`uv`, `poetry`, `pdm`, `pipenv`,
or `pip` for requirements files). That install failed: the tool is missing, the packages cannot be
downloaded or built, or the lock file installs local or editable packages, which nitpicker will not run
because their setup code is the repository's.

**Fix.** Read the command's output after the colon. Install the tool the message names, or make the
packages installable on the base. If the base installs local packages, create an environment of your own
and point `python.environment` at it: the base then uses it as it is. If the dependency files are the
same on both sides, no base install happens, so rebasing onto the latest main avoids it.

### A Python tool fails

**Symptom.** A tool error of the `python` analyzer such as `ruff check exited 2 in the uv environment:
...`, `coverage ... exited 1`, `mypy ...`, with a rule like `ruff-failed`, `format-failed`, `types-failed`,
`coverage-failed`, `rules-failed` or `structure-failed`.

**Cause.** A tool exited with a status that is neither success nor "findings found", so there is no
usable result. Typical reasons are a config the tool rejects (an unknown option, a TOML error in
`pyproject.toml`, a pyright or mypy configuration error), a tool version that is too old for the config,
or an import error while the type checker or the test runner loads the project.

**Fix.** The message ends with the tool's own output: run the same tool in the project's environment
and fix what it reports. `python.typeChecker`, `python.formatter` and `python.testRunner` choose a
tool when detection picks the wrong one. When the tool is timed out, see
[An analyzer times out](#an-analyzer-times-out).

### mutmut fails

**Symptom.** A tool error of the `mutation` analyzer with the rule `mutation-failed`: `mutmut was not
found in the uv environment`, `mutmut 2.5.1 is not supported`, `mutmut run exited 1 in the uv environment`, or
`failed to collect stats` followed by a hint about `also_copy`.

**Cause.** Mutation testing runs mutmut 3.x after the `python` analyzer, with pytest. It needs the
`mutmut` package in the project's environment and a project whose tests pass, and it is skipped when
the `python` analyzer had a tool error. mutmut works on a copy of the sources, so tests that read
files outside the source roots fail there while they pass in a normal run.

**Fix.** Install `mutmut` 3.x and `pytest` in the project's environment (a Django project also needs
`pytest-django`) and check that the tests pass on their own. List the files the tests read outside the
sources under `also_copy` in `[tool.mutmut]` of `pyproject.toml`. If mutation testing is not wanted,
set `"disable": ["mutation"]`. On native Windows mutmut does not run; see
[Windows and WSL](#windows-and-wsl). See also
[mutation testing for Python](python-preset/slice-6-mutation-testing.md).

## Go

### Go is missing from the PATH

**Symptom.** A tool error of the `go` analyzer with the rule `go-missing`: `go was not found on the
PATH: install Go (https://go.dev/dl/) or put its bin folder on the PATH`, or `go version could not
run: <message>`.

**Cause.** Every step of the Go preset starts with `go version`. The `go` that nitpicker runs is the
one on the `PATH` of the process that started it, which is not always the one your shell has: a CI
job that has not installed Go, an editor or a Git hook that starts with a shorter `PATH`.

**Fix.** Install Go (https://go.dev/dl/) or add its `bin` folder to the `PATH` of the process that
runs nitpicker, for example with `actions/setup-go` in GitHub Actions, and check that `go version`
works from there. The project's `GOTOOLCHAIN`, `GOFLAGS` and `GOPROXY` apply to every Go command
nitpicker runs. See [the Go preset](go-preset.md#selection).

### A Go module does not load

**Symptom.** A tool error of the `go` analyzer with the rule `go-mod-tidy-failed`, `go-list-failed`,
`go-env-failed` or `go-inspect-failed`: `go mod exited 1: <output>` or `go list exited 1: <output>`,
where the output names a `go.mod` that cannot be parsed, a module that cannot be found, or a package
that cannot be loaded.

**Cause.** The `go` command could not resolve the module of the snapshot: a `go.mod` with a syntax
error or a `go` line newer than the installed toolchain, a requirement that cannot be downloaded
(no network, a private module without `GOPRIVATE`, a `GOFLAGS=-mod=vendor` without a `vendor`
folder), or a `go.sum` that does not match. The base snapshot is a checkout of the merge base, so a
`go.mod` that only the head repairs fails on the base.

**Fix.** Run the command from the message in the project (`go mod tidy -diff`, `go list ./...`) and
fix what it prints. Download the modules before nitpicker runs in CI (`go mod download`) and set
`GOPRIVATE` and the credentials for private modules. When the `go` line asks for a newer Go than the
one installed, install it or leave `GOTOOLCHAIN` at its default so `go` fetches it.

### `go vet` or `go test` fails to run

**Symptom.** A tool error of the `go` analyzer with the rule `go-vet-failed` or `go-test-failed`:
`go vet exited 1: <output>` or `go test exited 1: <output>`, where the output holds no diagnostic or
failing test that nitpicker can read.

**Cause.** `go vet -json ./...` and `go test -json ./...` ran but ended without a result nitpicker
can use: the module does not load (see [A Go module does not load](#a-go-module-does-not-load)), a
build tag set that excludes every file, a package that fails to build in a way that has no file
position, or an environment problem such as a read-only module cache or no disk space. A test that
fails normally is not this error: it is reported as a failing test, see [Tests fail](#tests-fail).

**Fix.** Run the command from the message in the project with the same `GOFLAGS` and build tags
(`go.buildTags` in `nitpicker.config.json` is passed as `-tags`) and fix what it prints. When the
timeout is the cause, see [An analyzer times out](#an-analyzer-times-out).

### A pinned Go tool fails to build

**Symptom.** A tool error of the `go` analyzer with the rule `go-tool-install-failed`,
`go-lint-build-failed` or `go-inspect-build-failed`. The message starts with the failed command, `go install`
or `go build`, then `exited` with its status and the command's output.

**Cause.** nitpicker builds gofumpt, goimports, deadcode and its own lint and inspect programs once
into the cache (`~/.cache/nitpicker`, or `nitpicker` under `XDG_CACHE_HOME`). The pinned gofumpt and goimports need
Go 1.26 or later and the lint program needs Go 1.27. With an older `go` and `GOTOOLCHAIN=local` the build
fails; so does a build with no network or no access to the module proxy.

**Fix.** Use a `go` of the required version, or leave `GOTOOLCHAIN` at its default so an older `go`
downloads the newer toolchain for the build. Make the module proxy reachable (`GOPROXY`) the first time,
and keep the cache between CI runs. A project that pins the formatter with a `tool` directive in its
`go.mod` runs its own version instead, see [the Go preset](go-preset.md#selection).

## Java and Kotlin

### The Gradle build fails

A build that loses its daemon, or a tool JVM to exit 137, runs once more with one worker and no
engine sessions. An error that says it was the second run means the machine needs more memory.

**Symptom.** A `gradle-failure` tool error of the `java` (or `kotlin`) analyzer on `base` or `head`
that says the preset failed "on the base" or "on your change", followed by the cause Gradle gave (at
most 12 lines) and `Full Gradle log: reports/quality/diff/logs/<preset>-<base|head>-gradle.log` with
the whole output. Exit code 2 when there are no new findings. A change that does not compile is not
this error: each compile error is a `build/compile-error` finding at its line (exit 1), with a
`compile-failed-skipped` note that the other checks did not run.

**Cause.** nitpicker runs the build through an init script, and the build failed on that snapshot. Common
reasons: a base that does not compile, a missing dependency or repository, a Gradle or JDK version the
build does not support, a plugin that needs a network the runner does not have, or a failing test (see
[Tests fail](#tests-fail)).

**Fix.** The output holds the cause. Run the project's own build and tests (`./gradlew build`,
`./gradlew test`) on that commit; if the same error shows, fix the project. On `base`, the commit is
the merge base, so check it out to reproduce. A runner without network access needs the Gradle
distribution that the snapshot's `gradle-wrapper.properties` names, and the dependencies, in its cache.
If the build passes by itself and only fails under nitpicker, open an issue with the output.

When a package repository answers `429 Too Many Requests`, the message ends with `A package
repository rate-limited the build (HTTP 429)`: nothing is wrong with the project, so rerun later. The
`Caused by:` lines in the message come from the failure itself; a stack trace that a tool logged as a
warning and went past (PMD's "continuing with next rule", for example) is left out.

A helper process of the build (Error Prone, `StructureMetrics` on a module the engine hands back) that dies without
output reads `exited with 137 (killed, usually by the out-of-memory killer; ...), and its log is empty`:
give the job more memory or run fewer jobs at once. A killed Maven or Java tool reads `was killed by
SIGKILL`, with the same remedy.

`nitpicker needs Gradle 7.5 or newer`: upgrade the wrapper (`distributionUrl` in
`gradle/wrapper/gradle-wrapper.properties`) or point `NITPICKER_GRADLE` at a newer Gradle.

### The Maven build fails

**Symptom.** A `maven-failure` tool error of the `java` analyzer holding Maven's `[ERROR]` lines (up to
4000 characters) on `base` or `head`, possibly with `nitpicker needs Maven 3.6.3 or newer`, or
`The kotlin preset needs a Gradle build, and this project builds with Maven`. Compile errors on `head`
are `build/compile-error` findings instead, as for Gradle.

**Cause.** The same as for Gradle: the Maven build failed on that snapshot. A
surefire or Failsafe configuration with `<testFailureIgnore>false</testFailureIgnore>`, or a
`jacoco:check` with `<haltOnFailure>true</haltOnFailure>`, makes a violated rule stop the build. A
multi-module build that depends on a `test-jar` of another module cannot resolve it in the `test` phase.
Maven older than 3.6.3 is not supported, and the `kotlin` preset runs on Gradle builds only.

**Fix.** Run `mvn test` (or `./mvnw test`) in the project at that commit and fix the error it
reports. Upgrade Maven if it is older than 3.6.3. For a Maven project with Kotlin sources, use
`"preset": "java"`, which checks its Java sources. For a failing test, see [Tests fail](#tests-fail).

### Gradle, Maven or Java is not found

**Symptom.** `gradlew was not found. Add the Gradle wrapper (gradlew) to the project, put gradle on the
PATH, or set NITPICKER_GRADLE`, `mvn was not found. Add the Maven wrapper (mvnw) to the project, put
mvn on the PATH, or set NITPICKER_MAVEN`, or `java not found (java): set JAVA_HOME to a JDK, or put its
bin directory on the PATH`.

**Cause.** nitpicker runs the project's wrapper when it has one (`gradlew`, `mvnw`; run with `sh` when it
is not executable), else `gradle` or `mvn` from the `PATH`, and the JDK tools from `JAVA_HOME` or the
`PATH`. None was found. A wrapper is looked up in each snapshot, so a base that predates the wrapper
has none even when the head does.

**Fix.** Commit the wrapper, install Gradle or Maven on the machine, or set `NITPICKER_GRADLE` or
`NITPICKER_MAVEN` to the command to run. Install a JDK (the Java preset needs Java 21) and set
`JAVA_HOME` or put it on the `PATH`. When only the base lacks a wrapper, rebasing onto a base with the
wrapper helps.

A `gradlew` or `mvnw` with Windows line endings (CRLF) cannot start on Linux or macOS, and nitpicker
says so. Convert the file to LF, add `gradlew text eol=lf` or `mvnw text eol=lf` to `.gitattributes`
and commit both.

### The Gradle or Maven wrapper cannot download its distribution

**Symptom.** `Could not download the Gradle wrapper distribution from <host>: <reason>` (or `the Maven
wrapper distribution`), or `mvnw could not start: .mvn/wrapper/maven-wrapper.jar is missing or broken`.

**Cause.** The wrapper starts by downloading the build tool, or its own jar, and that failed before the
build began: the host does not resolve, the connection or TLS handshake failed, a proxy refused it, or
the server answered with an HTTP error such as 503.

**Fix.** Do what the reason says: rerun after a server error, and otherwise check the network, the proxy
settings and, for a certificate that is not trusted, the trust store of the JDK. `./gradlew --version` or
`./mvnw --version` shows the same failure without nitpicker. In CI, cache `~/.gradle/wrapper` or
`~/.m2/wrapper`.

### Gradle or Maven times out

**Symptom.** A `tests-timed-out` tool error, `Gradle did not finish the tests, coverage and mutation
testing within 15 minutes, so they were skipped and the other checks ran without them` (or `Maven did
not finish ...`); `Gradle did not finish within 15 minutes and was stopped. Set
NITPICKER_GRADLE_TIMEOUT_MINUTES to give each Gradle command more time`, `Maven did not finish in <dir>
within 15 minutes and was stopped`; or `NITPICKER_GRADLE_TIMEOUT_MINUTES must be a whole number from 1
to 17895 (minutes)`.

When the full analysis command (tests, JaCoCo and PIT included) times out, nitpicker runs it once more
without any test, coverage or mutation step, so PMD, SpotBugs, Error Prone, Checkstyle, the formatter
check, structure, duplicates and the ArchUnit rule classes still report. The run then has no
coverage, CRAP, slow-test or mutation results: on the head it is a `tests/tests-timed-out` tool error
(exit 2) and none of the base's results of those rules counts as resolved; on the base it is a note,
and the head's results of those rules count as new only on changed lines, as for a base whose tests
fail. A `--quick` run, which runs no tests, and a second timeout stay the plain timeout error above.

**Cause.** Each Gradle command has a budget of 15 minutes plus 30 seconds for each build file and 2
minutes for each started thousand `.java` and `.kt` files (two commands per analyzer, the optional
Checkstyle export and the analysis), and each Maven command the same. When Gradle is stopped after some
projects finished, those projects are reported and one `gradle/module-build-failed` tool error names
the projects that were not reached. A cold Gradle cache, a wrapper
that is downloading a distribution, a large test suite, or mutation testing with PIT exceed it. Maven's
message warns that its post-integration-test steps may not have run, so containers or servers the build
started may still be running.

**Fix.** Set `NITPICKER_GRADLE_TIMEOUT_MINUTES` (Gradle) or `NITPICKER_MAVEN_TIMEOUT_MINUTES` (Maven)
to a positive whole number of minutes, for example `NITPICKER_GRADLE_TIMEOUT_MINUTES=45 npx nitpicker`.
It applies to base and head alike, and empty values, fractions, units such as `45m` and numbers above
17895 are refused. On Maven it also covers each Java tool nitpicker starts after the build (PIT, Error
Prone, SpotBugs and the others). Warm the Gradle cache in CI and run on a faster runner. Check for and
stop leftover containers or servers after a Maven timeout.

### PIT fails or times out

**Symptom.** A `pit-failure` tool error of the `pit` tool on `base` or `head`, such as `PIT did not
finish in <dir> within 15 minutes and was stopped. Set NITPICKER_MAVEN_TIMEOUT_MINUTES ...` or `PIT
failed with exit code 1: ...` followed by PIT's last output lines, or `PIT was not started in <dir>:
less than a minute of the Java analyzer's time limit was left`. The other Java or Kotlin findings of
that run are still reported; only that module's mutation findings are missing (all of them, even when
only one of its Gradle test tasks failed, since the other tasks' results alone would show mutants the
failed task's tests kill as surviving; the message names that task). A failure on `base` makes the
module's `head` mutants count as new only on changed lines, and a failure on `head` resolves none of
its `base` mutants.

**Cause.** Mutation testing runs the tests once per mutated class, in a fresh JVM, so a large module,
slow tests or Spring application contexts make it the longest step. `--all` mutates every class; see
[Mutation in a comparison](java-preset/mutation-in-a-comparison.md) for what a comparison mutates. PIT
also fails when a test fails or hangs under its agent, or when it cannot start the project's test
engine. PIT stops when a test does not pass on the unmutated code, which happens when an earlier test
leaves state that only PIT's single-JVM run exposes. Nitpicker then runs PIT once more with PIT's own
`--skipFailingTests` (this retry is nitpicker's; a project's `skipFailingTests` is still never taken from
its config) and keeps the mutation findings of the remaining tests. A `pit-skipped-tests` notice, not
an error, says `15 tests in ExampleTest did not pass without mutation under PIT; they pass under the
build's test task`, names the first five skipped tests and the count of the rest, and warns that
mutants only the skipped tests would kill may count as surviving. When the second run fails too, the
`pit-failure` tool error leads with that same summary line. When the tests are in more than one test
class, the summary names the first five classes. The retry shares the time limit of the first run, as
on Gradle: on Maven it gets what is left of that limit (and of the analyzer's time) and is not started
with less than a minute left. In a comparison, when the retry on the base ran out of time and the same
test classes fail on the head, the head does not run it again and says so in its `pit-failure` error,
so the run pays for the retry once.

**Fix.** On Maven, set `NITPICKER_MAVEN_TIMEOUT_MINUTES` to give PIT more time. Each module's PIT run
gets at most that limit, cut so that it ends two minutes before the Java analyzer's own deadline, which
keeps the other findings when PIT is the step that runs long. On Gradle, PIT runs inside the analysis
command and gets the time left of `NITPICKER_GRADLE_TIMEOUT_MINUTES` after a one minute reserve for the
reports (and never past the same two minute cut before the analyzer's deadline). When that time runs out
nitpicker stops PIT and its minion JVMs, and the module reports a `pit-failure` tool error while the other
findings are kept (also when the build is cancelled, PIT is stopped; on a Gradle daemon running Java 8 only
the main PIT process can be stopped, not its minion JVMs). When the whole Gradle command times out, nitpicker
reruns the analysis without tests, coverage and mutation (see "Gradle or Maven times out"). For a failure,
read PIT's output in the message: a test that fails only under
PIT usually depends on test order or on state another test left behind.

To run the Java or Kotlin gate without mutation testing when PIT is too slow for the project, add
`"mutation"` to `disable` in `nitpicker.config.json`. PIT then runs on neither the base nor the head,
no mutation findings are reported, and the run says on stderr that the config turned mutation off.
Everything else (tests, coverage, CRAP and the other tools) still runs. `--quick` also skips mutation,
but drops tests and coverage too.

### A step did not run because the engine is off or failed

**Symptom.** A run note or a tool error such as `The copy-paste search did not run: the engine is off
(NITPICKER_ENGINE=off). nitpicker does not start PMD CPD in their place; install or fix the engine to check them.` The same note can name nitpicker's PMD rules, the
Checkstyle checks, its Java and Kotlin source rules, the structure metrics, the Spring architecture rules or the engine's SpotBugs
patterns, the check for annotations that silence PMD, SpotBugs or Error Prone, the Java design rules, the shallow-module rule, conditions and conversions written again, or restated formats, lists and
settings, and on TypeScript the lint rules that run on the engine, the coding-standards rules, the typed fact checks
(unused API, design signals, public contract use), the structure metrics and the reuse checks, the near-duplicate
check, `duplicate-branch`, `result-slip` or, outside TypeScript, `decided-condition`, `integer-slip` and `shorter-condition`. For Java and Kotlin one note names the rules
about reused code (`duplicate-definition`, `exported-name-collision`, `sibling-copy-edit`, `shared-used-by-one-feature` and
`public-alternative-bypass`) together with those about what functions do (`near-duplicate`, `decided-condition`,
`duplicate-branch`, `result-slip`, `integer-slip` and `shorter-condition`). When the reason is `the engine could not read`
followed by files, the rules it names ran on every other file, except for `shared-used-by-one-feature` and
`public-alternative-bypass`: they need every file, so they report nothing in that run. When the note names
`The proofs of near-duplicate that need a solver`, that rule still reports copies whose code lines up, but not copies that only a
proof shows to be the same.

When the engine is off, the console and the GitHub step summary name all of these checks in one line that starts
with `Not checked:`. The report files hold the full notes.

**Cause.** These checks run on nitpicker's Rust engine, and nitpicker no longer starts the
original tool when the engine cannot answer. `NITPICKER_ENGINE=off` is set (or, on TypeScript, a step's own switch:
`NITPICKER_TYPED_ENGINE`, `NITPICKER_STRUCTURE_ENGINE` or `NITPICKER_NEAR_DUPLICATE_ENGINE` is `off`), the JDK has
neither `jmods` nor `lib/modules` (the note says so), or the engine failed. A failure is a tool error and the run exits
with code 2; an engine that is off is a run note only. Either way the step's findings are missing from the run. An
engine that is not there at all stops the run before any check: see [The engine is missing](#the-engine-is-missing).

The unused code check is the exception: knip answers it whenever the engine cannot, so none of its findings are
missing. A note that `The dead code checks ran in knip instead` means that the engine failed.

**Fix.** Unset `NITPICKER_ENGINE=off` and the step switches set to `off`, or point `NITPICKER_ENGINE` at a working binary. For the JDK note, run the build with a full JDK. If the engine failed, the note carries its
message; report it with the project shape that triggers it.

### Error Prone cannot find a JDK

**Symptom.** `Error Prone needs at least JDK 21 (JDK 21 or newer, and at least the project's own JDK),
and java is JDK 17. nitpicker found no such JDK in JAVA_HOME, the JAVA_HOME_<N>_X64 variables,
~/.m2/toolchains.xml, SDKMAN, /usr/lib/jvm or /Library/Java/JavaVirtualMachines.`

**Cause.** On Maven, the Error Prone and NullAway compile runs on a JDK 21 or newer, and one that is at
least as new as the project's own JDK, while the project keeps compiling for its own release. The JDK
Maven runs on is older, and no suitable one is installed in the places nitpicker looks.
(`--enable-preview` projects need exactly the project's JDK.)

**Fix.** Install a JDK 21 or newer on the runner, in a place from the message: set `JAVA_HOME_21_X64`
(hosted CI images set it), add a `jdkHome` entry in `~/.m2/toolchains.xml`, or install it with SDKMAN or
the system package. Or run Maven itself on JDK 21. On Gradle, the toolchain service finds or downloads
the JDK.

### Tool hosting misbehaves

**Symptom.** A Maven or Gradle run with several modules prints `nitpicker: Java tools run in separate JVMs per module (tool hosting is off: ...)`, or a Java tool reports something a run on one module does not, or `java` processes named `nitpicker.host.ToolHost` stay after a crashed run.

**Cause.** Maven runs with two or more modules, and Gradle runs with three or more projects, keep resident JVMs, one per tool and a few for detekt and the Kotlin compiler (see [Shared tool JVMs on Maven](internals/presets/java.md#shared-tool-jvms-on-maven)). The first line is only a notice: the run went on with a JVM per tool and module, which is slower, not different. A tool whose static state leaks between modules, or a sandbox that blocks Unix sockets, can make the hosted result differ.

**Fix.** Set `NITPICKER_NO_TOOL_HOSTS=1` to turn hosting off; the results are those of a separate JVM per tool and module. Set `NITPICKER_TOOL_HOSTS_TRACE=<file>` to see which jobs ran hosted. Report a difference with the trace and the tool's name. A host exits by itself when the run that started it is gone; if one remains, kill it by its process id.

## Platforms

### No engine for this platform

**Symptom.** `nitpicker failed: nitpicker has no engine for freebsd-x64, so a check cannot run here.`
Exit code 2, and nothing was analyzed.

**Cause.** Most checks run on nitpicker's Rust engine, a native binary. The package holds one for Linux,
macOS and Windows, each on x64 and arm64, and none for another system or CPU, such as BSD or 32-bit
ARM.

**Fix.** Run nitpicker on one of those platforms, for example in CI. An engine you build yourself also
runs when `NITPICKER_ENGINE` names its file, but such a platform is not tested.

### The engine is missing

**Symptom.** `nitpicker failed: The nitpicker engine for linux-x64 is missing, so a check cannot run: there is no
.../engine/bin/linux-x64/nitpicker-engine.` Exit code 2, and nothing was analyzed.

**Cause.** nitpicker has an engine for this system and CPU, but this copy of nitpicker does not hold it. Usually the
install is incomplete: a step copied or pruned `node_modules` and left out binary files, or `node_modules` comes from
an older or changed package. An install straight from the git repository, or a tarball packed from a checkout, never
holds the engine; only a release does.

**Fix.** Install nitpicker again from a release on the machine that runs it, and copy the whole package folder where an
image or a cache copies it. In a checkout of nitpicker, build the engine:
`npm run build:engine`. `NITPICKER_ENGINE` can also name the file of an
engine elsewhere.

### Windows and WSL

**Symptom.** `Failed to install merge-base dependencies: installing the base dependencies is not
supported on native Windows`, or a Python mutation run that reports `mutation-skipped` and says it
needs WSL.

**Cause.** nitpicker is developed and tested on Linux (its continuous integration runs on Ubuntu), and
some steps do not work on native Windows:

- Installing the base's dependencies runs the package managers' `.cmd` shims, which Node.js refuses to
  start without a shell, so a base that needs its own install fails.
- mutmut forks processes, so Python mutation testing does not run on native Windows; the analyzer
  reports a skipped finding.

**Fix.** Run nitpicker inside WSL (Windows Subsystem for Linux), with the repository in the Linux file
system (`~/project`, not `/mnt/c/...`, for speed and correct file modes). Install Node.js, Git and the
project's toolchains inside WSL. The base install is the only TypeScript step that refuses to run on
Windows, and it happens only when the base's `package.json`, lockfile or manager config differ from the
head's.
