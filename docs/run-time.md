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

| Project     | Wall s | CPU-s | CPU-s / 4 | Seconds with at most 1.5 cores busy | Floor s                            |
| ----------- | -----: | ----: | --------: | ----------------------------------: | ---------------------------------- |
| Spring Boot |    591 | 1,962 |       490 |                            70 to 80 | about 210 (measured, plain build)  |
| Kafka       |    595 | 1,945 |       486 |                           90 to 100 | about 180 (measured, plain build)  |
| Backstage   |    893 | 2,787 |       697 |                            35 to 55 | about 150 (guess)                  |
| Cal.com     |    573 | 1,658 |       415 |                            65 to 80 | about 70 (guess)                   |
| Meilisearch |    466 | 1,294 |       324 |                          140 to 155 | about 190 (measured, plain clippy) |
| ripgrep     |     31 |    86 |        22 |                             5 to 15 | about 10 (guess)                   |

- **CPU-s / 4** is the wall time of the same work if no core were ever idle.
- **Floor** is what is left if everything except the compiler-based work cost nothing: for Java and Rust the
  project's own compile (and clippy), for TypeScript the CPU of the type server and the typed lint rules of the
  TypeScript compiler, divided by 4.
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
  (guess: they wait for one build folder, #7034).
- **ripgrep.** Too short to matter.

## CPU by kind of work

CPU-s, measured. The split of the Spring Boot build into the project's own part and what nitpicker's checks add
and of the Kafka build uses the plain builds above, measured in separate runs (Spring Boot's on an earlier day), so it is estimated.

| Project     |    Project's build | Added to the build by our checks | Engine | Our Node | Outside checkers | git | Other |
| ----------- | -----------------: | -------------------------------: | -----: | -------: | ---------------: | --: | ----: |
| Spring Boot |                767 |                        about 470 |    343 |      249 |              109 |   6 |    18 |
| Kafka       |          about 520 |                        about 230 |    460 |      284 |              429 |   9 |    14 |
| Backstage   |                    |                                  |    240 |    1,360 |              783 | 274 |   131 |
| Cal.com     |                    |                                  |    180 |      851 |              382 | 167 |    78 |
| Meilisearch | 958 (with repeats) |                                  |     23 |       59 |              175 |   8 |    73 |
| ripgrep     |                 35 |                                  |      6 |       22 |               15 |   2 |     5 |

Outside checkers are the Java tool host, Checkstyle and SpotBugs, the TypeScript type server, typed lint and
JavaScript linters, and clippy. The largest parts of "Our Node":

| Project     | Compiling JavaScript (V8) | Garbage collection | Start-up and orchestration | Other large parts                                                    |
| ----------- | ------------------------: | -----------------: | -------------------------: | -------------------------------------------------------------------- |
| Backstage   |                       535 |                210 |                        218 | TypeScript library parsing 114, listing files 85, design analysis 80 |
| Cal.com     |                       332 |                123 |                        130 | TypeScript library parsing 93, design analysis 54, listing files 50  |
| Spring Boot |                        45 |                 21 |                         52 | reading build reports and findings 80, source rules 34               |
| Kafka       |                        25 |                 41 |                         25 | source rules 105, reading build reports and findings 80              |

## The compile stage

For Java and Rust the compile is the floor, unless a build that already exists is reused.

- **Reuse a build that exists.** `nitpicker --all` builds HEAD in a fresh worktree, so the first run compiles
  everything again. Later runs restore unchanged compile tasks from Gradle's build cache. This is the largest
  item of the compile stage: up to about 190 s of Spring Boot's 591 s and 130 s of
  Kafka's 595 s on a first run over a built tree (estimated, #7040).
- **Do not compile twice.** The engine answers javac lint. Where it cannot, Gradle reads it from the project's
  own compile (`-Werror` builds and some files still get a javac run of their own), and Maven runs a separate
  compile (#4270, #4526).
- **Run checks while it compiles.** Once the compile starts all four cores are busy, so this gains nothing there.
  The idle time is before it, but the checks that need only sources are too little work to fill it (#7041).
- **Analyse fewer dependents of a changed module.** This helps runs on a change, not `--all`, and is not safe as
  planned (#4449).
- **What our plugins add.** About 45% of the Gradle daemon's CPU, and about 20 s of configuration at the start of
  a Spring Boot run (#4849, both measured on an earlier commit).
- **Rust.** Crates are built several times in one run. The plain clippy run takes 193 s against 466 s with
  nitpicker, and up to about 115 s of that is repeated builds (estimated, #7034). nitpicker keeps its own build
  folder between runs, so this cost is highest on the first run.

## Where the other work is filed

Speed issues carry the `kind: speed` label and a score. Others that may change the wall time of the runs above
are #7025 (search for sibling imports), #7031 (moving Node work into the engine) and #4434 (one engine pass for a
whole Java build).
