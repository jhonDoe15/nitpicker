# Where the time of a run goes

A snapshot of six public projects, to decide which speed work to do first. It describes one commit of
`integration` (`b2860bb35`) and goes out of date as speed work lands. Measure again before relying on a
number that matters.

Labels used below: **measured** (read from a profile), **estimated** (worked out from measured numbers) and
**guess** (not checked).

## How it was measured

One cold `nitpicker --all --quick --no-cache` run per project on a 4-core, 16 GB cloud machine, with the engine
built as releases build it. 99 Hz CPU samples of the whole machine, a process sampler every 0.25 s and the run's
log. Findings were not compared between runs, and single runs on cloud machines differ by about 10%.

| Project     | Commit       | Build          |
| ----------- | ------------ | -------------- |
| Spring Boot | `47d0a4a2d3` | Gradle, JDK 25 |
| Kafka       | `feeeee88f9` | Gradle         |
| Backstage   | `a8a15b3c82` | TypeScript     |
| Cal.com     | `ae027bb70e` | TypeScript     |
| Meilisearch | `0c7f8f4`    | Cargo          |
| ripgrep     | `496a9db`    | Cargo          |

Limits of these runs: `cargo deny` was not installed. Kafka's second project (`api-checker`) failed after 49 s on a
refused download. In Meilisearch the build script of the `meilisearch` crate could not download its assets, so
that crate was not linted and the run would be longer on a machine where it can. In Cal.com one package
(`embed-core`) was not checked because its dependencies were not installed.

## Wall time

| Project     | Wall s | CPU-s | CPU-s / 4 | Seconds with at most 1.5 cores busy | Floor s                                   |
| ----------- | -----: | ----: | --------: | ----------------------------------: | ----------------------------------------- |
| Spring Boot |    591 | 1,962 |       490 |                            70 to 80 | about 210 (measured, plain build)         |
| Kafka       |    595 | 1,945 |       486 |                           90 to 100 | about 180 (measured, plain build)         |
| Backstage   |    893 | 2,787 |       697 |                            35 to 55 | about 35 (estimated, type check measured) |
| Cal.com     |    573 | 1,658 |       415 |                            65 to 80 | about 70 (guess)                          |
| Meilisearch |    466 | 1,294 |       324 |                          140 to 155 | about 190 (measured, plain clippy)        |
| ripgrep     |     31 |    86 |        22 |                             5 to 15 | about 9 (measured, plain clippy)          |

- **CPU-s / 4** is the wall time of the same work if no core were ever idle.
- **Floor** is what is left if everything except the compiler-based work cost nothing: for Java and Rust the
  project's own compile (and clippy), for TypeScript one type check and the typed lint rules. For Backstage one
  `tsrs --noEmit` over the root `tsconfig.json` took 8.6 s and 12 CPU-s; typed lint adds at most about 25 s (its 95 CPU-s in the profile,
  divided by 4).
  Cal.com's configurations do not load in a plain `tsrs` run, so its floor stays a guess.
- The plain builds, run without nitpicker on the same kind of machine: Spring Boot `gradle classes testClasses`
  208 s and 767 CPU-s, Kafka the same 178 s and about 520 core-seconds, Meilisearch `cargo clippy --all-targets`
  193 s and about 660 core-seconds (both Meilisearch numbers without the `meilisearch` crate). A plain build does
  not keep all four cores busy either.

While all four cores are busy nothing runs "on the side": every piece of CPU that goes shortens the run by about
a quarter of it. Running things in parallel only helps in the windows where cores are idle.

## What holds up each run

- **Spring Boot.** 0 to 120 s about two cores (start, Gradle configuration and first tasks). 120 to 540 s all four
  are busy: compile workers, engine sessions, the Java tool host and the Gradle daemon. From 540 to 591 s are the
  steps after the build, on two to four cores until about 555 s and then about one (#6364).
- **Kafka.** 0 to 60 s about two cores. 60 to 450 s all busy. 450 to 595 s about two on average: the findings are
  collected on one core for about 65 s (#6364), then the second project runs alone for about 50 s (#7032).
- **Backstage.** About 3.5 cores from start to end. The run is bound by how much CPU it uses, not by any one chain.
- **Cal.com.** From 40 to 155 s only about 2.6 cores are busy, with one project worker (#6384). Mostly busy later.
- **Meilisearch.** From 10 to 49 s one core: 125 `cargo tree` calls one after another before the first build
  (#7026). The cores drop again around 120 s, 195 s and from 420 to 460 s, while several cargo commands run
  (they wait for the lock of the one build folder, confirmed by a replay, #7034).
- **ripgrep.** Too short to matter.

## CPU by kind of work

CPU-s, measured. The split of the Spring Boot and Kafka builds into the project's own part and what nitpicker's
checks add uses the plain builds above, measured in separate runs (Spring Boot's on an earlier day), so it is
estimated.

| Project     |    Project's build | Added to the build by our checks | Engine | Our Node | Outside checkers | git | Other |
| ----------- | -----------------: | -------------------------------: | -----: | -------: | ---------------: | --: | ----: |
| Spring Boot |                767 |                        about 470 |    343 |      249 |              109 |   6 |    18 |
| Kafka       |          about 520 |                        about 230 |    460 |      284 |              429 |   9 |    14 |
| Backstage   |                    |                                  |    240 |    1,360 |              783 | 274 |   131 |
| Cal.com     |                    |                                  |    180 |      851 |              382 | 167 |    78 |
| Meilisearch | 958 (with repeats) |                                  |     23 |       59 |              175 |   8 |    73 |
| ripgrep     |                 35 |                                  |      6 |       22 |               15 |   2 |     5 |

On the cloud machines `git` is a wrapper script that calls Git several times itself, so the git column includes the
wrapper's work; how much of it was not measured.

Outside checkers are the Java tool host, Checkstyle and SpotBugs, the TypeScript type server, typed lint and
JavaScript linters, and clippy. The largest parts of "Our Node":

| Project     | Compiling JavaScript (V8) | Garbage collection | Start-up and orchestration | Other large parts                                                    |
| ----------- | ------------------------: | -----------------: | -------------------------: | -------------------------------------------------------------------- |
| Backstage   |                       535 |                210 |                        218 | TypeScript library parsing 114, listing files 85, design analysis 80 |
| Cal.com     |                       332 |                123 |                        130 | TypeScript library parsing 93, design analysis 54, listing files 50  |
| Spring Boot |                        45 |                 21 |                         52 | reading build reports and findings 80, source rules 34               |
| Kafka       |                        25 |                 41 |                         25 | source rules 105, reading build reports and findings 80              |

## Node in TypeScript runs

Measured on the same commit with two more cold runs of Backstage that recorded each request an analyzer host
served: 3,339 requests in about 300 hosts, a median of 7 requests each. About three quarters of the V8 compile
samples are the optimising compiler (417 of 559 CPU-s over all Node processes of the Backstage run): hot code is
optimised again in each short-lived process.

| Check                                         | Node CPU-s in the run | One replay process for all packages | Tracked in   |
| --------------------------------------------- | --------------------: | ----------------------------------: | ------------ |
| Prettier                                      |            205 to 221 |                                 103 | #7052        |
| design check and unused API                   |            202 to 209 |                                 185 | #7053        |
| lint runner                                   |            176 to 191 |                                 139 | #7054, #7052 |
| dead code                                     |            126 to 135 |                                  56 | #7052, #2431 |
| knip (already on the run's hosts)             |             91 to 100 |                        not replayed | #2431        |
| type check                                    |              75 to 79 |                        not replayed | #7069        |
| coding standards                              |              73 to 78 |                                  14 | #7052        |
| duplicates                                    |              48 to 56 |                                  20 | #7052        |
| dependency graph (already on the run's hosts) |              48 to 52 |                        not replayed | #3046        |
| lint planner (already on the run's hosts)     |              42 to 45 |                        not replayed |              |
| test runtime                                  |                    35 |                                  25 | #7052        |
| entry points                                  |              30 to 31 |                        not replayed | #7069        |
| coupling                                      |                    26 |                                  11 | #7052        |

The replay sent every third package's recorded requests to one host, without the run's shared services, and
scaled the result to 239 packages.

Node CPU-s of one request on 16 Backstage packages, on a later commit (`30aa950e7`), for three steps the table
above did not replay. Medians, the first request a process serves against later ones:

| Step         | First in its process | Later |
| ------------ | -------------------: | ----: |
| type check   |                 0.44 |  0.07 |
| entry points |                 0.27 |  0.08 |
| lint planner |                 0.72 |  0.16 |

The samples are small: the later type check median comes from 5 requests, and another run gave 0.14. The
first two run on long-lived hosts since #7069, the planner's repeated work is #7070.

- **Longer-lived processes.** Parallel runs with more than 12 selected TypeScript or JavaScript projects share hosts
  for Prettier, type check, entry points, coding standards, coupling, test runtime, duplicates and dead code (#7052,
  #7069). Smaller runs keep these checks on project workers because sharing slowed both initial 12-package trials.
  On machines with at most two CPUs, these checks use one shared host when every selected TypeScript or JavaScript
  project has at most 100 files. Nested tools run separately. The initial Backstage trial for the first six checks
  measured two pairs of runs: wall -2 to -11%, all CPU -3 to -11%, Node CPU -11 to -19%, peak memory +0.3 to +1.0 GB,
  same findings (#7052).
- **Tried before, under 3% each** (#7033): a Node compile cache, V8 flags, and one pool of hosts for every task
  on small samples.
- **Orchestration.** The project worker, main and CLI processes use about 275 of 2,787 CPU-s on Backstage, so at
  most about 70 s of wall time even if they were free. Part of that is analysis done inside the workers. This
  counts whole processes; "start-up and orchestration" in the table above counts samples by the code they are in.

## The compile stage

For Java and Rust the compile is the floor, unless a build that already exists is reused or the compile itself
is made cheaper. Full runs below are single runs on one day, on a machine where the default Spring Boot run took
665 s.

- **Reuse between nitpicker runs works already.** With the compile tasks in Gradle's build cache the Spring Boot
  run took 331 s instead of 665 s, with identical findings (measured).
- **A person's own build fills that cache too, since #7342.** Before, after `gradle classes testClasses
--build-cache`, nitpicker took 3 of 585 compile tasks from it and ran 581 s: it added actions to each compile
  task, and Gradle counts those in the cache key. A Gradle project without the build cache, and a Maven project,
  still compile again (#7040).
- **Compile with the fast JIT compiler alone.** `-XX:TieredStopAtLevel=1` took the Spring Boot run from 665 to
  531 s with identical findings, and its plain build from 246 to 289 s down to 179 to 189 s. Kafka's plain build
  did not change (#7056).
- **Skip the compile.** With class files that exist already in place of the compile, three projects gave the same
  findings. Dropping the checks that read class files as well saves almost nothing more and loses findings (#7057).
- **Do not compile twice for the javac lint.** The engine answers it. A separate javac compiles only the source
  sets it cannot answer and the files it hands back (#4270, #4526).
- **Run checks while it compiles.** Once the compile starts all four cores are busy, so this gains nothing there.
  The idle time is before it, but the checks that need only sources are too little work to fill it (#7041).
- **Analyse fewer dependents of a changed module.** This helps runs on a change, not `--all`, and is not safe as
  planned (#4449).
- **What our plugins add.** About 45% of the Gradle daemon's CPU, and about 20 s of configuration at the start of
  a Spring Boot run (#4849, both measured on an earlier commit).
- **Rust.** The clippy commands of a Meilisearch run, one after another, take 343 s against 158 to 193 s for one
  command over the workspace (measured). The difference was shared dependencies built once per feature set. The
  crates of a run are now linted in one command with their features united (#7034). Running several commands at
  once did not help: they wait for the one build folder.
- **TypeScript.** The type server builds one program per package and takes about 505 CPU-s on Backstage; one
  type check of the whole workspace takes 12 (#3631). Loading fewer files of other packages is #6609.

### Tried and not worth it

Each was measured once or twice on 4 cores. Do not repeat these without a new reason.

| Idea                                                              | Result                                                                                                                          |
| ----------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| Parallel GC on every JVM of the plain Spring Boot build           | 231 s alone (one run); 190 s with the fast JIT compiler, which alone gives 179 to 189 s. The daemon alone is still open (#4849) |
| Clippy without debug info                                         | 163 s against 158 s                                                                                                             |
| Clippy with `CARGO_INCREMENTAL=0`                                 | 152 s against 158 s                                                                                                             |
| One `git grep -F` over everything the sibling import search needs | that one search took 20 s (#7025)                                                                                               |

Two projects at once: on a repository of two Java projects (531 and 92 files, 4 CPUs) running the small one beside
the large one took 49.6 s against 62.2 s (mean of three alternating pairs, the same 13,461 findings, 120 against
116 CPU s), and that is the default since #7032. On Kafka it is not settled: 570 s with `--jobs 2` against 546 s, one
run each, and `api-checker` failed both times. An AOT cache for the compile JVMs was not measured, because the
JVMs rejected the cache that the trial wrote.

## Runs without `--quick`

Measured apart from the runs above, on commit `7e75c95b1`: one `nitpicker --all --no-cache` run each on small
projects, on a 4-core machine. The added steps run the tests, coverage and mutation testing, and mutation testing is
nearly all of the time.

| Project          | Language   | Whole run s | Of it mutation testing |
| ---------------- | ---------- | ----------: | ---------------------- |
| Commons CLI      | Java       |         283 | 236 (PIT)              |
| Spring PetClinic | Java       |         214 | 177 (PIT)              |
| `unjs/ufo`       | TypeScript |         168 | 161 (Stryker)          |
| `unjs/pathe`     | TypeScript |         437 | 429 (Stryker)          |
| `dtolnay/semver` | Rust       |         285 | 264 (cargo-mutants)    |
| `itsdangerous`   | Python     |          45 | 36 (mutmut)            |

The Java speed-up (#7071) is built: PIT runs a thread per tool slot and its minions use the fast compiler only,
so the Java rows above are from before it. Speed-ups that keep the findings are filed for Rust (#7072) and
TypeScript (#7073). #7074 is about Python projects that leave slow tests out by marker.

Projected saving on Spring Boot and Backstage: none, for these speed-ups and the ideas below alike, because
both reference runs use `--quick`, which leaves these steps out.

### Tried and not worth it

| Idea                                               | Result                                                      |
| -------------------------------------------------- | ----------------------------------------------------------- |
| cargo-mutants with `--test-tool nextest`           | 205 s against 162 s on semver, and three outcomes changed   |
| cargo-mutants without debug info                   | 157 s against 162 s with two jobs, 256 against 261 with one |
| Four cargo-mutants jobs instead of two             | 151 s against 162 s, for twice the build folders            |
| Six PIT threads on four cores                      | 116 s against 106 s with four (Commons CLI)                 |
| mutmut without the pytest plugins it does not need | 34 s against 34 and 35 s on itsdangerous                    |
| mutmut with 6 or 8 workers instead of one per core | 34 s, no change                                             |

On `itsdangerous`, more than half of mutmut's time is `freezegun`, which the tests use: it looks through every loaded
module each time a test freezes the clock. That is the project's own choice, so nitpicker leaves it.

## Running again

Measured on commit `30aa950e7`, one run each, 4 cores. `--all` is `--all --quick`; a comparison is
`--quick --base HEAD`, after one line was added to one file unless the table says otherwise. Wall seconds.

| Project (file edited in)          | `--all`, first run | `--all`, unchanged | First edit | Compared again, no change | Second edit |
| --------------------------------- | -----------------: | -----------------: | ---------: | ------------------------: | ----------: |
| Spring Boot (spring-boot-jackson) |       not repeated |       not measured |        468 |                        15 |         484 |
| Backstage (scaffolder-node)       |              1,018 |              1,016 |      1,698 |                        81 |         777 |
| Meilisearch                       |                388 |                161 |        235 |                        88 |         104 |
| ripgrep                           |                 22 |                 15 |         18 |                       4.7 |         8.5 |

- The Rust first runs had the findings cache off and an empty build folder. Backstage's is the first run with the
  cache on; a run with `--no-cache` just before it took 913 s. All other runs had the cache on.
- The first edit is the first comparison of its base, except for Spring Boot, where the base was already cached.
- Every run went through the `git` wrapper except the unchanged Backstage comparison (127 s through the wrapper).
- A first comparison of Spring Boot with nothing changed took 906 s (#7079).
- `--all` reuses no findings for the head. That is on purpose for a full run, which runs tests; #7078 asks for reuse
  in `--all --quick`.
- A Rust rerun rebuilds the workspace crates, because each run checks out into a new folder, with new file times
  and a new `--cfg` value. A trial that kept all three fixed took the unchanged `--all` rerun of Meilisearch from
  about 160 to 80 s with the same findings (#7067). Projected saving on Spring Boot and Backstage: not measured;
  Backstage has no compile step, so likely none (guess).
- Failed analyzers are not cached, so they ran again in every comparison: `cargo deny` was not installed, and in
  Meilisearch the `meilisearch` crate fails to build on the cloud machines.
- The edit in `scaffolder-node` selected all 239 projects, through development dependencies (#7076). With every
  result cached the comparison still takes over a minute (#7077).

For Python, cold `--all --quick --no-cache` runs on Poetry took 21 to 25 s; the profile is flat and showed no new
cause worth an issue.

## Where the other work is filed

Speed issues carry the `kind: speed` label and a score. Others that may change the wall time of the runs above
are #7025 (search for sibling imports), #7031 (the Java source rules still in Node), #7052, #7053
and #7054 (Node in TypeScript runs), #7069 and #7070 (two more Node steps), #7067 and #7076 to #7079
(runs that repeat or follow a change) and #4434 (one engine pass for a
whole Java build).
