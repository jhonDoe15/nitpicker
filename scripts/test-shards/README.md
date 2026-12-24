# Test shard timings

The duration sequencer assigns every selected file to exactly one shard, longest files first.
Files without a measurement count as one second, so a new file, end-to-end ones included, needs
no profile edit. The plan is rough until `record-durations` measures the file. With a suite flag such
as `NITPICKER_JAVA_E2E=1` set, `vitest.config.mts` selects the test files that read that flag
(`suiteFiles` in `e2e-gates.mts`, itself or through a module it imports), so adding a test to a
language suite edits neither a shard list nor the `test:<language>` script in `package.json`.

`durations.json` describes ordinary `npm test` runs. `java-e2e.json` and `kotlin-e2e.json` describe
the corresponding enabled end-to-end suites. Selection uses the same `NITPICKER_JAVA_E2E=1` or
`NITPICKER_KOTLIN_E2E=1` flag that enables those suites. The recorder and sequencer use the same
profile; recording disabled tests in an ordinary run cannot erase enabled-suite measurements.

## Where the unit test weights come from

`durations.json` holds the seconds of every file that took more than one second in
[run 51519170348](https://github.com/jhonDoe15/nitpicker/actions/runs/51519170348) (2026-12-24, 3,356 files in three
shards). Files at or under one second are left out, since that is what an unlisted file counts as. The times of shards 2
and 3 come from their `test-blob-<n>` artifacts and include loading the file. Shard 1 had uploaded none, so its times
are the ones its job log prints, plus 0.8 s, the average loading time on the other two. By these times the largest shard
goes from 4,036 to 3,298 seconds of test time.

To refresh them without running the suite, take a run whose three test shards finished, download the blobs
(`gh api repos/<owner>/<repo>/actions/artifacts/<id>/zip`) or read the job logs, and write the sorted seconds,
rounded up, of every file above one second.

## Where the end-to-end weights come from

`java-e2e.json`, `kotlin-e2e.json` and `python-e2e.json` hold the median per-file time, rounded up
to whole seconds, from the shard job logs of CI runs. The default reporter prints one line per
passed file, `✓ <file> (<n> tests) <ms>ms`, and that time includes the file's hooks. The current
values come from every Java, Kotlin and Python shard job that finished, passed or failed, from
2026-11-09 to 2026-11-10: 11 to 160 samples per file. A file that failed in a job is not counted for
that job, which puts files that often fail slightly low. Files that no longer exist are dropped, and
a file with no passing sample keeps the one-second default.

Before this refresh, 15 Kotlin files (the Kotlin-on-Maven suites and newer files) had no weight.
They all counted as one second, so the sequencer put them on the same shard: the measured medians
of that shard's files add up to about 2,940 seconds against 1,310 and 1,380 for the other two, and
slow runners hit the 60-minute job limit. With the measured medians the sequencer's estimated loads
are 1,876–1,880 seconds for Kotlin, 1,004–1,006 for Java (the old plan's shards add up to 842–1,158) and 776–777
for Python. The longest single file, `kotlin-maven-lint` at about 511 seconds, is well below a
Kotlin shard's load, so no file needs a split.

To refresh the weights, list a workflow's recent runs
(`gh api repos/<owner>/<repo>/actions/workflows/<language>-e2e.yml/runs`), read each shard job's
log (`gh api repos/<owner>/<repo>/actions/jobs/<id>/logs`), collect the `✓` lines per file, take
the median and write the sorted profile. Run `node scripts/test-shards/verify-e2e-shards.mts
<language>` afterwards: it prints the estimated load of every shard and fails when the profile
names a file the suite does not select. The paragraphs below record how earlier splits were sized.

Python uses `python-e2e.json` when `NITPICKER_PYTHON_E2E=1`, with two isolated runner jobs and
two test workers each. Its initial weights come from the successful
[Python run 39316386448](https://github.com/jhonDoe15/nitpicker/actions/runs/39316386448) on
`aec1d434adabc8259fc8e0e56840687952a6c4d1`: 42 files, 767 tests and 399.74 seconds of test-run
wall time, plus roughly 40 seconds of tool/dependency setup. The sum of per-file times is larger
because files ran concurrently. The target is 2–4 minutes including setup, subject to measurement
in the new matrix. Keep Python 3.9/3.10/3.13, version constraints and all current tests on every
relevant shard; partitioning files must not change interpreter or behavioral coverage.

The initial JVM weights are per-file milliseconds from successful CI logs on main commit
`e527ccb15c2200c9b60c6d07d3fa010b020a5baa`, rounded up to seconds:

- [Java run 39273740484](https://github.com/jhonDoe15/nitpicker/actions/runs/39273740484):
  11 files, 67 tests, 1,826 seconds of test-run wall time before sharding.
- [Kotlin run 39273740059](https://github.com/jhonDoe15/nitpicker/actions/runs/39273740059):
  6 files, 54 tests, 1,121 seconds of test-run wall time before sharding.

The first three-shard runs measured slowest-shard test times of 767.55 seconds for Java
and 447.28 seconds for Kotlin:
[Java](https://github.com/jhonDoe15/nitpicker/actions/runs/39316386497) and
[Kotlin](https://github.com/jhonDoe15/nitpicker/actions/runs/39316386344). The next successful
three-shard sample ([Java](https://github.com/jhonDoe15/nitpicker/actions/runs/39324054668),
[Kotlin](https://github.com/jhonDoe15/nitpicker/actions/runs/39324054835)) on
`16deb5774cd7013978b9566041fceeff340a9973` measured Java preset cases
at 780.49 seconds, Maven preset cases at 347.68 seconds, Kotlin lint at 417.14 seconds and
Kotlin coverage/structure at 297.21 seconds. Every individual case took at most 66.63 seconds.
JSON first-to-last assertion time excludes the first `beforeAll`: the Spring file actually
spent 213.51 seconds including hooks, and Kotlin one-way rules spent 211.65 seconds.

The refined split uses 16 Java and 10 Kotlin runners. Java preset cases are grouped into nine
pairs, Maven into five behavior groups, Kotlin lint into five pairs and coverage/structure into
three groups. Spring retains its three existing independent build hooks in separate files.
Kotlin one-way rules build only the banned, allowed or hostile-config snapshot needed by their
file, rather than rebuilding all three snapshots in every group. Each original assertion is retained. Named timeout projects select the Java/Kotlin test subject
independently of the `.mjs` harness extension. Tests have a three-minute execution deadline;
Java build hooks have five minutes and Kotlin hooks three minutes. The lint rule enforces
the corresponding finite declaration ceilings without path exemptions. Fixture setup and cleanup remain isolated by Vitest file isolation and runner.

The framework cases merged from #279 add nine Java cases and one Kotlin case, giving 76/54
cases in total. Their unchanged files use measured module durations from successful #279 CI:
127 seconds for Java test frameworks ([run 39408625114](https://github.com/jhonDoe15/nitpicker/actions/runs/39408625114))
and 99 seconds for Kotest ([run 39408625035](https://github.com/jhonDoe15/nitpicker/actions/runs/39408625035)).
These measured weights are integrated into the same deterministic partition.

The Kotlin parity guards file and the added one-way rules bring the Kotlin total to 71 cases, and the
Kotlin review rules file (three cases) and the added `kotlin-psi` cases to 79; the guards and review
rules files are planning estimates of 100 and 110 seconds for their single builds.

The split-file weights remain planning estimates, not measurements of the new split. Unchanged files
use the successful isolated-shard log totals, including hooks. Split case groups sum their
measured case times plus original hook time and a conservative 25-second allowance for the
additional first JVM build. Spring review/console weights are 88/150 seconds: their individual
hooks were not logged, so these budget the observed combined 186 seconds by their two/four
snapshot builds, with extra startup allowance. One-way banned/allowed/hostile weights are
128/81/81 seconds, budgeting the observed 165-second combined hook evenly plus extra startup;
the banned group also retains its measured 46.52-second exception comparison. These allocations
are hypotheses to replace with new full-module measurements.

The deterministic sequencer gives estimated Java loads of 111–181 seconds and Kotlin loads
of 117–181 seconds, before runner setup. The goal is 2–3 minutes normally and under five minutes
including setup. The successful warm-cache sample on `0925469` measured Java jobs at 112/152/277 seconds
(minimum/median/maximum) and Kotlin jobs at 110/150.5/206 seconds. Every shard stayed under
five minutes; two shards per language exceeded three minutes. Java queue delays were
116–255 seconds, separate from job execution. These measurements predate the layered timeout
change; they do not prove cold-cache behavior. The prior setup overhead was
29–45 seconds per job. More isolated runners repeat dependency/setup work and compete for
account runner capacity, so queue delay and total runner minutes can rise even if each job is
faster. One active file per runner avoids competing JVM builds inside a shard.

Each shard uploads a JSON test report under a language/shard/attempt-specific artifact name,
including on test failure when a report exists. Compare the test step and full job elapsed time,
including setup, on warm and cold dependency caches. Do not use JSON assertion spans as hook
measurements. The existing duration recorder uses Vitest module diagnostics, which include hook
execution in the module duration, and writes sorted whole-second profiles. Record enabled suites
with the same package filters and flags after obtaining an isolated timing sample.

`node scripts/test-shards/verify-e2e-shards.mts [java|kotlin|python]` collects through the real
package scripts. It first lists every `.e2e.test.` file, and every other test file that reads a
`NITPICKER_*_E2E` flag itself or through a module it imports, once with no suite flag and once with
each suite's flag. Each of those files must be gated by exactly one suite flag (cases listed with it
and not without any flag), and the flag it reads must be that one: a file gated by two flags, by
none, or by a flag no suite sets fails the check. Each package script must then select exactly the
cases its flag gates, so the expected cases are derived rather than counted by hand and a gated
file that a script leaves out fails. It checks the workflow wiring: the shard job runs the package
script with `--shard`, the plan job runs this verifier for its language, and the one aggregate job
always runs, needs both and checks both results. It resolves CLI shard options through Vitest and
exercises the configured sequencer with the language's profile. It requires the profile to name
only selected files (a new file may be missing from it) and each matrix shard to be nonempty,
with every selected file in exactly one shard. Vitest list itself does not apply sharding, so its
`--shard` output alone is insufficient to verify the partition. The script's own main guard
resolves `process.argv[1]` through `realpathSync`, so a run through a symlinked path checks rather
than exiting silently.

Fixture Git trees, generated reports and build outputs remain local to each runner. The existing
Maven/Gradle actions cache dependencies; mutable fixture builds are not shared between shards.
The aggregate `java` and `kotlin` checks retain their names and require matrix success: a failed,
cancelled or unexpectedly skipped matrix cannot turn green. Unrelated PR labels still skip the
workflows' test jobs as before.

The Java guard integration adds 23 guard cases. The Failsafe cases stay in the existing split
Maven integration file rather than running the moved copy a second time. The new Gradle guards, Maven CPD and guard-parity
files have planning weights of 160, 40 and 150 seconds, respectively. These are explicit
estimates for deterministic assignment until isolated CI module timings are collected; they
are not measurements of the new shards.

The Kotlin style file test (`kotlin-e2e/style/kotlin-style-files.e2e.test.mts`, nine cases) was
gated on the Java flag but selected by neither suite. It runs the init script's two Kotlin style
tasks against a stand-in Kotlin plugin, so it now sits under `kotlin-e2e/`, is gated on the Kotlin
flag and runs in the Kotlin suite with a planning weight of 120 seconds (about 64 to 85 seconds
locally). Its first run showed two expectations older than the enforcement of the followed base
values: a project `.editorconfig` that sets another value gets the followed one appended, and a
project-first detekt precedence gets the enforced layer last. The Kotlin review rules file
(`kotlin-e2e/kotlin-preset-review-rules.e2e.test.mjs`) weighs 170 seconds: its shard in
[run 39777693542](https://github.com/jhonDoe15/nitpicker/actions/runs/39777693542) took 291 seconds
together with a file of about 120. Each language workflow runs the verifier in its own shard-plan
job; it lists tests without starting a JVM build or a Python project, and the aggregate check
requires it. The listing sets `NITPICKER_MAVEN` to a path that does not exist: collecting a test
file must not resolve Maven tools, so one that does fails at once instead of downloading from Maven
Central, where a rate limit (HTTP 429) once failed the shard-plan job.

The verifier lists tests with `--no-isolate` and runs the four listings at once, which keeps the
shard-plan job at about half a minute instead of about two. Sharing one module graph between
files is safe here: `vitest list` imports the test files and collects their names but runs no
test body or hook, each listing is a process of its own with one fixed set of flags, so a module
that reads a flag at import time reads the same value for every file, and the listings with and
without `--no-isolate` were compared and are identical.

Four Python files (`ruff/ruff-rules`, `ruff/ruff-groups`, `adapters/formatting/format-scope` and
`adapters/configuration/python-ruff-config`, six cases) were gated on the Python flag but selected
by no script. They are now in `test:python` with a weight of one second each: they only run the
installed ruff and black, and took under four seconds together locally.

The three `--fix` files (`languages/python/fix/e2e/python-fix`, `java-e2e/fix/java-fix` and
`kotlin-e2e/fix/kotlin-fix`) weigh 73, 99 and 153 seconds: their whole-file times, hooks included,
measured locally with warm Maven and Gradle caches and rounded up. Most of it is the cases that run
the real gate after `--fix`: 14 to 30 seconds for each of the three Python cases (most of it
installing coverage, pytest, ruff and black into a fresh virtualenv), about 90 seconds for the Java
Gradle case and about 72 seconds for each Kotlin case. The other cases run the fake analyzer and
take one to seven seconds.

The integration-test cases (`java-e2e/integration/`) were one file with a planning weight of 290
seconds and seven Gradle and Maven builds in its hooks; one local run of that file took 516 seconds,
which put its shard over five minutes. They are now two files: `integration-checked` (the suites
wired to `check`, Gradle against Failsafe, three builds) and `integration-unchecked` (an unwired
suite, a skipped task and a failing one, four builds), measured locally at 159 and 185 seconds.
Every assertion is unchanged; the fixture helpers moved to `java-e2e/test-support/`.

The coverage precedence file (`adapters/configuration/coverage-config/coverage-precedence`, five
cases) is in `test:python` with a planning weight of 45 seconds: it installs coverage and pytest
into one uv environment and runs the test step nine times, which took about 30 seconds locally.

The rule reference adds three files with planning weights. `java-e2e/tool-text/tool-text.e2e.test.mts`
(120 seconds) resolves the pinned PMD, Error Prone, NullAway and detekt jars and compares their rule
text with the committed snapshots, and `errorprone/error-prone-report.e2e.test.mts` (30 seconds)
compiles and runs `ErrorProneReport.java` once. `ruff/ruff-snapshot.e2e.test.mts` (one second)
only asks the installed ruff for its rule list.

The ruff lint precedence file (`adapters/project-tools/ruff/ruff-lint`, ten cases) is in
`test:python` with a planning weight of 15 seconds: it runs only the installed ruff on small
projects, and took about six seconds locally.

The touched-lines files run one gate over a legacy project after a helper extraction, a formatter
run, an added repeat and an edited line: `java-preset-touched-lines` (Gradle) and
`maven-preset-touched-lines` (Maven) share their scenario, and the Kotlin and Python files mirror
it; the Python one runs the real `ruff format` over a file with 400 legacy findings. With them the
suites list 124 Java, 110 Kotlin and 952 Python cases. Their weights (65, 78, 66 and 18 seconds)
were recorded locally with `record-durations.mts` on warm Gradle, Maven and uv caches, one file at
a time; CI measurements should replace them.

The shard counts were later lowered twice so that more pull request runs fit into the account's
concurrent job limit at once. The loads, targets and measurements earlier in this file describe
the previous split; this paragraph replaces them. The unit `test` job went from eight shards to
two, Java from 16 to four, Kotlin from ten to three, Python from four to two and Go from two to one.
Fewer runners also repeat the per-job setup (checkout, `npm ci`, toolchains) fewer times. At that
change the sequencer estimated about 1,334 seconds per unit shard (run with one worker per vCPU,
so roughly six to nine minutes of wall time) and 70 seconds for Go; the measured end-to-end loads
are at the top of this file.

## Validation of the shard counts

The numbers below come from the eight most recent successful runs of each language workflow on
`main`, taken on 2026-11-13 through the REST API: a shard job's time is its `completed_at` minus
`started_at`, its setup overhead is that time minus its longest step (the test step), which
includes checkout, Node, toolchain and cache restore, `npm ci`, the artifact upload and the post
steps, and the queue delay is `started_at` minus `created_at`. Runner minutes add up every shard
job of a run; the shard-plan, change-detection and aggregate jobs are not included. Each cell is
the median of the eight runs with the range after it. Every run in the sample restored its npm,
Maven, Gradle or pip caches, so no cold-cache timing exists in it; a cold run is expected to add
the dependency download time to the setup overhead and to the first cases that resolve tools.
The weights in `java-e2e.json`, `kotlin-e2e.json`, `python-e2e.json` and `go-e2e.json` were
refreshed from the same logs (the median of the eight per-file times, rounded up to whole seconds).

### Java: 4 shards, 72 files, 233 cases

| Measure                      | Median  | Range            |
| ---------------------------- | ------- | ---------------- |
| Slowest shard job            | 1,365 s | 1,119 to 1,679 s |
| Median shard job             | 1,149 s | 1,081 to 1,425 s |
| Runner minutes per run       | 77.5    | 71.2 to 98.1     |
| Setup overhead per shard job | 42.5 s  | 34 to 50 s       |
| Queue delay per shard job    | 971 s   | 4.5 to 4,305 s   |

The sequencer plans 1,102 seconds of test time for each of the four shards, so the plan is even and
the measured spread between the shards comes from runner speed and from the Gradle and Maven
builds inside the files. Nine of the 72 weights had drifted by more than a quarter and ten seconds
(for example the Maven reactor modules file, 45 to 153 seconds, and the guards file, 160 to 56) and
are refreshed.

Outcome against the target of two to three minutes per runner: not met. The shards run about 19
minutes of tests and the suite has grown from 124 to 233 cases since the 16-shard measurement of
3,043 runner-seconds (50.7 runner minutes, median shard about 165 seconds). Going from 16 shards to
four was a deliberate maintainer decision to fit more pull request runs into the account's
concurrent job limit; it costs wall time per run and, with the larger suite, about 27 more runner
minutes. Setup is about 4 percent of a shard job, so the setup repeated by additional shards is
not what limits the shard count. Reaching the target again means returning to roughly 16 to 20
shards, which only the queue delay (a median of 16 minutes in this sample) argues against.

### Kotlin: 3 shards, 63 files, 261 cases

| Measure                      | Median  | Range            |
| ---------------------------- | ------- | ---------------- |
| Slowest shard job            | 2,365 s | 2,039 to 2,778 s |
| Median shard job             | 2,088 s | 1,806 to 2,631 s |
| Runner minutes per run       | 104.8   | 94.9 to 131.9    |
| Setup overhead per shard job | 42.5 s  | 33 to 47 s       |
| Queue delay per shard job    | 923 s   | 3 to 4,116 s     |

The sequencer plans 2,078 to 2,081 seconds of test time per shard. Six of the 63 weights had
drifted by more than a quarter and ten seconds (the review rules findings file, 227 to 345
seconds, is the largest) and are refreshed; the profile now sums to 6,238 seconds against 5,635.

Outcome against the target of two to three minutes per runner: not met. A shard runs about 35
minutes of tests, against 110 to 206 seconds per job in the 10-shard sample recorded above, and
the suite has grown from 79 to 261 cases since then. As for Java, the lower shard count is the
maintainers' choice to stay within the concurrent job limit, and it costs wall time per run (the
slowest shard is 39 minutes, under the 60-minute job limit but with little margin: the maximum
was 46 minutes). Setup is about 2 percent of a shard job.

### Python: 2 shards, 136 files, 1,668 cases

| Measure                      | Median | Range          |
| ---------------------------- | ------ | -------------- |
| Slowest shard job            | 556 s  | 489 to 632 s   |
| Median shard job             | 522 s  | 468 to 548 s   |
| Runner minutes per run       | 17.4   | 15.6 to 18.3   |
| Setup overhead per shard job | 54 s   | 47.5 to 58.5 s |
| Queue delay per shard job    | 182 s  | 3 to 271 s     |

Setup is about 10 percent of a shard job: roughly 19 seconds for the three Python versions, 12 for
the constrained tool install, 3 for Poetry and 15 for `npm ci`. The sequencer plans 903
seconds of test time per shard (two workers each), against the measured 470 to 580 seconds of
test step. Four of the 135 weighted files had drifted by more than a quarter and ten seconds and five
files had no weight; all are refreshed or added. The earlier four-shard sample (127 to 193 seconds per
shard, 760 runner-seconds) came from a smaller suite.

Outcome against the target of two to four minutes: not met. The slowest shard takes about nine
minutes, and with two shards the runner minutes (17.4) are above the four-shard run (12.7) because
the suite has grown. The Python weights shown above hold for any shard count, so raising it again
is a one-line matrix change.

The uv cache is not added. The only cache in the workflow is the pip cache of `setup-python`,
which holds the constrained tool wheels (the 12-second install step); the environments of the sample
projects are built by `uv` inside the test step, and the logs of that step do not separate download
time from build and test time, so no measurement shows what a `~/.cache/uv` cache would save. It could
save at most the wheel downloads of a test step of about 520 seconds per shard, while each shard
would pay a restore and a save step (about 10 seconds for the Gradle one) and a cache that is
stored per shard and per constraints hash. Without a measured saving that exceeds this cost the
cache is not worth carrying. To measure it, run a shard once with `UV_CACHE_DIR` on an
`actions/cache` path and compare the test step of a warm run against this table.

### Go: 1 shard, 9 files

| Measure                | Median | Range         |
| ---------------------- | ------ | ------------- |
| Shard job              | 382 s  | 318 to 416 s  |
| Runner minutes per run | 6.4    | 5.3 to 6.9    |
| Setup overhead per job | 31.5 s | 29 to 40 s    |
| Queue delay            | 464 s  | 59 to 1,490 s |

Only two of the nine Go files had a weight (30 and 40 seconds); the profile now holds the measured
medians of all nine (31 to 293 seconds). It does not change the plan while there is one shard.

## Shards under a selection

On a pull request the `changes` job of each workflow selects the test files the change can affect
(`scripts/ci/affected-tests.mts`) and outputs them with the non-empty shard indices of
`assignShards(files, profile, count)`. The shard jobs keep their static matrix and names; a shard
whose index is not listed runs none of its steps. The listed shards set `NITPICKER_TEST_SELECTION`
to a JSON file (a list of files, or `{ "files": [...], "shards": [...] }`) and `vitest.config.mts`
intersects it with the include list, or with the enabled suite's files, so the sequencer shards
exactly the files that the `changes` job planned. `selection/selection.mts` reads the file.

`node scripts/test-shards/verify-e2e-shards.mts <language> --selection <file>` checks the same
plan: the files are the suite's files that the selection names, each is in exactly one shard, and
the non-empty shards are the ones the file lists. Without `--selection` every shard must hold a file.
