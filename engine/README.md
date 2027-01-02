# nitpicker-engine

The Rust program behind much of nitpicker's static analysis. It runs rules for TypeScript, JavaScript, Java
and Rust, the custom rules of a project, and checks that nitpicker used to need other tools for (see "What runs
on the engine, per tool"). It has two goals: the same findings as the tool it replaces in a fraction of the
time, and one shared picture of the project, so that a rule can see more than one file.

For Java it needs no JVM: tree-sitter parses the sources, a type index reads class files, and an XPath 3.1
evaluator runs the PMD XPath rules of the Java rulesets unchanged. A Java run of nitpicker sends the XPath
rules of a module and the ported ones to the engine and leaves PMD the other rules it implements in Java (see
"In a Java run").

## Layout

- `src/engine/`: language-neutral part (file walk, parallel run, findings, token duplicates). `engine::Options`
  holds what every language reads (encoding, test-only, the request); a language's own settings sit in
  `Options::language`, parsed and read back by that language (Java's in `src/java/settings.rs`). `tree/` is the
  syntax tree of the Java and Rust checks, `memory/` the memory functions of the Linux binaries (see "Speed rules
  for engine code").
- `src/project/`: what a runner needs in every language: nitpicker's globs, exceptions, identities and the report rows.
  `src/typescript/runner/` adds the policy, layout and files of a TypeScript project.
- `src/conditions/`: the conditions that the code before them decides or that have a shorter form, the whole-number
  operations that go wrong, the results that are misread and the branches that do the same (`condition-rules`)
- `src/branches/`: how two branches are compared (`duplicate-branch`)
- `src/near/`: the near-duplicate search, and the units every language hands it (`src/near/units/`, see
  "Near-duplicate units").
- `src/java/`: Java checks on the syntax tree (a set of Checkstyle checks, facts, metrics).
- `src/java/cpd/`: PMD CPD's Java tokens and match search, for the duplicates step (see "In a Java run").
- `src/java/types/`: type index over class files (jars, folders, the JDK's `jmods` or `lib/modules`) and the
  sources, and expression and call resolution.
- `src/java/bytecode/`: class files with method bodies as ASM's tree API shows them, and ASM's frame analysis (see
  "Class files with method bodies").
- `src/rust/`: Rust on tree-sitter-rust (see "Rust").
- `src/java/pmd/`: the tree as PMD shapes it (`tree/`), the XPath evaluator (`xpath/`, its short ways in
  `xpath/quick/`), the PMD functions
  `pmd-java:typeIs`, `typeIsExactly`, `matchesSig`, `modifiers` and friends (`xpath/library/`), suppressions
  (`suppress.rs`) and the rule runner (`rules.rs`, `rules/running.rs`).
- `tests/`: Java fixtures, rule lists and the findings PMD gave for them.
- `parity/`: scripts that ask PMD for its findings and compare.
- `../scripts/errorprone-skip/skip-compare.mts` (`npm run errorprone:skip-compare -- --java <JDK 21+ java> --work <empty dir> [--json <results.jsonl>] [--tools <class path>] <project> <arguments file or folder of .args files>...`) runs each source set of a built project with whole Error Prone and with the plan from the same arguments files and prints outcome, findings same / missed / extra, and time and memory of both, then the project's summary; `--json` (default `<work>/results.jsonl`) gets one JSON line per source set. The arguments files are the ones a build's Error Prone step writes (`<report dir>/errorprone/*.args`), kept next to the build output whose class folders they name. A Gradle build leaves Error Prone's own jars out of them and passes them when it runs, so give that class path (Error Prone and NullAway jars, `:`-separated) with `--tools`; Maven's files carry them. `NITPICKER_ENGINE` names the engine binary; CPU time and memory come from `/usr/bin/time`.

### Error Prone checks and node kinds

Each entry of `CHECKS` (`src/java/errorprone/mod.rs`) names the node kinds its check reads, and a node is handed only
to the checks of its kind. A check that starts with a guard on the kind of its node lists the kinds the guard lets
through; `ANY` is for the rest. A test (`errorprone/dispatch/tests.rs`) reads the source of each check and fails when
the guard lets through a kind the entry does not list.

## Run

```
npm --prefix .. run build:engine
JAVA_HOME=<jdk 21> target/release/nitpicker-engine <source dir> --xpath-rules tests/rules/all.json \
  --rules _XPath --classpath <file with one jar or class folder per line, absolute paths> --out report.json
```

`tests/rules/all.json` holds the 353 XPath rules a Java run sends to PMD (name, message, query, properties):
the 252 XPath rules of the Java rulesets and the 101 built-in PMD XPath rules those rulesets switch on, with
their property overrides. `parity/rules-from-rulesets.py <rulesets dir> <pmd-java jar> <out.json>` writes it
and prints the built-in rules PMD implements in Java, which the engine does not run. The built-in rules keep the
suppressions and categories recorded for parity; the suppressions nitpicker adds to them in its rulesets
(`AvoidCatchingThrowable`, `AvoidCatchingGenericException`) are tested from the ruleset files in
`tests/pmd_false_positives.rs`.

PMD selects nothing for an element name it has no node type for, without an error. A unit test parses every
query of the Java rulesets and fails on a name missing from `tests/rules/pmd-node-names.txt`, the concrete
node types of PMD 7.16.0's Java tree.

PMD also selects nothing for an attribute a node does not have. `src/java/pmd/xpath/attributes/pmd-attributes.txt`
lists the XPath attributes of each node type of PMD 7.16.0, read from PMD's own `AttributeAxisIterator`. A query
that asks a named node for an attribute PMD does not give it, or any node for an attribute no node has, cannot be
read: a custom rule is refused, one of nitpicker's rules stops the run, and a project's XPath rule is handed back
to PMD. The attribute axis never gives what the engine alone records on its tree. Such a record has a name that
starts with a lowercase letter, as `prefix` on a unary expression does; PMD's `containsComment` is the one
exception. `nitpicker-engine tree` and custom rule plugins still show them.

The engine records only some of those attributes. `attributes/unrecorded.txt` lists the ones it does not, and a
custom rule that asks a named node for one of them is refused, since it has no PMD to fall back on. A project's
rule that asks for one is handed back to PMD at run time, and none of nitpicker's rules may ask for one.
A custom rule that reaches such an attribute through a wildcard, a union or a variable does not run on that
file, and the report says why. Where PMD gives an attribute to every node of a kind, `attributes/defaults.rs`
fills the nodes the builder left without it.

Other switches: `--xpath-only <rule,rule>` (or the rule names in `--rules`) runs some rules, `--debug xpath-stats=<file>` writes time
and findings per rule, `--debug slow-xpath=<ms>` prints the files slower than that, `--debug resolver` prints each
type question the resolver gave up on.

### Run settings and debug switches

What changes the findings of a run is a flag that every command takes (`src/engine/settings.rs`, listed by
`nitpicker-engine --help`): `--xpath-rules`, `--suppress-marker`, `--jdk`, `--slow-files`, `--nullaway-packages`, `--checkreturnvalue-packages`,
`--errorprone-may-report`, `--errorprone-quiet-generated`, `--errorprone-context-roots`,
`--errorprone-audit-classes`, `--spotbugs-context-roots`, `--spotbugs-audit-classes`, `--spotbugs-low-priority`, `--spotbugs-exact`,
`--main-roots`, `--main-classpath`, `--deeply-nested-max-depth`, `--errorprone-only`, `--spotbugs-only` and `--xpath-only`. Path lists are split like a class path (`:`, `;` on Windows); a flag given twice
adds to the list. Debug and tracing switches go under one flag, `--debug <name>[=<value>],...` (`trace`,
`xpath-stats`, `slow-xpath`, `resolver`, `steps`, `tree-out`, `cpd-tokens`, `errorprone-profile`, `nullness`,
`custom-stats`, `test-panic` and more; a part that names no switch belongs to the value before it).

The settings that differ between the source sets of one build are values of the request, not of the process
(`src/engine/request/`, `PER_REQUEST`): `--errorprone-only`, `--errorprone-may-report`, `--errorprone-context-roots`,
`--errorprone-audit-classes`, `--spotbugs-only`, `--spotbugs-context-roots`, `--spotbugs-audit-classes`,
`--xpath-only`, `--main-roots`, `--main-classpath`, `--checkreturnvalue-packages`, `--nullaway-packages`,
`--errorprone-quiet-generated`, `--xpath-rules`, `--suppress-marker` and `--synthetic-parameter-names` (a rule file is read for every
request, and parsed only when its text is new), with the group members `--rules` names and the
custom Java rules (`--custom-rules-root` is an argument of the call, not a setting). The command line fills them from the same flags; they travel in `Options::request` and the
project keeps them, so one process can answer several Java requests, each with its own values. `settings` refuses
to answer for them, and a test fails on any source that reads one from it. Caches kept across files on a thread are
keyed by the request (`JavaProject::run`, the id of the custom rules), while compiled XPath rules are cached per
distinct rule definition and pooled per worker thread (`src/java/pmd/rules/prepared/copies.rs`). The rest stays
build-wide.
`--debug errorprone-profile` and `--audit-calls` keep process-wide counters: they are single-request debug modes.

`--run <file.json>` gives flags as one JSON object, keys without their `--`: `true` turns a switch on, `false` and
`null` leave the flag out, a text or number is its value and a list repeats the flag per item
(`{"xpath-rules": "rules.json", "lombok": true, "custom-rules": ["a.yaml", "b.yaml"]}`); it may stand anywhere among
the flags (`src/engine/run_file.rs`).

`JAVA_HOME` is the default of `--jdk`. With `NITPICKER_ENGINE_TRACE` set, nitpicker passes
`--debug trace` to its lint and typed check runs. Variables read only by `cargo test` (`NP_UPDATE_VOUCHED`, `NP_DOC_TREES`, ...)
are not run settings.

## Command line

`nitpicker-engine --help` lists the commands, `nitpicker-engine <command> --help` the flags of one, and
`nitpicker-engine --version` prints the version. `nitpicker-engine --build-id` prints the hash of what the engine was
built from (`build.rs`), which is part of the key of nitpicker's findings cache. The table and the texts are in `src/cli/help.rs`; every subcommand
reads its arguments with `src/cli/args.rs`, so an unknown flag, a missing value or a file that cannot be read is one
line `nitpicker-engine: <problem>` on stderr and exit status 2, never a panic. A first word that is not a command is
a folder of the default `java` command when it names something on disk (or has a `/`, `\` or `.`), else an unknown
command.

Exit statuses, for every command:

| Status | Meaning                                                                                                                                                                                                                      |
| ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0      | Done. Findings do not change the status.                                                                                                                                                                                     |
| 1      | `test-rules`: an example failed. `tree`: the file does not parse.                                                                                                                                                            |
| 2      | Usage or input error: unknown flag, command or rule, missing value, unreadable or unwritable file, bad rule file.                                                                                                            |
| 3      | The work is handed back to the tool the engine replaces (`cpd`, `java-structure`, `forbidden-apis`, `java-class-edges`; the last also for a missing folder), or the compiler's types are not available (`typescript-typed`). |
| 101    | Never: a crash is a bug. A panic on one file is caught and that file handed back (`src/engine/guard.rs`).                                                                                                                    |

`nitpicker-engine list-rules [--language java|typescript] [--json]` lists every name `--rules` takes: the id, the
language, the group it runs in (`engine`, `_ErrorProne`, `_SpotBugs`, `_XPath`, `typescript-lint`,
`typescript-typed`, `custom`, `development`), what it needs besides the source (`classpath`, `types`) and a
one-line description. The descriptions of built-in rules live in one table per kind of rule
(`src/cli/rules/descriptions/*.tsv`: name, source, text); the text comes from nitpicker's rule reference, or from
`core/reference/engine/own-descriptions.json` for a rule the reference does not list. A new rule needs a line there
(the `list-rules` tests fail without one), and `node core/reference/engine/write-engine-descriptions.mts` refreshes
the texts; a test fails when they drift from the reference. With `--custom-rules <path>` it lists those rules too, with `--xpath-rules
<file>` the rules of that file. `--rules` on a Java run takes these names: an Error Prone check, a SpotBugs pattern or
an XPath rule runs its group narrowed to the names given, a group named whole runs whole, and a name that is no rule
exits 2 (`src/java/selection.rs`). A name that is both an engine rule and a check (`ParameterName`) runs the engine
rule; `--errorprone-only ParameterName` runs the check. The SpotBugs patterns the engine reports are listed in
`src/java/spotbugs/patterns.txt`; a nitpicker test checks that every pattern nitpicker hands the engine is there.

### Findings report

`java` and `typescript-lint` write one report (`src/engine/report.rs`, schema `../spec/engine-report.schema.json`,
checked against both commands' output by `tests/report_schema.rs`): `schemaVersion` (1), `engine` (name, version),
`command`, `findings` and `handBacks`, then the command's own fields (a Java run adds `language`, `files`, `lines`,
`functions`, `duplicates`). A finding has the same keys in every language: `file`, `rule`, `line`, `column`,
`endLine` and `endColumn` when the engine knows the end, `message` and an optional `data` object (Java: SpotBugs'
`symbol`, `priority`, `arguments`; TypeScript: `conditions`, `fix`, `suggestions`,
and `silencedOver`, the lines a disable directive must cover when they are not the finding's own). A rule id that starts with `_`
is a note for the caller, not a finding. A hand-back names a file, the rules not checked there (`*` for all) and why:
`unparsed` (the engine cannot read the file or a rule failed on it), `no-types` (the rules need the compiler's types)
or `not-answered` (the tool the engine replaces runs these rules on this file).

`--format sarif` writes the same findings as SARIF 2.1.0 (notes left out, hand-backs as tool execution
notifications, lines and columns at least 1, absolute paths as `file://` URIs). nitpicker reads the report through
`shared/engine/report/engine-report.mts`.

### Fact outputs

The commands that write facts rather than findings start their JSON with the same header (`schemaVersion`, `engine`,
`command`; `report::header`) and hand files back in one form, `{file, reason, detail}` with the reasons above
(schema `../spec/engine-facts.schema.json`, one definition per command, checked against each command's output by
`tests/fact_schemas.rs`):

- one JSON document (`typescript-structure`, `typescript-typed`, both files of `java-structure`, `effects`,
  `spring-arch`): the header, `handBacks`, then the command's fields. `java-structure`'s structure file holds its
  entries as `functions`; nitpicker reads that file and the bare list StructureMetrics writes alike. `effects` hands
  back the project class files it cannot read.
- JSON lines (`typescript-reuse`, `java-reuse`, `java-review`, `java-suppressions`, `typescript-imports`): the header is the first line; a file the
  engine cannot read is a line `{"handBack": {file, reason, detail}}`.

`cpd` keeps PMD CPD's XML report, which nitpicker reads as CPD's own.

### One module request (`java-module`)

`nitpicker-engine [settings] java-module <request.json>` answers every rule family of one Java source set (or of the
sets of one module) in one process (`src/java/module/`, #4441). The request is
`{"handBack": <file>, "families": [{"name", "command", "arguments"}]}`: `command` is `java`, `cpd`, `java-structure`,
`java-reuse`, `java-design-facts` or `spring-arch`, and `arguments` are what that command takes on its own, `--run`
files included. The flags that differ between source sets (`--errorprone-only`, `--xpath-only`, `--main-roots` and
the rest of `engine::request::PER_REQUEST`) go in the family's arguments and become its own `Request`; on the command
line they are refused. A build-wide setting (`--jdk`, ...) goes on the command line, once for every
family, and a family that repeats one must give the same value. Each family writes the files its own command writes,
in the same format, so nothing that reads them changes.

The `java` families are lenses over one visit: each file of their union is outlined once for every lens that needs a
project and parsed once for every lens's rules, and the first `java-structure` family takes its facts from the same tree
(a file the lenses do not list is parsed for it alone). The outline pass keeps up to 32 MB of parsed files for the rules
(`src/engine/runner/kept.rs`), and for SpotBugs checks that read another file in a run without `--encoding`; any other
file is parsed again. Each lens keeps its own rules, settings, class path
and project, built from the outlines of its own files in its own order, so its findings are those of its own call. Each
class path entry is listed and read once for all the lenses that name it (`types::index::entries`): its look-up by name
and what the class scan learned from its bytes stay with the listing. The families of one request ask the file system
about an entry once (`types::index::entries::Looked`); the next request asks again. Each lens looks a name up in the
order of its own class path, and lenses that name the same entries in the same order share that look-up
(`types::index::layer`). Lenses share a visit only when they read files in the same character set; `java-structure`
reads UTF-8, so it joins the lenses without `--encoding`. Thread caches keep as many requests as a visit has lenses (at
least `request::cache::KEPT`), so lenses that interleave on a thread do not refill each other's. `cpd` (its own lexer),
`java-reuse` (the tree of the raw text), `java-design-facts` (every tree held at once) and `spring-arch` (class files)
run after the visit, each as its own
command would. stderr has one line per visit:
`java-module: <n> files, each outlined once and parsed once for <k> lenses ...`.

A family that stops is listed in the hand-back file (`#/definitions/java-module` of
`../spec/engine-facts.schema.json`) with the exit status its own command would have given and the text it stopped with
(a crash: the panic's message), and the other families' files stand: a usage error (2), a hand-back to the tool the engine replaces (3), a crash
(101). A panic on one file stays inside the family as before (`src/engine/guard.rs`). Commands stop through
`engine::stop::stop`, which exits the process except inside `java-module`'s families. The command exits 0 once it has
written the hand-back file, and 2 when the request itself cannot be read. `--debug module-view=separate` runs every
family as its own command would, one after another in the process, for comparing; `tests/java_module.rs` checks that
both ways write the same bytes as separate calls.

### A build session (`session`)

`nitpicker-engine [settings] session --inbox <folder> [--memory-budget-mb <n>] [--idle-seconds <n>]` serves the
`java-module` and `effects-module` requests of a whole build from one process (`src/engine/session/`, #4443 and
#4557, design in #4434). The build
starts it once, before the first compile ends, with the settings every request shares; callers then run
`java-module --session <folder> <request.json>` instead of `java-module <request.json>`. That caller hands the request
to the session and exits as `java-module` would once the session has written the hand-back file; when there is no
session in the folder, the session runs with another fingerprint, it ends before answering, or it answers that it
could not serve the request, the caller serves the request in its own process and says why on stderr, so a build
never loses a source set to the session (a request the session failed on fails the same way there, with the exit
status of its own `java-module` call). The fingerprint is every setting and debug switch (`--debug build-stats` and `build-index`
aside), the working folder (relative paths in a request) and `JAVA_HOME`.

The inbox is plain files, the same on every platform and from Gradle workers, the Maven runner or Node:

| File                          | Written by | Meaning                                                                                                                                                                                                                                                                                                                                                                                                    |
| ----------------------------- | ---------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `session.json`                | session    | `{"pid", "fingerprint"}`; written when the session is ready, removed when it ends                                                                                                                                                                                                                                                                                                                          |
| `alive`                       | session    | the time in milliseconds since 1970, rewritten every half second. Where `/proc` exists, a `pid` with no process means the session is gone, and a `pid` still there waits up to 120 s for the next beat (a suspended machine or stopped process); elsewhere an `alive` older than 10 s does. A caller in another process namespace than the session's never sees its process and serves its requests itself |
| `<id>.java-module.json`       | caller     | a `java-module` request file; written as `<id>.java-module.json.part` and renamed, so the session never reads half a file                                                                                                                                                                                                                                                                                  |
| `<id>.java-module.json.taken` | session    | the request, renamed when the session claims it; removed after the answer                                                                                                                                                                                                                                                                                                                                  |
| `<id>.effects-module.json`    | caller     | one module of an `effects` request (with `id` and `output`) and `needs`, the ids of the modules it reads from; written like the request above                                                                                                                                                                                                                                                              |
| `<id>.index-module.json`      | caller     | one module for the build index (see "The build index"); written like the requests above                                                                                                                                                                                                                                                                                                                    |
| `<id>.project-checks.json`    | caller     | `{"steps", "out", "crashes"}`: a `project-checks` call (see "Parallel monorepo runs"), written like the requests above                                                                                                                                                                                                                                                                                     |
| `<id>.caller`                 | caller     | empty; `java-module --session` creates it before its request, holds a lock on it while it waits and removes it with the answer. A lock the system released without that means the caller ended (it was killed, or its deadline passed)                                                                                                                                                                     |
| `<id>.answer.json`            | session    | `{"status": "done"}`, or `{"status": "failed", "exit", "reason"}` with the exit status `java-module` would have stopped with; renamed from `.part` once whole; the caller removes it                                                                                                                                                                                                                       |
| `finish`                      | the build  | empty, or the plan of the build index. The session serves every request already in the inbox, runs the build phase, removes its files, answers a request that arrived meanwhile as failed (its caller serves it) and exits 0                                                                                                                                                                               |

The session lists the folder when its time changed, and every 100 ms in any case. It ends when nothing arrives for
`--idle-seconds` (600) or the folder is removed, also with a unit running, so a build that dies leaves no process
behind. A request whose caller ended is dropped while it waits. Once it runs, its unit stops before the next file it
checks or writes (`src/engine/cancel.rs`), its result is not answered, and it holds up neither other units, whatever the
budget, nor the end of the session; one that hangs inside a file ends with the process. While a unit still waits for
another it stays six times as long, since a build can take long between a module's compile and its request. A build that
writes `finish` waits 30 s for the session; one still serving keeps its folder, and whoever needs its answers (the
effects read of a Gradle run) waits for them, and removes the folder when it gives up. Each unit runs on a thread and a
worker pool of its own, so thread caches never cross units, and its files are those of a `java-module` process of its
own (`tests/java_session.rs` checks the bytes, with units in a shuffled order, several in flight, and two class paths
that order a shadowed class differently). Class path entries are listed once for the session (`types::index::entries`)
and kept between units, so later source sets reuse the listings and decoded classes of earlier ones. A jar is kept under
its canonical path, size and time; a class folder under the bytes, the count and the latest time of the files under it,
so a folder that the build recompiles between two units is listed again. The scheduler and the inbox
(`src/engine/session/`) know no language: a kind of unit (`session::Units`, here `src/java/module/unit.rs`) says how to
estimate, serve and keep what its units share.
The Gradle and Maven runners use it (#4444): `openBuildSessions` (`shared/engine/module/session/`) makes one folder per
run and exports it as `NITPICKER_ENGINE_SESSIONS` (to Gradle's Node calls as `-Pnitpicker.engineSessions`). The first
`java-module` request of a settings group (the build-wide settings, the working folder and `JAVA_HOME`, which are the
session's fingerprint) starts `session --inbox <folder>/<group>` and waits up to 5 s for `session.json`; every request
of that group then goes out as `java-module --session`. The calls that read a class
path go there also when nothing is grouped with them (SpotBugs, the javac lint stand-in, the only Error Prone set of a
project, the Spring architecture rules), as a request of one family, so what the session already holds is not read
again (`buildCallLaunch` and `moduleLaunch` in `shared/engine/module/`). The run's end writes `finish` in every group
folder, waits for `session.json` to go, and removes the folder. A step with a deadline of its own (the Spring
architecture rules of a Maven run) goes to the session too: its caller is stopped at the deadline, which stops the unit. A call that is no
`java-module` family (`forbidden-apis`, ...; effects have requests of their own, below) and a session that does not come up run as before;
`NITPICKER_NO_ENGINE_SESSIONS=1` turns sessions off.

**Effects.** An `effects-module` request is one module of an `effects` request and `needs`. It waits, without being
counted against the budget, until every module it needs is answered, then writes the module's `effects.json` (and
dump). For modules that each have their own classes, these are the files the `effects` command writes for the whole
build. The session only compares a consumer with the modules it needs, so a class or `main` folder that another
module also has still counts as the needed module's own. What each module found out about its own classes is kept
for the session, for the modules that come later. A needed module whose request failed is analysed in the consumer's
view, like a dependency no module compiled. So is one that never arrived, once the session is told to finish (or goes
idle); modules that need each other are then answered too, after one of them stops waiting. Decoded classes are kept
between requests and dropped, like class path entries, under memory pressure. When a jar or a class folder on a class
path changed, the session reads every entry again. A jar is checked at each request. A class folder is walked once
(`effects/build/stamps.rs`), and again when a request names it as its `main` or when the folder's own size or time
changed, so a folder that is no module's `main` and is rebuilt in place during the session is not noticed. The answer
file of a request is `<id>.answer.json` as above, so ids are unique
across both kinds of request in an inbox. Gradle sends a module's
request as its `nitpickerEffects` task runs and names the modules of the build whose main classes or jars it compiles
against; Maven sends all of them after its compile. Both take a missing or unreadable report as the sign to run the
modules of that JDK in one `effects` command, as without a session (`languages/java/builds/effects/`, #4559).

**Budget.** `--memory-budget-mb` defaults to half the machine's memory (4 GB where it is unknown). A unit's footprint
is estimated as 48 MB plus 40 times the bytes of its source files (each counted once: the files of its `--files`
lists, and the files of a source folder only when no list names a file under it, so a folder that a list covers in
part counts as that part) plus an eighth of the bytes of the jars on its class path (a class folder counts none),
scaled by what earlier units of the same kind that ran alone added to the resident memory. An `effects-module` unit
counts the class files of its `main` and `dependency` entries as sources and the rest of its class path as jars. A
waiting unit is admitted
while the resident memory, what the running units may still add to it and its footprint fit the budget, and at most
one unit per core runs; one unit always runs, so a budget below two units runs them one at a time. Before admitting
under pressure, the session drops the class path entries used longest ago that no waiting or running unit names (the
JDK stays) and hands freed pages back to the system. Parsed source trees are not kept between units yet: nothing reads
them after their unit until the build phase of #4434 does.

**Counters.** `--debug build-stats=<file>` writes one JSON line per unit (`unit`, `kind`, `status`, `line` with what
`java-module` prints or `effects-module: <id>; <n> ms`, `waitedMs`, `ms`, `files`, `parts`, `inFlight`, `estimateMb`, `rssStartMb`, `rssEndMb`,
`peakMb`, `budgetMb`, `classesRead`, `store`). `parts` times `<family> setup` for each `java` family (reading its
arguments and listing its files), `shared visit` for each visit that the `java` families and the joined
`java-structure` share (their checks and reports), and each other family by its name. Each eviction gets a line
(`evicted`, `freedMb`, `rssMb`), and the session a last one (`session` units, `ms`, `peakMb`, `evicted`, `freedMb`,
`store`). `store` holds `entriesListed`, `hits` (listings reused), `evictions`, `entriesKept`, `heldMb` (an estimate:
listed classes plus four times the bytes of the class files decoded), `classesParsed` and `classBytesParsedMb`. Memory
numbers are the process's (Linux), so with several units in flight a unit's peak and classes read include the others'.
An `effects-module` line has no `files` or `parts`, and `store.effects` counts `classesDecoded`, `decodedAgain` and
`summariesKept`.

#### Parallel monorepo runs

A parallel monorepo run that does not fix files starts one session of its own (`shared/engine/checks-session/`,
exported to the project workers as `NITPICKER_ENGINE_CHECKS`; #7407). The workers' `project-checks` calls go to it as
`<id>.project-checks.json` requests. The session refuses a request whose steps
name a command it does not serve, or a path that is not absolute (`src/pass/session.rs`). A call the session does not answer within the engine's time limit fails as a process of its own would, and the run
kills a session still busy when it ends. A worker starts a `project-checks` process of its own
whenever the request is refused or fails, a step stops, the session does not answer, or the session was started from
another engine binary. A `--fix` run starts no session. What the session's
shared pass and its TypeScript and source text readers open is read once and its bytes shared between requests
(`src/engine/files/`), until the file's size, modification time or (on Unix) inode or change time changes, up to
256 MB; under memory pressure the budget drops them too. `store` in the counters carries `filesRead`, `filesReused`
and `fileMbHeld`. `NITPICKER_NO_ENGINE_SESSIONS` turns it off.

#### The build index

The index (`src/java/index/`, #4445) holds, for every module of a build, its types, members and references, read from
the class files and, for names only the source shows, from the source files. Gradle and Maven runs build it once the
build tool is done, in one `session` run of its own that ends after the build phase (`docs/internals/presets/java.md`). The report's
`boundedThreadLocals` lists the lines of final instance `ThreadLocal` fields of classes that are only created while
static initializers run; Gradle and Maven runs drop `ThreadLocalUsage` there.
`fixedPaths` (`fixed_paths/`, #4273) lists the lines that build a path from parameters no caller passes input to; Gradle
and Maven runs drop `PathFromParameter` there. Every call in the build outside tests must pass a literal, a constant, a
system property or environment variable of a literal name, a `+` or `?:` of these, or a parameter that is itself so. A constant
is a `static final` string literal of the calling class or a compile-time constant written `Name.FIELD`; a static import is
not followed. A method keeps its finding when its module is published or not whole, when a string or resource names it,
when a method reference takes it, when it or a method it overrides carries an annotation `unused_methods/framework.rs`
does not list as harmless, when its class or a class below it carries such a one or extends a type outside the build,
when its name starts with `set` or it takes `...`, when it assigns the parameter, when a caller is not Java, and when
only tests call it. So does a line that also builds a path in a lambda, a constructor or a field.
`sharedTestBases` lists the classes named like a test that a class of another module extends (`test_bases.rs`); the same
runs drop `TestClassWithoutTestCases` there.
`openBodies` lists the class methods with a body that a class of the build other than a test overrides, and the types declared
twice or extended by such a type; the loop rule asks it about a client of another module (`effects/rules/loop_io/plain.rs`).

The report's `findings` are the rows of rules that ask the whole build, each with the full rule id, the source file and
line, the symbol, and the values its message names. They are empty when any module is unknown. `structure/unread-setting`
(`unread_settings/`, #5052) is the first: `shapes/` follows `@ConfigurationProperties` types to their fields and keys,
`escapes/` finds the types whose objects are handed on whole, with the frames of the effects analysis over every class
that handles one, and `names.rs` the keys that code or resources spell out. `coupling/unused-method` (`unused_methods/`,
#5004) lists the methods without a use: `framework.rs` holds what may call a method without naming it, `place.rs`
finds its line, and `circles.rs` the methods that only call each other. A call written in the source counts unless the
class files show that it means another method. Rows of one circle share a `circle`, the name of one of its methods; the
report's `sources` lists the source files behind the class files, whose calls Node need not look up by name. Node then drops the ones that other project files name. `coupling/unread-parameter`
(`unread_parameters/`, #6213) reads the class files of every implementation of a method again (`bodies.rs`) and lists the
parameters none of them loads. To add a rule, append its rows in
`report.rs` and its message in `languages/java/builds/build-index/rows/`.

One request per module, `<id>.index-module.json`:

```json
{
  "id": ":app",
  "needs": [":lib"],
  "published": false,
  "sets": [
    {
      "role": "main",
      "classes": ["app/build/classes"],
      "sources": ["app/src/main/java"],
      "generated": []
    }
  ],
  "resources": ["app/src/main/resources"]
}
```

`role` is `main` or `test`. A type whose source is under a `generated` root has the role `Generated`. `published` says
whether code outside the build uses the module; without it that question is unknown for what such code could reach.
Every folder listed must exist: a caller leaves out the folders its build does not have. References to `java.*` and
`jdk.*` are left out. Words of resource files of up to 1 MiB and of string constants are kept, as names reflection can
use.

The `finish` file, written as `finish.part` and renamed, holds the plan and where the report goes:

```json
{ "modules": [{ "id": ":lib" }, { "id": ":app", "needs": [":lib"] }], "report": "build-index.json" }
```

An empty `finish` file runs no build phase. The report counts types, members, references and their bytes per module.
`--debug build-index=<file>` writes every answer, one symbol a line. A plan that cannot be read or a report that cannot
be written ends the session with a non-zero exit status and leaves no earlier report behind.

An answer about who uses a symbol is unknown, never "nobody", in these cases:

- A module that could change it is missing from the index or not whole: a folder that is not there, an unreadable class,
  a source file without a class (unless it holds no code but `package` and `import` lines, as an empty or commented-out
  file does), or a module sent twice. A missing module hides its own symbols and those of every
  module it needs. A module the plan does not list is hidden.
- The symbol is a compile-time constant, because javac copies the value into its readers.
- Nothing uses a type, and a source file that shows no use of it in its class files names it (a constant read, a local
  variable, a source-only annotation).
- Nothing uses a method the platform calls (`equals`, `main`, the serialization methods) or a public or protected method
  of a type that extends or implements a type from outside the build.

A call to a method counts as a use of every method that overrides it. A call that javac removes, inside a branch that a
constant switches off, is not seen.

## Custom rules

A project can write its own rules as YAML or JSON files, one rule per file, without Rust (design in issue #3107;
schema `../spec/custom-rule.schema.json`). `src/custom/` reads them: `nitpicker-engine check-rules <file or folder>...`
checks every `.yaml`, `.yml` and `.json` file it finds and prints each problem as `file:line:column: message`, exit 2
when there is one. It refuses unknown keys, node kinds that are not ESTree (TypeScript, JavaScript) or PMD 7 (Java)
names (`src/custom/language/estree-fields.txt`, `tests/rules/pmd-node-names.txt`), fields a kind does not have,
patterns that do not parse, regular expressions and XPath queries that do not compile, `ref`s with no `define`, cycles
in `define`, metavariables in `message`, `where` or `report` that no pattern captures, and two rules with one id.
With `--json` first and no problem, it prints one JSON line listing each rule's file, id, language, severity and
labels; nitpicker's `custom-rules` analyzer reads that, then runs `typescript-lint --custom-rules` on the project.

```yaml
id: no-axios-without-timeout
language: typescript
message: 'axios.create($$$ARGS) without a timeout can hang forever'
match:
  pattern: axios.create($$$ARGS)
  not:
    has:
      kind: Property
      has: { field: key, regex: ^timeout$ }
```

A map with several matcher keys matches a node that all of them match. `field` goes inside `has`, where only the
node's direct child in that field is looked at (`has: { field: superClass }` alone means the field is set), or inside
`inside`, the field of the ancestor the node is in. `stopBy` is `end` (any distance, the default), `neighbor`, or a
matcher. A pattern is tried as a statement or declaration (an expression statement stands for its expression), then
an expression, a class member and a type, and must be one whole node; `pattern.kind` is the kind of that node.
Metavariables in `message`, `where` and `report` must be bound by a pattern of `match` or a `define` it refers to,
not one under `not`. Plain YAML numbers, `true`, `false` and `null` are not texts: quote them. `tests/fixtures/custom-rules/` holds valid and broken rule files and the problems expected for them.

`typescript-lint --custom-rules <file or folder>` (repeatable) runs the `typescript` rules on `.ts`, `.tsx`, `.mts`
and `.cts` files and the `javascript` rules on the other JavaScript files, narrowed by `files.include` and
`files.exclude` (globs on the reported path). They run in the same file pass as the built-in rules, on the same
ESTree view: each rule is compiled once, rules are indexed by the node kinds their outer matcher can match, and each
file's nodes are walked once for all of them, each node offered only to the rules for its kind. Findings are rows like
the built-in ones, rule `custom/<id>`. `--rules` takes `custom/<id>` names too; when it names none, every custom rule
runs; an unknown `custom/<id>`, or one named without `--custom-rules`, exits 2. A bad rule file stops the run with exit
2 and the problems on stderr. Globs know `**`, `*`, `?`, `{a,b}` and `[...]`; a leading `./` of the path is dropped. `--debug custom-stats=<file>` writes time and
findings per custom rule.

A pattern matches a node of the same kind whose fields match the pattern's (parentheses and comments are not in the
tree). It ignores the type annotations, type arguments and decorators it does not write. `$X` takes any node and
`$$$X` takes any run of list items (a bare JSX text `$$$X` takes the children); the same name twice must take the
same code (spacing, quotes and parentheses aside). `$X: string` takes a name with that type. Bindings made inside
`not` are dropped; a `where` or `report` uses the bindings of the first way the match succeeded.

### Java

The Java run (`nitpicker-engine <folders or --files> --custom-rules <file or folder>`, repeatable) runs the `java`
rules on PMD 7's tree (`src/java/pmd/tree/`), the tree the XPath rules read, so `kind` takes PMD 7 node names. The
custom rules run in the same file pass as the XPath rules (`--rules _XPath`) and share each file's tree with them;
without `--xpath-rules` the tree is built for the custom rules alone. Each rule visits only the nodes of the kinds
its outer matcher can match (`tree.named`), or the nodes its `xpath` selects; each query runs once per file. `--rules`
works as for `typescript-lint`; `--rules custom/<id>` alone runs no built-in rule. Rows are the usual findings,
placed where PMD places a finding on the node, rule `custom/<id>`. `files` globs are matched against the path
as given, made relative to the working folder when it is inside it, or to the folder `--custom-rules-root <folder>` gives
(a setting of the call, so calls of one process can have different roots).
`--custom-rules` does not go with `--audit-calls`. `--debug custom-stats=<file>` writes time and findings per rule.

A Java pattern is tried as an expression, a statement (with or without its `;`), a class member and a compilation
unit, and must be one whole node; a snippet that starts with a member modifier (`public`, `static`, ...) is not
tried as a statement. If it does not parse, a metavariable alone on a line, or alone in braces (`{ $$$BODY }`), gets a `;`. `$X` takes
any node where a name, a type, or an expression statement stands, and the name of a method, class or variable
(`void $NAME() {}`); the same name twice must take the same code. A pattern matches a node of the same kind with
the same written attributes (names, operators, literal images) and children; PMD's derived attributes (visibility,
types, `Static` of a variable) are not compared. Dotted names match by their text whatever PMD makes of them
(`AmbiguousName`, `VariableAccess`, `FieldAccess`, `TypeExpression`). Modifiers the pattern writes must be there,
others may be too; a pattern without modifiers or annotations takes any; `throws` and type parameters it does not
write are ignored. A type matches by what the pattern writes: `List<String>` also matches `java.util.List<String>`.
A metavariable may stand before the last dot of a name (`$A.size`) but not between dots (`foo.$B.baz`, refused).
`precedes` and `follows` on a call written without `;` look at the statements around the call's statement. A
`where` regex on a name a metavariable took matches the name. Suppression comments and annotations do not hide
custom findings; nitpicker's `exceptions` do. A snippet is tried as written first, then with the `;`s above added.

`xpath: <query>` matches the nodes a PMD-dialect query selects from the file's root, run by the engine's XPath
evaluator. The query must stay inside the vouched set (`src/java/pmd/xpath/vouched.txt`): a function or element
outside it is a problem when the rule is read, since there is no PMD to hand the rule back to. Attributes are read as
the engine has them, as for the built-in rules. A query that fails on a file gives one `!custom/<id>` row for the
file with the reason, and no findings of that rule there. A rule copied from a ruleset as `xpath:` gives the built-in rule's rows (`tests/custom_rules_java.rs`).

### Rust

`nitpicker-engine rust <folders or --files> --custom-rules <file or folder>` (repeatable) runs the `rust` rules on
the tree of `src/rust/tree.rs`: tree-sitter-rust's named nodes, so `kind` and `field` take tree-sitter-rust's kind
and field names (`call_expression`, `function: ...`), without comments and empty statements. The arguments of a macro
called with `(..)` or `[..]` are read as expressions when they parse as a comma-separated list of them (`format!`,
`println!`, `vec!`, `assert_eq!`, also inside one another), so a pattern or a `has` sees the calls inside; other
macro arguments (`m! { .. }`, `matches!(x, Some(1) | None)`, `log!(target: "a", ..)`) stay tokens, and nothing
inside a `macro_rules!` definition is in the tree. A pattern is
tried as statements in a function body, then an expression statement, an `impl` member, an item, a type and a match
arm; `$X` is any node, `$$$X` a run of list items (arguments, statements). A metavariable alone in braces also
stands for the items, fields, variants or match arms there (`impl $T { $$$B }`, `struct $S { $$$F }`,
`match $X { $$$A }`); next to other items it is not read. It compares kinds, the
operators and keywords a node holds and, for a node without children, its text; it ignores the visibility, function
modifiers, generic parameters, `where` clause, return type, `let` type and attributes it does not write. Custom Rust
rules have no `type`, `subtypeOf`, `annotated`, `imports` or `xpath`.

### Tree printer and cookbook

`nitpicker-engine tree [--language typescript|javascript|java|rust] <file>` (`src/custom/printer.rs`) prints the tree
custom rules match against, one node per line indented by depth: the field it sits in (`callee: `, `arguments[0]: `),
its kind, where it starts (line:column, UTF-16 columns from 1, as findings give them), its scalar fields (ESTree) or
the attributes a Java pattern compares (PMD 7) or the operators and keywords of a Rust node, and the text of a node
with no child nodes. The language comes from
the extension when `--language` is left out. `docs/custom-rules.md` is the rule author's guide, and
`docs/custom-rules/cookbook/` holds twelve rules whose examples `tests/custom_rule_cookbook.rs` runs.

### Examples: `test-rules`

`nitpicker-engine test-rules [--compiler <tsc of TypeScript 7>] <file or folder>...` runs each rule's `examples` (`src/custom/examples.rs`): every
`invalid` snippet must give a finding of the rule, at each `/*^*/` marker when it has any (the marker stands just
before the code the finding starts at), and every `valid` snippet none. Each snippet becomes a file of the rule's
language (`.ts`, or `.tsx` when it needs JSX; `.js`; `.java`) run through the same pass as a project's files, with
the rule's `files` globs left out. A Java snippet is read as a whole file when it is only declarations, else as
class members, else as a method body. It prints one line per failing example, `<rule file>: <id>: invalid example
2: gives no finding` (examples count from 1), and exits 1 when there is one; a rule file with a problem prints the
problems as `check-rules` does and exits 2. nitpicker's `custom-rules` analyzer runs it after `check-rules`, so a
rule that stopped matching its own example stops the run like a bad rule file. `tests/custom_rule_examples.rs`. The examples of a TypeScript rule that asks for types run against the compiler
given with `--compiler`, in a project of their own (each example a module); without it they are not run, and a
`warning:` line on stderr names the rule.

### Semantic matchers

`imports: { module, name }` (TypeScript and JavaScript) matches a name, a member (`ns.create`, `ns["create"]`), or
a call, `new` or tagged template of one, that the file's scopes resolve to an import of `module`: a default import
is `name: default`, a namespace import or `import x = require(...)` is `name: *`, and `name` left out takes any.
`require('m')` of the global `require` is `name: default` of `m`. Renamed imports, namespace members, destructuring
of a namespace or default import (`const { create } = axios`) and aliases (up to four in a row: a `const`, or a
`let` or `var` declared once and never assigned again) are followed; a parameter, a local or
a global with the same name does not match, and neither does the name in the import itself or a shorthand
property's key. The module is compared as written, so `./db` and `./db.ts` differ. `src/custom/typescript/imports.rs`.

`type: <class>`, `subtypeOf: <class>` and `annotated: <annotation>` (Java) use the type resolver the XPath rules
use: `type` is PMD's `typeIsExactly`, `subtypeOf` is `typeIs` (the class, or one that extends or implements it),
and `annotated` is `hasAnnotation`, all by fully qualified name (`java.util.Map$Entry` and `java.util.Map.Entry`
both work). A class neither on the classpath nor in the sources resolves by its import.

`type: <name>` and `subtypeOf: <name>` of a TypeScript rule (`src/custom/typescript/types.rs`) take the type's own
name: a class or interface by its symbol's name, or a primitive (`string`, `number`, `bigint`, `boolean`, `symbol`,
`any`, `unknown`, `never`, `void`, `null`, `undefined`, `object`). The node's type comes from the compiler's
`getTypeAtLocation`, with `null` and `undefined` left out unless the name is one of them. A union matches when each
member does, an intersection when one does; `subtypeOf` also walks base classes and interfaces (from the generic
target of an instantiation) and type parameter constraints, and takes literal types under their primitive. A rule
with either runs in the typed pass (`--compiler`, `--project`), each file against one compiler
session, and not in the untyped pass; `Selection::has_typed` counts it, so the typed pass runs for custom rules
alone. Without a compiler, each file such a rule targets gets a `no-types` hand-back. `check-rules --json` gives each rule's
`types`. JavaScript rules refuse both.

Each TypeScript rule is also given the identifier names (three letters or more) every match must contain: the
plain identifiers of its patterns, through `all`, `ref` and relations, and only the names common to every `any`
branch (`src/custom/typescript/words.rs`). One Aho-Corasick scan of the file's text turns off the rules whose words
are not all there, and a file with no rule left skips the ESTree view. A file with a `\u` escape keeps every rule.

With only custom rules selected, a file no custom rule of the typed pass covers is not read by that pass, so it
gives no `no-types` hand-back.

## What runs on the engine, per tool

With `NITPICKER_ENGINE=off` nitpicker does not start the original Java
tools in the engine's place (#4501): PMD runs only the rules the engine never covers, CPD, the Spring architecture
rules and the structure metrics write empty reports, Checkstyle runs only the project's own checks, and SpotBugs keeps
the engine's detectors omitted. On TypeScript, the lint rules the engine would run are handed neither to the
oxlint JavaScript plugin host nor to the residual ESLint run, and the coding-standards rules do not run at all.
Each skipped step leaves one notice for the run (see "Engine notices" in [docs/internals/presets/java.md](../docs/internals/presets/java.md)). The same holds when the engine fails, and then the run reports a tool
error. The PMD, SpotBugs and Spring architecture steps also need a JDK with a `jmods` folder or a readable
`lib/modules`; without one they give the same notice. Error Prone is not covered yet. Each row below assumes the
engine is found.

| Tool                                                                         | On the engine                                                                                                                                                                       | The tool still starts when                                                                                                                                                                                                                                                  | Why                                                                                 |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------- |
| PMD | XPath rules of every ruleset and the Java rules ported to Rust (`PORTED_RULES` in `languages/java/builds/rulesets/engine/ported/pmd-ported-rules.mts`), vouched for a project's own rulesets | a rule is neither, a project rule uses what the engine does not vouch for, a project changes the message of a ported rule or the properties of one outside `TUNED_RULES`, a ruleset fails to load or the engine hands a rule back; with `UnnecessaryPmdSuppression` on, one rule left to PMD sends them all | PMD is skipped when every rule of the module runs on the engine |
| CPD                                                                          | the whole duplicate search (`cpd.xml`)                                                                                                                                              | the engine hands the module back (exit status 3)                                                                                                                                                                                                                            | none left                                                                           |
| Checkstyle                                                                   | the bundled configuration with the guard checks                                                                                                                                     | the project adds its own configuration, or for the files the engine cannot parse (only those files)                                                                                                                                                                         | Checkstyle is skipped when the engine answers every file                            |
| StructureMetrics                                                             | `structure.json` and `classes.json`                                                                                                                                                 | the engine declines the module                                                                                                                                                                                                                                              | none left                                                                           |
| Error Prone and NullAway                                                     | the checks in `languages/java/gradle/errorprone/engine-checks.json`, NullAway on main sources                                                                                       | a source set still has a check that may report in one of its files: a check the engine lacks or hands back, a check plugin other than NullAway; or the whole source set when an option, a processor setup or Lombok version is outside what the engine follows              | no compile starts when no remaining check may report                                |
| SpotBugs and FindSecBugs                                                     | the patterns of `ON_ENGINE` (`languages/java/builds/spotbugs/spotbugs-patterns.mts`); their detectors are omitted                                                                   | with `NITPICKER_SPOTBUGS_JVM` set, for the detectors not yet ported (#4499); always, without the omissions, for a module outside the engine's plan (Kotlin, processors, project SpotBugs settings, a Java file `compileJava` does not compile) or one the engine hands back | detectors left to port; dropped detectors (see "SpotBugs patterns") are omitted too |
| oxlint and ESLint (JS-plugin rules)                                          | the rules of `ENGINE_PLUGIN_RULES` and, with simple settings, the testing-library rules; their findings are replayed                                                                | always: the native oxlint rules and the rules not ported run there, and a ported third-party rule runs there for a file the engine hands back; never nitpicker's own rules, which only the engine has                                                                       | rules left to port                                                                  |
| typed lint (tsgolint, or the linter inside tsrs)                             | typed rules on the engine, through TypeScript 7's compiler                                                                                                                          | for the rules and files the engine does not cover, and with no native `tsc`; the typed rules the engine would run do not start there when it is off, missing or fails                                                                                                       | rules left to port                                                                  |
| coding-standards (ESLint)                                                    | the whole policy                                                                                                                                                                    | `tools.eslint.engine = "eslint"`, a policy rule the engine lacks, or a file the engine cannot parse but the parser accepts (only those files); oxlint no longer runs it                                                                                                     | none left                                                                           |
| effects (Java bytecode: scopes, locks, retries, async, jobs, data rules)     | every rule of the tool, read from the class files                                                                                                                                   | never: with the engine off, no binary for the platform or no JDK it can read, each module gets one `effects/effects-unavailable` notice and nothing else runs; an engine that crashes or writes no report is a tool error                                                   | none left                                                                           |
| forbiddenapis                                                                | the whole check of the signature file (`forbidden-apis.txt`), read from the class files                                                                                             | the engine is off, has no binary or no JDK it can read, hands the module back (exit status 3: a glob class pattern, `@includeBundled`, or a signature class or member it cannot find) or fails; the reason is written to `forbidden-apis-engine-log.txt`                    | none left                                                                           |
| jdeps (class dependency graph)                                               | `java-class-edges`: the edges of `jdeps -verbose:class -filter:none`, read from the class files                                                                                     | the engine is off, has no binary, hands a class file or a missing folder back (exit status 3) or fails; the reason goes to stderr                                                                                                                                           | none left                                                                           |
| nitpicker's source rules for Java and Kotlin                                 | `java-review`: the ten rules listed in `ENGINE_REVIEW_RULES` (`languages/java/adapters/review-rules/engine-rows/review-rows.mts`)                                                   | never: no other tool has them; with the engine off they leave a notice                                                                                                                                                                                                      |
| repeated definitions, colliding names, copied neighbours and near duplicates in Java and Kotlin | `java-reuse-rules`: `duplicate-definition`, `exported-name-collision`, `sibling-copy-edit`, `near-duplicate`, the rules of `condition-rules` and what `shared-used-by-one-feature` and `public-alternative-bypass` read | never: no other tool has them; with the engine off they leave a notice |  |
| the annotations that silence PMD, SpotBugs or Error Prone                    | `java-suppressions`: reported as `InlineSuppression`                                                                                                                                | never: with the engine off they leave a notice                                                                                                                                                                                                                              |
| `decided-condition` and `shorter-condition` for Java, Kotlin, Python, Go and Rust, `integer-slip` for Java, Kotlin and Go, `result-slip` and `duplicate-branch` for every language but Rust | `condition-rules` (for Java and Kotlin inside `java-reuse-rules`): conditions that are decided or have a shorter form, numbers that are misread and branches that do the same                                                                                                              | never: no other tool has it; with the engine off it leaves a notice                                                                                                                                                                                                         |
| lazy to-one relations that only mirror a collection (`JpaLazyFetching`)                                                                                                                     | `java-back-references`: PMD findings that only guard a back reference are dropped                                                                                                                                       | the engine is off or has no binary, a source is not UTF-8, a pattern gives up, or the command fails                                                                                                                                                                                                         | the same check stays for those cases                                                |
| which declared dependencies a module's classes use                                                                                                                                          | `java-class-usage`: the names in the class files against the entries of each dependency's archives, for every module in one call                                                                                        | the engine is off, has no binary, cannot read a class folder or report, or fails                                                                                                                                                                                                                            | none left                                                                           |
| top-level types of Java sources | `java-declarations`: each type with its line and whether it holds `main` | the engine is off or has no binary, the command fails, or it cannot read a file | Kotlin files are read by Node, which keeps its Java reader for the fallback |
| documentation comments of Java main sources | `java-doc-comments`: each comment with the declaration it documents and its description | the engine is off or has no binary, the command fails, or it cannot read a file | Kotlin files are read by Node, which keeps its Java reader for the fallback |
| annotation facts of class path jars (test-only classes, unbound Spring keys) | `java-jar-annotations`: meta-annotations and the Spring property keys, read from the class files                                                                                    | the engine is off, has no binary, leaves a jar out (it cannot read the archive or a class) or fails                                                                                                                                                                         | none left                                                                           |
| the formatter, detekt, Kotlin PSI                                            | nothing                                                                                                                                                                             | always                                                                                                                                                                                                                                                                      | not moved                                                                           |

## In a Java run

The PMD step of a module (Gradle or Maven) resolves its rulesets the way PMD does and splits them
(`languages/java/builds/rulesets/engine/`): each rule whose class is `XPathRule` goes to the engine with the
include and exclude patterns of the ruleset it runs in, as does each rule PMD implements in Java that is ported
(`PORTED_RULES`), and the rest go to PMD in generated rulesets. The engine reads the same source folders and class path file as PMD and the JDK PMD runs
on (`--jdk`), and takes PMD's `--suppress-marker` as its own `--suppress-marker`. Its findings are written
as `pmd-engine.sarif` next to `pmd.sarif` and join PMD's findings when the reports are read.

- `ReflectionOnPrivateMemberInTest`, an engine rule with no PMD counterpart, runs in every such call over the
  test sources (files outside `--main-roots`) and prints as `pmd/ReflectionOnPrivateMemberInTest`.
  `UnawaitedAsyncVerificationInTest` runs the same way and reads the main sources for how they call what a
  `@SpringBootTest` class verifies. `LiveScheduledJobInTest` also reads the `application*` files beside
  the sources and the build files of the module.
- `GitWithInheritedEnvironmentInTest` runs in every such call too, over files under `src/test` or another test source
  set, and prints as `pmd/GitWithInheritedEnvironmentInTest`.
- Ten engine rules with no PMD counterpart run in the same engine call when the plan lists the module's main
  source folders (`mainSources`): `--rules _XPath,ReflectionOnPrivateMemberInTest,UnawaitedAsyncVerificationInTest,GitWithInheritedEnvironmentInTest,LiveScheduledJobInTest,ThreadLocalNeverRemoved,BypassedCollaborator,HttpClientWithoutBootBuilder,SelfBuiltClient,HandBuiltBean,SpringSecurityShadowedMatcher,ConfigurationPropertiesNotValidated,NestedConstraintsNotCascaded,ServiceConstraintsNotValidated,ValidationProviderMissing,...` and `--main-roots`.
  Their rows print as `pmd/ThreadLocalNeverRemoved`, `pmd/BypassedCollaborator`,
  `pmd/HttpClientWithoutBootBuilder`,
  `pmd/SelfBuiltClient`, `pmd/HandBuiltBean`, `pmd/SpringSecurityShadowedMatcher` and
  `pmd/ConfigurationPropertiesNotValidated`; `NestedConstraintsNotCascaded` prints as
  `pmd/NestedConstraintsNotCascaded`. `ThreadLocalNeverRemoved` reads
  every main file of the module before it reports a private or package-private `ThreadLocal` field that is set and
  never removed. `BypassedCollaborator` reports a class that uses an ambient clock, random source, executor, HTTP
  client or JSON mapper although it is given one. `HttpClientWithoutBootBuilder` reports a client with its own
  timeouts that a Spring Boot application builds without the auto-configured builder. `SelfBuiltClient` reports a Spring stereotype class that builds its own
  outbound client and keeps it. `HandBuiltBean` reports `new` on a Spring component that relies on the
  container. `SpringSecurityShadowedMatcher` reports an authorization rule that an earlier rule of the same chain
  shadows. `ConfigurationPropertiesNotValidated` reports constraints on configuration properties that are never
  checked. `NestedConstraintsNotCascaded` reads every main file and reports a nested object or list that validation
  never goes into. `ServiceConstraintsNotValidated` prints as `pmd/ServiceConstraintsNotValidated` and reports constraints
  on the parameters of a bean that is not `@Validated`.
  `ValidationProviderMissing` (`pmd/ValidationProviderMissing`) reports a Spring Boot application whose
  class path (`--main-classpath`, the module's compile and runtime class path, which the plan gives as
  `mainClasspath`) has no Bean Validation provider. When a project ruleset sends every rule to PMD, these rules and
  the four above run in an engine call of their own. When the engine does not run, none of them runs: PMD has no
  implementation of them.
- Vouched rules: an entry of the rule list may carry `vouch: true`. The engine then answers it only while it stays
  inside `src/java/pmd/xpath/vouched.txt`, which records every XPath function (name/arity), element name,
  (node, attribute) pair and `{0}` message node type the parity-tested rules use. A rule that uses anything outside
  it (an unreadable query, suppress query or path pattern; a function or element name; at run time an attribute
  pair or `@*`, or a `{0}` message on another node type; a regular expression using XPath-only syntax (`-[` subtraction, `\i` `\c`, `\p{Is…}`) or one the engine cannot read) is handed back (`not-answered`) in each file of its scope
  and gives no findings, so the caller runs it on PMD. A vouched rule with a port (`port`) is handed back only for a
  property the port cannot read. Rules without `vouch` behave as before. Regenerate the set with `NP_UPDATE_VOUCHED=1 cargo test --release --test pmd_vouched` after a
  parity case changes; `--debug xpath-vouched-out=<file>` writes what one run's rules used. Parity compares file, rule,
  line and column only; message text is not compared.
- A file the grammar cannot read in full (an `unparsed` hand-back) goes back to PMD with the XPath
  rules that cover it, and the engine's findings in it are dropped. Grammar gaps in valid Java are masked before
  parsing, keeping every byte in place (`src/java/grammar/`): an annotation before `...` or after the `|` of a
  multi-catch, a qualified record pattern, a decimal floating point literal that starts with `0` (`012d`), a
  Unicode escape in a name (the checks read the name javac reads, `S\u0042ox` is `SBox`), and a NUL character
  in a string, text block, character literal or comment, where the grammar would stop. A NUL in code leaves the
  file broken. So does a literal the grammar accepts but Java rejects (`'ab'`, `"\q"`, a line break after a
  backslash in a string), as it does for PMD and javac.
- The grammar is a copy of tree-sitter-java with two forms of Java 25 added (`vendor/tree-sitter-java/`):
  statements before `this(...)` or `super(...)`, and `import module`. `java.base` is the one module whose packages
  the engine knows, so a file that imports another one is handed back. PMD's rules leave every file with an
  `import module` to PMD.
- The engine's findings in a file PMD could not read are dropped: PMD reports none there.
- A project's own PMD ruleset goes through the split, all or nothing per module: its rules go to the engine
  vouched, and only when PMD loads every ruleset and the engine answers every rule of the module. Otherwise
  PMD runs every rule of the module, and a line on stderr says why.
- The engine reads class declarations (supertypes, setter-like methods) from the whole compile class path, but
  SpotBugs only loads the entries it is given. `--spotbugs-classpath <file>` lists those entries; a class whose
  winning entry is not among them is hidden from the SpotBugs patterns (a source class of the same name replaces
  it). Without the flag every entry is visible. Eight pattern families use that second view: mutability
  (`EI_EXPOSE_REP`, `EI_EXPOSE_REP2`, `EI_EXPOSE_STATIC_REP2`, `MS_EXPOSE_REP`; a hidden type is not mutable and a
  superclass walk stops at a hidden class), equals and method hiding, clone / iterator / map iterator / calendar,
  comparator and serializable, null-return marks and annotation retention, casts and singletons, unread fields and
  `NM_CLASS_NOT_EXCEPTION`, and the taint sink walk. The other families still read the whole compile class path
  (#3032). `tests/spotbugs_visible.rs` compares the three ways to run (no flag, flag listing
  the library, empty flag) with SpotBugs rows kept in `tests/expected/spotbugs-visible.json`.
- When `NITPICKER_ENGINE=off`, when the engine fails, or when the
  JDK has neither a `jmods` folder nor a readable `lib/modules`, PMD runs only the rules the engine never covers and
  the run carries an engine notice for the rest.

The Error Prone step of a module (Gradle or Maven) asks the engine first
(`languages/java/builds/errorprone/`) and starts Error Prone only where a check the engine does not run may report;
`docs/java-preset/error-prone-and-nullaway.md`, "When Error Prone starts", has the plans (none, narrowed, whole), the
reasons a source set stays whole and where they are written. For each source set it runs `--rules _ErrorProne` with
the checks of `ENGINE_CHECKS` (`languages/java/gradle/errorprone/engine-checks.json` and NullAway) in
`--errorprone-only` (in a `--run` file), and asks `_MayReport` for the checks it leaves to Error Prone: a check with
a precondition in `src/java/errorprone/may_report.rs` may report only in a file where it holds, any other check in
every file. A file the engine cannot answer for exactly is handed back for the check. NullAway runs on main
sources only, with `--nullaway-packages` set to the packages of the module's own classes, as the Error Prone run sets
`AnnotatedPackages`. Every source set, test sets too, gets `--checkreturnvalue-packages` set to the same packages of
its own classes (for a test set they hold the main output), as the Error Prone run sets `CheckReturnValue:Packages`;
without the flag the engine checks the packages of the sources it reads. The source sets of a module go to one
`java-module` process as its families (`shared/engine/module/module-launch.mts`), when they share the build-wide
settings (`--jdk`, ...); sets that do not, a request the engine cannot read and an
engine without `java-module` run one call per set, as does every set of a request whose process was killed; no more
processes run at once than the pool allows (`poolWidth`). A set the engine hands back ends as its own call would have,
with the reason it stopped with. The tool ceiling then covers the module's request as a whole, and a request that does
not finish within it ends every set it holds.
The engine's findings are written as `errorprone-engine.json` next to `errorprone.json`, in the
same shape, and join it when the reports are read. The engine skips the checks a run did not select. A library class
counts as checked by NullAway the way NullAway decides it: `@NullMarked` on the class, a class around it or its
`package-info`, `@NullUnmarked` to switch it off again. The module path of a source set reaches the engine apart from
the class path (`--module-path`): a module on it whose declaration carries `@NullMarked` makes NullAway check its
packages, except a `@NullUnmarked` one, as NullAway decides it. A class file's nullness comes from its declaration
annotations and from its type annotations (JSpecify's `@Nullable` is written that way): a mark on the type itself
makes a field, a result or a parameter nullable, one on a variable arity parameter's elements lets each argument be
null, and one on its array lets the array be null. A parameter list printed in a message shows the type annotations
the way javac prints them.

- `RequireExplicitNullMarking` (NullAway's, silent at its default suggestion level) runs on the engine only when `--errorprone-only` or `--rules` names it, which the
  Error Prone step does for a project that raises it to a warning; it reads `@NullMarked` on a source `module-info.java` too.
- `JSpecifyUnrecognizedAnnotationLocation` (NullAway's, also silent at its default suggestion level) runs the same
  way: it reports a JSpecify `@Nullable` or `@NonNull` where JSpecify gives it no meaning, reading the grammar's tree
  the way javac builds it (an annotation before a type lands on the element of an array or the outermost qualifier of
  a name; one in a declaration's modifiers stays with the declaration, read once per variable of `T a, b[];` with
  that variable's brackets). A file goes back to Error Prone where the grammar does not show javac's tree: such an
  annotation in brackets after a name (`String x @Nullable [];`), on a for-each `var`, or on a qualified variable
  arity type with annotations before `...`. Its option `CheckLocalVariableRootType` keeps it on Error Prone.
- Source sets that run annotation processors keep their checks on the engine when the processors only add files
  (below, "Error Prone next to annotation processors that only add files") or run a compared Lombok version (below,
  "Error Prone on code Lombok rewrote"); otherwise they stay whole on Error Prone, with the reason in the plan.
- Test sources run with `--test-only`, Error Prone's `-XepCompilingTestOnlyCode`: the checks that return early
  on test-only code report nothing there, `NarrowCalculation` leaves out products, `UseCorrectAssertInTests`
  looks at every method and an ignored `boolean` result is fixed with `assertThat(...).isTrue()`.
- A source set compiled with `-encoding` other than UTF-8 is read in that character set (`--encoding`). The
  engine knows the sets whose decoding it shares with the JDK (`src/engine/encoding.rs`); another one stops the
  engine, and Error Prone keeps the checks of that source set.
- A check the project switched off is not run. Findings in generated source folders are dropped, as the Error
  Prone run excludes those paths.
- With `-XepDisableWarningsInGeneratedCode`, the step passes `--errorprone-quiet-generated` with the checks at error level
  (`src/java/errorprone/generated.rs`). The engine then drops the other checks' findings inside a declaration that
  carries an annotation named `Generated`, and in a whole file when a top-level type carries one, as Error Prone
  does. An annotation whose `value` is an empty array does not count. A finding a check reports without its matched
  node, at a place inside such a declaration, goes back to Error Prone, and so does a check under a `Generated` on a
  member or variable that is not a known declaration annotation (a type-use one is not on the declaration).
- `RedundantNullCheck` reports the `==` and `!=` null checks Error Prone flags (`src/java/errorprone/null_check_gate.rs`
  works out, per checked expression, whether it is non-null by language semantics, a non-null annotation or a JSpecify
  `@NullMarked` scope). A file goes back to Error Prone for it (a hand-back) when it holds a syntax error or a
  unicode escape that changes how javac reads the file (`null_argument::has_lexical_escape`: one outside a literal or
  comment, or one inside that can end it), or when a null check depends on something the engine does not model: a
  member of another source file that holds such an escape or a syntax error, a record component, a pattern binding, a nullable annotation inside an array type, a `NullMarked` that is not
  JSpecify's, or overloads the resolver cannot tell apart. `Objects.requireNonNull` is flagged only with the check's
  `CheckRequireNonNull` option, which keeps the check on Error Prone for the project.
- `UnsafeWildcard` reports the `? super` wildcards Error Prone flags whose lower bound does not fit inside the type
  variable's bound (`src/java/errorprone/unsafe_wildcard*.rs`): written supertypes, uninitialised non-final fields,
  explicit type arguments, `new` expressions, and `null` (bare, parenthesised or in a `?:`) flowing to a variable,
  field, return, lambda result, cast or same-file parameter of such a type. The project index first names the members
  and classes through which an unsafe wildcard can reach other files (`src/java/types/wildcard_names.rs`). A file goes
  back to Error Prone (a hand-back) when a wildcard type is inferred there (a diamond, a generic call, a
  switch of nulls) from code that mentions one of those names, when a reported type carries a type-use annotation,
  for a parse error, for Lombok code that writes `super`, or when a unicode escape outside a string, character or
  comment decodes to a `? super` wildcard or to one of those names (in a declaration that other files read, the whole
  run goes back).
- `NullArgumentForNonNullParameter` reports the definitely-null arguments Error Prone flags (`src/java/errorprone/null_argument.rs`):
  `null`, a `?:`, switch expression, cast, parenthesised or assigned form of it, `Optional.orNull()`,
  `Strings.emptyToNull`, or a value of type `Void`, passed to a primitive parameter, to `Optional.of` or
  `ArgumentCaptor.forClass`, or to a parameter in `@NullMarked` code of `com.google.common` (the check's default
  `Nullness:Conservative` trusts no other package, so a reference parameter elsewhere is never reported, whatever its
  annotations or type). A file goes back to Error Prone (a hand-back) when a call that passes such an argument
  cannot be resolved or the class it calls is not known, and for a unicode escape that changes how javac reads the file
  or a syntax error. For a parameter that may be non-null, it also goes back for an anonymous class, a union in a
  `catch`, or an argument or catch type the engine cannot type. Inside `com.google.common` it goes back too for a
  parameter with both a nullable and a non-null annotation, for a nullable annotation on an array parameter whose class
  is not known or a nullable mark written inside the array's type, for a type variable with a bound, and for an
  enclosing class it does not know.
- `RefactorSwitch` decides which arrow-case switch statements Error Prone would rewrite as a `return switch` or an
  assignment switch (`src/java/errorprone/refactor_switch.rs`), and hands the file back for each one,
  since Error Prone prints the fixes; a switch it rejects is silent, as on Error Prone. The decision follows Error Prone's
  analyses: every case returns or throws, or assigns one symbol the same way, in a switch that is exhaustive (a
  `default`, a pattern, or an enum covered in full) and has no `continue` leaving it. A target that may or may not be the
  same symbol (`x` and `this.x`), an enum or selector the engine cannot resolve, and the file go back too. The check's
  simplify rewrite is off unless the project sets an option, which keeps the check on Error Prone.
- Error Prone runs every check, as before, when `NITPICKER_ENGINE=off` or when the JDK has neither a `jmods` folder nor a readable `lib/modules`. When Error Prone is
  skipped for a module, the engine's findings for it are not reported either.

Measured times with the engine on and off are in `docs/java-preset/error-prone-and-nullaway.md`, "When Error Prone
starts".

The duplicates step of a module (Gradle `nitpickerCpd`, Maven) runs `cpd --report <cpd.xml> <source dir>...`
in place of PMD CPD (`src/java/cpd/`). It is CPD as nitpicker's `CpdReport.java` runs it, step for step: the
same text (byte order mark dropped, line endings turned into `\n`, `.class` overwritten with `const`, Unicode
escapes translated and mapped back to columns the way PMD maps them), the same tokens from a port of the lexer
part of PMD's Java grammar, the same filter (package and import statements, semicolons, `CPD-OFF`/`CPD-ON`
comments, `@SuppressWarnings("CPD-START")` ... `"CPD-END"`, identifiers and literals anonymized, a
constructor's name kept, with one constructor detector for all files in order, as PMD keeps one, so a file
that leaves a class open changes the next), the same image ids, rolling hash and match collection, and the same report order.
The report is PMD's `cpd.xml` without the code fragments and the time stamp, which nitpicker does not read.
The hash groups are searched in parallel: a token belongs to one group, and every mark and pair of a match
stays inside the group its first window falls in, so the order PMD visits them in does not change the result.

- The engine leaves the module to CPD (exit status 3, the reason in `cpd-engine-log.txt`) when PMD would skip
  a file or report a lexical error in it, when a file is not UTF-8, when a source folder holds a symbolic
  link, and when two source folders reach the same file. `cpd-engine-log.txt` says which of the two wrote the report.
- When `NITPICKER_ENGINE=off`, or when the engine fails or writes
  no report, CPD does not start: the step writes an empty `cpd.xml` and an engine notice.

Every token of every Java file of Apache Kafka (6,321 files), Keycloak (8,730) and mall (524) is the same as
PMD's, and CPD over each whole repository gives the same report (15,089, 8,805 and 5,240 duplications): 2.0 s
instead of 13.4 s on Kafka, 2.8 s instead of 10.3 s on Keycloak, 1.3 s instead of 22.6 s on mall.

## Class dependency graph (`src/java/class_graph/`)

`nitpicker-engine java-class-edges --out <file> <class folder>...` writes the lines `jdeps -verbose:class
-filter:none` prints for the folders (`   <from> -> <to>   classes`), which the coupling, stability-direction and
test-runtime rules read from `jdeps.txt` and `jdeps-test.txt`. Both builds ask it first and run jdeps only when the
engine is off, hands a class file back (exit status 3) or fails; the Gradle task then no longer copies
the class files into a staging folder. The edges are the ones JDK 21's jdeps finds, pinned by running both on
17,000 classes of six JDK modules (226,773 edges, no difference): every `Class` entry of the constant pool,
the descriptor of every field, method and `NameAndType` entry, `Signature` attributes (the bounds of a class's type
parameters are not read, those of a method's are), `Exceptions`, and the types of runtime-visible annotations and
parameter annotations. Not read: class values and nested types inside annotations, runtime-invisible annotations,
`MethodType` constants, type annotations. `module-info.class` is skipped.

The third column is always `classes` (jdeps prints the archive); the parity claim covers `<from> -> <to>`. Known differences: the engine reads class files of any major version, where JDK 21's jdeps rejects newer ones; a later JDK reads class files through the ClassFile API, and its jdeps may print other edges for
descriptor-only and annotation references; the command matches JDK 21, so a run on a later JDK may report a
different edge set than before the engine. `tests/class_edges.rs` compares the output with what JDK 21's jdeps
printed for `tests/fixtures/class-edges/` (`tests/expected/class-edges.txt`); `parity/class-edges/refresh.sh`
recompiles the fixtures and writes the expected edges again. The compiled classes are checked in; the test needs
no JDK.

## Code model (`src/context/`)

`nitpicker-engine context --language <java|rust|typescript> --out <file> --project <folder> --files <list>
[--packages <file>]` writes the engine's code
model of the listed files: each file's package, types and members, with their visibility, parameters, the statements
behind each member and its shape (accessor, factory, pass-through, constant or a body of its own), and one `depth`
row per package that the `shallow-module` design rule reads. The model is language-neutral (`src/context/mod.rs`);
Java fills it from the tree-sitter tree (`src/java/context/units.rs`), Rust from its own (`src/rust/context/`) and
TypeScript and JavaScript from the oxc tree (`src/typescript/context/`); other languages follow (#4771). A file
the grammar rejects is handed back and left out of every row. The format and the thresholds are in
`docs/internals/engine/context.md` (Engine code model); `tests/code_model.rs` and
`tests/code_model_typescript.rs` pin them on `tests/fixtures/code-model*/`.

## Where state is written (`src/context/state/`)

`nitpicker-engine state --language <java|rust|typescript> --out <file> --project <folder> --files <list>` prints, per
class, struct or React component, its fields, every write of them, the writes visible when control leaves a method,
and why a field is `open` (a write may exist that is not listed). `docs/internals/engine/context.md` (State facts) describes the
fields; `tests/state_*.rs` cover them. `parity/state/` checks the listed writes against the `putfield` instructions of
compiled Java classes, a second walk over the TypeScript compiler's tree, and the Rust compiler's MIR. Their inputs
are a compiled class folder (`javap` on the path), a `typescript@5` install on `NODE_PATH`, and the MIR text of the
crate (`cargo rustc --release -p <crate> --lib -- --emit mir`). `--findings` prints the listed writes of fields that are not
open as findings of `state/write`, for the proof tool.
`--whole-project --skipped-checks` (Java) prints instead the findings of `skipped-construction-check`: every
constructor that stores a field holds its value to a condition, and another method that the project or a framework uses
stores its parameter there with no check. It reads the call sites of the listed files as well.

## Shared rule concepts (`src/context/concepts/`)

A rule that means the same in several languages is written once here. A concept asks its questions through the
`Syntax` trait (the calls on a receiver, names, string literals, constants, the text a step came from, what the
enclosing unit mentions) and takes a table of the language's API names. Each language implements `Syntax` once over
its own tree and keeps its rule names and messages:

| Concept                                | Java (PMD rule list)   | TypeScript                   |
| -------------------------------------- | ---------------------- | ---------------------------- |
| `host_port` (`host-port-split`)        | `HostPortColonSplit`   | `no-host-port-colon-split`   |
| `newline_split` (`newline-only-split`) | `NewlineOnlyLineSplit` | `no-newline-only-line-split` |

Java's side is `src/java/context/concepts/`: a PMD rule names its concept in the `sharedConcept` property, and the
engine runs the concept in place of the query. The query stays in the rule for the files that run on PMD, so a change
to one of these rules changes both. A rule of a project's own rulesets, and a shipped rule the project overrides,
always runs its query. TypeScript's side is `src/typescript/rules/text_splits/concepts.rs`. The counterpart table
(`shared/reference/groups/`) marks a group with `sharedConcept` when its Java and TypeScript rules run one concept; the
group's rules in other languages are written separately.

The two languages differ where their rules already did, and each difference is a table entry or a `Syntax` answer:
TypeScript reads split separators and sliced positions through constants, counts a regular expression or template
newline, follows up to seven steps back to a file read, and reads comment text; Java counts a search only with one
argument, follows one step, and reads the initializers of a method's locals.

## Forbidden APIs (`src/java/forbidden_apis/`)

`nitpicker-engine forbidden-apis --signatures <file> --out <report> [--classpath <file|list>]... [--jdk <home>]
<class folder>...` gives the report of the forbiddenapis 3.10 command line tool for nitpicker's
`rules/forbidden-apis.txt`, read from the class files. It reads the signature syntax (`@defaultMessage`,
`@ignoreUnresolvable`, `@ignoreMissingClasses`, `Class`, `Class#field`, `Class#method(types)` and `Class#method(**)`,
and ` @ message` overrides) and checks class, field and method declarations, annotations and type annotations,
record components, supertypes, method and field uses, array creation, class and method handle constants, lambdas
and `invokedynamic`, deprecation and `@SuppressForbidden`, in the tool's order, with its lookup of a member through
the supertypes. Classes come from the JDK (`--jdk`, the `jrt` image), then the class path in order, then the
folders. Exit status 3 leaves the check to the tool: a glob class pattern, `@includeBundled` or any other `@` line,
a signature class, method or field that cannot be found while `@ignoreUnresolvable` has not been seen, a class file
that cannot be read, or no class files.

Known differences: every folder is scanned (the tool reads only the first `-d`); classes are reported in name order
(the tool's order is that of a hash map); type annotations inside method bodies (casts, locals, `new`, `catch`,
`instanceof`) are not read, which matters only for a signature that bans an annotation type, and none of nitpicker's
does; a multi-release jar is read at its base version, and the `Class-Path` of a jar manifest is not followed; a class in
several folders is reported once, from the first; a line number of 0 in a `LineNumberTable` is not a line (the tool
reports `File.java:0`), which javac never writes.
`tests/forbidden_apis.rs` compares reports with the ones the tool wrote for the classes in
`tests/fixtures/forbidden-apis/` (`tests/expected/forbidden-apis-*.txt`); `parity/forbidden-apis/refresh.sh`
recompiles the fixtures and writes the expected reports again with the tool's jar. The compiled classes are
checked in; the test needs a JDK 21 (`NITPICKER_JDK_21` or `JAVA_HOME`) for the JDK classes the fixtures extend, is
skipped without one, and fails on CI without one.

## Same findings as PMD

`cargo test --release` runs the fixtures in `tests/fixtures` and compares file, rule, line and column with
`tests/expected`, which PMD 7.16.0 produced:

```
PMD_CLASSPATH=<class path of the PMD 7 command line> \
  python3 parity/pmd-expected.py tests/rules/all.json tests/fixtures/formats tests/expected/formats.json
```

For a real project, write PMD's rows once and compare an engine report with them:

```
python3 parity/pmd-expected.py tests/rules/all.json <source dir> pmd-rows.json <class path file>
python3 parity/compare.py report.json pmd-rows.json <source dir> [rule]
```

Measured with all 342 rules on 4 cores (findings: same / missed / extra):

| Code base                    | Files, lines | PMD 7.16.0 wall, CPU, peak | Engine              | Findings       |
| ---------------------------- | ------------ | -------------------------- | ------------------- | -------------- |
| Nacos, all modules           | 5,407, 844k  | 158 s, 611 s, 2.4 GB       | 44 s, 171 s, 0.5 GB | 20,506 / 1 / 4 |
| commons-lang, main and tests | 217k lines   | 52 s, 196 s, 2.7 GB        | 14 s, 52 s, 0.2 GB  | 4,343 / 9 / 0  |
| jhipster-sample-app          |              | 10.5 s                     | 1.1 s               | 718 / 0 / 0    |
| Elasticsearch `server`       | 5,106, 1.04M | 146 s, 565 s, 2.6 GB       | 31 s, 119 s, 0.6 GB | 14,458 / 2 / 0 |

The first three rows were measured before the lookup caches of #2064; the Elasticsearch row after them and after
#2121 and #2122. The two Elasticsearch rows the engine leaves out are wrong PMD findings: PMD leaves the type of
two lambdas unfinished and `RetryInTest` then matched them; the rule now asks `typeIsExactly` for lambdas and
method references (#2125). The PMD-shaped trees of all 5,106 files have
the same node names in the same places as PMD's but for one (`module-info.java`).

On the whole Elasticsearch tree (18,155 files, 3.3M lines) with the 130 rules of the first set the engine takes
75 s, 264 CPU-s and 1.7 GB. PMD takes about 190 s, 750 CPU-s and 4.6 GB there and stops reporting after a
StackOverflowError in its type inference, so findings on that tree are compared part by part.

With spring-petclinic and five fixture projects of the Java adapters that is 27,983 findings the same, 12
missed and 7 extra. The 19 differences are type questions (a raw `Constructor` receiver, a primitive varargs
overload, a lambda parameter inside `argThat`, the diamond on a self-bounded class) and one file tree-sitter
parses differently. 302 of the 342 rules fire on these projects; `tests/fixtures/builtins` makes most of the
rest fire.

Known upstream bug: PMD 7.16.0 drops supertypes without type parameters from a raw type, however it is written
(declared, extended or built) and wherever the class comes from (sources, compiled classes or jars): a raw `Serde` is no
`Closeable` there, and `new ArrayList()` no `RandomAccess`, so `typeIs` misses them. The engine keeps them, as Java does
(`tests/expected/raw-pmd-missed.json`).

## Memory

The type index is built from outlines: each file with the bodies of methods, constructors and initializers
blanked (kept when a class is declared inside). The outlines are dropped before the rules run, and each file is
parsed again for its rules and dropped when they are done, so the peak does not grow with the full trees of the
whole project. Class files are listed at start and read on first use. A Rust call is the exception: its passes
share one tree per file, kept until the call ends.

## Speed rules for engine code

- `use tree_sitter::Node` names the engine's own node (`src/engine/tree/`), not the parser library's. Right after
  parsing, a file's tree is read into one list of nodes, parents before children, and the library's tree is dropped,
  because every step in it is a search. The types keep the library's method names. `parent`, `next_sibling`, `kind`
  and the byte and row positions are lookups; `child(n)`, `named_child(n)` and `child_count` step over the children
  before, so walk `children` instead of asking for child after child by number. The library is the crate
  `tree_sitter_library`, which only that folder uses.
- Known bug of the parser library, not copied: its `next_sibling`, `prev_sibling` and their named forms pass over an
  empty node, such as the `;` the grammar adds in `return 1 }`, although it is among the children. The engine's node
  gives it. No valid file compared so far showed a difference.
- `tests/spotbugs_deep_nesting.rs` guards the time of a method with a 3,000-branch `else if` chain.
- Measure the kind of binary that ships. On Linux that is the musl build (`cargo build --profile dist --target
x86_64-unknown-linux-musl`), whose C library is slower than glibc at allocating, copying and comparing small blocks.
  `src/engine/memory/` replaces those functions there: `compare.rs` and `copy.rs` work in blocks of 16 and 32 bytes
  whose last one overlaps the one before, and mimalloc's `override` feature gives the parser library's C code the engine's allocator.
  `memcpy` is replaced on x86-64 only, because musl has a fast one for arm64. The empty `asm!` in the copy loops keeps
  the compiler from turning a loop into a call of the function it is part of. `engine-binaries.yml`, which runs for a
  release or by hand, checks that the linked binary uses the replacements.
- The binaries of the npm package are compiled twice (`engine-binaries.yml`): the first build records which code is busy
  while `scripts/release/engine-recording/` runs it over files of this repository, and the second is arranged by that
  recording. The container images have a build of their own without one. The recording also runs this repository's own
  check (`node core/cli.mts --all --quick --no-cache`), so every command that a run on a TypeScript project starts is in
  it, and stops when that run has a tool error. A command or rule family for another language that takes long belongs in
  the list of calls there. Functions that never ran are left out of the recording (`--sparse`), so they are
  compiled as before. With them in it, the compiler takes them for unused, and `cpd` got 15% slower. A recording fits only
  the same target and Cargo profile: Cargo puts a hash of both into every function name, and the compiler ignores names
  it does not know without a word. A local build has no recording, so compare two local builds with each other, never
  one with a shipped binary.
- `engine::memory::counted::allocations` counts the allocations of a piece of work in a unit test. Use it to guard a
  saving: the count is the same on every machine, unlike a time. It counts the calling thread only, and
  musl test builds do not have it.
- The XPath evaluator (`src/java/pmd/xpath/`) answers most questions of a rule without a list (`quick/`): `walk.rs`
  judges the nodes of an axis one by one and stops at the first hit when a query only asks whether there is one,
  `compare.rs` compares an attribute with literals where the tree keeps it, and `names.rs` numbers node names so that a
  node test compares two integers. A predicate that may read `position()` or `last()`, or that may give a number, goes
  the long way (`predicates.rs`), and so does a rule whose reads are recorded (`vouched.rs`), so the record stays
  complete. A query that would fail on a node after its first hit no longer fails, and of two predicates that both
  fail another one may be named.
- A step to named children that starts with `[@Name = <value>]` (`eval/by_attribute.rs`) takes them from a map, kept for
  the file, when the node has 16 children or more. That holds for every text attribute the tree keeps and a value that
  does not read the node, so a rule may ask for a method of the class by name at every call. The map only narrows: the
  predicates are still asked of each child it gives.
- Answer a question about all files of a run before the first file is checked, in `FileRule::prepare`, with all
  threads. Asked inside the check of one file, it reads every file on one thread while the others wait. What SpotBugs
  asks about stores into fields is one such pass (`src/java/spotbugs/stored_anywhere.rs`); a question about one other
  file goes through `nulls::Elsewhere::within`, which keeps the files a thread parsed last.
- XPath rules are prepared once per distinct rule definition (`name`, query, port, message, suppress, properties and
  `vouch`), leaving each module's `include` and `exclude` path patterns in per-request `Scopes`
  (`src/java/pmd/rules/prepared.rs`, capped at 2,048 rules). Threads do not share the parsed queries, since they would
  all count references on the same memory: each thread keeps an unshared copy table indexed by rule slot, copying a
  rule the first time it covers a file, and returns the table to a pool of at most one idle table per core when the
  thread ends (`src/java/pmd/rules/prepared/copies.rs`).
- What depends on the selected checks and not on the file is worked out once and kept for the process, such as the table
  of the Error Prone checks that read each kind of node (`src/java/errorprone/plan.rs`). The scans of a text that need
  to know which bytes are code share one answer (`src/java/grammar/code.rs`).
- The caches of the name resolver and the class lineages use `rustc_hash`. Use it for a new map on a hot path: with the
  standard hash, hashing was 12% of a profile of the SpotBugs checks and 8% of the Error Prone checks.

## Context facts for XPath rules

`src/java/context/` holds the one list of each moment at which framework code runs (set-up, start-up,
shutdown, a scheduler tick, a message, a request, a health probe); `src/java/pmd/xpath/facts/` answers it on
the PMD tree of a file, so a ruleset rule asks the question instead of spelling its own annotation list
(#4357). Every function takes only string literals and answers yes or no.

When PMD runs a ruleset (the rules the engine never covers, or a module the engine hands back), `pmdSafeRulesets`
(`languages/java/builds/rulesets/engine/safe/pmd-safe.mts`) hands it a copy in the report folder that PMD can
read. There `nitpicker:runsAt` asks only the nearest method, constructor or initializer: its annotations and
names for `construction`, `init`, `post-construct`, `startup` and `setup` (`safe/pmd-moments.mts`), with no
private helpers, lambdas, `@Bean(initMethod)` targets or start-up events; every other moment and every other
function reads `false()`. So PMD reports more than the engine where a fact clears a finding (a client built in
a private helper that only `@PostConstruct` calls, a write of a field through a set-up lambda, a polling loop),
and `SpringNoPostConstructIo` reports only calls written right in a `@PostConstruct` or `afterPropertiesSet`
method.

- `nitpicker:runsAt('<moment>', ...)`: the node's code runs only at one of the moments. A method has the moments
  its annotations and overrides give it (`context/lifecycle.rs`). A private method has the moments that every
  call to it shares: its calls on the object itself, plus every call of its name through a receiver that may
  be the class (its type is the class, or is unknown and the receiver is a name), which count as calls at no
  known moment, as does a method reference to it that is not handed to a call that runs it at once; overloads
  are not told apart. A lambda has the moments of its code when it is handed straight to a call that runs it
  before returning (`forEach`, `computeIfAbsent`, `collect`, `ifPresent` and the like), or to a stream step
  (`map`, `filter`, ...) that a terminal call of the same chain pulls through; it has none otherwise, and an
  anonymous class has none. Moments: `init` (constructors, initializers, injection methods, `@Bean` methods,
  the lifecycle callbacks, a `@ConfigurationProperties` setter), `construction` (the part of `init` that runs
  per instance: constructors and instance initializers), `post-construct` (`@PostConstruct`,
  `afterPropertiesSet`, a `@Bean(initMethod)` target), `startup` (`ApplicationRunner`, `CommandLineRunner`,
  `afterSingletonsInstantiated`, a Play plugin's `onApplicationStart` or `afterApplicationStart`, an
  `@EventListener` of `ApplicationReadyEvent`, `ApplicationStartedEvent` or
  `ContextRefreshedEvent`), `setup` (`init` and `startup`), `shutdown` (`@PreDestroy`, `destroy`, `close`,
  `stop`, an `@EventListener` of `ContextClosedEvent`), `scheduled` (`@Scheduled`), `listener` (the message
  listener annotations, and any other `@EventListener`), `boundary` (`scheduled` and `listener`), `request`
  (`@RequestMapping` and the other handler mappings) and `health` (a health indicator's `health` or
  `doHealthCheck`). Code in a static initializer or a static field's initializer is `init` too.
- `nitpicker:writtenOnlyAt('<moment>', ...)` on a field (its declaration or name): the field is `private` and
  every assignment and `++`/`--` of it in the file runs at one of the moments; a static field counts its own
  static initializers, never a constructor. A write of its name through another receiver
  (`other.field = x`), or in a unit that declares a local of the same name, is a write at no known moment.
  `nitpicker:changedOnlyAt` also counts each call that changes the collection it holds (`add`, `put`, `clear`,
  ...) and is `false` once the field is used any other way than read (`get`, `contains`, `size`, `stream`, a
  for-each loop), at any moment.
- `nitpicker:injected()` on a field or a parameter: the container fills it (`src/java/context/role.rs`). A field
  carries `@Autowired`, `@Value`, `@Inject`, `@Resource`, or an annotation that carries one. A parameter carries
  `@Value`, `@Qualifier`, `@Autowired` or `@Named`, or belongs to a `@Bean`, `@Autowired` or `@Inject` method or
  constructor, or to the only constructor of a stereotype class (`@Component`, `@Service`, `@Repository`,
  `@Controller`, `@Configuration`, `@Named`, ... or an annotation that carries one).
- `nitpicker:declaresBean()` on a class: the class, or a class or interface of the run's sources it extends or
  implements, has a method with `@Bean` or with an annotation that carries it. An abstract or private method above the
  class does not count, nor one that a class below declares again. A library's `@Bean` methods are not looked at.
- `nitpicker:runsAsync()` on a method: Spring runs it on another thread. The method, its class, or a class or
  interface above them carries `@Async` or an annotation that carries it. A method above counts when it has the same
  name and no parameters, as a `@Scheduled` method has.
- `nitpicker:supportClass()` on a class: it exists to be extended or to configure a container, so a test runner
  does not run it as a test class of its own. It is abstract, carries `@Configuration`, `@TestConfiguration`,
  `@SpringBootConfiguration` or `@AutoConfiguration` (or an annotation that carries one), or a class of the
  run's sources names it as its superclass.
- `nitpicker:comparesIdentity()` on an expression: its class has no `equals` of its own (`src/java/types/identity/`),
  so `==` and `equals` give the same answer. It is an enum, or no class it extends declares `equals(Object)` and it
  is final, a class outside the JDK or one of the run's sources with no subtype in the sources that declares or
  inherits one, or sealed with only such subtypes. A JDK type that can be extended and a type with a supertype the run
  cannot resolve do not count. A subtype that only a library declares is not seen.
- `nitpicker:reflectedInTests()` on a field: a test source sets the field by name with a reflective write
  (`ReflectionTestUtils.setField` with the name as its second or, in the four-argument form, third argument,
  `FieldUtils.writeField`, `Whitebox.setInternalState`). A test source is a file whose path has `src` directly
  followed by `test`. The name is matched across the run's sources, not by class, so a same-named field elsewhere
  counts too. Known limits: other source sets (`src/integrationTest`) and a checkout whose own path holds `src/test`
  count as test code too. The PMD path, which has no such fact, reads it as false.
- `nitpicker:leavesLoops()` on a node in a loop: every path after it leaves all the loops around it in its method
  or lambda (`return`, `throw`, or a `break` out of the outermost one), so it runs at most once. A `continue`, a
  `break` that an outer loop repeats, and a `try` whose `catch` or `finally` can go on in the loop do not count.
- `nitpicker:polling()` on a loop: it is a worker's polling loop, which runs for the life of the worker. The
  loop is in `run()` or in a lambda handed to `submit`, `execute`, `runAsync`, a thread start or a `Thread`
  constructor, and its test is `true` (or missing, `for (;;)`), a boolean field the loop does not assign, an
  `AtomicBoolean` field's `get()` or a JDK stop check (`isShutdown()`, `isInterrupted()`, `isCancelled()`,
  ...), joined by `!`, `&&` and `||`; a `break` or `return` under a branch in its body makes it an ordinary
  loop. The effects pass asks the same of bytecode for `run()`, where a loop that switches is never polling.
  A loop with no test at all is polling even when it ends by an exception (a read until end of file).
- `nitpicker:inMemoryLock()` on a `synchronized` method or a `synchronized` block (`facts/locks/`): the lock
  guards only the class's own memory, the same way everywhere in the class. Either a double-checked lazy
  initialisation of a private `volatile` field (`if (f == null) { synchronized (m) { if (f == null) { f = ...; } } }`,
  each block holding only that, the class's own instance or class as the monitor, no other write or change of the
  field outside construction), or a section that only reads and writes private fields of its own class
  (primitives, boxed values, strings, and `java.util` collections it creates itself in a final field), calls only
  its own private helpers (resolved by signature, their bodies held to the same rule), `Math`,
  `System.currentTimeMillis`/`nanoTime`, `Objects` and the collection methods that take no function, and creates
  nothing; a lookup, a string joined with `+` and an `Objects` call count only for values whose `equals`, `hashCode`
  or `toString` is known to run no other code (`facts/locks/sections/quiet_values.rs`: primitives, JDK value classes, enums,
  arrays, records of them, and types that leave the method to `Object`), so `items.contains(o)` on an `Object` keeps the
  finding (#4437); and every use of each field it touches outside the class's construction runs under the same monitor (a
  `java.util.concurrent` collection may also be read without it). The monitor is `this`, the class's own class
  literal or a private final field no local hides; a static field needs a static one. Code in a lambda, a method
  reference or a nested class, a name a local may hide, and a field reached through another object keep the
  finding.

Rules of tools that run outside the engine ask the facts through marks: `languages/java/builds/rulesets/engine/
marks/context-marks.json` lists XPath rules that the engine run of a module's PMD rules adds; their rows are written
to `context-marks.json` in the module's report folder instead of the PMD report, and a forbidden-apis finding of the
rule a mark names on a marked line is dropped (`guards/forbidden-apis.mts`).

## PMD behaviour the engine copies

- A query that fails at run time on a file gives no findings for that rule and file. The report lists it as
  rule `!<name>`.
- `// NOPMD` on the first line of a finding and `@SuppressWarnings` with `"PMD"`, `"PMD.<Rule>"` or `"all"` on
  any enclosing declaration hide the finding. Block comments and other spellings do not. `"serial"`,
  `"unused"` and `"fallthrough"` hide the rules PMD maps them to.
- A rule's `violationSuppressXPath` runs on the node of each finding and drops the finding when it selects
  anything.
- In XPath regular expressions `\w` does not match `_`, and `\s` is space, tab, line feed and carriage return.
- A `let` value is worked out on first use when it can be several items and does not read the context item,
  or when the variable is read at most once outside a loop; otherwise at the declaration. A query that fails in
  PMD on a value it never uses therefore fails here too.
- `matchesSig` compares the parameter types after type arguments are filled in; a single-type import names a
  class even when its jar is missing; columns count UTF-16 units.

## Spring architecture rules

`nitpicker-engine spring-arch <out.json> <main-dirs> <unit-test-dirs> [<other-test-dirs>] --classpath <file>
[--roles <file>]` takes the
arguments of `engine/parity/spring-arch/archunit` `ArchRules` and writes the same `{root, violations}` JSON, from the class
files alone and without a JVM. The Gradle and Maven steps run it when the engine binary is there
(`languages/java/builds/spring-arch/spring-arch-engine.mts`, with the module's JDK as `--jdk`) and write an empty
report with an engine notice when the engine is off, cannot read that JDK, or fails; ArchRules on ArchUnit no longer
runs in a build (it stays as the parity oracle), and `spring-arch-engine-log.txt` in the module's report directory
says why. Directory lists are joined with the platform's path separator, and
the `--classpath` file holds one entry per line.

It ports every ArchRules rule: root-package detection and `spring-layout`, `spring-feature-boundary` and
`spring-shared-pure` (`layout.rs`); `spring-controller-repository`, `spring-controller-controller`,
`spring-controller-entity`, `spring-service-web` and `spring-repository-service`, with the project's role markers from
the `--roles` file of `role=name` lines (`layers/roles.rs`); and the jMolecules rules `ddd-aggregate-reference`,
`ddd-foreign-entity` and `ddd-value-object-reference` (`ddd.rs`); and `contract-infrastructure-type` (`contracts/`),
which also runs without Spring; the test rules (`tests.rs`); and the request rules `spring-typed-request-field` and
`spring-unmapped-exception` (`web/`). The request rules read method code the way ArchUnit records it through ASM
(`web/bytecode/`, over the shared reader of `src/java/bytecode/`): try blocks with a catch, lambda bodies counted for the method that creates them, and the lines of
directly thrown constructor calls. When one exception is reachable along two call paths of the same length, ArchUnit
reports the path it meets first in hash-set order; the engine follows the code order. `spring-scope-capture`
(`beans/`) finds a singleton bean that has a request, session, websocket, step or job scoped bean injected without a
proxy; annotation elements include the defaults their type declares (`@RequestScope` proxies through `TARGET_CLASS`),
as ArchUnit gives them. ArchUnit meets a class's annotations and constructors in hash-set order; the engine takes the
class-file order, which only matters for a class with two scope annotations or several `@Autowired` constructors.
`spring-request-state` (`state/`) follows request data (handler arguments, request objects, the request and
security context holders) through each method with an ASM-style frame analysis over the shared reader
(`interpreter.rs`, `flows.rs`), carries it across calls with per-method summaries settled over the call graph
(`summaries.rs`), and reports the singleton, enum, Kotlin `object` or static fields it ends up in. Its set-up
annotations, start-up methods and request mappings come from `context::lifecycle`; `evidence/` holds what clears a
write (admin-mapped handlers, maps of meters or throttles), and a store into what a static singleton holds
(`flow::SINGLETON`) reports only under a request-derived map key. Library receivers
(maps, collections, atomic references, builders, request types) are recognised through the type index where ArchRules
loads the class from its class path. A type whose superclasses and interfaces do not all resolve on the class path is
unknown to both, as `Class.forName` fails on it (`state/Unloadable.java` in the fixture extends classes left off every
class path). One difference, not seen on the fixtures, the adapter projects or the library jars compared: ArchUnit
meets the run's classes in hash order and the engine in name order, which can change what a recursive call cycle
returns to the method that enters it first. Other load failures are not modelled: a class the JVM rejects for another reason
(`IncompatibleClassChangeError` from mismatched library versions, `IllegalAccessError` from a superclass it cannot
see) still counts on the engine. One ArchRules defect is left out on purpose: a default-package project class named
like one of ArchRules' own default-package classes (`Flow`, `Library`, ...) loads as that rule class on ArchRules'
class path, so ArchRules misses its collection or request supertypes; the engine reads the project class
(`ShadowedHolder` in the fixture, `KNOWN_DIFFERENCES` in `tests/spring_arch.rs`).
A `--roles` file that cannot be read fails the run, as it fails ArchRules. `types/compiled.rs` gives each class its enclosing class, source file, Kotlin kind and the
classes it depends on, listed as ArchUnit's `getDirectDependenciesFromSelf` lists them: a cast or an array creation is
no dependency, an array of a class is one in every dimension, and a catch type, a method reference and an enum or
class value in an annotation are. Library lookups (meta-annotations, supertypes) go through the type index over the
main directories, the class path and the JDK's `jmods`; `usesSpring` means it holds `ApplicationContext`. The layer and jMolecules rules
read a class-path class from its class file when a rule first asks (`world.rs`), with the generic field, method and
supertype signatures ArchUnit models (`signature.rs`); a class the class path lacks has only its name, as ArchUnit's
stub classes have.

`tests/spring_arch.rs` compares the ported rows with `tests/expected/spring-arch.json`, which the real ArchRules wrote
for the class files in `tests/fixtures/spring-arch-classes` (sources: `tests/fixtures/spring-arch`).
`parity/spring-arch/archrules-expected.py <archunit+asm class path> <out> [<classes dir>]` compiles the fixture and the
rules and writes both, so the class files and the rows come from one compile; it also writes
`tests/expected/spring-arch-no-spring.json`, ArchRules' rows for the same classes without the stubs (no Spring).

Known difference, left to the later slices: ArchUnit also counts the classes an annotation type's own default values
name; the engine reads only what the annotated class file writes.

## Class files with method bodies (`src/java/bytecode/`)

The effects analysis and the Spring request-state rule read compiled code through ASM's tree API and its frame
analyser (issue #2429, #2428). `src/java/bytecode/` gives the engine the same view without a JVM. The Spring request
rules (`spring_arch/web/bytecode/`) read method code through it; it is the base the other ports build on.

- `class.rs`, `annotations.rs`, `pool.rs`: `ClassFile::read(bytes, options)` is `new ClassReader(bytes).accept(node,
flags)`: header, `SourceFile`, `SourceDebugExtension`, `InnerClasses`, `EnclosingMethod`, fields and methods with
  access (ASM's pseudo flags for `Deprecated`, `Synthetic` and `Record` included), descriptor, generic signature,
  `MethodParameters`, and visible and invisible annotations with every element value. `Options` are ASM's
  `SKIP_CODE`, `SKIP_DEBUG` and `SKIP_FRAMES`. An error means ASM throws for the file.
- `code/`: a method body as `MethodNode.instructions`: instructions with resolved operands (short forms such as
  `iload_0`, `ldc_w`, `goto_w` and `wide` folded as ASM folds them), and label, line-number and frame nodes where
  `ClassReader.readCode` puts them. A node's index is ASM's `InsnList.indexOf`; jump and switch targets, exception
  ranges and local-variable ranges are node indices.
- `analysis/`: ASM's `Analyzer` and `Frame`, generic over an `Interpreter` trait with ASM's operations.
  `source::SourceInterpreter` (which instructions produced each value) and `basic::BasicInterpreter` (the kind of
  each value) are ports of ASM's; a rule brings its own by implementing the trait, as the unit test's constant
  folder does.

Where labels come from decides the indices, so the reader copies ASM's sources of labels exactly: jump and switch
targets, exception ranges, line entries, local-variable ranges, the ranges of type annotations on local variables,
the offset of every stack map frame (read one frame ahead, so a first frame at offset 0 gets no label), and every
byte 8 in the stack map table that is followed by the offset of a `new` instruction (ASM's shortcut for
uninitialised types, false positives included).

Methods with `jsr` and `ret` (class files older than Java 6) are analysed as ASM's `Analyzer` analyses them
(`analysis/subroutine.rs`): each node belongs to the subroutine first found to reach it, a subroutine records the
locals it uses and the `jsr` nodes that call it, and a `ret` merges into the node after each caller, with the
caller's values in the locals the subroutine leaves alone.

Known differences from ASM, none of which a compiler produces today:

- A jump or exception range that points inside an instruction makes the class unreadable; ASM returns a label node
  that is in no list. A variable range that does so reads as `code::NOT_IN_LIST`, ASM's index -1.
- An unpaired surrogate in a string reads as U+FFFD.
- Opcodes above 201, which only ASM's writer uses between two of its passes, make the class unreadable.
- A `Code` attribute whose code is longer than the attribute itself is unreadable, so that the work stays in step
  with the size of the file. ASM reads on into the bytes that follow.
- Dynamic constants nested more than 16 deep are unreadable. Each one is built once, as in ASM.
- Names and descriptors are not validated. A missing name (pool index 0) is unreadable here and `null` in ASM. A
  descriptor that is no type, a class constant with an empty name, an index to a pool entry of the wrong kind, a
  `StackMap` attribute before a `StackMapTable`, a `tableswitch` whose size overflows an `int` and a number
  element of an annotation that points at a string are taken differently on the two sides: one reads the class or
  analyses the method where the other refuses (#3204).

### Same nodes and frames as ASM

`nitpicker-engine bytecode-dump [--digest] [--stats] [--interpreter source|basic|none] [--skip-frames] [--only
<text>] <jar, folder or class file>...` prints, per class, everything the reader decodes and, per method, every
node (index, line, opcode and operands) and the frame before every node (for each local and stack slot its size and
the node indices of its producers, or its kind with `basic`). `parity/bytecode/Dump.java` prints the same text from
ASM 9.9, and `parity/bytecode/compare.sh <folder with the ASM jars> <engine binary> <inputs>...` runs both and
shows the first difference. `--digest` prints one SHA-256 per class, `--stats` only totals.

Equal text, with both interpreters and with `--skip-frames`, on:

| Input                                                                                                                                                                                                     | Classes |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------- |
| `kafka-clients` 4.1.0                                                                                                                                                                                     | 3,976   |
| `kotlin-stdlib` 2.2.20                                                                                                                                                                                    | 974     |
| `commons-lang3` 3.12.0 (compiled for Java 8)                                                                                                                                                              | 345     |
| `java.base` of JDK 21                                                                                                                                                                                     | 7,616   |
| the effects fixture projects, built with Gradle (`effects-project`, `effects-kotlin-project`, `kotlin-fan-out-project`, `kotlin-reactive-fan-out-project`) and `effects-samples` compiled with `javac -g` | 379     |
| every jar those builds download (Spring, Hibernate, Reactor, the Kotlin compiler and more)                                                                                                                | 88,443  |
| the jars of a Gradle 8.14.3 distribution (all but 11 classes, #3433)                                                                                                                                      | 82,496  |
| `tests/fixtures/spring-arch-classes` and the other class files under `tests/fixtures`                                                                                                                     | 307     |

Until #3225 the methods with `jsr`/`ret` (39 in the downloaded jars, 65 in the Gradle distribution) were refused on
both sides of that comparison. Both sides now analyse them: on the Gradle 8.14.3 jars the 62 classes with such
methods give equal text with both interpreters. 11 other classes there differ in a line entry of 0 (#3433).

`tests/bytecode.rs` keeps that true for `tests/fixtures/bytecode/classes` (javac output with every instruction
family, annotations of every element kind, lambdas, switches, `finally`, type annotations on locals; plus classes
ASM wrote with `jsr` (one subroutine called twice, nested subroutines with a long local, `finally` around a throw, a
switch inside a subroutine), a dynamic constant, wide instructions, every stack shuffle and code the analysis
rejects). The
spring-arch fixture classes change with their own tests, so no ASM output is kept for them: the test checks that
every one is read and analysed. A unit test damages four of those class files byte by byte and cuts them at
every length: the result is an error or a class, never a panic. `tests_hostile.rs` builds class files by hand for
the cases above that have a rule: overlapping `Code` attributes, a dynamic constant used many times, a variable
range that ends inside an instruction and versions with the top bit set.

Decoding all of `kafka-clients` and analysing its 50,978 method bodies (1,535,697 nodes) with the source
interpreter takes 0.43 s wall and 1.2 s CPU on 4 cores, 49 MB peak (`bytecode-dump --stats`).

## Not done yet

- `tests/rules/all.json` is generated but checked in; a Java run builds its rule list from the rulesets.
- The JDK classes are read from `jmods`, or from `lib/modules` when a JDK has no `jmods` (the class files there are
  the same bytes, besides a few that jlink writes). The engine exits with an error when `lib/modules` holds compressed
  class files, and the tools run everything.
- A type question that needs more than 20,000 resolution steps is answered "unknown" (29 on Elasticsearch).

## TypeScript structure and reuse facts

The TypeScript structure analyzer asks the engine for everything in one run: `project-checks --steps <file> --out <file>`
answers a list of commands and reads each file of the project once for all of them (`src/pass/`,
docs/internals/engine/typescript.md). The list holds the `structure` runner (`typescript-runner`: limits, rules over all
modules, checks that need the compiler), `typescript-functions` (near-duplicate and recreated functions), `helpers` and
the checks written as scripts, each as it can be run on its own.
There is no JavaScript copy: a command that stops, or an engine that is missing, is a tool error.

`java-reuse` writes the near-duplicate units of each listed Java file (`nearDuplicateUnits`: methods, constructors and
lambda fields as language-neutral trees, in the shape the Java analyzer builds with web-tree-sitter), and its reuse
definitions and imports (`packageName`, `imports`, `tokens`, `headerEnd`, `declaredTypes`, `memberNames`,
`definitions`), read in `src/java/reuse/definitions/` on the tokenizer in `src/java/tokens/`. Nitpicker itself asks
`java-reuse-rules` (`src/java/reuse/whole/`, docs/internals/engine/java.md), which reads the Java and Kotlin files of a
project once and runs the rules over their definitions and functions. There is no JavaScript copy of it.

### Unused code reports (`src/typescript/knip/`)

The dead-code check asks `typescript-knip-report --dir <package> --config <knip config JSON file>...` for knip's reports
of a package, one per config, from a port of the parts of knip it uses. The answer is
`{"reports": [{"issues": [...]}], "handBack": null}`, or `{"handBack": [reasons]}` when one config needs something the
port does not read exactly as knip does; knip then answers all of them, as it does when the engine is off
(`NITPICKER_ENGINE=off` or `NITPICKER_DEAD_CODE_ENGINE=off`) or fails. `NITPICKER_DEAD_CODE_ENGINE=required` fails
instead when the engine is missing or fails.

`--loaded <file>`, with one `--config`, holds what `typescript-loaded-folders` found as `[{"by": <file>, "entries":
[globs]}]`. The files of every loader that the report does not list as unused become entries, and the report is made
again until no further loader is used. The answer adds `"loaded": [by]`, the loaders that count. The rounds, and the
configs of one call, share what they read: the listing of each folder and the imports and exports of each file.

## Near-duplicate units (`src/near/units/`)

Every language hands `near-duplicate-report` the same `Unit` (id, file, name, lines, token count, `final`) with a
language-neutral `TreeNode` tree of the body. A tree-sitter language fills in a `Grammar` table and gets its units
from the one `Walker`: which node kinds are units and where their name, parameters, result type and body are; what
each kind becomes where an expression or a statement is read (a bound or free name, a literal, a type, an opaque
node, or a tree node of a given kind with its parts read from fields or children); which kinds are skipped,
unwrapped, left out of a block or kept opaque; which kinds declare names; how text folds into values and snippets;
and which characters quote a string for the token count. A kind with no shape is an `expression` of its children,
or opaque without children; an unlisted statement is `evaluate` of its expression. `Hooks` answer the kinds a table
cannot describe and give the unit labels and `final`. Rust (`src/rust/units.rs`) is a table and a few hooks (unary,
reference, `?` and `.await` operators, closures, `if`, `loop`, `match`, labels, blocks). Java (`src/java/reuse/`) keeps converters that port the Java
analyzer's web-tree-sitter converters one for one, and TypeScript builds its trees from oxc; both build the same
`Unit` and `TreeNode`.

## Rust

`src/rust/` reads `.rs` files with tree-sitter-rust (MIT) for what clippy does not do; type-aware Rust checks stay
with clippy. A walk of folders leaves out `target`, `node_modules` and hidden folders.

tree-sitter-rust 0.24 rejects some valid Rust. A text it rejects is parsed a second time with those places masked
(`src/rust/grammar/`), and that tree is used only if it has no error. Every byte stays in place, so positions and names
are those of the file, but the tree of such a file lacks what became spaces (also
an attribute on a field of a struct literal that a `|` follows, which looks like a pattern):

| Valid Rust the grammar rejects                                                   | Masked                                                      |
| -------------------------------------------------------------------------------- | ----------------------------------------------------------- |
| an attribute on a field of a struct pattern: `let B { #[cfg(test)] x, .. } = b;` | every such attribute                                        |
| a second attribute on a function parameter: `#[files("x")] #[case] p: P`         | all but the first                                           |
| a turbofish in the path of a struct pattern: `m::B::<F> { x }`                   | the turbofish                                               |
| a higher-ranked bound behind a `+`: `impl A + for<'a> B<'a>`                     | `for<'a>`                                                   |
| a function or macro named like a primitive type: `char::<_, E>('#')`, `str![..]` | the last letter becomes `_`; rules still read the real name |
| `safe fn`, `safe static` and `unsafe static` in an `extern` block                | `safe`, `unsafe`                                            |
| a lifetime as the first bound: `dyn 'static + Send`, `impl 'a + Trait`           | the lifetime and its `+`                                    |
| a unit struct with a `where` clause: `struct A where T: B;`                      | the clause                                                  |
| an attribute on a later element of a tuple: `(b, #[expect(x)] a.b())`            | every such attribute                                        |
| an attribute on a closure's parameter: `\|#[a] y: u8\| y`                        | the attribute                                               |

- `rust <folders> | --files <list>`: the findings report of the custom Rust rules (above; `--depth` adds the code
  model's row of each module, the design facts and the repeated conditions, `--imports` one row per import from a
  listed file to a listed file), each function's metrics
  (`functions`) and, with `--duplicates <tokens>`, the token-window duplicates of the Java run: imports, attributes
  and comments are left out, and names count by their text, so renamed copies are the near-duplicate rules' job.
  A file the grammar cannot read is handed back as `unparsed`.
- `rust-structure`: per `fn` (free functions, methods of `impl` and `trait` blocks, a `fn` inside another named
  `outer::inner`, modules and the `impl`'s type in front: `inner::Cache::get`): lines, parameters (without
  `self`), statements (the items of every block), control nesting (`if`, `match`, loops; `else if` stays at its
  `if`'s depth), cyclomatic complexity (one per branch, loop, `&&`/`||`, match arm past the first and guard) and
  cognitive complexity as SonarSource defines it (closures add nesting, `else if` and `else` add one, a sequence
  of one logical operator adds one, a labelled `break` or `continue` adds one). A closure counts in its function.
  Branches inside the arguments of a macro called with `(..)` or `[..]` count when the arguments read as
  expressions (`assert!(a && b)`), and a `let .. else` is a branch. `select!` and `select_biased!` (with any
  path) count like a `match` with the same branches: the body of a branch counts like other code, a guard is a
  condition, `biased;` is not a branch, and a `select!` that does not read as branches counts as any macro. `test` is set inside `#[cfg(test)]` modules
  and files (`#![cfg(test)]`), under conditions that need `test` (`cfg(all(test, ..))`), on `#[test]` and
  `#[<runtime>::test]` functions, and, in `rust-structure`, in the files of a module that a `#[cfg(test)] mod
name;` (or one with `#[path]`) declares in a listed file, also inside an inline `mod { }`. A file that production
  code uses is never one of them: a crate root (a test target aside), and a file that a listed
  file outside test code reads with `include!("..")` or declares without the attribute: by name, by any `#[path]`,
  by a path in `cfg_attr`, or through a macro of a listed file that is handed the name. Not followed:
  an `include!` with a path from `concat!`, and a macro that is defined elsewhere, called by another macro or handed the
  whole declaration as tokens. Functions in a `const` initializer or inside an item macro
  (`cfg_if! { .. }`) are not reported, and a file the grammar cannot read is unparsed.
  `tests/fixtures/rust/expected-structure.json` holds the hand-checked answers.
- `rust-reuse`: one JSON line per file with `nearDuplicateUnits` shaped like the TypeScript units (`function`,
  `block`, `if`, `foreach`, `while` for `while` and `loop`, `call`, `member`, `name` bound or free...), so
  `near-duplicate-report` compares Rust functions with the same rules. `match` is a `statement` with `case`
  children; a block's last expression is a `return` in a function body.
  A node's `item` is the declared item its names stand for, and `converts` holds the types of a conversion.
- `condition-rules --in <jsonl> --out <jsonl>`: finds the conditions that the code before them decides or
  that have a shorter form, the whole-number operations that go wrong, the results that are misread and
  the branches that do the same, for the rules each unit names, in the units `nearDuplicateUnits` lists. Each unit
  is a line with its fields and a line with its tree; each output line is a finding, or the reason why the rule crashed on a unit. Java and Kotlin functions
  are checked by `java-reuse-rules` instead.
- `logic-decide --in <jsonl> --out <jsonl>`: answers `shared/logic` questions (`conditions`, `query`, `options`
  per line) with the engine solver, one `{"result": ...}` line each in input order. `open` means the engine did not
  settle it. With `"explain": true` the result is a counterexample, the values of the named unknowns that break
  the query (`name:"x" = -1, ...`), or `none` when the engine proves there is none.
  Terms may nest as deeply as the caller writes them, and a text may hold half a surrogate pair.

On the engine's own source (2,221 files, 318k lines) `rust-structure` takes about 1.2 s and `rust
--duplicates 100` about 1.7 s (release build, 4 cores).

## Adding a language to the engine

A language is a folder `src/<language>/` with these pieces; `src/rust/` is the small example. The TypeScript side of a
new language is in [CONTRIBUTING.md](../CONTRIBUTING.md#adding-a-language).

- **`Language`** (`src/engine/mod.rs`): `id`, `extensions`, the tree-sitter `grammar`, `rules` (each a `FileRule`)
  and `facts` (tokens for duplicates, metrics per function). The defaults cover the rest: override `grammar_text`,
  `names` or `broken` where the grammar falls short, and `outline` and `project` for rules that need the whole
  project. Settings only this language reads go in `Options::language`. TypeScript is the exception: it parses with
  oxc and does not implement the trait.
- **Commands.** A `cli` module for the language's subcommands, their dispatch in `src/main.rs` and their help in
  `src/cli/help.rs`.
- **Units.** A `Grammar` table and, for what a table cannot describe, `Hooks` (see "Near-duplicate units").
- **Code model** (optional): for the design rules that read it, fill the model of "Code model" from the language's tree,
  as `src/java/context/units.rs` does. Java, Rust and TypeScript fill it (`src/rust/context/`, `src/typescript/context/`).
- **Rules.** `rules` returns them. `list-rules` lists the built-in rules of Java and TypeScript only, not Rust's. To
  list a language's rules, add its entries and descriptions in `src/cli/rules/`, include them in `built_in()` of its
  tests and add the `--language` value; nothing fails otherwise.
- **Custom rules** (optional): the variant in `custom::language::Language` and its `NAMES`, the node kinds and
  pattern reading under `src/custom/`, and `spec/custom-rule.schema.json`. Also the `tree` command
  (`custom/printer.rs`), `test-rules` (`custom/examples.rs`), the keys refused per language
  (`custom/matcher/reader.rs`) and the custom entries of `list-rules` (`cli/rules/mod.rs`). All but `reader.rs` fall
  back to TypeScript in places.
- **Outputs.** Findings use the shared report and facts the shared header; update `spec/engine-report.schema.json`
  and `spec/engine-facts.schema.json` where they name languages or commands.
- **Tests.** Fixtures under `tests/fixtures/<language>/` with hand-checked answers.

## TypeScript checks that need types

The engine has no TypeScript type system. A check that needs types reads the tree the TypeScript compiler's
API server (`tsc --api`, TypeScript 7) parsed and asks that server over a pipe: symbols, types, signatures and
type text, by node, alone or in batches (`src/typescript/types/`). All checks of a run share one server and
one loaded project. `--compiler` takes TypeScript 7's `tsc` or tsrs, a Rust port of it: the engine only talks to
the TypeScript version its tables were generated from (`src/typescript/types/compiler.rs`), and reads tsrs's
`Version 7.1.1-rc (tsrs ...)` line as the TypeScript version it pins.

The engine links the release of tsrs that nitpicker installs. When `--compiler` is a binary of exactly that release, the
engine asks the linked checker in its own process (`src/typescript/types/linked.rs`): the same questions and answers, with
no second process and no pipe. The binary is then only started for its version, and gives the folder of the library
files. Any other compiler, such as `tsc` or another release of tsrs, is asked over the pipe.

```
nitpicker-engine typescript-typed --compiler <tsc of TypeScript 7> --project <tsconfig.json> --checks <name,name>
    [--input <check>=<json file>] [--all-reads] [--out <file>] [--server <address>]
nitpicker-engine typescript-typed-serve
```

| Check              | What it is                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| ------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `public-contracts` | The public contract usage check of `coding-standards`. It asks the compiler only about member reads named like a contract method; `--all-reads` asks about every read. An optional `--input` names the own root (`{"ownRoot": "<folder>"}`), for a workspace package whose program holds the whole workspace: contracts then come only from classes and interfaces under it, and uses still count from every production file.                                                                       |
| `unused-api`       | The unused option and unused prop check, with the props a component never reads. nitpicker decides which files the program has and what role each plays and passes that with `--input`; the engine returns the targets, their members and the references it found, and nitpicker turns them into findings.                                                                                                                                                                                          |
| `design`           | The facts of the design signals check: the project's types with their fields, and its callables with their parameters, calls, reads and decisions (`src/typescript/typed/design/`). nitpicker names the files that count with `--input`, marks what is published and evaluates the rules.                                                                                                                                                                                                           |
| `report-types`     | Type questions about single lint reports whose rule cannot see types (`src/typescript/typed/report_types.rs`). `--input` lists questions of a file and UTF-16 extent: `promise-context` (whether an async function, or the method `member` of an object literal, sits where a function returning a thenable is expected) and `string-type` (whether an expression is a string, `any` or `unknown`). The answer is one `true`, `false` or `null` per question; nitpicker drops the report on `true`. |

`structure` asks for `unused-api` and `design` in one call when both build the same project, so the program is
loaded once and types both checks ask about are computed once.

A parallel run starts one `typescript-typed-serve` and keeps a compiler in it for the whole run, so a file that
several packages' programs hold is parsed once when their calls run beside or right after each other. `typescript-typed --server <address>` and `typescript-lint
--server <address>` hand their calls to it and wait for the answer; when nothing answers there, the call runs
alone. `typescript-lint` runs its untyped rules itself and hands only the files its typed rules run on, or on which an untyped rule asked for a type, and gets
their findings back in the answer, so it starts no compiler of its own. It sends each distinct list of file settings
once (`settings`), and each file names its list by index. A lint call with custom rules always runs alone. The list
of `--files` is shortened the same way: a column `#<n>` stands for line n, from 0, of the file named by `--settings`. The diff
type check sends the server a `{"command": "typescript-typecheck", "args": ["--compiler", <tsc>, "--project",
<tsconfig>, "--scoped", <tsconfig>]}` line (`--scoped` optional); the server opens the tsconfig, answers with the
compiler's own diagnostics (`configErrors`, `program`, `diagnostics`, `rootFiles`, and the program's and the scoped
tsconfig's `files`), and nitpicker turns them into findings as it does with a compiler of the check's own, which it
opens when no answer comes.

A package under a parent tsconfig is checked with that config's ambient files, and those can load thousands of files
that change nothing in the package. With `--ambient <json>` (`files`, the ambient files; `folder`, the parent tsconfig's
folder; `graph` and `narrowed`, where the engine may write a tsconfig, which the caller removes) the check leaves those
out (`src/typescript/typed/ambient/`). The first call loads the graph of the ambient files and sorts it for the run:

- Always kept: scripts, files with a `declare global` or an `export as namespace`, files that do not parse, sources
  with a `using`, and files that augment a module which cannot be placed (not installed, built into Node.js, declared
  by a script, or matched by `paths`).
- Kept when needed: a file that augments an installed or linked package, once the package's program holds a file of that
  package or of one whose exports it passes on (in any form of `export … from`, or an import that is exported again),
  and a file with a `/// <reference lib>` the program lacks. A package that passes on a module which cannot be placed
  makes the files that augment it always kept.
- Left out: everything else. What the package imports itself is still loaded.

Each call opens the package with the files that are always kept, those of the packages its manifest leads to (its
dependencies, those among its `devDependencies` that are linked libraries, and all of theirs, and the other
`devDependencies` alone), those that augment one of these, and all that these load. It adds the ones its program turns
out to need, and repeats until none is missing. What a file loads is resolved nearly as the compiler does
(`graph/order.rs`), so one round is mostly enough. A guess too many does no harm, since the whole config loads the same
file.

The order of a program's files decides how a union is written and which of several declarations counts. So the files
that are left must come first and in the order of the graph. When they don't, each one that is loaded is named in
the config, in the order in which the compiler finds them in the whole program.

`--ambient` needs `--reported`. The config is opened as it is when that does not settle in six rounds and when the
answer could differ:

- the config lists other files than the ambient ones, or an ambient file lies in the package itself;
- the first guess already holds nine tenths of the graph, so leaving out the rest saves too little;
- the files cannot be brought into the order of the graph;
- one of its `compilerOptions` other than `paths` names a path that starts with `.`, or its `extends` is not one path;
- the compiler reads other options for the package than for the graph, as `${configDir}` in the parent does;
- a type package in the package's own `node_modules/@types` replaces one the graph asks for;
- an ambient file loads a source of the package that its own config leaves out;
- the check finds an error in the declarations the package would emit: whether a type can be named depends on every
  file that is loaded;
- the narrowed config cannot be written, has a config error or has no root file, or a file it needs is gone.

A `typescript-lint` call that runs alone starts one compiler, or up to `--typed-sessions <n>` of them
(`src/typescript/rules/typed/sessions.rs`). A compiler answers one question at a time, so one of them leaves the other
cores idle. With the linked checker the first one loads the project and the others ask the same program; with any other
compiler each loads it. Each takes the next 32 files of the list until none is left; the findings are the same for any
`n`. One that does not open leaves its files to the others; when the shared project does not load, none opens. When a compiler stops part way, the file it
was on and the rest of its 32 get a `no-types` hand-back; the other compilers lint what is left, and when there is none, those
files get it too. nitpicker asks for one per 500 files, at most `NITPICKER_MAX_PARALLEL`, and only as many as fit
in the memory the lint step was admitted with, plus what is free in the run's memory ledger. With the linked checker,
whose sessions share one program, the first one counts as 1,300 MB plus 30 MB for each MB of the project's TypeScript
source (at least 0.13 MB for each file) and a further one as 400 MB; with any other compiler each counts as 1,536 MB or
more. What the first one needs beyond the step's memory is taken from the ledger before any further one, so a very
large project on a small machine gets one (`languages/typescript/adapters/oxlint/run/typed-sessions/`).

`--type-check <job> --type-check-out <file>` gives such a call a `typescript-typecheck` job, the line that
`typescript-typed-serve` takes, and the file for the answer that it would give (`src/typescript/rules/typed/type_check/`).
Types are what a type check and the rules both cost, so each compiler first checks its share of the files, every n-th run
of 32, and then lints on the checker that holds the answers. The order matters: a rule's question can meet an error
first, and the check would no longer report it in its place. The check's config usually opens more files than the lint's.
One more compiler opens it, checks the files that only it holds, unless the job's `--scoped` config leaves them out, and
says whether the shared files mean the same in both programs: the options are equal, the lint's files are all there in
the same order, and no added file reaches others with globals, an augmentation, a module pattern or an ambient module
that the lint's files import. When they do not, or the linked checker is not the one that opened them, the
check runs in its own program in the same process, and stderr says why. A check that breaks off gives an answer with
status 1 and the reason; its compiler opens the project again for the rules.

The served calls run at once. `typescript-typed-serve` reads one job line after another, each with an `id` the run's
server adds, runs each on a thread of its own and writes each answer with the same `id` when it is done. A compiler
answers one call at a time over the MessagePack pipe, the same one a call outside the server uses: a call takes the
idle compiler, or starts another when none is idle, and one compiler stays idle for the next call. The others stop
with their call. Compilers of the linked release that are open at once ask one session, whatever their projects are, so
a program that loads beside others reuses the files they hold parsed, such as the library and dependency files of a
monorepo's packages; each still has a program, checkers and a snapshot of its own, released when it stops. A session one
of them failed in takes no new compilers. A project whose configs extend each other in a circle loads in a session of its own.
A compiler over a pipe shares nothing and parses its program from nothing. The
compiler's JSON-RPC mode
(`--api --async`) takes several callers, but tsrs starts a thread for every question there, which made a question
cost about four times as much. A call that leaves its compiler unfit (a type check that failed part way) stops it. A
compiler, in the server or in a call of its own, that sends nothing for 10 minutes while a question waits is
stopped, and the call's error says When no call has run or waited for 2 s, the server asks the idle compiler to
release its snapshot, so it frees the last package's program and types between packages and while the run goes on
after its last call; the next call opens its project from nothing and parses its files again. `--debug
typed-idle-release=<ms>` changes the wait (a value that is no number leaves 2 s), and 0 never closes the project. A
compiler that loads another project makes a new snapshot and then releases the last one, so it sees every file that
changed, appeared or went away since and still reuses what it parsed of unchanged files. The run's server
(`shared/engine/typed-server/`) sends a job whenever none runs, and each further one only while fewer than the
machine's cores run and the run's memory ledger leases room for its compiler (half the compiler's memory limit); a
call that gets no room runs once room is leased or no other call runs. The run's server and its job lines are in
`docs/internals/presets/typescript.md` (Shared typed server).

The server also keeps three facts of a source file from call to call (`src/typescript/support/kept.rs`): the names it
deprecates, whether it declares a `using`, and which of its exports return a generated value. A file whose size or
modification time differs is read again, and a read that fails is not kept. A tool that rewrites a file during the run
with the same size and puts the old time back is not noticed. The facts of a file are a few names, so they have no
limit and go when the server ends with the run.

A question costs more in the round trip than in the answer, so the checks ask in groups and keep what they learn
(`src/typescript/types/`). The typed lint rules ask for one type at a time; after four such questions about the file
being linted, the engine asks in one question for the types of the nodes rules mostly read: receivers, callees,
arguments, operands, conditions and returned values (`types/ahead.rs`). Up to about 20,000 answers
are kept from file to file. Trees of source files other than the one being linted stay until they take over 32 MB
together, then they are fetched again when needed.

The unused API check resolves an imported name once for each module and name, not once for each importing file
(`typed/unused_api/imports.rs`). Which module a specifier names depends on the folder and extension of the importing
file, so an answer is shared only below the nearest `package.json` or `node_modules`, and imports with attributes
are never shared.

Exit status 3 with `types unavailable: <reason>` on standard error means the compiler cannot answer here (no
binary, a version the engine's tables were not generated from, a project that does not load, a compiler option
TypeScript 7 removed such as `baseUrl` or `moduleResolution: node10`): nitpicker then runs the check with the
JavaScript compiler in its own process. When the engine is off (`NITPICKER_ENGINE=off` or `NITPICKER_TYPED_ENGINE=off`)
or stops in any other way, the checks report nothing and an engine notice instead (docs/internals/presets/java.md, Engine
notices); `NITPICKER_TYPED_ENGINE=required` fails instead when the engine or the compiler is missing or the engine stops
in any other way.

In a JavaScript file TypeScript 7 turns documentation comments into syntax (a parameter's type from `@param`,
a type alias from `@typedef`). The JavaScript compiler's tree has no such nodes, so the tree reader leaves
them out.

Where a union lists the same property in several members, the unused API check reports the declaration that
comes first by file name and position. The two compilers order union members differently, so the check in
nitpicker's own process uses the same rule.

The design facts do not depend on the order a compiler lists things in either: type text has the members of
every union and every object type sorted, and the fields of a type are listed by the file and position of
their declarations. A return type is read from a comment only in a JavaScript file. The engine hands a project
back when a JavaScript file of it has types in documentation comments, or a property is declared by
assignment. The generated project names the type roots of the original one, so `/// <reference types>` lines
find the same packages. It sits in a temporary folder, so unless the original names a `rootDir`, it names the disk's
root: the compiler otherwise reports each source file as outside the project's root folder, hundreds on a large one.

Measured on Grafana, 4 cores (wall, CPU, peak memory of the process tree; findings identical in every row):

| Project                                               | Node check           | Node, only named reads | Engine               | Engine, `--only-named` |
| ----------------------------------------------------- | -------------------- | ---------------------- | -------------------- | ---------------------- |
| Root application, 6,364 production files, 61 findings | 65.0 s, 86 s, 4.4 GB | 43.2 s, 61 s, 3.7 GB   | 26.9 s, 44 s, 4.3 GB | 14.5 s, 29 s, 3.4 GB   |
| `grafana-ui`, 1,185 production files, 58 findings     | 10.2 s, 19 s, 1.0 GB | 6.9 s, 13 s, 0.9 GB    | 4.0 s, 8 s, 0.9 GB   | 1.8 s, 4 s, 0.7 GB     |
| The 15 packages with a tsconfig, 216 findings         | 53.3 s, 101 s        |                        |                      | 10.8 s, 30 s           |

Unused option and unused prop check on the same machine, whole nitpicker call (findings identical):

| Project                                      | Node check           | Through the engine   |
| -------------------------------------------- | -------------------- | -------------------- |
| Root application, 2,378 targets, 17 findings | 49.8 s, 68 s, 3.8 GB | 32.2 s, 48 s, 4.5 GB |
| `grafana-ui`, 331 targets, 9 findings        | 10.0 s, 17 s, 1.0 GB | 6.1 s, 10 s, 1.1 GB  |

Of the 32.2 s, 24.6 s is the engine waiting for the compiler's answers to 275,680 questions.

Nearly all of the engine's time is the compiler computing types, on one thread; a question costs about 10
microseconds on the pipe once its type is known. Types the server computed for diagnostics are not reused for
questions.

The 42 type-aware plugin rules ask 134,885 distinct questions about nodes on `grafana-ui`. The native compiler
gives the same answer as the JavaScript compiler for 132,720 (98.4%); 2,058 differ only in the order of union
members or properties in the type text, or in the escaping of names that start with two underscores; 107
(0.08%) differ in substance (index-signature symbols, the declaration node of a property assigned onto a
function, standard library versions).

### `functional/prefer-immutable-types`

The engine runs eslint-plugin-functional's `prefer-immutable-types` only with the options the domain preset
gives it (`enforcement: "ReadonlyDeep"`, `variables.ignoreInFunctions`), rating types the way is-immutable-type
does from the compiler's answers (`src/typescript/rules/functional/immutable/`), and gives the plugin's
`readonly` suggestion for class properties and parameter properties. A file goes back to the plugin rule when a
type nests type arguments deeper than the plugin wrapper tells apart, when the compiler answers an error type,
when a mapped type renames its keys, or when a mapped property is readonly in only some of the types it maps.

Known differences:

- is-immutable-type lowers the rating of an object that has nothing of its own to walk (only readonly index
  signatures, say) by whatever value the type walked just before it left, often a sibling in a union whose order
  follows type ids. Such an object can come out Mutable or ReadonlyShallow because of an unrelated type, and
  the result changes with the declarations around it. The engine does not read that value, so it reports fewer
  findings there (2 of 9,326 findings on this repository's own files).
- TypeScript 6 and 7 can infer different parameter types for a callback whose context the checker has not
  resolved yet (one parameter of 9,326 findings on this repository's own files); the engine follows TypeScript 7.

## The solver (`src/solver/`)

`decided-condition` asks whether the conditions before a test already decide it, and `shorter-condition`,
`integer-slip` and the near-duplicate proofs ask questions of the same kind. The engine answers them with its own
solver, so no foreign solver has to be built for, or shipped with, the engine targets. The proofs, which
are written in TypeScript, ask through `logic-decide`; `condition-rules` asks it directly.

`solver::facts::solve_facts(conditions, query)` tries a truth table first (`table.rs`), then `solver::decide` when values matter. `decide` gives
"true", "false", "open" or "unreachable", and works in four steps:

1. `formula/encode.rs` gives every node of a term a number, a not-a-number flag and a truth value:
   unknowns by term key (a fresh one per occurrence for calls that may answer differently),
   whole-number marks for sizes, indexes and whole literals, bounds for value models, and "different text,
   different value" for literals. Terms with a fixed bit width (the Java, Kotlin and Go checks) are read as
   described below.
2. `formula/lower.rs` pushes negations down to facts: yes/no unknowns and sums compared with zero. A choice
   inside a sum becomes one case per way it can fall; a product of unknowns becomes an unknown of its own.
3. `search.rs` looks for an assignment of the facts that makes every formula true. Facts a formula forces are
   assigned first, and a branch stops as soon as its numbers cannot be met.
4. `theory/` decides whether numbers exist for the assigned facts, with fractions of big integers, so nothing
   rounds or overflows. Equalities are solved first, between whole numbers the way Euclid finds a common
   divisor (`equalities.rs`); the bounds that are left go to the simplex method, strict bounds as an infinitely
   small step (`simplex.rs`); whole numbers are sharpened to the nearest whole bound and split when the answer
   is a fraction, and "not equal" facts are split to one side (`split.rs`, `integers.rs`).

A product of two unknowns is only known through rules the search adds when the numbers it found break it
(`formula/products.rs`): the sign of the product, the planes through the found point it must lie above or
below, and, for a whole factor, that the product is that many times the other factor.

"true" and "false" are proofs. A step budget ends a search that grows too far, and the answer is then "open".
Steps do not say how long a question is, so its size has a limit of its
own (`solver/work.rs`): the parts of the formula looked at and the terms of the sums handled count against
200,000,000 for each question, over its whole answer. That is far above what any recorded question needs (its proofs
stay under 2,000,000), and it ends a condition of several hundred comparisons after seconds, as "open". It is a count and
not a clock, so an answer is the same on every machine.

### Fixed-width numbers (`formula/vectors/`)

A term with `bits` (and `signed`) is a Java, Kotlin or Go `byte`, `short`, `char`, `int` or `long`, or an unsigned
width. The engine reads it as the whole number its bits stand for, in that width's range, instead of as bits:

- A result that leaves the range (a sum, difference, product, negation, cast, or an operand extended or cut to
  another width) wraps around: `r = x - 2^bits * k` with a fresh whole `k`. Every value carries the least and most
  it can be, so a result that cannot leave the range needs no `k`, and constants are worked out at once.
- Division and remainder round toward zero; a zero divisor gives what the SMT-LIB bit-vector operations give
  (-1 or 1, unsigned all ones; the remainder is the dividend) unless `nonZeroDivisors` rules it out.
- Shift counts are masked to the width; shifts by a constant multiply or divide by a power of two, and an
  unknown count is a choice over the counts it can be.
- `&`, `|` and `^` with a mask of low bits are remainders; anything else is said bit by bit (`a | b` is
  `a + b - (a & b)`). Comparisons extend both sides to at least 32 bits and compare signed when either side is.

An operation on operands it has met before has the result it had then (`vectors/repeated.rs`), so `n % k == 0` asked twice
is one question about one remainder. The operands are compared as they are encoded, so a call that may change its
result is a new operand each time. For two operations of one kind on different operands the bits are first asked with
the fact that equal operands give equal results, then without it; products of plain numbers get it as a rule of the
search (`formula/products.rs`), from its second round on and only for two products for which the numbers just found
break it, because more facts than needed use up its budget.

When some comparison in the question has a decimal in it (`ratio < 1` beside `n % k == 0`), the bits cannot say it, and
an unknown without limits is only tried within 32 bits. If that reading gives no answer, the bits are read once more with
every such comparison free to hold or not (`ruled_out` in `solver/bits/mod.rs`). That allows more than the question does,
so only "cannot hold" is taken from it.

A text has no bits of its own, only a value that differs from every other text. The bits first give each text a fixed
number (`with_numbered_texts` in `solver/bits/numbers.rs`), so no search has to tell 25 texts apart. Numbers found that
way are checked like any others, but "cannot hold" says nothing then: the question goes on to `ruled_out`, and last to
the reading in which the texts are free numbers too, for a text that some comparison holds to a small number.

These definitions hold for every operand, so their facts hold globally. When the search finds numbers whose
products are wrong, each added unknown is worked out again from the values it comes from (`vectors/derived.rs`)
before any further rules are added. A product of two bounded factors also gets the planes through the corners
of its bounds. A search step over many unknowns costs more, so fixed-width questions weigh their steps by the
square of their size over 16 unknowns, from a budget of 20,000 steps. A counterexample gets the same limits: `integer-slip` asks for one at every candidate, not only at a finding.

### Compared with Z3

The checks asked Z3 before the engine had a solver. Its answers were recorded, so the comparison still runs without it.
`cargo test solver::` replays `tests/fixtures/solver/*.jsonl`: the 58 questions the rule's own tests put to Z3
and 960 random ones (seed 2026, a quarter of the open answers kept). Each line also checks the truth
table, `needs_values` and `solve_facts`. `NITPICKER_SOLVER_CORPUS=<file>:<file>` adds more files to the replay.
`explain.jsonl` holds 79 questions that want a counterexample: the replay checks that the engine finds one where Z3
does, proves there is none where Z3 finds none, and names the same unknowns.

| Questions                                                                                       | Count  | Different |
| ----------------------------------------------------------------------------------------------- | ------ | --------- |
| The rule's tests                                                                                | 58     | 0         |
| What the rule asks on Grafana `public/app`, novu `apps/api` and twenty `packages/twenty-server` | 6,029  | 0         |
| Random: real numbers, mixed, many conditions (profiles `real`, `mixed`, `many`; seed 7)         | 10,000 | 0         |
| Random: whole-number sums (`whole`, seed 7)                                                     | 4,000  | 1         |
| Random: one product of two unknowns per question (`product`, seed 7)                            | 4,000  | 0         |
| Random: several nested products per question (`products`, seed 2026)                            | 3,000  | 44        |
| Java and Go facts tests (fixed widths, `java-go-tests.jsonl`)                                   | 118    | 0         |
| Random fixed-width questions (`bits`, seeds 7, 11, 23, 2026; open answers 30% kept)             | 2,400  | 21        |

The answers differ in four kinds of question, and none of the three projects asks any of them.

- Two whole-number unknowns that differ. From `a.length < b.length` the engine knows `a.length + 1 <= b.length`;
  Z3, asked the way the plugin asked it (real numbers marked as whole), spent its whole budget on that
  question, four to six seconds, and left it open. The engine reports such a condition and says nothing
  when the facts before it cannot hold together. `two_sizes_that_differ_are_at_least_one_apart` pins this.
- Nine or more `? :` choices inside one comparison. The engine reads a comparison once for every way its
  choices can fall and stops at 256 ways, leaving the question open; Z3 still answers.
- Several products of unknowns. All 44 are questions Z3 proves and the engine leaves open: products of three
  and four unknowns, or a product whose factors an equality ties together. Z3 is not steady on such questions
  either: it answered one of them differently in two calls in a row, and gave up on another after 31 seconds
  that the engine proves from its sums alone.
- Fixed widths. Four answers differ because Z3 ran out of its resource limit when the corpus was written: asked
  again without a limit, Z3 gives the engine's answer. In the other seventeen the engine says less than Z3:
  sixteen it leaves open and one it calls "false" where the facts cannot hold at all. Z3 decides them by
  reasoning over bits, such as `a * a << 2 == 32` for a `byte` never holding (a product of two unknowns compared
  exactly after a wrap-around), or `&`, `|`, `^` of two unknowns. The engine never answers where Z3 without a
  limit answers differently; two reviews checked about 34,000 more questions against Z3 and against every value
  of small widths. `tests/fixtures/solver/bits.jsonl` keeps 400 of the questions that both answer at once.

## Error Prone checks

`--rules _ErrorProne` runs checks written after Error Prone 2.50.0 (`src/java/errorprone/`): `OperatorPrecedence`,
`UngroupedOverloads`, `MissingBraces`, `EmptyCatch`, `NonFinalStaticField`, `ThrowSpecificExceptions`, `SystemOut`,
`JavaUtilDate`, `StringCaseLocaleUsage`, `MissingOverride`, `ReferenceEquality`, `PrivateConstructorForUtilityClass`
and `InconsistentOverloads`, and the ones added since: `parity/errorprone/ported.json` lists every check. A finding carries the check, the line and column javac reports for it, and the
message; `@SuppressWarnings` with the check name or `all` hides it. `--rules <check>` runs one check.
`--debug errorprone-profile` times every check on every node and prints the checks by total time (CPU of all threads) to stderr when the run ends.

`tests/expected/errorprone.json` holds what Error Prone reported for `tests/fixtures/errorprone`. For a real
project, `parity/errorprone/ErrorProneRun.java` compiles a source list with Error Prone and writes its findings
and the time of each check, and `parity/errorprone/compare.py report.json ep.json [check] [-v]` compares.

`ImmutableEnumChecker` runs only when `com.google.errorprone.annotations.Immutable` is among the classes of the
project, since nitpicker turns the check off in Error Prone when the annotation is out of reach. The fixtures
carry their own copy of the three annotations the check reads; to run Error Prone on them, put an entry whose
path contains `error_prone_annotations` on the class path so `ErrorProneRun` leaves the check on.

`ReferenceEquality`, `BoxedPrimitiveEquality`, `MemorySegmentReferenceEquality`, `OptionalEquality`, `BadInstanceof` and
`EqualsBrokenForNull` read Error Prone's nullness dataflow (the non-trusting `NullnessAnalysis` of Error Prone 2.50.0,
on the Checker Framework's flow graph). `errorprone/flow_nullness/` ports it: the lattice, access paths (locals by
declaration, field chains through `this`, a type name or a local), the transfer rules (null tests, `instanceof`,
dereferences, unboxing, `+` on text, `requireNonNull` and the other tables, `equals`, field initializers of the file,
annotations, AutoValue accessors), the graph Error Prone builds (`assert` both on and off, `switch` guards, an exhaustive
`switch` that never falls out, exceptional edges with the store before the step) and the lub over every node a tree maps
to. Each answer is sure or unsure; a check that needs an unsure answer (or one the graph has no node for) hands the file
back. A call whose declared result is a type variable is answered the way Error Prone's `NullnessQualifierInference`
answers it: when its constraint graph stays empty (the callee, its type variable bounds, the arguments tied to the
result, the receiver and the place the result goes carry no nullness annotation and no literal, `null`, `new` or `this`
that would add a fact) the assumed nullness stands and the answer is sure. A `?:` is typed the way javac types it
(primitive when both arms are numeric or boolean, boxed otherwise) before unboxing is decided. Unsure: a generic result
whose inference may hold a fact, a type-use annotation on the result or a type parameter bound of a class-file method
(javac reads those from class files depending on the JDK), a `?:` whose type the engine cannot tell, a method with a
`try`-with-resources that has `catch` or `finally`, and a path the engine cannot name.
`--debug nullness=<file>` writes the engine's answer for every expression (path, line, start byte, end byte, kind, answer)
to compare with a javac plugin that prints Error Prone's. On Error Prone's own `check_api` and `core` sources,
commons-lang3, Guava and jackson-databind, 399,224 answers were sure and 10,585 unsure; 76 sure answers differ from
Error Prone (a type-pattern `switch` selector after the switch, polymorphic-signature calls and a few others, #3487). A
unicode escape that changes how javac reads the file, or a syntax error, hands `ReferenceEquality` back too.

`IncompatibleArgumentType` infers a type parameter of the called method that `@CompatibleWith` names when the call
gives it explicitly, or when every parameter that mentions it is the bare type variable and the arguments there have
one same standalone type (`null` adds nothing). It hands the file back to Error Prone for other inferences (a nested
mention, varargs, a result or `throws` clause alone, arguments of different types, a generic call or lambda as the
argument, a call inside a class or method that declares type parameters, an annotation inherited from a generic
super method) and for a type parameter of a class that encloses an inner class (it needs the type of the outer instance).

The checks are ports of Error Prone's (Apache-2.0, see `NOTICE` at the root of the repository). The doc comment
parser under them (`doc.rs`, `docparse.rs`, `doctags.rs`, `docref.rs`) is written from the Documentation Comment
Specification for the Standard Doclet. `tests/expected/doctrees.txt` holds the trees javac 21 builds for
`tests/fixtures/doctrees`, printed through the public `com.sun.source.doctree` API by
`parity/errorprone/DocTreeDump.java <source list> <out>` (run from the fixture folder), and a unit test compares
them part by part. `NP_DOC_TREES=<dump of any code base, absolute paths> cargo test --release doc_comments`
compares a whole code base the same way.

Measured on 4 cores against Error Prone running only these checks (findings: same / missed / extra):

| Code base              | Files, lines  | Error Prone wall, CPU, peak | Engine                | Findings      |
| ---------------------- | ------------- | --------------------------- | --------------------- | ------------- |
| Elasticsearch `server` | 5,106, 1,035k | 26.5 s, 75.6 s, 3.4 GB      | 7.8 s, 28.6 s, 0.5 GB | 5,476 / 4 / 0 |
| Nacos                  | 3,118, 548k   | 13.4 s, 42.3 s, 1.5 GB      | 5.5 s, 13.1 s, 0.3 GB | 4,837 / 7 / 7 |
| javaparser-core        | 594, 121k     | 7.8 s, 24.2 s, 0.9 GB       | 1.0 s, 3.5 s, 0.1 GB  | 5,399 / 0 / 6 |
| Guava                  | 610, 183k     | 7.2 s, 22.8 s, 0.8 GB       | 1.1 s, 3.8 s, 0.1 GB  | 198 / 0 / 0   |
| jackson-databind       | 478, 134k     | 5.0 s, 16.0 s, 0.5 GB       | 0.8 s, 2.7 s, 0.1 GB  | 1,130 / 0 / 0 |
| commons-lang           | 264, 106k     | 3.3 s, 10.6 s, 0.4 GB       | 0.5 s, 1.5 s, 0.1 GB  | 302 / 0 / 0   |
| MyBatis                | 393, 40k      | 3.3 s, 10.6 s, 0.4 GB       | 0.3 s, 0.9 s, 0.1 GB  | 155 / 0 / 0   |

`--release <n>` gives the Java release the sources are compiled for. When it is older than the JDK, the type
index reads the library of that release from the JDK's `lib/ct.sym`, as javac does, so a `List` method added in
Java 21 is not there for code compiled with `--release 17`. With it (javaparser-core is built for 17) the seven
code bases give the same findings as Error Prone; the differences in the table were type questions closed since
it was measured.

### Error Prone next to annotation processors that only add files

Most annotation processors (AutoValue, MapStruct, Dagger, Immutables, JMH, metamodel generators) only write new
files, so a source set that runs them keeps its checks on the engine. The Java run lists the sources the build's
processors wrote (`--processor-output=` in the arguments file) after the source set's own and sets
`--errorprone-context-roots` to their folders: the engine types code against them and reports nothing there. Error Prone
checks such as `AutoValueConstructorOrderChecker` need them, since class files keep no parameter names.

With `--errorprone-audit-classes` (the build's class folders), the engine compares every class of the source, local and
anonymous ones by javac's numbering (`Outer$1`, `Outer$1Local`), with its class file
(`src/java/errorprone/processor_audit.rs`): fields by name and `static`, methods by name, parameter count and
`static`, constructors by count and member classes by name, leaving out what javac adds itself (synthetic and bridge
members, default constructors, enum and record members). Then the class's superclass, interfaces and access, each
member's erased types against the type index, its access bits and the annotations javac kept, added or dropped
(`processor_shapes.rs`; a dropped one only when the index knows the annotation type's retention, from a class file or
its source), each annotation's element values and the count of a repeated one, parameter annotations, type-use
annotations, `transient`, the `throws` clause and a literal constant value (`processor_values.rs`; a value the engine
cannot fold, such as a constant expression, is not compared); a type the index could not resolve compares by its
written name, an annotation written once accounts for one class-file annotation only, and a repeated annotation
compares by its container. A class file beside the file's classes that none
of them accounts for, other than javac's synthetic helpers, counts too. A difference, or a class without a class
file, is a `_Rewritten` row; the source set then goes whole to Error Prone and the log names the class and member.
A Java run does not compare Lombok source sets (see below: they run with `--lombok --classes`), but the comparison
itself accepts what Lombok writes: members and member classes marked `@lombok.Generated` are accounted for, and where
`@UtilityClass`, `@Value` or `@FieldDefaults` apply the class file decides `static`, `final` and field access (#2583).
Not compared: code, constant values that are not literals, and the constructors of local and anonymous classes (javac
adds the captured variables to them). `tests/errorprone_processors.rs` holds an AutoValue and MapStruct project with
Error Prone's rows, Java
shapes javac adds members to, the Lombok fixture the comparison flags and class files compiled from a changed copy
of their source (`errorprone-processors-shapes`); the Lombok fixture passes the comparison with no row.

### Auditing call resolution (`--audit-calls`)

A development mode that cross-checks the engine's type answers without Error Prone. `--audit-calls <class dirs>` (a file
or a list, one per line or `:`-separated (`;` on Windows), like `--classes`) runs only the `_CallAudit` rule: for
every method call in a source file it compares the method the engine resolves with the invoke instructions
(`invokevirtual`, `invokespecial`, `invokestatic`, `invokeinterface`) javac wrote on the same line of the file's class
files (javac puts a call at its opening parenthesis).
Methods match by name and erased descriptor; owners are not compared, since javac writes the qualifying type and the
engine the declaring one, and a `MethodHandle` or `VarHandle` call matches by name. A row is a call that differs, that
the engine left unresolved or that has no instruction on its line, or a file with no class file; the report also gets
`callAudit` with `compared`, `matched`, `differ`, `unresolved` and `unmatched`. Constructors, method references and
`invokedynamic` are not audited. `tests/call_audit.rs` runs it over `tests/fixtures/call-audit`, compiled with
`javac --release 17` together with `call-audit-context` (not given to the engine) into `call-audit-classes`.

### Error Prone on code Lombok rewrote

Error Prone sees the tree after Lombok has rewritten it. Its findings positioned only on code Lombok generated are
known differences, which the engine never reports: nobody can fix them, and checks that scan a whole class or
file get past the `@SuppressWarnings("all")` Lombok puts on what it writes (the maintainers decided this in #2585).
A finding is inside generated code when only trees a plain parse of the file does not give sit at its position
(`parity/errorprone/ErrorProneRun.java` marks it `generated`; `shared` when a written tree has its preferred
position there too, which the comparison keeps). Lombok places what it writes at the annotation or field that asks
for it, so while Error Prone checks a file, the runner gives each member Lombok added and marked
(`@lombok.Generated` or `@SuppressWarnings("all")`) a position of its own, a whitespace offset, and puts the member's
own position back afterwards: a finding on such a member is inside generated code even where it shares a position
with a written field, and NullAway's findings on it stay at the member's own position (#2819). The member's start
stays where it was and counts as generated (Error Prone reports a copied doc comment there), and trees inside a
member marked `@SuppressWarnings("all")` do not count. Both runners share this code
(`GeneratedCode.record`); a finding on a written Lombok annotation at a generated member's start (none in
the corpus) still counts as generated. The kinds; the
first three are in `tests/fixtures/errorprone-lombok` (`tests/errorprone_lombok.rs`), the others were seen only in
the corpus below:

- `UnnecessarySemicolon` on a Lombok annotation, once per member it writes: the check reads the tokens between a
  generated member, which sits at the annotation, and the next one, and finds the fields' semicolons.
- `UnnecessarilyFullyQualified` on names Lombok writes in full (`java.lang.Object`, `lombok.Builder.Default`).
- `RedundantNullCheck` on the null check Lombok's `@NonNull` writes into a method that has a non-null parameter.
- Rarer, on Lombok's own test sources: `MultiVariableDeclaration` and `EmptyBlockTag` in builders and accessors
  Lombok copies doc comments to, `SynchronizeOnNonFinalField` on `@Synchronized` locks, `ExplicitArrayForVarargs`
  on `@ExtensionMethod` calls, `ReferenceEquality` and `SuppressWarningsWithoutExplanation` in generated `equals`.

With the build's class directories (`--classes`), the engine reads what Lombok wrote from the class files javac
made (`src/java/types/compiled.rs`): the methods and fields marked `@lombok.Generated`, the member classes Lombok
wrote whole (builders, with all their methods), the calls and field accesses in that code, and the modifiers it
changed (`@UtilityClass` makes members static). The type index gets the written methods and classes
(`src/java/types/compiled_members.rs`) and the fields Lombok wrote, such as the logger of every Lombok log annotation
(`@Log`, `@Log4j2`, `@CommonsLog`, ...), typed from the class file, so a call on `log` resolves, and a call to a
builder setter Lombok wrote resolves; Error Prone checks
count written members (`src/java/errorprone/compiled.rs`): a class whose only member is a Lombok logger is a
utility class, a private method that only a generated `toString` or delegate calls is used, a member class
`@UtilityClass` made static is not reported by `ClassCanBeStatic`, and a `this` inside a member class's
generated code keeps the class around it from being static, as in Error Prone. `tests/fixtures/errorprone-lombok-members`
comes with its class files. Without class files these differences stay (#2583).

Lombok also rewrites code the programmer wrote, and Error Prone checks the rewritten statements. The engine models
these rewrites (#2723, #2934, #2935, #2936); `tests/fixtures/errorprone-lombok-modelled` (with its class files) has Error
Prone's rows for them:

- Doc comments on fields Lombok writes a getter, setter, wither or builder setter from
  (`src/java/errorprone/lombok_javadoc.rs`). Lombok copies the comment to the accessor and strips the field's own:
  sections such as `--- GETTER ---`, then `@return` lines for a getter and `@param` lines for the setter kinds, unless
  the accessor took its text from a section; the new comment reports every position at the start of the field. Which
  accessors Lombok wrote comes from the class files (methods marked `@lombok.Generated`), so one it skipped because
  the class already has it changes nothing. When the field's first modifier is a field-level `@Getter`, `@Setter`,
  `@With`, `@Wither` or `@WithBy` that wrote its accessor, Lombok removes it and Error Prone reports nothing on the
  comment, so the engine's Javadoc checks skip it too (#4377). One that wrote nothing (`AccessLevel.NONE`, or a
  `@Setter` on a final field) stays, and the comment is reported at the start of the field.
- The null check `@NonNull` writes at the start of a method for each annotated parameter of a reference type (varargs
  included), after a `this(...)` or `super(...)` call, unless the leading statements already check it
  (`lombok_nonnull.rs`): `AlreadyChecked` then knows the parameter is not null in the rest of the method. With
  `lombok.nonNull.exceptionType` set to `JDK`, `Guava` or `Assertion` the check is a call or an `assert`, which
  `AlreadyChecked` does not take as a check, so nothing changes. On a record component the check goes into the
  canonical constructor Lombok writes with `@SuppressWarnings("all")`, which `InconsistentOverloads` then skips.
- `val` with modifiers or annotations: Lombok adds a `@val` annotation after the modifiers, written where the type
  was, so `AnnotationPosition` reports it after `final` (`annotated.rs`). Error Prone crashes in `AnnotationPosition`
  on a `val` without modifiers, so a Java run switches the check off for that compile (`_Crash` rows, #3210).
- The initializer `@Builder.Default` moves into a static method Lombok writes with `@SuppressWarnings("all")`:
  nothing inside it is reported.
- `@SneakyThrows` puts the body (after a `this(...)` or `super(...)` call) in a `try` with a `catch` per listed
  exception that throws `Lombok.sneakyThrow($ex)` (`lombok_wrapping.rs`): what the body throws, as
  `CheckedExceptionNotThrown` and `InterruptedExceptionSwallowed` count it, loses what the catches take and gains a
  `RuntimeException`. Findings on the generated `catch` sit at the annotation, inside generated code. The first
  listed `catch` takes an `AssertionError` when it is `Throwable`, `Error` or `AssertionError`, so
  `AssertionFailureIgnored` reports JUnit assertions in the body, and `ReturnValueIgnored` counts a call before
  `fail()` as tested for an exception. Error Prone crashes building the fix for a `fail()` that ends such a body
  (`_Crash` row).
- `@Cleanup` puts the rest of the block in a `try` whose `finally` calls `close` (or the named method) on the
  variable: what that method throws counts as thrown for `CheckedExceptionNotThrown`, a stream closed that way is
  not reported by `StreamResourceLeak`, and `LockNotBeforeTry` sees the statements after the declaration as a block
  of their own inside that `try`.
- `@Synchronized` and `@Locked` (`.Read`, `.Write`) wrap the body in a `synchronized` block or lock calls on a field
  (`src/java/types/lombok_locks.rs`): the type index gets the `$lock` or `$LOCK` field Lombok adds when the class
  has none, and `GuardedBy` holds that lock in the body.

Two `lombok.config` keys decide these, read as Lombok reads them from the source file's folder upwards
(`lombok_config.rs`): `lombok.nonNull.exceptionType` (only the throwing kinds are modelled) and
`lombok.addSuppressWarnings`. The rest is not modelled; with `--lombok` the engine lists each place as a
`_LombokRewrite` row whose message names the feature (`src/java/errorprone/lombok_rewrites.rs`), so a run can leave
that file to Error Prone instead of guessing (#2584):

- `NonNull` in a type-use position (`String @NonNull []`), or on a component of a record that writes its canonical
  constructor: Error Prone keeps findings on the check Lombok writes there, at the position of the written annotation
  (#2819). Also any `NonNull` in a file that writes the class of the configured `JDK` or `Guava` check by its full
  name: Error Prone's `UnnecessarilyFullyQualified` fix then rewrites the generated calls too.
- `ExtensionMethod` and `Helper`: calls rewritten to static calls or to a helper instance.
- `Getter(lazy)`: the field's initializer moved into a generated method.
- `Builder.Default` where the move is not modelled: a static field, several declarators, no `@Builder` or
  `@SuperBuilder` on the class, or `lombok.addSuppressWarnings = false`.
- `onX`: an `onMethod`, `onParam` or `onConstructor` argument, which Lombok takes off the annotation.
- `var`: a Lombok `var` local with modifiers or annotations (Java 10 and later read `var` as Java's own).
- `Javadoc`: a documented field that gets accessors when the engine cannot tell which: no class files, several
  declarators, accessor names a configured prefix changed, or clean-ups whose result depends on their order. Static
  fields, and fields Lombok's class-level annotations skip, are left alone: names starting with `$`, final fields for
  `@Setter`, and initialized final fields for `@With` and `@Builder`.

`tests/fixtures/errorprone-lombok-rewrites` uses each of them, also through on-demand and static imports.

Some Error Prone checks crash on code Lombok writes, and a Java run then turns the check off and compiles the whole
source set again, so the check reports nothing anywhere in that set (#3210). With `--lombok` the engine lists such a
file with a `_Crash` row whose message names the checks (`src/java/errorprone/lombok_crashes.rs`); a run sends the file
to Error Prone with those checks, where they crash the same way and the crash is reported as in a run without the
engine, and drops the engine's findings of those checks in the whole source set. Measured with Error Prone 2.50.0
and Lombok 1.18.30 to 1.18.46:

- `AnnotationPosition` on a `val` local (also a `for` variable or a resource) written without a modifier or annotation.
- `StringConcatToTextBlock`, from Java 15 on, on the message of a null check Lombok writes for `@NonNull`: a parameter
  of a written method or constructor (any `lombok.nonNull.exceptionType`), a component of a record that writes its
  canonical constructor, and under `lombok.addSuppressWarnings = false` any `@NonNull` field or record component
  (that pass has the check off).
- `UnnecessarilyFullyQualified` on `@lombok.Builder` written with its package, on a class, constructor or method.

`tests/fixtures/errorprone-lombok-crashes` holds each case and the forms that do not crash.

`parity/errorprone/lombok/corpus.sh <work folder> <Lombok version>...` compares the engine with Error Prone on
Lombok's own transformation test sources (`test/transform/resource/before`, fetched with the release, not kept
here): each file compiled alone with javac 21, its `//CONF:` lines as a `lombok.config` (its `//version`
lines are not followed: a file that does not compile on 21 is counted as such), Lombok on the processor
path, the libraries of Lombok's own tests and its stubs on the class path, and Error Prone with the preset's
`checks.json` (NullAway off; `NULLAWAY=1` runs it too, with each file without a package statement moved into package
`corpus` on its first line so NullAway checks it). A check that crashes is switched off and the file compiled
again, as Java runs do; the engine's findings of that check are then not compared in that file. Files with a
`_LombokRewrite` row are counted per feature and not compared, since a run leaves them to Error Prone.
It prints a table per version: files compared, findings the same, only from Error Prone, only from the engine,
with another sentence, and inside generated code; `ONLY=<file pattern>` runs part of the files. Real runs read the
Lombok version from the `Lombok-Version` line of the jar's manifest and keep a source set on Error Prone with
the reason in the log when the version is outside the range compared (`TESTED_LOMBOK` in
`languages/java/builds/spotbugs/processors/processor-whole.mts`). A Java run moves a Lombok source set's checks to the
engine when its Lombok version is in that range, Lombok is the only processor that changes code (processors that only
write files, such as MapStruct, may sit next to it), and the sources' `lombok.config` files mark what Lombok writes
(`@lombok.Generated`). The engine then runs with `--lombok --classes <the module's class directories>` and without
`--errorprone-audit-classes`, and a file with a `_LombokRewrite` row is handed back for every check the engine ran: it
is named in the run's notes with those checks, and goes to a narrowed Error Prone run only when another check starts one
(see "When Error Prone starts" in `docs/java-preset/error-prone-and-nullaway.md`). NullAway runs on the engine too
(#2932): the class files give it the constructors Lombok wrote, which fields each stores, and the nullness annotations
Lombok copied onto accessors and builder setters. Java runs keep NullAway's findings inside generated code, since a
field a generated constructor leaves without a value is fixed in written code, so the engine reports those at the
annotation that asked for the constructor (the line javac gives it);
where two such annotations share that line the file goes back to Error Prone for NullAway. A Lombok set
next to a processor that may rewrite classes, or under a `lombok.config` that does not mark generated code, still
compiles whole on Error Prone with the reason in the log.

Measured on 2026-12-03 with the class files, the modelled rewrites and the rewrite rows (#2583, #2584, #2723; all
ported checks, NullAway off; findings same / only Error Prone / only engine / other sentence). The findings only from
Error Prone sit on a class annotation at the start of a file without a package statement, except one
`NonCanonicalType` that does not depend on Lombok; the one finding only from the engine is a `NonCanonicalType` on
`a.new B(s) {}`, also not Lombok's (#2724); the other sentences are Error Prone fixes printed from
positions Lombok moved. Modelling doc comments, `@NonNull` checks and `@Builder.Default` moved 28 files from Error
Prone to the engine in each version (85 to 57 left).

| Lombok  | Compared | Left to Error Prone | Do not compile alone | Identical | Findings           | Inside generated code |
| ------- | -------: | ------------------: | -------------------: | --------: | ------------------ | --------------------: |
| 1.18.38 |      300 |                  57 |                   61 |       261 | 1420 / 61 / 1 / 10 |                   716 |
| 1.18.40 |      301 |                  57 |                   61 |       261 | 1425 / 62 / 1 / 10 |                   717 |
| 1.18.46 |      316 |                  57 |                   61 |       274 | 1531 / 66 / 1 / 12 |                   727 |
| 1.18.48 |      319 |                  57 |                   63 |       274 | 1528 / 70 / 1 / 12 |                   727 |

Measured on 2026-12-08 with NullAway on (`NULLAWAY=1`, Lombok 1.18.46): 322 files compared, 49 left to Error Prone
(57 before `val` and the other `@NonNull` forms were modelled), 301 identical; NullAway has no difference, its 15
findings at constructors Lombok wrote included.

Lombok before 1.18.38 differs in two ways, both handled since 2026-12-10 (#2933), so the range compared
(`TESTED_LOMBOK`) starts at 1.18.30. Java runs pass the version to the engine (`--lombok-version`, from the
`Lombok-Version` line of the jar's manifest):

- It copies an annotation onto the members it writes (accessors, constructor, `with` and builder parameters) with
  the annotation's own name and arguments, and gives them the written member's position, so Error Prone reads a
  qualified name there at the position of the last member written with it: inside generated code, or on a written
  name that shares it. A file with a qualified name in an annotation Lombok may copy (on a field, a record component,
  a parameter of a `@Builder` method or constructor, or on a `@Jacksonized` class; Lombok's own annotations other than
  `@NonNull` are not copied) goes back to Error Prone for `UnnecessarilyFullyQualified`.
- It makes a member `@UtilityClass` static by its modifier only: the class keeps its outer instance, which the
  constructor Lombok wrote takes in the class file. `ClassCanBeStatic` reports it, without a fix, as Error Prone does.

`tests/fixtures/errorprone-lombok-shared` (class files written with Lombok 1.18.36) holds both. Measured on 2026-12-10
with NullAway on (`NULLAWAY=1`; below 1.18.34 the corpus adds `lombok.addLombokGeneratedAnnotation = true`, as Java
runs need it there):

| Lombok  | Compared | Left to Error Prone | Do not compile alone | Identical | Findings          |
| ------- | -------: | ------------------: | -------------------: | --------: | ----------------- |
| 1.18.30 |      305 |                  35 |                   56 |       294 | 1587 / 0 / 0 / 14 |
| 1.18.32 |      315 |                  35 |                   60 |       304 | 1640 / 0 / 0 / 14 |
| 1.18.34 |      319 |                  36 |                   60 |       308 | 1649 / 0 / 0 / 14 |
| 1.18.36 |      320 |                  36 |                   61 |       309 | 1651 / 0 / 0 / 14 |

The other sentences are the fix texts of #3293, as with 1.18.46. Error Prone's rows are the same for 1.18.30 and
1.18.32.

Error Prone's own rows on the files that compile alone in all versions (rewrite rows aside) are the same for 1.18.40
and 1.18.42 and for 1.18.44 and 1.18.46 (measured 2026-11-27), so those two are not run again; each other step changes
some (16 files from 1.18.36 to 1.18.38, 32 files, most of them `@SuperBuilder`, from 1.18.46 to 1.18.48).

## SpotBugs patterns

`--rules _SpotBugs` runs bug patterns rebuilt after SpotBugs 4.9.8 (`src/java/spotbugs/`). SpotBugs is LGPL: each
pattern is rebuilt from its documented meaning and from what SpotBugs reports on test code written for the
purpose, and its source is not read. A finding carries the SpotBugs pattern name, line and message;
`@SuppressFBWarnings` hides it, as below. `--rules <pattern,...>` runs some (`--spotbugs-only` narrows `_SpotBugs`).

### Suppression

`src/java/spotbugs/suppression/` reads the annotation as SpotBugs does. Without a `value`, or with `{}`, it hides
every pattern. A value hides the pattern it starts, so `HSM_` and `H` both hide `HSM_HIDING_METHOD`, and the pattern
whose abbreviation (`HSM`) or category (`CORRECTNESS`) it is, in any case (`names.txt`). With `matchType` `EXACT`
a value is a whole name, abbreviation or category in the same case, and with `REGEX` a regular expression one of the
three matches whole. The deprecated `edu.umd.cs.findbugs.annotations.SuppressWarnings` reads the same, written in
full or imported by name. A constant the engine cannot resolve hides every pattern, and any other expression it cannot
fold hides none. A `REGEX` value is read with `fancy-regex`, so Java's own constructs (`\Q`, `\h`,
`\p{javaUpperCase}`, a comment under `(?x)`) and POSIX-like brackets can read differently.

An annotation hides the findings inside its declaration. On a member or local class it also reaches the classes of
the file whose binary name starts with that class's name: `Outer$Item` covers `Outer$Items`. A method or constructor
annotation hides `SS_SHOULD_BE_STATIC`, the `MS_*` and `PA_*` field patterns and
`SE_COMPARATOR_SHOULD_BE_SERIALIZABLE` for the whole class, with the same reach. #4919 lists the declarations the engine does not yet treat as SpotBugs does.

Known upstream bug: SpotBugs 4.9.8 throws on a `REGEX` value Java cannot compile and loses findings. The engine reports the finding (`tests/spotbugs_suppression.rs`).

### Known differences from SpotBugs

The maintainers decided in #3900 to harden patterns against false positives even where the result then differs from
SpotBugs. `--spotbugs-exact` turns these off, so `tests/spotbugs.rs` still compares the rebuilt patterns with what
SpotBugs reports; `tests/spotbugs_false_positives.rs` and `tests/spotbugs_resource_false_positives.rs` hold a
fixture and a still-reported twin for each.

- `THROWS_METHOD_THROWS_CLAUSE_BASIC_EXCEPTION` and `_THROWABLE` (#4198): not reported for an `@Override` method,
  Spring Retry's `@Recover`, or an `@Around` advice that calls `proceed()` (`tests/spotbugs_contract_throws.rs`).
- `UWF_*` and `NP_UNWRITTEN_*` (`src/java/spotbugs/attributes/filled.rs`): a field counts as set when its name, as a
  literal or a constant, is handed to a lookup by name (`newUpdater`, `findVarHandle`, `getDeclaredField`, a call that
  also gets a class literal, a static `writeField` or `setField`); when generated code (`--spotbugs-context-roots`) or
  a class file in a folder on the class path, such as Kotlin's, stores into it; and when its class has an annotation of
  JPA, JAXB, Jackson, Spring Data, picocli or `@ConfigurationProperties`, or is read by a Gson or Jackson mapper
  (`tests/spotbugs_unset_fields.rs`).
- `DM_DEFAULT_ENCODING` (#5139): `getBytes()` on a 7-bit ASCII compile-time constant, and a `String` built straight
  from those bytes, are not reported, as by `errorprone/DefaultCharset` (`tests/spotbugs_default_encoding.rs`).
- `REDOS` (#4047): a pattern is dropped only on closed evidence that it runs in linear time, all four of: it is
  built from constructs both engines read alike (`src/java/spotbugs/taint/alike.rs`); it is strongly
  one-unambiguous, every input having one derivation per match (`shape.rs` states the claim and checks each
  construct): its Glushkov position automaton is deterministic, no follow edge is reached in two ways (which rules
  out a repetition directly around another, such as `(a+)+`), and no sub-expression matches empty in two ways
  (`(?:y?)?`, `(?:|)`); a counted repetition with a variable count sits on one atom outside every repeated group,
  and a repeated group whose body can be empty, a lazy or possessive quantifier, lookaround or a
  backreference leaves it undecided; as in `(#[0-9]+;)*` and `(?::[A-F]+)*`; the site is anchored, a
  `matches` call or a pattern starting with `^`, so a `find()` cannot retry from every start; and
  `regexp/no-super-linear-backtracking` (the check behind `BacktrackingRegex`) finds no trade within one attempt.
  Anything short of that keeps FindSecBugs' verdict. `text.matches(p)`, `text` a parameter or local nothing
  reassigns, after a check that caps `text.length()` or `text.getBytes(..).length` at 256 or less on every path
  (the left side of `&&` or `||`, the `if` or `else` around the call, an earlier `if` that returns or throws),
  placed after `text`'s declaration, is reported at priority 3 when `shape.rs` proves the pattern linear (one the
  other conditions still keep, such as one with a character past ASCII); without that proof a cap bounds nothing, as
  an exponential pattern behind 64 characters still runs for seconds. A line keeps its most urgent call. The message
  says the time grows at least polynomially with the input length and asks for a cap.
  `tests/redos_false_positives.rs` holds the cases.
- `OS_OPEN_STREAM` (#4280): a stream handed to `super(...)` or `this(...)` belongs to that constructor. One that
  neither keeps nor closes it is missed; PMD's `UnclosedInlineResource` draws the same line (#4083).
- `VA_FORMAT_STRING_USES_NEWLINE` (#4255): not reported when the formatted string is handed to `Files.writeString`,
  `Files.write` or a `Writer` that is not a `PrintWriter`, `StringWriter` or `CharArrayWriter`, directly, joined with
  `+` or through `getBytes`: generated files need `\n` on every platform. Held in a variable first, it is reported.
- `DLS_DEAD_LOCAL_STORE` (#4190): a binding of a record pattern nothing reads is not reported; the pattern has to
  name every component. A later store into the binding that nothing reads still is.
- `NP_NULL_ON_SOME_PATH` (#4171): not reported where the `if` / `else if` chain around the dereference cannot be
  taken with the variable null, as long as each condition is made of null tests, boolean variables, record accessors
  and `has...()` methods of classes outside the run's sources and the JDK, on variables nothing in the chain assigns.
- `NP_NULL_ON_SOME_PATH` (#4079), `NP_NULL_PARAM_DEREF` (#4080): not reported where the null comes only from a test of
  a parameter that nothing assigns and no caller hands null to: one marked never null for SpotBugs (itself or by a
  default), or one of a private method without annotations a framework calls it by, when every call in the file hands
  over `this`, a new object, a string literal, or a local the caller already dereferenced on every way to the call.
  A framework hook that never gets null needs the mark, such as `@Nonnull`.
- `NP_BOOLEAN_RETURN_NULL` (#4166): priority 3 (a SARIF note, which does not fail a run) when the method's `@return`
  names null as a result or it is marked `@Nullable` or `@CheckForNull`, unless a call in the same file uses the
  result as anything but an object. Callers in other files are not looked at.
- `CT_CONSTRUCTOR_THROW` (#3880): a class whose declared constructors are all private, and that has no Lombok
  annotation writing one, is not reported unless a class or anonymous class of the same file extends it: nothing
  else can subclass it to catch the half-built object.
- `PREDICTABLE_RANDOM` (#3872): `new Random(seed)` with a literal or constant seed is never reported, and another
  generator only where its numbers may become a secret: the statement, method or class around it, or around a use
  of the variable it or its number is stored in, names a token, password, secret, salt, nonce, key, session, OTP,
  code, CSRF value, UUID, id, PIN, reset, invite, JWT or challenge (`generateOTPCode`, `apiKey` and `apikey` all
  count). Jitter, sampling, benchmarks and test data are left alone, as the pattern's own message allows.
- `PREDICTABLE_RANDOM` (#4194): nor where every number drawn from the generator only picks a server, an index into
  a collection whose name ends in servers, nodes, hosts, instances, replicas and the like, or draws a sample compared with a
  rate or probability. A field other files can read is not judged this way.
  `tests/spotbugs_security_false_positives.rs` holds the cases of this and the next two.
- `UNSAFE_HASH_EQUALS` (#4225): a comparison with a member of a manifest or of metadata, directly or through a
  local, is not reported unless a side or the method names a secret (password, token, key, signature, HMAC, code
  and the like) or the holder is a repository, service or store.
- `THROWS_METHOD_THROWS_RUNTIMEEXCEPTION` (#4203): a `throw` of the parameter of an enclosing `catch` that nothing
  assigns is not reported: the method only passes on what was thrown.
- `RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT` (#3862): an abstract method of a public or protected interface or
  abstract class that is not sealed, nested only in such types, is an extension point, so a call on it is never
  taken as free of side effects because the only implementation the run has is pure.
- `PATH_TRAVERSAL_IN`, `URLCONNECTION_SSRF_FD` (#3805): reported only for a value the taint model marks as input
  (a request parameter, header, cookie or body, and the other sources it lists); FindSecBugs reports a value of
  unknown origin (a parameter, field or configuration value) at medium priority too. A string joined with `+` from
  such input stays input, where FindSecBugs takes it for unknown.
- `EI_EXPOSE_REP`, `EI_EXPOSE_REP2`, `MS_EXPOSE_REP` (#3781): only a value the caller could copy counts as
  mutable: arrays, JDK classes with setters and the JDK's collections and maps (not throwables, threads, futures,
  executors, streams or `InetAddress`), a library's or the project's collections and maps, and another class
  outside the JDK that is not an interface and offers a copy route (a public copy constructor, `clone()`, `copy()`
  or `copyOf`). Services, entities and nested configuration beans are shared on purpose.
- `EI_EXPOSE_REP` (#4227): `Collections.unmodifiableCollection` and the sequenced unmodifiable views count as values
  nobody can change, as `List.copyOf` and `unmodifiableList` already do.
- `EI_EXPOSE_REP2`, `EI_EXPOSE_STATIC_REP2` (#4235): a stored `java.util.concurrent` handle is not reported (atomics, locks, latches,
  barriers, semaphores, phasers, exchangers, executors, blocking and concurrent queues): it is passed in to be
  shared, and a copy would coordinate nothing.
- `EI_EXPOSE_REP`, `EI_EXPOSE_REP2` on records (#4126): a component whose implicit or compact canonical constructor
  keeps the caller's object is reported once, as `EI_EXPOSE_REP2`. Not reported when every construction of the
  record in the run (`new`, and `this(...)` inside it) passes an object the caller no longer holds: one made in
  place, copied, deserialised, or a local that is only filled and looped over before the construction and never
  used after it. A `::new` reference, or a record the run never constructs, is reported. Constructions the run does
  not read as Java are not seen: a library consumer's, another module's and Kotlin code. A record with an explicit
  canonical constructor or accessor keeps the two findings.
- `RC_REF_COMPARISON`, `RC_REF_COMPARISON_BAD_PRACTICE_BOOLEAN` (#4076, #4082): a comparison Error Prone's
  `BoxedPrimitiveEquality` and `ReferenceEquality` leave alone is not reported either, through the decision they
  share (`equality_skipped`): `Boolean.TRUE` or `Boolean.FALSE` against a value that can only be one of them, two
  values that can only be cached boxes, `==` OR'ed with a value test of the same pair (behind null tests of the pair
  at most), and the branch where one of two locals is null. `tests/errorprone_value_false_positives.rs` holds the
  fixture; a deserialized `Boolean`, a `new Boolean` local, two large boxes and boxes reassigned through parentheses
  are the still-reported twins.
- `EQ_DOESNT_OVERRIDE_EQUALS` (#4044): judged from the source of the class that declares the inherited `equals`,
  read closed: every field it reads is one of that class's own, directly or through a getter that only returns
  it, and every other call resolves to a JDK comparison (`equals(Object)` on a value, `Object.getClass`,
  `Class.isAssignableFrom`, `Objects.equals`/`deepEquals`, `Arrays.equals`/`deepEquals`, a boxed type's
  `compare`). Not reported then: an `@Entity`, `@MappedSuperclass` or `@Embeddable` class (javax or jakarta)
  whose `equals` a mapped class declares and compares only `@Id` or `@EmbeddedId` fields; and a class whose
  `equals` tests `getClass()` of the receiver against the argument's and keeps a closed key apart from a field of
  its own state. The key is closed when every compared field is private or final, of a primitive, boxed or
  `String` type, initialised by nothing or a literal, and written only with `=` from a literal or from a parameter
  its method uses nowhere else; a left-out field holds state when it is private or final and written the same way.
  Any other write to a compared field (compound, `++`, an expression, a call, a field or a local, inside a lambda or
  a nested class) keeps the finding. Neither shape applies when the reported class, or a class between it and the
  declaring one, declares its own `hashCode()`. A field written in `hashCode()` or `toString()` (a cache) does not
  count; any other field left out, one never written in the class among them, keeps the finding, as do a class read
  only from a class file, a value `equals` on a mapped base, a `super.equals` call, a project method named like a
  JDK comparison, or any other call.
- `EQ_DOESNT_OVERRIDE_EQUALS` (#4239, #4044): nor when every added instance field is `final` and set to a
  compile-time constant where it is declared, or, in an `@Entity` or `@MappedSuperclass` inheriting from one, is a
  `@ManyToOne`, a `@OneToOne(mappedBy = ...)` or a JPA `@Transient` field.
- `EC_UNRELATED_TYPES_USING_POINTER_EQUALITY` (#4223): not reported when the declared types are an interface and an
  enum or final class that does not implement it. javac refuses that comparison, so the run's class path holds
  another version of one of them than the sources were compiled against.
- `AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE`, `AT_STALE_THREAD_WRITE_OF_PRIMITIVE`, `AT_NONATOMIC_64BIT_PRIMITIVE`
  (#4057, #4058): a read does not count against a write when both run under one job entry, `run()` of a
  `Runnable` (a `Thread` is one), `call()` of a `Callable` or `doJob()`/`doJobWithResult()` of a Play `Job`, found by
  type, and nothing else can touch the field:
  - the entry itself or private methods only it calls, which no other code of the top-level class names;
  - no code of the top-level class calls the entry directly, on the class, a supertype or an unresolved receiver
    (not `super`), since that runs it on the caller's thread too;
  - the job class holds no lambda, method reference, anonymous class or local class, which may run elsewhere;
  - no class of the file extends the job class, which could call its `run()` through `super`;
  - the field is a private instance field (a static one is shared by every job instance, each on its own thread),
    and the top-level class names it nowhere but bare or on `this` in the job class itself. A package-private field
    counts too when no class of the run extends the job class and no other top-level class of its
    file or package takes a field of that name from the job class or from an object of unknown type
    (`entries/package_uses.rs`).

  The rest of the file is read once per top-level class, and only for a class that has a job entry.

  Any other public method of a shared object may run on several threads, so it still counts. Missed on purpose:
  one job instance handed to several threads at once. A field read by a public getter is still reported, since the
  analyzer cannot see which thread calls it.

  A read of an instance field through a local the method set to `new` of the class itself (`copy.done` after
  `copy.doJob()`) does not count either: it can only see that thread's own write. The local is used for nothing but
  its fields and the class's own methods, and the class never lets an instance out (no `this` other than as the object
  of a field or call or in `this(...)`, no lambda, method reference, inner, anonymous or local class, no unqualified,
  `this` or `super` call to anything but its own or a static method). Missed on purpose: a superclass whose
  constructor hands the new object to another thread.

By default a run whose module the engine covers starts no SpotBugs at all, even though some detectors are not
rebuilt yet (#4499): the engine's patterns are the SpotBugs findings, and the patterns of the detectors in
`languages/java/builds/spotbugs/detectors/spotbugs-left.json` are no longer reported. On Spring Boot that JVM was
about 2,270 of 5,970 CPU seconds (38%) for 541 of 1,505 findings, most of them `CRLF_INJECTION_LOGS` and
`IMPROPER_UNICODE` after #4498; the engine reports both itself since #2520. `NITPICKER_SPOTBUGS_JVM=1` (any non-blank
value) keeps SpotBugs running beside the engine for those detectors, as before. A module outside the engine's plan (one that applies the Kotlin plugin
under the Kotlin preset (#7348), annotation processors other than Lombok, project SpotBugs settings, no classes of `compileJava`, Java files another language's compiler compiled)
still runs SpotBugs, with a run note that says why, and so does a module the engine hands back; an engine that is off or fails leaves a notice and starts no SpotBugs (#4501). A Lombok module runs fewer patterns on the
engine, so by default it loses the ones the engine leaves to SpotBugs there too.

When every detector a default SpotBugs run enables (the 283 of the observed execution plan) is omitted, a Gradle run starts no SpotBugs and writes an empty SpotBugs report next to the engine's; `NITPICKER_SPOTBUGS_DETECTORS=<detector,...>` narrows the enabled set, for tests. A module outside the engine's plan, or one the engine hands back, still starts SpotBugs; an engine failure leaves a notice instead (#4501). The 18 early passes that report nothing and only feed later detectors (`SILENT_PASSES` in
`languages/java/builds/spotbugs/detectors/spotbugs-plan.mts`: `FindNoSideEffectMethods`, `FieldItemSummary`,
`NoteDirectlyRelevantTypeQualifiers`, `FunctionsThatMightBeMistakenForProcedures`, `BuildObligationPolicyDatabase`,
`CalledMethods`, `BuildAccessMethodsDatabase`, `BuildStringPassthruGraph`, `ExplicitSerialization`,
`NoteSuppressedWarnings`, `FindBugsSummaryStats`, `NoteAnnotationRetention`, `NoteJCIPAnnotation`, `Methods`,
`NoteCheckReturnValueAnnotations`, `NoteNonnullReturnValues`, `ReflectiveClasses`, `PotentialValueTracker`) run while
a reporting detector does and do not keep SpotBugs running on their own. `ReflectiveClasses` declares no pattern;
leaving it and `PotentialValueTracker` out changed no row on commons-lang, mybatis-3, jackson-databind or 163 lab
fixtures (#2962, #3086).

Patterns nobody sees count as covered too, so a detector that reports only them is omitted with no visible change.
`FILTERED_PATTERNS` are the patterns of `languages/java/gradle/security/exclude.xml`, which every run passes.
That omits the endpoint and cookie-read detectors (`FILTERED_DETECTORS` in
`languages/java/builds/spotbugs/detectors/spotbugs-detectors.mts`: `CookieReadDetector`, `JaxRsEndpointDetector`,
`JaxWsEndpointDetector`, `ServletEndpointDetector`, `SpringCsrfProtectionDisabledDetector`,
`SpringCsrfUnrestrictedRequestMappingDetector`, `SpringMvcEndpointDetector`, `Struts2EndpointDetector`).
`HIDDEN_AT_MEDIUM` lists patterns a `-medium` run never shows: an entry needs a fixture for each documented shape of
the pattern where a `-low` run gives it priority 3 and a `-medium` run shows nothing. One shape at priority 1 or 2, or
another detector reporting the same pattern at priority 1 or 2, keeps the pattern off the list (it becomes a port).
Runs pass `-low` with `languages/java/gradle/security/low-priority.xml`, which keeps priority 3 only for the patterns
it names (#3759); those patterns are shown, so they never go on `HIDDEN_AT_MEDIUM` and a port reports their
priority-3 shapes too.
Both lists live in `languages/java/builds/spotbugs/detectors/spotbugs-dropped.mts`.

Dropped, not ported (#3024): the maintainers decided to remove the low-value detectors from the default run
instead of rebuilding them. `DROPPED_DETECTORS` (`languages/java/builds/spotbugs/detectors/spotbugs-dropped.mts`)
lists them and they are omitted whenever the engine runs (a module the engine does not run on, or an
engine failure, still runs them, as for every omission): Android (`AndroidSqlInjectionDetector`, `BroadcastDetector`,
`ExternalFileAccessDetector`, `GeolocationDetector`, `WebViewJavascriptEnabledDetector`,
`WebViewJavascriptInterfaceDetector`, `WorldWritableDetector`), legacy or niche frameworks and the security manager
(`AwsQueryInjectionDetector`, `BadlyOverriddenAdapter`, `DangerousPermissionCombination`,
`EnabledExtensionsInApacheXmlRpcDetector`, `FindPotentialSecurityCheckBasedOnUntrustedSource`,
`FindVulnerableSecurityCheckMethods`, `GroovyShellDetector`, `LostLoggerDueToWeakReference`,
`NormalizationAfterValidationDetector`, `OgnlInjectionDetector`, `PebbleDetector`, `PermissionsSuper`,
`ReflectionIncreaseAccessibility`, `StdXmlTransformDetector`, `XSSRequestWrapperDetector`), and serialization
declarations and style (`CheckImmutableAnnotation`, `CheckTypeQualifiers`, `DontCatchIllegalMonitorStateException`,
`DontUseFloatsAsLoopCounters`, `DuplicateBranches`, `FinalizerNullsFields`, `FindEmptySynchronizedBlock`,
`FindFinalizeInvocations`, `FindRoughConstants`, `FindUncalledPrivateMethods`,
`OverridingMethodsMustInvokeSuperDetector`, `SerializableIdiom`, `SuspiciousThreadInterrupted`,
`UncallableMethodOfAnonymousClass`, `UnnecessaryEnvUsage`, `UselessSuppressionDetector`, `XMLFactoryBypass`).
The same list holds the detectors #3041 drops because they cannot fire on what nitpicker analyses: precompiled
JSP classes (`JspSpringEvalDetector`, `JstlExpressionWhiteLister`, `JstlOutDetector`, `XslTransformJspDetector`),
JUnit test classes (`DontAssertInstanceofInTests`, `InvalidJUnitTest`), Scala and Play code
(`PlayUnvalidatedRedirectDetector`, `ScalaSensitiveDataExposureDetector`, `XssTwirlDetector`), identifiers javac
rejects (`DontUseEnum`), a sink config nitpicker never passes (`CustomInjectionDetector`), Struts 1 and Wicket
forms and components (`StrutsValidatorFormDetector`, `WicketXssComponentDetector`), and the Struts 1, Tapestry and
Wicket endpoint markers, whose documented patterns `exclude.xml` already hides (`Struts1EndpointDetector`,
`TapestryEndpointDetector`, `WicketEndpointDetector`; no single-detector run has confirmed they report nothing
else). `XssJspDetector` is omitted with both its patterns on the engine; on lab code it reports no `XSS_SERVLET` of
its own, which leaves the rows #3041 names to `XssServletDetector`.
`DROPPED_PATTERNS` are filtered out of every run and count as covered: `UUF_UNUSED_FIELD` and
`UUF_UNUSED_PUBLIC_OR_PROTECTED_FIELD` belong to `UnreadFields`, which stays, and the five
`US_USELESS_SUPPRESSION_ON_*` patterns are what SpotBugs reports for a `@SuppressFBWarnings` that matched no row,
which every omitted detector causes (#3915). That also hides a suppression that is useless for a detector that still
runs; useless suppressions were dropped with `UselessSuppressionDetector` above. Duplicate branches, uncalled
private methods and unused fields stay covered by the structure and PMD rules. The engine's own rows of
`SE_BAD_FIELD` and `SE_NO_SERIALVERSIONID` are kept. The micro-performance checks are kept:
`SIC_INNER_SHOULD_BE_STATIC` is ported (see "Declaration patterns"), `HSC_HUGE_SHARED_STRING_CONSTANT` is to be
ported.

Done: `EI_EXPOSE_REP`, `MS_EXPOSE_REP`, `EI_EXPOSE_REP2` and `EI_EXPOSE_STATIC_REP2` (#2098) and
`CT_CONSTRUCTOR_THROW` (#2112), together 76% of what SpotBugs with FindSecBugs reports on the seven code bases
below, and the statement patterns of #2113 (see "Statement patterns"). The rest is planned in #2097.
`EI_EXPOSE_BUF`, `EI_EXPOSE_BUF2`, `EI_EXPOSE_STATIC_BUF2` and `MS_EXPOSE_BUF` (a buffer that wraps or duplicates
a field, or a field given a buffer over a caller's array) are priority 3 in every shape measured, which `-medium`
hides, so the engine reports none and SpotBugs no longer runs FindReturnRef (`tests/fixtures/spotbugs/expose_buffers`).

`tests/expected/spotbugs.json` holds what SpotBugs reported for the compiled `tests/fixtures/spotbugs`; each
fixture folder is one experiment on SpotBugs' behaviour. `parity/spotbugs/run.sh` runs SpotBugs the way a Java
run does, `rows.py` turns its XML report into rows and `compare.py report.json spotbugs.xml <patterns>
[sources.txt] [-v]` compares by pattern, file, line and message.

Measured on 4 cores (findings: same / missed / extra, exposed representation then constructor throw). SpotBugs
runs all its patterns and needs compiled classes first (31 s for Elasticsearch `server`); the engine column is
these five patterns from source:

| Code base              | Files, lines  | SpotBugs wall, CPU, peak | Engine                | Exposed representation | Constructor throw |
| ---------------------- | ------------- | ------------------------ | --------------------- | ---------------------- | ----------------- |
| Elasticsearch `server` | 5,106, 1,035k | 249 s, 417 s, 3.2 GB     | 8.0 s, 28.9 s, 0.5 GB | 4,330 / 5 / 1          | 1,539 / 0 / 0     |
| Nacos                  | 3,118, 548k   | 108 s, 242 s, 2.9 GB     | 5.6 s, 18.0 s, 0.3 GB | 2,440 / 0 / 6          | 85 / 0 / 0        |
| javaparser-core        | 594, 121k     | 48.3 s, 97.2 s, 2.3 GB   | 0.9 s, 3.0 s, 0.1 GB  | 500 / 0 / 0            | 17 / 0 / 0        |
| Guava                  | 610, 183k     | 43.6 s, 99.8 s, 1.8 GB   | 1.3 s, 4.3 s, 0.1 GB  | 14 / 0 / 0             | 0 / 0 / 0         |
| jackson-databind       | 478, 134k     | 35.7 s, 78.2 s, 1.7 GB   | 0.9 s, 3.3 s, 0.1 GB  | 224 / 0 / 0            | 17 / 0 / 0        |
| commons-lang           | 264, 106k     | 19.9 s, 50.5 s, 1.2 GB   | 0.7 s, 2.2 s, 0.1 GB  | 15 / 0 / 0             | 17 / 0 / 0        |
| MyBatis                | 393, 40k      | 15.5 s, 50.3 s, 0.9 GB   | 0.4 s, 1.2 s, 0.1 GB  | 173 / 0 / 0            | 32 / 0 / 0        |

Exposed representation, 12 differences (7,696 same):

- A field that only ever takes a parameter, read back from another object and stored, 1 constructor missed.
- A field of the superclass returned through a field typed with that superclass, 1 missed.
- 10 not explained yet (tracked in #2098). The engine reports alone: 4 getters of one protobuf-generated builder
  whose field is typed `Object` and only ever takes one message type, 2 getters of a protobuf-generated message
  whose place in the visiting order among classes that call each other is not known, and 1 other getter. Only
  SpotBugs reports: 3 getters over a field that takes nothing but `Map.of` or `Map.copyOf` results, two of
  them in a subclass of the class with the field. Small classes of the same shape do not reproduce them.

Constructor throw: no differences (1,707 same).

Measured again on 2026-11-26 with every pattern of this section and the statement patterns (13 patterns), on the
five libraries, Nacos at its current commit, mall (Spring Boot with Lombok) and the Kafka `generator` module: all
the same except 2 getters of Nacos' protobuf-generated `TrafficPolicy` the engine reports alone (visiting order
among classes that call each other). The 4 `Delay$Builder` getters are explained by the class-literal rule below.
Elasticsearch could not be built for this run.

A class whose `Class` object the code names anywhere (`X.class`, a logger made from it, or an `assert`, which reads
the class literal of its top-level class) loses what SpotBugs learned about the types stored in its fields
(`literals`): a field declared with an unchangeable type is no longer reported for the one changeable type stored
in it, and of the `c ? a : b` table only the rows that compare the two producers by name (`List.of()` against
`List.copyOf(x)`, two `unmodifiableList(...)` calls) turn to changeable.

A private field that holds nothing but parameters, stored in a constructor (or any static field), counts as a
parameter when another field is given its value (`held`): `other = raw` is reported as `EI_EXPOSE_REP2` with the
variable `?`. One store of anything else, in any method or constructor, ends it; a field stored only in instance
methods never counts.

What SpotBugs counts as "an exception can leave the constructor", as measured (`tests/fixtures/spotbugs/ctor_*`):
a `throw` or `assert` the handler around it does not take; a call to a method that declares exceptions; a call
to a method of the same class from which one of those can leave, however deep; `this(...)` to a constructor with
one of those, one level deep. Not counted: calls to constructors, to undeclared methods of other classes, anything
before the first constructor call of the body (which a `new` among the arguments of `super(...)` already ends),
and a rethrown `Throwable`. Final classes, enums, records and classes with a final `finalize()` are exempt.
An anonymous class is reported for what its field initializers and initializer blocks can throw, under the
constructor the compiler writes for it (`new p.Outer$1(Outer, int)`); what the constructor of its superclass
throws does not count (`tests/fixtures/spotbugs/ctor_anonymous`).

Only the innermost handler around a place is asked, as the compiled exception table lists it
(`ctor_finally`, `ctor_nested`, `ctor_order`, `ctor_helpers*`): the `catch` clauses of the nearest `try`, and an
outer `try` never. A `try` with a `finally` block and no `catch`, a `catch` block of a `try` with `finally`, and
a `synchronized` block let everything through. The body of a `try` with resources lets nothing through, and
the `close()` the compiler adds after it counts as a call under the `catch` clauses of that `try`. In a
constructor one matching `catch` clause is enough; for a call in a method every `catch` clause of the `try`
has to take the exception. That `close()` is reported on the last line of the body of the `try`.

A class missing from the class path is one SpotBugs cannot follow (`ctor_missing`): a `throw` of an exception
class it cannot find, and the closing of a resource whose class it cannot find, do not count.

How a field counts as holding only unchangeable values (`loads*`, `visits`, `values`, `across`, `calls`):

- Stores are gathered over the whole run, from every file, while the files are checked; a getter that hangs on
  them is decided after the last file (`known.rs`).
- For a getter in class G, the stores G makes and the stores of classes visited before G are asked first: one
  changeable value among them and the getter is reported, otherwise one unchangeable value (`null` too) and it
  is not. When they say nothing, all stores of the run are asked: no changeable value and at least one
  unchangeable value other than `null` and the getter is not reported.
- A call result that is stored counts as changeable, whichever class the method is in, unless the call is one
  of the library calls known to make an unchangeable value (`List.of`, `Map.copyOf`,
  `Collections.unmodifiableList` and their like).
- A field of an unchangeable declared type that every store of the run gives one changeable type is reported;
  `null` stores are passed over and a store whose type is not known ends it.
- Classes are visited in the order of a Java `HashMap` keyed by the class name with slashes, sized for the
  number of classes in the run. A class is put off until all others are done when it calls a method or
  constructor that takes or returns an object, of a class of the run that is not an interface and was not
  visited yet; methods `Object` declares and calls between classes that call each other in a circle put
  nothing off. Classes put off are visited last one first (`order.rs`, `calls.rs`).
- What counts as such a call, as the compiled form has it: the constructor of an inner class (it takes the
  outer object) and of an anonymous class outside a static place or with arguments; `super(...)` and
  `super.m()` go to the superclass, a bare `m()` to the nearest class around that has an `m`; a call belongs
  to the innermost class around it. The engine asks the overloads of that name and argument count and
  resolves the call only when they disagree. A call into a class in the same `HashMap` slot puts the caller
  off.
- A value read from another field is fine when that field was given an unchangeable value at least once, anywhere in
  the run. The field read back into itself (`this.f = other.f`) says nothing, and counts against the field when it
  went through a local variable first.
- A local variable with two values is judged the way `c ? first : second` is.

Also measured: the accessor of a record's varargs component is reported and its constructor is not; a pattern
variable of `instanceof` holds the tested value; one parameter stored twice in a field of one method is one
finding; the outer-instance field of an inner class is `this$N`, N counting the inner classes around the outer
one; the line of an inner-class constructor is the line of its opening brace.

Known gaps in what is rebuilt: `c ? a : b` stored in a field follows a table measured on SpotBugs, which decides by
the compiled form (`tests/fixtures/spotbugs/choices*`); a local variable with more than two values is taken as
changeable, and so is a value more than 8 local variables or 256 nested values deep; a branch SpotBugs finds dead
because it compares a field nothing writes with a constant is still looked at; a call that is the very first
instruction of a `finally` block is still covered by the handler before it in the compiled form, which the engine does
not rebuild. Of the visiting order: two classes in the same `HashMap` slot are taken as neither before the other; the
classes the compiler adds for a `switch` over an enum, the bodies of enum constants, and the calls the compiler adds
(the iterator of a `for` over a collection, the constructor call of an inner superclass) are not counted, and neither
is a call on a lambda parameter without a declared type inside nested call arguments, which costs seconds per file to
resolve. `--debug spotbugs-calls=<file>` writes the calls the order is built from; `parity/spotbugs/calls.py` reads the same from
class files and compares (Nacos: 10,350 same, 76 only in class files, 2 only in the engine).

A stored value also carries the variable SpotBugs names as the place of the finding (`symbol` in the report,
`<method>#<variable>`, `tests/expected/spotbugs-variables.json`): the first variable, parameters first and then
locals in the order they are declared, that holds the very value stored, so a copy of a parameter or a cast or
pattern variable of it is named after the parameter; a variable given different values on two paths is named
itself; a value only a call made (`Objects.requireNonNull(p)`) or a `?:` choice right in the store is `?`; the
outer instance of an inner class is `this$N` and a record component its own name.

### Null patterns

`src/java/spotbugs/nulls/` follows values through a method on the flow graph of `src/java/flow/`: a backward
pass finds where a value is dereferenced whichever way the flow goes, a forward pass carries what is known about
each local variable and field. Compared with SpotBugs on seven code bases (same / missed / extra, the three
patterns together):

| Code base              | Same | Missed | Extra |
| ---------------------- | ---- | ------ | ----- |
| commons-lang, guava    | 0    | 0      | 0     |
| jackson-databind       | 5    | 0      | 0     |
| mybatis-3              | 1    | 0      | 0     |
| javaparser-core        | 6    | 0      | 0     |
| Nacos                  | 13   | 0      | 0     |
| Elasticsearch `server` | 618  | 29     | 73    |

On Elasticsearch `server` by pattern:

| Pattern                                  | Same | Missed | Extra |
| ---------------------------------------- | ---- | ------ | ----- |
| `NP_NULL_ON_SOME_PATH_FROM_RETURN_VALUE` | 526  | 20     | 66    |
| `NP_NULL_ON_SOME_PATH`                   | 92   | 9      | 7     |
| `NP_ALWAYS_NULL`                         | 0    | 0      | 0     |

The engine with all its SpotBugs patterns takes about 22 s wall, 75 CPU s and 0.64 GB at its peak on that code
base (4 cores), 5 s more than without the work across files; SpotBugs with all its patterns takes 249 s, 417 CPU s
and 3.2 GB after a 31 s compile. The null pass runs once per file, a body nothing in which can be null is skipped
after a glance at its text, and what a method of another file does is worked out only when a call hands it a
value that matters, then kept for the run.

An `NP_ALWAYS_NULL` finding carries the place and arguments SpotBugs' SARIF gives (#2509): the local variable, or
for a field the field under the class of the method that reads it, and the name and method; dereferences on one line
that name the same place are one finding. `NP_ALWAYS_NULL` runs on the engine in real runs (SpotBugs'
FindNullDeref still runs for its other patterns, which are filtered out here), except in Lombok modules.
`NP_NULL_ON_SOME_PATH` carries the same place and arguments (the local, the field under the class of the reading
method, or the method when the value has no name) and also runs on the engine in real runs, except in Lombok modules.
`NP_NULL_ON_SOME_PATH_FROM_RETURN_VALUE` lists the reading method and names the local or field the result was stored
in (the first local holding the value, as for the messages), the called method (as the class it is called on, `callee()`)
for a result used where it is made or a value that met another at a join, and a local named `?` for the copy javac
keeps of an iterated array, a switched-on string or a locked value; it runs on the engine in real runs too, except in
Lombok modules. A
`CT_CONSTRUCTOR_THROW` finding names its constructor the same way, also for what a field initializer throws.

What SpotBugs does, as measured (`tests/fixtures/spotbugs/null_*`, 240 findings of these patterns, all the same):

- A `static final` field of a source file whose initializer is the literal `null` (also a constant of an interface) is
  null wherever it is read, in its own class or in another file of the run (`tests/fixtures/spotbugs/null_static_final`):
  `NP_ALWAYS_NULL` for a dereference, `NP_NULL_PARAM_DEREF_NONVIRTUAL` for an argument and
  `RCN_REDUNDANT_NULLCHECK_OF_NULL_VALUE` for a test. A non-final static, a field without an initializer and a final
  instance field holding `null` are not reported.
- Only `@CheckForNull`, or an annotation whose own declaration carries `@CheckForNull` (a nickname, as measured
  with `@TypeQualifierNickname` beside it), marks a method result or a field. `javax.annotation.Nullable` and
  other annotations named `Nullable` that are not such nicknames do nothing. The
  mark is inherited from an overridden method, and a record component hands it to its accessor and field.
- A few JDK methods count as returning null (`File.list` and `listFiles`, `Path.getFileName`, `getParent` and
  `getRoot`, `Reference.get`, `ReferenceQueue.poll`, `Files.probeContentType` and a few more), looked up by the
  receiver's class and then the classes and interfaces above it. `src/java/spotbugs/nulls/jdk-nulls.tsv` holds
  them, the JDK methods that never return null and the JDK parameters SpotBugs takes as dereferenced; it was
  made by calling every public method of `java.base` in lab code and reading what SpotBugs reported.
- A value that only may be null is reported where it is dereferenced, as long as it is dereferenced whichever
  way the flow goes from where it arose. `return` and `throw` are ways without a dereference; an exception
  thrown by a call is not a way. A value that is certainly null (from `null`, or on the null side of a test)
  stays reportable past a split.
- A dereference is a call on the value, a field or array access, unboxing, `synchronized`, `throw`, the iterable
  of a `for`, a `switch` on it, and handing it to a method that dereferences that parameter on every way through
  (static, private, final or not overridden; followed through further calls, in this file, in other files of the
  run, and in the JDK table).
- A method whose every return gives a value never null (a new object, a string, or a call to such a method, in
  this file, another file or the JDK) makes the null side of a test of its result impossible, so nothing on that
  side is reported. Other files are worked out in two rounds: the first knows nothing of calls into further
  files, the second uses the first; a third round changes nothing on the code bases above.
- What is known of a field ends only for fields some code of the run stores into outside constructors and
  initializers, and then at: a call that returns nothing, `getClass`, `clone`, an instance call of a library method
  that returns a value (not `toString`, `hashCode`, `equals`) and a call that does not resolve, for the fields of
  the value it is made on (`this` for an unqualified call, `super.`, `Outer.this`) and of each value handed to it; a
  static call, also the one boxing an argument makes, for static fields; `this(...)` and `super(...)`; a lambda or
  method reference, for the fields of what it captures; a `synchronized` block, for every field; a call to a method
  of the same file that stores into the field itself, for that field on every value. The field then holds a value
  nothing is known about, so a null that reaches the same place by another way is still a null on some path. A
  `volatile` field is read anew each time.
- A `catch` of `NullPointerException` itself around a dereference ends every report of it. Priority 2 instead of 1
  inside a `try` with resources, inside a `finally` block, and when the innermost `try` has only a `finally` that
  calls something; also when the method can only throw past the dereference. Past which it can neither return nor
  throw, nothing is reported.
- A test `== null` whose null way only throws a new `NullPointerException` is reported as a dereference of the
  value tested when that value may already be null on some path.
- The test of an `assert` is run (where it fails, its message is made and the method ends as at a `throw`), and
  past any `assert` a value that only may be null is no longer reported.
- Lambda bodies are not reported by these three patterns; anonymous classes, constructors, initializers and field
  initializers are.
- Several results of one method dereferenced on one line make one finding.

Differences on Elasticsearch `server`, 100:

- `Path.getFileName()` and `Path.getParent()` dereferenced, 47 extra: SpotBugs reports them in lab code, in
  Nacos, and in an Elasticsearch class analysed alone, but not when the Elasticsearch classes are analysed
  together; which classes turn it off is still being narrowed down.
- A value arising after several null tests in a row, 6 extra: SpotBugs drops it (a field then gets
  `NP_NULL_ON_SOME_PATH_MIGHT_BE_INFEASIBLE`). The experiments show three tests in a row are enough, and that
  calls, other branches, loops and tests of method results in between each weaken it by a different amount; no
  rule tried so far fits both the experiments and this code base, so none is built in.
- A helper that always throws, 2 extra: SpotBugs knows the call does not return.
- `switch` with `case null`, 1 extra.
- Not looked at one by one yet: 31 missed and 13 extra (counted before the rule above for which calls end what is
  known of a field).

#### Redundant tests, known nulls, `Boolean` and `equals`

`src/java/spotbugs/nulls/redundant.rs` reports from the same forward pass `RCN_REDUNDANT_NULLCHECK_OF_NONNULL_VALUE`,
`RCN_REDUNDANT_NULLCHECK_OF_NULL_VALUE`, `RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE` and
`NP_LOAD_OF_KNOWN_NULL_VALUE`; `src/java/spotbugs/methods/` holds `NP_BOOLEAN_RETURN_NULL` and
`NP_EQUALS_SHOULD_HANDLE_NULL_ARGUMENT`. All six are exact on the six smaller code bases above. On Elasticsearch
`server`:

| Pattern                                         | Same | Missed | Extra |
| ----------------------------------------------- | ---- | ------ | ----- |
| `RCN_REDUNDANT_NULLCHECK_OF_NONNULL_VALUE`      | 29   | 4      | 1     |
| `RCN_REDUNDANT_NULLCHECK_OF_NULL_VALUE`         | 0    | 2      | 0     |
| `RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE` | 3    | 2      | 2     |
| `NP_LOAD_OF_KNOWN_NULL_VALUE`                   | 14   | 2      | 0     |
| `NP_BOOLEAN_RETURN_NULL`                        | 10   | 0      | 0     |
| `NP_EQUALS_SHOULD_HANDLE_NULL_ARGUMENT`         | 2    | 0      | 0     |

A reflective lookup such as `Class.getDeclaredField(name)` starts by requiring a non-null name, so a later null test of `name` is reported as `RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE` even when the call is inside a `try` that catches `Exception` or `NoSuchFieldException` (fixture `null_reflect_lookup`, recorded from the pinned jar).

`NP_LOAD_OF_KNOWN_NULL_VALUE` runs on the engine in real runs too, at priority 2 with the method as its argument and the local as its place (SpotBugs' `LoadOfKnownNullValue` is no longer run), except in Lombok modules.

`RCN_REDUNDANT_NULLCHECK_OF_NONNULL_VALUE` (priority 1 or 2; SpotBugs shows both as notes), `RCN_REDUNDANT_NULLCHECK_OF_NULL_VALUE` (priority 2) and `RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE` (priority 1 or 2, by the way the test rules out) run on the engine in real runs too, with the tested local or field as the place and SpotBugs' message arguments (`FindNullDeref` still runs for its other patterns), except in Lombok modules.

`NP_BOOLEAN_RETURN_NULL` and `NP_EQUALS_SHOULD_HANDLE_NULL_ARGUMENT` run on the engine in real runs, with SpotBugs'
priority and SARIF place (the method; the `equals` parameter); SpotBugs no longer runs `BooleanReturnNull`. The
other four stay with SpotBugs until Elasticsearch is exact.

What SpotBugs does, as measured (`tests/fixtures/spotbugs/null_methods`, `null_redundant`, `null_repeated`,
`null_copies`, `null_asserts2`, `null_lambdas`):

- A comparison with `null` of a value already known is reported by what is known and by where the way the test
  rules out leads: code of its own, a place other ways reach too, or a `throw` (an `assert` that fails counts as
  one). Known from a dereference: high / medium / medium priority; proved by an earlier test: high / medium / not
  reported; created here (`new`, a string, `this`, a method that never returns null): medium / not / not.
- A created value that is then tested counts as proved by that test from then on. Of all the tests one value makes
  redundant, only the one with the highest priority is reported, the first of them on a tie.
- A variable copied from another variable or from a field holds the same value: a test or dereference of one
  tells about all, and the message names the first local variable holding it (parameters first), else the field.
- `x == null ? 0 : 1` and `x == null ? false : true` only turn the test into a number: not a test.
- Handing a value to `this(...)` or `super(...)` whose constructor dereferences it dereferences it.
- The line of a test or a read is the line of its statement, moved on by each method call that finished before it
  and by the condition of a `?:` or a loop it is in (the line of the condition's operator).
- Lambda bodies are methods of their own here: their redundant tests and reads of known nulls are reported.
- A read of a local variable known to be null from a comparison is reported once per such null, where it is
  first read, unless it goes straight to `return`.
- A comparison with `null` of the result of a call that never returns null (`toString()`, `getClass()`, ...) is
  reported where the way it rules out is code of its own. A static field just given a new value is not.
- For `NP_EQUALS_SHOULD_HANDLE_NULL_ARGUMENT` (also `tests/fixtures/spotbugs/bc_equals*`, `null_equals_this`): at
  an `instanceof`, a comparison with `null`, `Objects.isNull` / `nonNull`, or an `if` whose condition is
  `this == o` or `o == this` (not `!=`, not inside `||` or `return`), only the way a null argument takes counts,
  also when a copy of it is tested; a comparison with `null` whose two ways meet right away ends it, as does locking
  on it. A dereference in a `finally` body, in a `synchronized` block, or where a `catch` of `NullPointerException`,
  `RuntimeException` or `Exception` (not `Throwable`) or a `finally` would see it does not count.
- `NP_BOOLEAN_RETURN_NULL` is high priority for a method whose name starts with `is`;
  `NP_EQUALS_SHOULD_HANDLE_NULL_ARGUMENT` for a final method, a final class or a record.

Differences on Elasticsearch `server`, 13: three `assert` tests of a value from a method that never returns null
(`ProjectResolver` 48, `ValuesSourceRegistry` 175, `EscfDoubleColumn` 38) that lab code with the same shape does
not reproduce; two tests of fields known null (`DesiredBalanceComputer` 649, `AbstractTSDBDocValuesProducer`
3266); two line numbers of a `?:` test spread over lines (`RestTasksAction` 141); a parameter dereferenced by a
call before a test that SpotBugs does not count (`RestCatComponentTemplateAction` 117); and 5 not looked at one by
one yet.

`NP_PARAMETER_MUST_BE_NONNULL_BUT_MARKED_AS_NULLABLE` (`methods/marked_params.rs`, fixtures `null_marked_params`,
`null_locals`) reports a parameter marked as possibly null that the method dereferences on every path that leaves it
normally. It runs on the engine in real runs, with the parameter name as its message argument and the parameter as its place (SpotBugs' `NoteUnconditionalParamDerefs` is no longer run), except in Lombok modules. As measured:

- The mark: `@CheckForNull`, a nickname for it, or `@Nonnull(when = MAYBE)` is priority 1; JSR-305 or SpotBugs
  `@Nullable` is priority 2; a plain `@Nullable` that is no nickname says nothing. A parameter without a mark of its
  own takes the one of the method it overrides, one priority lower, so a `@Nullable` one is not reported.
- The dereference is what the call patterns work out, so locking on the parameter, or a dereference inside a
  `finally` or a `synchronized` block, counts. A dereference that a `catch` of `NullPointerException`,
  `RuntimeException` or `Exception` around it would see does not (a `catch` of `Throwable` does not stop it).
- The line is the first one of the code, the first statement, or the first inside it when that is a `try` block; for a
  constructor without `this(...)` or `super(...)`, the line of its name. Constructors are reported, lambdas are not
  (an explicitly typed marked lambda parameter gets nothing).

Not rebuilt yet: `NP_GUARANTEED_DEREF` and `NP_NULL_ON_SOME_PATH_MIGHT_BE_INFEASIBLE`.
`NP_NULL_ON_SOME_PATH_EXCEPTION` is rebuilt only for the `default` way of a `switch` (priority 2); the way through a
`catch` handler is not, so the pattern stays with SpotBugs in real runs.

#### Non-null marks and overrides that change them

`nulls/marks.rs` reads which parameters and results a method marks non-null, the way SpotBugs' null patterns read
them (fixture `null_nonnull_marks`). `NP_NULL_ON_SOME_PATH_FROM_RETURN_VALUE` counts a possibly null result handed
to a marked parameter, or returned from a method whose result is marked, as a dereference; the `RCN_*` patterns and
`NP_PARAMETER_MUST_BE_NONNULL_BUT_MARKED_AS_NULLABLE` count a marked parameter as dereferenced. As measured:

- Non-null: JSR-305 `@Nonnull` (not with `when` other than `ALWAYS`), SpotBugs `@NonNull`, JetBrains `@NotNull`,
  Lombok, AndroidX, Android support, Checker Framework, Eclipse and Spring `@NonNull`, and an annotation that carries
  `@Nonnull` and `@TypeQualifierNickname`. Not Jakarta `@Nonnull` or JSpecify `@NonNull`. A parameter or method that
  also carries a possibly-null mark is not marked.
- Defaults: `@ParametersAreNonnullByDefault`, SpotBugs `@ReturnValuesAreNonnullByDefault`, Spring `@NonNullApi`, and
  an annotation carrying `@Nonnull` and `@TypeQualifierDefault` (Guava's included), on the class, an outer class or
  `package-info.java`. A possibly-null mark on the element wins over a default.
- A method without a mark of its own takes the one of a method it overrides, in a class or an interface, also
  where the overridden parameter is a type variable the subclass fills in. Varargs methods take none.
- A local or anonymous class takes the defaults of its package but not those of the classes around it.
- A certainly null value handed to a marked parameter is `NP_NONNULL_PARAM_VIOLATION`, which is not rebuilt yet, so
  the engine reports nothing there; a possibly null one stays `NP_NULL_ON_SOME_PATH_FROM_RETURN_VALUE`.

The `RCN_*` messages now name the callee as SpotBugs does: `java.lang` classes without their package, others in
full with their parameter types (`p.K.k8(boolean)`).

`NP_METHOD_PARAMETER_TIGHTENS_ANNOTATION` and `NP_METHOD_RETURN_RELAXING_ANNOTATION` (`methods/relaxing.rs`, fixture
`checkrelaxingnullnessannotation`) report an override that marks a parameter stricter, or its result looser, than a
method it overrides. They run on the engine in real runs (SpotBugs' `CheckRelaxingNullnessAnnotation` is no longer
run), except in Lombok modules. The module comment of `relaxing.rs` lists what SpotBugs does, as measured: marks read
by simple name with the last one winning, no nicknames or defaults, declaration marks only on the overriding side,
bridge methods reported on the class line, and the parameter named by its local variable slot. Known gaps: a
parameter marked with only a type-use annotation in a class file of the class path is not seen on the overridden
side. For a call handing a possibly null result to a parameter that carries both a non-null and a possibly-null
mark, SpotBugs reports a finding in some runs and not in others; the engine reports none, as most XML runs do.

#### Parameters handed null

`NP_NULL_PARAM_DEREF`, `NP_NULL_PARAM_DEREF_NONVIRTUAL` and `NP_NULL_PARAM_DEREF_ALL_TARGETS_DANGEROUS` report a
value that is null, or may be null, handed to a parameter the callee dereferences. The callee is known from the
same file, from another file of the run, or from the JDK table (`nulls/jdk-nulls.tsv`); the forward pass already
turned such a hand-off into a dereference site. Measured on `tests/fixtures/spotbugs/null_params` and the other
fixtures that hand null to a method:

- The variant: a value that only may be null (some path) is `NP_NULL_PARAM_DEREF`, whatever the call. A value that
  is certainly null is `NP_NULL_PARAM_DEREF_NONVIRTUAL` when the call cannot be redirected (a static or private
  method, a constructor, `this(...)`, `super(...)`, `super.m()`, `Outer.super.m()`) and
  `NP_NULL_PARAM_DEREF_ALL_TARGETS_DANGEROUS` for any other call, a `final` method or a method of a `final` class
  included.
- The message is "Null passed for non-null parameter of {callee} in {method}" for the first two kinds and "Non-virtual
  method call in {method} passes null for non-null parameter of {callee}" for the nonvirtual one. The callee is
  named after the class that declares the method (not the one the call is made on: `D.inst(String)` for an
  inherited `inst` called on a subclass, `Thread.setName(String)` from a subclass of `Thread`), without the package
  of the class the call is in, and without that class for its own methods. A JDK method is named after the class
  whose row of the JDK table answered, looking from the class the call is made on up
  (`java.io.BufferedWriter.write(String)`). A constructor is `new C(Type)` with the parameters javac writes: the
  instance around an inner class, or around a local class made in an instance method, first (`new C$Inner(C,
String)`), the name and position of an enum constant first (`new E(String, int, String)`), and what a local class
  takes from its method last; an anonymous class is named by javac's numbering with the instance around it, if
  any, and the superclass constructor's parameters (`new C$1(C, String)`). The message arguments are the callee
  and the calling method, the other way round for the nonvirtual one (fixtures `null_handed_declaring`,
  `null_handed_built`).
- The line is the line of the method name of a call. For a constructor it is the line javac gives the instruction:
  the line of the last call made among its arguments (at the call's `(`), or of a `?:` branch, else the line of
  the statement (a local at its name, `return` at the keyword), not the line of `new` when the call spans lines
  (fixture `null_handed_lines`). One finding for each call, at
  most, however many arguments are null; a value handed at several places past a split is
  `NP_GUARANTEED_DEREF`, not reported here. A result of a `@CheckForNull` method handed on stays
  `NP_NULL_ON_SOME_PATH_FROM_RETURN_VALUE`.
- A certainly null value that is dereferenced or handed to such a parameter ends its way: nothing after it on that
  way is reported (a second null argument on the next line, a second call on the same value). A way that only
  may be null goes on.
- Also reported: the arguments of an enum constant (in the static initializer), a record's compact or explicit
  constructor, and the parameters before the array of a varargs method.
- Not reported: a call to a method that something overrides without dereferencing the parameter, the array of a
  varargs method (handed separate arguments), a default method of an interface, a null in a lambda body, a field
  that is only null because of its initializer, and a value that only may be null when a check call starts after
  the place the value came from: `Objects.requireNonNull`, any method whose name starts with `check` or `assert`,
  or the check javac adds for `outer.new Inner()` and for a method reference on a value (`field::method`, not
  `new X()::method`). Certainly null values are still reported there (fixture `null_required`, which shows the
  same for `NP_NULL_ON_SOME_PATH`).

The place of a value with no name is the method that declares the parameter (`java.io.Writer.write(String)` for a
call made on a `BufferedWriter`). A field is named under the class of the calling method, which also gives the
file's folder (`p.D.f` read in `r.R` is `r.R.f`). A field of `this` that is certainly null and handed to a method
another class declares, called on `this`, has no name when the code writes the field anywhere but while building
the object; a static field that is certainly null and handed to a static method has none when the code writes it
outside the static initializers of its class. Writes are read from the file that declares the field and the file
of the call (fixture `null_handed_fields`).

Known differences, left out of the expected rows: the engine does not report a certainly null array passed to a
varargs method (`va((Object[]) null)`), a call through an interface or abstract method whose implementations
dereference the parameter (also JDK interface methods such as `Map.putAll` and `List.addAll`), or a `static final`
field that holds `null`; and it reports `NP_NULL_PARAM_DEREF_NONVIRTUAL` for a certainly null value handed to
`Integer.parseInt(String)`, where SpotBugs reports `NP_NONNULL_PARAM_VIOLATION` (it reports
`NP_NULL_PARAM_DEREF` when the value only may be null).

The three patterns run on the engine in real runs, except in Lombok modules (SpotBugs' FindNullDeref still runs
for the patterns not rebuilt, which are filtered out here). Compared with SpotBugs 4.9.8 on commons-lang 3.18.0,
mybatis-3 3.5.19 and jackson-databind 2.19.2, rows, priority, SARIF place, level and arguments are the same for
these three patterns and `NP_NULL_ON_SOME_PATH` (jackson-databind: 8 `NP_NULL_PARAM_DEREF`, 2
`NP_NULL_PARAM_DEREF_NONVIRTUAL`, 6 `NP_NULL_ON_SOME_PATH`; none on the other two).

### Dead stores

`src/java/spotbugs/dead/` rebuilds FindDeadLocalStores: `DLS_DEAD_LOCAL_STORE`,
`DLS_DEAD_LOCAL_STORE_SHADOWS_FIELD`, `DLS_DEAD_LOCAL_STORE_OF_NULL`, `DLS_DEAD_STORE_OF_CLASS_LITERAL`,
`DLS_DEAD_LOCAL_INCREMENT_IN_RETURN` and `IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN`. On the seven code bases all 71
findings SpotBugs reports are the same (Elasticsearch `server` 17, Guava 20, javaparser-core 21, Nacos 12,
jackson-databind 1). They run on the engine in real runs, with SpotBugs' priority and SARIF place (the variable);
SpotBugs no longer runs FindDeadLocalStores, except in modules where Lombok runs. `--spotbugs-low-priority` also reports
priority 3, which SpotBugs shows with `-low`, for comparing with lab runs.

What SpotBugs does, as measured (`tests/fixtures/spotbugs/dead_stores*`, all priorities):

- A store is dead when no way from it reads the variable. Exception handlers count: a call reaches the handlers of
  unchecked exceptions and of what it declares; a division or remainder of whole numbers (by a constant too), an
  array access or `length`, a reference cast, boxing, `new`, a field of an object other than `this`, string
  concatenation, a lambda or method reference, `synchronized` and `throw` reach handlers of runtime exceptions.
  Static fields, fields of `this`, other arithmetic and `instanceof` throw nothing. What a lambda or a class in
  the method reads counts where it is made; lambda bodies are not looked at. `assert false` always throws, and
  code nothing reaches is not reported. Where the method can never end (a loop that neither leaves nor has an
  instruction that can throw), nothing counts as read or stored later: every store there is dead.
- Not reported on the line where javac starts the handler of a `synchronized` block (its closing brace) or of a
  `finally` (its first statement; its closing brace when it is empty and the `try` has a `catch`), when code of
  another line follows that handler in the compiled method. `IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN` is still
  reported there.
- Not reported: a constant, judged by the last instruction before the store (a `?:` or a `switch` by its last
  arm, a `?:` with a known condition by the arm javac keeps, a `final` field with a constant value read through
  an object too; `&&`, `||`, `!` and comparisons count, `instanceof` does not), except a `long` or `double` other than 0 and 1 in a slot with
  more than one store; the exception of a handler and copies of it; resources; the variables of `switch` patterns;
  the parameters of a compact constructor. Names such as `unused` or `ignored` do not matter.
- `null` is `DLS_DEAD_LOCAL_STORE_OF_NULL`, low priority (not shown) except for a parameter whose value is never
  read; a class literal is `DLS_DEAD_STORE_OF_CLASS_LITERAL`, medium; `return i++` on an `int` is
  `DLS_DEAD_LOCAL_INCREMENT_IN_RETURN`, medium, high for a parameter.
- Priority of the rest: medium, high for a parameter and for a variable named as an instance field of the class
  of an instance method, or as a static field of the class of a static method or initializer
  (`DLS_DEAD_LOCAL_STORE_SHADOWS_FIELD`; inherited fields do not count), always
  high for a parameter whose value is never read. A new object or array (not one filled in braces) raises it one
  step; it drops one step each for a read of an instance field (not one the store converts), a copy of a variable whose value is a number other
  than `long` or `double`, a `boolean` or a string (a conversion is no copy), a store after which another store
  to the same javac slot can come (in a loop, over an exception edge, by a variable reusing the slot), a slot with
  four stores or more, and a dead `++` on a slot with two or more.
- `IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN`: a parameter whose value is never read and that is stored to, on its
  first store: high when that store is dead, medium when it is a dead constant, low when it is read.
- Slots are javac's: parameters first (after the enclosing instance of an inner class's constructor, and the name
  and position of an enum's), a block's slots freed when it ends, two for `long` and `double`, hidden slots for
  `for` over an array (three) or a collection (one), `switch` on strings or patterns (two), `synchronized` (one,
  and one for the lock of Lombok's `@Synchronized`).
- One finding per method, pattern, name and priority, on the first line; `SHADOWS_FIELD` merges the priorities,
  on the line of the best. The line is the statement's (a declaration's own line), moved on by calls finished
  before the store. A variable javac's table of names does not cover right after the store is named `$L` and its
  slot (place `?`): a declaration that is the last code of a nested block, a `for` variable whose body is empty, a
  first assignment that is the last code of a branch javac leaves without a jump.

- An assignment whose value is used (`foo(a = x)`, `(r = new R()).run()`, `a = b = x` for `b`) stores after a
  `dup`: a reference stored so is never reported, any other value counts as neither a constant nor a copy. A read
  of a field through a cast javac writes no instruction for (to a supertype) is a field read like any other.
- A dead self assignment `x = x` of a parameter or of a variable named as a field drops one step for being a copy
  (not both at once) and not for a store that can follow; of any other variable it drops only for a store that
  can follow.

Known difference, in labs only: when sibling `if` and `else` branches store with the same priority, SpotBugs
sometimes reports the `else` line (`long` constants).

### Self assignments

`src/java/spotbugs/locals/` rebuilds FindLocalSelfAssignment2: `SA_LOCAL_SELF_ASSIGNMENT` and
`SA_LOCAL_SELF_ASSIGNMENT_INSTEAD_OF_FIELD`. Neither fires on the seven code bases; they run on the engine in real
runs and SpotBugs no longer runs the detector. Measured (`tests/fixtures/spotbugs/self_assign*`):

- `x = x;` on a local variable, parameter or pattern variable of a method, constructor, initializer or lambda is
  reported when the value is discarded, one finding per assignment (two with the same pattern, name, priority and
  line make one), on the statement's line. A `for` update the loop never reaches is skipped. A `catch` parameter is
  reported only when the handler reads it later.
- In instance code (a method, constructor, initializer, or a lambda whose body uses `this`: a field or method of the
  object, `this`, `super`, an anonymous class, a new inner class), a name the method's own class declares as a field,
  static or not, makes it `SA_LOCAL_SELF_ASSIGNMENT_INSTEAD_OF_FIELD`; in static code only static fields count.
  Fields of superclasses and outer classes do not count.
- High priority in a constructor, and for a parameter that no store instruction writes before the assignment in code
  order (`++`, and `+=` or `-=` of a small constant on an `int` do not store; a `for` update comes after the body),
  else medium.
- Instance initializer blocks and field initializers are reported once per constructor that does not start with
  `this(...)`, as javac copies them there; static ones in the static initializer.

### Useless objects

`src/java/spotbugs/locals/useless.rs` rebuilds FindUselessObjects: `UC_USELESS_OBJECT`, `UC_USELESS_OBJECT_STACK` and
`UC_USELESS_VOID_METHOD`. None fires on the seven code bases; they run on the engine in real runs and SpotBugs no
longer runs the detector. Measured with SpotBugs 4.9.3 on compiled fixtures (`tests/fixtures/spotbugs/useless_objects*`):

- A local set once to a new `ArrayList`, `LinkedList`, `HashMap`, `TreeMap`, `HashSet`, `TreeSet`, `Vector`,
  `ArrayDeque`, `StringBuilder` or array (not `Object[]`) that the method only changes is `UC_USELESS_OBJECT`, on the
  line of the `new`: every use is a call whose result is dropped, and at least one is `add`, `put`, `append` and the
  like (reads alone are not reported), or, for an array, a store into an element. Reading it, returning it, passing it
  on, assigning it again, using it in a lambda, a `synchronized` block or a loop header, and never using it all
  stop the finding. `StringBuffer`, `LinkedHashMap` and the `java.util.concurrent` classes are not followed.
- The same objects made and changed in one statement, `new ArrayList<String>().add(x);`, are
  `UC_USELESS_OBJECT_STACK`, on the statement's line; a longer chain is not.
- A `void` method that only makes and changes such objects and its own locals, with conditions, loops and `try`
  statements around that, is `UC_USELESS_VOID_METHOD` (`locals/nothing.rs`, fixture `useless_methods`), on the line of
  its closing brace (SpotBugs' SARIF line). It is priority 1 above 40 bytes of code, 2 from 16 bytes and 3, not
  shown, below.
- Not covered yet, so SpotBugs reports more: objects of other classes that are only configured (`SearchControls`
  setters, a `+=` on an element), aliases, an object reassigned, and `void` methods without any such object or that
  call methods of the run that do nothing (recursion, empty helpers, constructors without side effects). SpotBugs shows
  eight such methods in 41 libraries, six of them generated (#7437).

### Unreleased locks

`src/java/spotbugs/resources/` rebuilds FindUnreleasedLock: `UL_UNRELEASED_LOCK` and
`UL_UNRELEASED_LOCK_EXCEPTION_PATH`. The engine reports what SpotBugs reports on the seven code bases (4 findings:
Elasticsearch `server` 3, Guava 1), and SpotBugs no longer runs FindUnreleasedLock in real runs.
`resources/flow.rs` follows each `lock()` call (a site) over the flow graph to every way out of the method, telling
paths that took an exception edge from those that did not. SpotBugs never reports `CWO_CLOSED_WITHOUT_OPENED` on
lab code (an `unlock()` with no `lock()` before it, twice in a row or on some paths only), so the engine does not
either.

What SpotBugs does, as measured (`tests/fixtures/spotbugs/unreleased*`):

- SpotBugs looks only at classes whose own code (lambdas included, nested and anonymous classes not) calls a method
  or constructor that javac names on a class of `java.util.concurrent.locks` that is no interface: `new
ReentrantLock()`, `ReentrantLock::new`, `readLock()` on a `ReentrantReadWriteLock`, `LockSupport.parkNanos(1)`.
  A class that only calls `Lock.lock()` or `ReadWriteLock.readLock()`, calls a method only `Object` declares
  (`hashCode()` on a `ReentrantLock`), or names such a class in a cast, `instanceof` or class literal, is not
  reported (`unreleased20`, `unreleased22`).
- Only `lock()` without arguments on a value whose type is `java.util.concurrent.locks.Lock` or a subtype takes a
  lock; `lockInterruptibly()` and `tryLock()` take nothing, and calls named `lock`/`unlock` on other classes count
  for nothing. A method that never calls `unlock()` on a `Lock` is not reported (it takes the lock for its caller);
  an `unlock()` of another lock is enough, but only for a `lock()` that some path leads from to an `unlock()`:
  a lock taken after the last unlock is taken for the caller too (`unreleased22`). Methods whose name holds `lock` in any case are skipped, lambdas too
  when the method around them is (javac names them after it).
- `unlock()` releases the locks taken on the same object as the code names it: a field by its name (even after a
  store to it), the same parameter or local value, any array element (`a[0]` and `b[1]` alike), and any call result
  (`readLock()` and `writeLock()` alike). A call result, a field, a parameter and each `new` are told apart. A lock
  taken twice is released by one `unlock()`. A lock reached through the instance around an inner class (javac's
  `this$0`) takes nothing, nor does a field of the file that nothing stores into (SpotBugs takes it to be null).
- SpotBugs loses a lock taken on a field of a value that changes from one round of a loop around the `lock()` to
  the next (an array element at the loop's index, the variable of a for-each over an array, a call taking the
  index, a local the loop assigns) when the `unlock()` is reached through another loop inside that one (a loop
  on another branch, or one the code cannot go on from to the `unlock()`, does not count):
  the lock then counts as held on that path (`unreleased21`). A for-each over an `Iterable`, a constant index, a
  field or parameter, the lock value itself in a local, a loop inside a lambda, and a loop that cannot go round
  again (its body always returns) keep the lock.
- A way out still holding a lock is a `return`, the end of the method, or an exception leaving it. Exception edges
  are those of dead stores (above), except that `lock()` and `unlock()` themselves, a `ReadWriteLock`'s
  `readLock()` and `writeLock()`, reading a field of another
  object, a cast to a type the value already has and arithmetic on two literals throw nothing; writing a field of
  another object, `++` on it and an array's `length` do throw, and so does a failing `assert`.
- `UL_UNRELEASED_LOCK` (priority 1) when a path that took no exception edge holds the lock where it leaves,
  `UL_UNRELEASED_LOCK_EXCEPTION_PATH` (priority 2) when only paths through an exception edge do (a `catch` that
  returns counts as such a path). Each pattern at most once per method, on the line of the first such `lock()` call;
  both when one lock leaks on a normal path and another only on exception paths. Lambda bodies count as methods.

### Open streams

`src/java/spotbugs/resources/streams.rs` rebuilds FindOpenStream on the same flow graph as the lock patterns:
`OS_OPEN_STREAM` and `ODR_OPEN_DATABASE_RESOURCE` (priority 2, `may fail to close stream` and `may fail to close
Connection`, `Statement` or `PreparedStatement`). SpotBugs no longer runs FindOpenStream in real runs. The two
`_EXCEPTION_PATH` patterns have priority 3, so they never pass `-medium` and the engine does not report them; they
stay in the pattern lists so the detector can be dropped. Measured on SpotBugs 4.9.8
(`tests/fixtures/spotbugs/open_stream*`, `open_streams*`, `open_db*`):

- Opened: `new` of any subtype of `InputStream`, `OutputStream`, `Reader` or `Writer` (also a class of the file),
  `new ZipFile`, `Files.newInputStream`, `newOutputStream`, `newBufferedReader`, `newBufferedWriter`,
  `newDirectoryStream`, `newByteChannel`, `Class.getResourceAsStream`; `DriverManager.getConnection` and
  `DataSource.getConnection`, and `createStatement`, `prepareStatement` and `prepareCall` on a connection that is not a
  parameter. Not opened: sockets, `URL.openStream`, `RandomAccessFile`, channels, `ResultSet`s, a `ClassLoader`'s
  resource stream, the memory streams (`ByteArray*`, `String*`, `CharArray*`, `Piped*`) and a stream made around one
  of them, or around a parameter, an instance field or `System.in`.
- A stream made around a stream the method opened takes it over: only a close of the outermost one counts, and the
  leak is reported at its `new`. A stream (or connection) that is returned, stored into a field or array, handed to
  a call or to a class that is no stream, or closed under `if (s != null)`, in `finally` or by try-with-resources, is
  not leaked; `getChannel()` hands a stream over too. A stream handed to the `load`, `store` or `save` methods of
  `Properties` and `KeyStore` stays open. A lambda that uses it takes nothing.
- One finding per method and kind of the outermost stream, on the first leaking site in the order SpotBugs builds
  its blocks (the jump target of a branch before the code after it, handlers last). Initializer blocks and field
  initializers are not followed.

### Unsatisfied obligations

`src/java/spotbugs/resources/obligations/` rebuilds FindUnsatisfiedObligation: `OBL_UNSATISFIED_OBLIGATION` when a
path without a checked exception leaves a stream, `Statement` or `ResultSet` open, else
`OBL_UNSATISFIED_OBLIGATION_EXCEPTION_EDGE` when a path through a checked exception does (only in a method where no
type leaks on a normal path). Both are priority 2 and run on the engine; SpotBugs no longer runs the detector.
Measured on SpotBugs 4.9.8 (`tests/fixtures/spotbugs/obligation*`):

- SpotBugs counts open obligations per type (`InputStream`, `OutputStream`, `Reader`, `Writer`, `Statement`,
  `ResultSet`) and never tells two of a type apart. Opened: `new` of a subtype of `FileInputStream`,
  `FileOutputStream`, `FileReader` or `FileWriter`; `getResourceAsStream` on a `Class`; `createStatement` and
  `prepareStatement` on a `Connection` give a `Statement`, `executeQuery` on a `Statement` a `ResultSet`. A local
  declared as a wider type takes the type of what is stored into it.
- Settled: `close()` or `getChannel()` on the type (a `Statement`'s close settles a `ResultSet` too); a static method
  or constructor with a parameter of the type, whatever the argument, one per parameter; a `Closeable` parameter given
  one; returning it or storing it into a field (a `ResultSet` settles a `Statement` too); the side of a `null` test
  where it is `null`; leaving a try-with-resources over one; an anonymous or local class created where it is captured.
  A constructor of a subtype of the type that takes only a value of the type settles one more (two more for subclasses
  of `BufferedReader` and `PrintWriter`), except for `BufferedInputStream`, `DataInputStream`, `ObjectInputStream`,
  `BufferedOutputStream`, `PrintStream`, `DataOutputStream`, `DeflaterOutputStream` and `GZIPOutputStream`. Only
  wrappers measured in the fixtures are listed; this only matters with two or more of a type open at once.
- Only checked exceptions make edges; a `throw` of an unchecked exception ends its path. SpotBugs reports nothing for
  a method when a loop opens more on every round, or a loop head is reached with counts it has not seen while it
  already holds some.
- One finding per method and type, on the line of the step that opened the first obligation still open. Paths that
  reach a point with the same counts keep the step with the fewest calls since, then before it, then the earliest in
  the order SpotBugs builds its blocks; of the ways out with different counts, the earliest step in that order counts.
  Methods, constructors, lambdas and static initializers each count as a method.

### Dataflow patterns (#2264)

The SpotBugs patterns that need dataflow, by analysis. Findings are those on the seven code bases.

| Analysis    | Patterns                                                                                                                | SpotBugs findings                                       | Status                                                                                                                                                                                                                                                                              |
| ----------- | ----------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Nulls       | `NP_NULL_ON_SOME_PATH`, `NP_NULL_ON_SOME_PATH_FROM_RETURN_VALUE`, `NP_NULL_PARAM_DEREF` and the rest of "Null patterns" | 618 same, 29 missed, 73 extra on Elasticsearch `server` | engine; `NP_ALWAYS_NULL`, `NP_NULL_ON_SOME_PATH`, `NP_NULL_ON_SOME_PATH_FROM_RETURN_VALUE` and the three `NP_NULL_PARAM_DEREF*` patterns are on in real runs; `NP_PARAMETER_MUST_BE_NONNULL_BUT_MARKED_AS_NULLABLE` is on in real runs; `NP_GUARANTEED_DEREF` is in #2146 and #2267 |
| Dead stores | `DLS_*`, `IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN`                                                                         | 71                                                      | engine, same findings                                                                                                                                                                                                                                                               |
| Locks       | `UL_UNRELEASED_LOCK`, `UL_UNRELEASED_LOCK_EXCEPTION_PATH`                                                               | 4                                                       | engine, same findings                                                                                                                                                                                                                                                               |
| Streams     | `OS_OPEN_STREAM`, `ODR_OPEN_DATABASE_RESOURCE` (and their `_EXCEPTION_PATH` variants)                                   | 16                                                      | engine; the exception-path variants are priority 3 and not reported                                                                                                                                                                                                                 |
| Casts       | `BC_*`, `NP_NULL_INSTANCEOF`                                                                                            | see "Casts and `instanceof`"                            | engine                                                                                                                                                                                                                                                                              |
| Atomicity   | `AT_*`, `AT_OPERATION_SEQUENCE_ON_CONCURRENT_ABSTRACTION`                                                               | see "Thread patterns"                                   | engine                                                                                                                                                                                                                                                                              |
| Conditions  | `UC_USELESS_CONDITION`, `UC_USELESS_CONDITION_TYPE`                                                                     | see "Useless conditions"                                | engine                                                                                                                                                                                                                                                                              |
| Reads       | `SR_NOT_CHECKED`, `RR_NOT_CHECKED`, `UR_UNINIT_READ`                                                                    | see "Unchecked reads and uninitialized reads"           | engine                                                                                                                                                                                                                                                                              |
| Secrets     | `HARD_CODE_PASSWORD`, `HARD_CODE_KEY`                                                                                   | see "Hard-coded passwords and keys"                     | engine                                                                                                                                                                                                                                                                              |
| Sync        | `IS2_INCONSISTENT_SYNC` (FindInconsistentSync2)                                                                         | 23                                                      | engine, see "Inconsistent synchronization"                                                                                                                                                                                                                                          |
| Obligations | `OBL_UNSATISFIED_OBLIGATION`, `OBL_UNSATISFIED_OBLIGATION_EXCEPTION_EDGE`                                               | 9                                                       | engine, same findings; see "Unsatisfied obligations"                                                                                                                                                                                                                                |

### Unchecked reads and uninitialized reads

`src/java/spotbugs/values/` rebuilds ReadReturnShouldBeChecked (`SR_NOT_CHECKED`, `RR_NOT_CHECKED`) and
FindUninitializedGet (`UR_UNINIT_READ`). Both run on the engine in real runs and SpotBugs no longer runs the
detectors; Lombok modules keep `UR_UNINIT_READ` on SpotBugs, since the constructors Lombok writes run the field
initializers too. Measured (`tests/fixtures/spotbugs/values_reads*`, `values_uninit*`):

- A dropped result (a call statement, a `for` update, the body of a lambda returning nothing) of `skip(long)` or
  `skipBytes(int)` made on a subtype of `InputStream`, `Reader` or `DataInput` is `SR_NOT_CHECKED`; of `read(byte[])`
  or `read(byte[], int, int)` made on a subtype of `InputStream` or `DataInput`, or `read(char[])` or
  `read(char[], int, int)` made on a subtype of `Reader`, `RR_NOT_CHECKED`. The class is the one javac names in the
  call, the type of the receiver, also when it only inherits the method. Nothing on a `ByteArrayInputStream`, no skip
  on an `ImageInputStream`, and nothing when the receiver's class is not on the class path. A `skip` on a
  `BufferedInputStream` is priority 1, the rest priority 2. Each called method is reported once per method, on the
  first call's line.
- `UR_UNINIT_READ` follows a constructor's code in javac's order: the field initializers and initializer blocks run
  after the super call in every constructor that does not start with `this(...)` (and in the implicit one), and a
  `finally` block comes before the `catch` blocks and again, as javac copies it, before each `return`, `break` or
  `continue` that leaves it. The first read of each field of the class itself through `this` (a name, `this.f`,
  `Outer.this.f`, `((Own) this).f`) is reported when no store into that field, on any instance and on any path,
  came earlier. That first read is not reported, and the field is done with, inside a loop javac jumps back in (a
  loop whose body can reach its end or a `continue`; not `do ... while (false)`, and a `for` update javac drops
  when it cannot be reached). Labels, pattern variables and the names they hide are no reads. A read javac
  follows with `ifnonnull` is reported only at priority 1: `f == null` where the condition jumps when false (an
  `if`, a loop, `?:`, a boolean value, the right side of `&&` or `||` there), `f != null` where it jumps when true
  (an `assert`, the left side of `||`, under `!`). `f++`, `f += x` and `null == f` are no such reads; constants are
  inlined. Nothing more is reported after a call made on the class (a method of the class or one it inherits, not
  one `Object` declares, on any instance whose type is the class), a `super.` call, a `new` of the class itself, or
  a call of a method named `start` that is not static and not made on an interface. Static calls, lambdas and
  method references do not count. A constructor with a parameter whose binary class name starts with the class's
  own (the class, a nested class, `AB` for `A`) is skipped.
- Priority 1 names the parameter SpotBugs takes as the one meant: of the parameters of the field's erased type the
  constructor never loads, the one whose name is fewest edits (Levenshtein) from the field's; else, when none or
  several tie, the only parameter of that type at most two edits from it. javac's hidden parameters (the instance
  around an inner class, the name and ordinal of an enum constant) count as loaded. Otherwise priority 2, placed on
  the field.
- Not measured: the hidden parameters of local classes, an `int` parameter only ever incremented (`iinc`).
  Anonymous classes and enum constant bodies are not checked yet, though SpotBugs checks their implicit
  constructors.

### Hard-coded passwords and keys

`src/java/spotbugs/values/secrets/` rebuilds `HARD_CODE_PASSWORD` and `HARD_CODE_KEY`, which six FindSecBugs
detectors report. Both run on the engine in real runs; `ConstantPasswordDetector`,
`IntuitiveHardcodePasswordDetector` and `HardcodePasswordInMapDetector` are left out of SpotBugs (#2961).
`PotentialValueTracker` declares these and the DES and weak-digest patterns but reported no row of its own on
commons-lang, mybatis-3, jackson-databind or 163 lab fixtures; it is a silent pass now (#3086).
`HardcodedPasswordEqualsDetector` and `JschPasswordDetector` are left out too (#3918). Measured
(`tests/fixtures/spotbugs/secrets_*`):

- Each class is followed method by method: the static initializer, then the constructors and methods in source
  order (field initializers inside each constructor that does not start with `this(...)`), then the lambdas. A
  hard-coded value is a string constant, or a `char[]`, `byte[]` or `BigInteger` made from constants: a
  `toCharArray()`, `getBytes()` or `getBytes(String)` of a constant (or `null`), a non-empty array of constant
  elements, a `BigInteger` whose `String` and `byte[]` arguments are all hard-coded. `trim()`, `toString()`,
  `intern()` and `new StringBuilder(constant).toString()` keep a constant. A local holds one only when every path
  gives one; a string ternary needs the same constant on both arms. A string field holds the constant the file
  stores in it when it stores only one; a field with a store of a hard-coded array or number holds it for the
  methods visited after the store.
- Priority 1 for a hard-coded argument at a checked position of a JDK call (`secrets/sinks.tsv`), matched on the
  class javac names in the call: subclasses are not checked. The place is a field an argument was read from, else
  the call that made the hard-coded value, else the sink.
- Priority 2, once per class on its first line, when the class stores a hard-coded array or number in a field whose
  name holds `pass`, `pwd`, `psw`, `secret`, `key`, `cipher`, `crypt`, `des`, `aes`, `mac`, `cert` or `sign`, in
  any case: `HARD_CODE_PASSWORD` when one of them is a `char[]`, else `HARD_CODE_KEY`.
- `HARD_CODE_PASSWORD` at priority 2 on the calling method for a constant handed to a method named `password` or
  `pwd` with one `String` parameter, or one whose name starts with `set` and holds one of them; to `put`, `putIfAbsent` or
  `setProperty` returning `Object` with a constant key holding `password` or `pwd`; and as the passphrase of
  `JSch.addIdentity`: the last argument of an overload with two or more parameters, a `String` constant or, for
  `byte[]`, `getBytes()` of a constant (also through a local). A constant here also follows the taint table's one-source JDK methods and
  methods of the file that return a constant or their argument.
- `HARD_CODE_PASSWORD` at priority 2, once per line and method, for `String.equals(Object)` between a non-empty
  constant (folded, so `"x" + 1` counts) and a local or parameter whose name holds `password` or `pwd` in any case,
  or a value made from one: an array element, a cast, a JDK call or constructor whose taint table row
  (`jdk-taint.tsv`) takes its result from that receiver or argument (`trim()`, `String.valueOf(Object)`,
  `new String(String)`; not `Map.get(key)`, `valueOf(int)`, `Objects.toString` or `strip()`), and for release 8 and
  older a string `+` with a non-primitive side. Fields and empty strings report nothing. SpotBugs also follows
  `String.valueOf(char[])`, `Collections.singletonList` and `singletonMap`, methods of the file that return their
  argument and `getBytes().toString()`; the engine does not yet (#3941).
- Not measured: fields of other files, sinks of libraries beyond the stubs in `secrets_libraries`.

The two Kotlin detectors are ported (`secrets/kotlin.rs`, fixture `kotlin_calls`): `Intrinsics.areEqual` between a
constant and a value named like a password, and `TuplesKt.to` of a key that names one with a constant value. They
look for more words than the Java detectors above (`password`, `passwort`, `pwd`, `secretkey`, `heslo`, `clave`,
`senha` and others). `GoogleApiKeyDetector` is left out with nothing in its place: it reported no row for keys of
30 to 41 characters after `AIza`, as fields, return values, arguments or parts of a URL.

### Useless conditions

`src/java/spotbugs/values/conditions/` rebuilds RedundantConditions: `UC_USELESS_CONDITION` and
`UC_USELESS_CONDITION_TYPE`. Both run on the engine in real runs except in Lombok modules, whose generated setters
the engine does not see. Measured (`tests/fixtures/spotbugs/values_uc_*`):

- Followed values: locals and parameters of the integer types, `char` and `boolean` (boxed ones too, named as the
  variable, also through `intValue()` and the like), instance fields of those types (boxed too) except `long` read
  through `this`, `this$0` (a field of the class just
  outside, from an inner class) or a chain of fields from a local (`this.next.f`, `o.f`), the `length` of an array
  and `length()` of a `String` held that way. Static fields, `long` fields, `double`, `float`, other calls and a value
  compared with another variable are not followed; neither is code of lambdas, field initializers or instance
  initializer blocks.
- Only a comparison with a constant (`x < 3`, `3 > x`, a constant field, a `char` literal, `flag`, `flag == true`)
  narrows a value; a store forgets it, even of a constant. `int v = f` makes `v` stand for `this.f` until either
  changes. A side a known test rules out still runs on, with no value left for the variable: it decides no later
  test and adds nothing where paths meet. Paths that meet keep the union of what each knows. The failing side of an `assert` ends the method, and the
  test of an `assert` is never reported.
- A field read is forgotten by a store into the same field on any object, and by a call when some code of the run
  stores into the field outside constructors and initializers, unless the call has no side effect for SpotBugs: a
  JDK method the return-value table (`returns/jdk.rs`) marks so, made on a JDK class (`E.A.name()` on an enum of the
  run forgets) and without varargs (`Objects.hash` forgets), or a method of the file whose body is not empty, stores
  only into locals and calls only such methods, itself included. Making an object of the file forgets the same
  fields when its constructor stores elsewhere than into its own fields or makes such calls; of the JDK, only
  `Thread`, `File`, `Random`, `Scanner`, `Date`, `ThreadLocal` and `ReentrantLock` were measured to forget. Making a
  lambda, an anonymous class or an array and an array store forget nothing; entering a `synchronized` block is a
  call.
- `UC_USELESS_CONDITION`: what the method knows decides the comparison. `UC_USELESS_CONDITION_TYPE`: the range of
  a `short` or `char` decides it alone, whatever else is known; never for a `char` against 0 or less; for a `byte`
  only against -128 (`b < -128`, `b >= -128`); never for other types (an `int` against `Integer.MAX_VALUE` is
  silent).
- Priority 1 when the side the comparison rules out starts code that no path reaches without taking a side some
  known test of the method rules out; the `0`/`1` arms of
  `test ? 1 : 0` do not count, nor does a comparison javac compiles to a value (`q = x > 3`, `return x > 3`), which
  is always 2. A priority 2 finding is dropped when another test compared the value with the same constant before
  (for the type, when the constant is inside the type's range or next to it). A test whose two sides reach the same
  code (`if (x < 3) {}`) is not reported. Of the findings of a method with the same pattern and fact, only one is
  kept: the first in priority, then the last in the code (a test in a `finally` block counts for each copy javac
  makes of it).
- The message states what is known: the comparison when it always holds, its negation when it never does
  (`x >= 3`, `this.flag == false`), on the line javac gives the comparison. A constant from 32 to 127 shows its
  character, `x >= 50 ('2')` (not for a `long`), one above 128 its hex form, `x >= 200 (0xc8)`, a `long` beyond the
  `int` range `L`; a `char` shows its literal (`'\n'`, `'\\'`, `'\''`) where it has one.
- Not measured: purity of methods and constructors of other files (methods are treated as changing fields,
  constructors as not), JDK constructors beyond the measured ones (treated as not changing fields), a `char` against
  a negative constant inside a narrowed range.

### Optional nulls, end-of-stream casts and ignored `putIfAbsent`

Three detectors SpotBugs never fired on the benchmark projects: OptionalReturnNull (`NP_OPTIONAL_RETURN_NULL`, in
`src/java/spotbugs/methods/booleans.rs`), FindBadEndOfStreamCheck (`EOS_BAD_END_OF_STREAM_CHECK`,
`src/java/spotbugs/values/streams/`) and DontIgnoreResultOfPutIfAbsent (below). All run on the engine in real runs and
SpotBugs no longer runs any of them. Measured one class per SpotBugs run (`tests/fixtures/spotbugs/optional_returns`,
`end_of_stream*`):

- `NP_OPTIONAL_RETURN_NULL` follows `NP_BOOLEAN_RETURN_NULL` (a `null` handed straight to `return`, also as the
  last arm of `?:`, the arm javac keeps of a `?:` with a constant condition, or the last case of a `switch`
  expression, and in lambda bodies; one per method) for a method that returns `java.util.Optional` or Guava's
  `Optional` (not `OptionalInt` and the like), always priority 1. For both, a `finally` with no statements is no
  cleanup: javac writes no handler for it.
- `EOS_BAD_END_OF_STREAM_CHECK`: an `int` returned by a `read` the compiled code makes on `FileInputStream` or
  `FileReader` (or a subclass of `FileInputStream` that does not declare it), cast to `byte` or `char` (through
  `(int)` casts and unary `+`) and compared with -1 (`==`, `!=`) or with a literal 0 (`< 0`, `>= 0`, `0 > x`,
  `0 <= x`). The cast value counts on the stack, or in variables once the `read` result was kept in one, until
  that first variable is written again. Priority 2, one per compiled method. SpotBugs keeps the detector's state
  from one method and class to the next, so a cast in one class can be reported at a comparison in the next one it
  analysed (all the `end_of_stream3` expectations come from one SpotBugs run per class); that order-dependent leak
  is not copied.
  - Initializer code is part of each constructor that does not start with `this(...)` (the default constructor
    when there is none), named `new p.C(..)`, in source order before the constructor's own code; one finding per
    constructor, on the first hit. Static initializer blocks and static field initializers make the static
    initializer, named `p.C.<static initializer for C>()`. A constructor that starts with `this(...)` has only
    its own code.
  - The first variable counts as not written only along the paths that reach the comparison: where paths meet, a
    write on any of them ends it, so a write in a branch that returns, throws or leaves the loop before the
    comparison does not matter, and a write after the comparison inside a `while`, `for` or `do` loop does (the
    loop head meets it). A write in an `if` that falls through ends it. A cast value in a variable counts the
    same. Not matched: a `catch` handler entered after the write by an explicit `throw` still sees the first
    variable as not written in SpotBugs, and not in the engine.
- `RV_RETURN_VALUE_OF_PUTIFABSENT_IGNORED` (DontIgnoreResultOfPutIfAbsent, `src/java/spotbugs/values/puts.rs`,
  `tests/fixtures/spotbugs/values_puts1`): a statement `putIfAbsent` on a subtype of `ConcurrentMap` (not a `HashMap`)
  whose value argument is a local or parameter (through parentheses and casts) that is read again afterwards, or in
  the next round of a loop the call is in; not in lambda bodies, and not for a field, a `new` or a constant. The
  other arm of an `if` or `switch`, code after a `return` or `throw` of the same block, and code after a write that
  always runs first do not count. The message names the variable the value was first held in (`w = v` names `v`) and
  the compiled method, one per method and variable on the first call's line; the SARIF place is the variable
  under the called method. The priority follows the value's type (1 for arrays, collections, maps and classes that
  hold one, 2 for interfaces, abstract classes and classes with a non-final field, 3 otherwise, which a `-medium`
  run does not report); JDK classes are told by name.
- Not copied yet: for both patterns, a result marked nullable in other ways SpotBugs honours (an inherited
  JSR-305 or SpotBugs `@Nullable`, `@Nonnull(when = MAYBE)` and the like, `@UnknownNullness`).

### Casts and `instanceof`

`src/java/spotbugs/casts/` rebuilds FindBadCast2: the `BC_*` cast patterns and `NP_NULL_INSTANCEOF`. SpotBugs no
longer runs the detector. A forward dataflow over each method's control flow graph tracks, per local, the type the
compiled code has for its value, whether that type is exact, and where the value came from. Measured
(`tests/fixtures/spotbugs/casts*`, all priorities):

- A value's type is the erased declared type, or for a field the one type every store of the file gives it (stores in
  code javac drops behind a constant condition do not count). `new` makes an exact type; `Collection.toArray()` an
  exact `Object[]`. A catch parameter has the types the `try` body can throw that the clause catches, met as the
  verifier meets classes, counting unchecked exceptions as `RuntimeException` (and `Error`); of a multi-catch only
  the first type counts. Where two paths meet, a known null takes the other side's type.
- Nothing is reported for an array element, for the result of a static or private method, for a type variable, for
  a cast from `Object`, for a cast inside a `try` that catches `ClassCastException`, or for a cast to a type the
  method already cast the value to.
- `BC_IMPOSSIBLE_CAST` / `BC_IMPOSSIBLE_DOWNCAST` (a downcast when the target is a subtype), high: the value is of an
  exact type, a final class, or an array and the target is not one of its supertypes, or the two are unrelated
  classes, or the target is a final class that does not implement the source interface.
  `BC_IMPOSSIBLE_DOWNCAST_OF_TOARRAY`, high: a cast of `toArray()` to an array type.
- `BC_IMPOSSIBLE_INSTANCEOF`, medium (high for an array), and `BC_VACUOUS_INSTANCEOF`, medium, by the same rules;
  `NP_NULL_INSTANCEOF`, medium, for a value known to be null. The branch an impossible `instanceof` of a local
  never takes is not followed.
- `BC_BAD_CAST_TO_ABSTRACT_COLLECTION`: a `Collection` cast to `List`, `Set` or `SortedSet`.
  `BC_BAD_CAST_TO_CONCRETE_COLLECTION`: a collection or map interface cast to `ArrayList`, `HashMap` and the other
  JDK classes. `BC_UNCONFIRMED_CAST`: any other downcast or cross cast of a parameter, field, caught exception,
  merged or new value; `BC_UNCONFIRMED_CAST_OF_RETURN_VALUE`: of the result of an instance method, always low.
- Priorities, where plain means a parameter of a public method (an interface member, a static initializer):
  `BC_BAD_CAST_TO_ABSTRACT_COLLECTION` high when plain, else medium; `BC_BAD_CAST_TO_CONCRETE_COLLECTION` from
  `Collection` the same, from the others one step lower; `BC_UNCONFIRMED_CAST` medium when plain, else low. An
  earlier `instanceof` to the target lowers a finding two steps, two or more to other types one. An unconfirmed cast
  drops one step more to an interface or from an abstract class or interface, and one when the target is the only
  class of the run below an abstract source. A cross cast from a class of the run that no class of the run joins with
  the target rises two steps from a concrete class, one from an abstract class, to a class, or when the interface
  has implementors, never above high.
- The place is the variable the value came from (a parameter or catch parameter keeps its name through copies), the
  field under the class of the method, the called method or constructor, or the method itself for arrays and for
  `instanceof` always true or null.

Known differences, all low priority and so not shown: SpotBugs knows the one JDK class below some JDK interfaces
(`Queue` to `ArrayDeque`, `Runnable` to `Thread`) and drops a step for them; it reports a cast of the result of a
static method when the method is in a library; and a cross cast from a library class gets no adjustment from the
engine.

### Statement patterns

Patterns that look at single statements or at one method's switches (`src/java/spotbugs/statements/`), measured on
the same seven code bases (same / missed / extra, all seven together):

| Pattern                                                                  | Findings   |
| ------------------------------------------------------------------------ | ---------- |
| `DCN_NULLPOINTER_EXCEPTION`                                              | 26 / 0 / 0 |
| `JLM_JSR166_UTILCONCURRENT_MONITORENTER`, `JLM_JSR166_LOCK_MONITORENTER` | 35 / 0 / 0 |
| `PREDICTABLE_RANDOM` (FindSecBugs)                                       | 41 / 0 / 0 |
| `VO_VOLATILE_INCREMENT`                                                  | 22 / 0 / 0 |
| `WMI_WRONG_MAP_ITERATOR`                                                 | 33 / 0 / 0 |
| `SF_SWITCH_FALLTHROUGH`, `SF_SWITCH_NO_DEFAULT`                          | 52 / 0 / 0 |

With these the engine takes 13.2 s wall, 46.6 CPU s and 0.6 GB on Elasticsearch `server`, 10.2 s on Nacos.

What was measured (fixtures `tests/fixtures/spotbugs/stmt_*`):

- Lock patterns use the type a field was given, not its declared type. SpotBugs forgets those types for a class
  whose class literal (`X.class`) appears anywhere in the analysed code, and an `assert` reads the class literal
  of its top-level class; the declared type is used then. A parameter typed by a type variable is never reported.
- `PREDICTABLE_RANDOM`: `new Random(...)`, `ThreadLocalRandom.current()`, `Math.random()`, also inside lambdas, and
  every constructor of a class that extends `java.util.Random` (at `super(...)`, or at the constructor or class
  line when the call is implicit).
- `PREDICTABLE_RANDOM_SCALA`: `new scala.util.Random(...)` and the `next*` methods of the `scala.util.Random`
  object (`scala.util.Random$`), also in classes that extend it; the message names the Scala generator.
- `VO_VOLATILE_INCREMENT`: `++`, `--`, `+= 1`, `-= 1` (only `+= 1` for `long`) and `f = f + 1` on a volatile
  `int` or `long` instance field, when the value is not used.
- `WMI_WRONG_MAP_ITERATOR`: a `get(key)` on the map whose `keySet()` produced the key (enhanced `for`, an
  iterator's `next()`), not for `TreeMap`'s sorted siblings, `EnumMap` or `ConcurrentHashMap`; once per method
  and map field, plus once for all local maps.
- The switch patterns read the compiled switch, so the cases are laid out the way javac emits them: a `break`
  at the very end emits nothing, pending jumps join the `break` that follows, a block that declares variables
  ends on its closing brace, a loop's back jump counts as running on, `finally` and `synchronized` end in a
  rethrow, and a jump that lands on a loop's back jump becomes a jump back. A fall through is reported when a
  method has fewer than 4 of them in all its switches, or one stores a field the next case stores again. The
  default is missing when the code before the default jump target runs on into it and no forward jump goes
  further; a loop's back jump counts too when javac emits a table with holes (they jump to the default). A last
  `case null -> {}` in a pattern switch is a fall through for SpotBugs.

Each of these findings carries what SpotBugs' SARIF names (#2418, `src/java/spotbugs/place.rs`): the method,
the field (a map field for the map-iterator pattern) or the local, and the priority that sets the SARIF level
(`JLM_JSR166_LOCK_MONITORENTER` is priority 1, the others 2). A finding in a field initializer or an initializer
block is named once for each constructor that does not start with `this(...)`, or for the static initializer;
a finding inside a lambda names the lambda's method. A lock finding lists the lock's type and the method, as
SpotBugs does (#2474): a lock on `this` names the local `this`, one on `Outer.this` the `this$<depth of Outer>`
field javac reads last (in a constructor of the class just inside `Outer`, the constructor's parameter of that
name), and SARIF names a lock field under the class of the method that reads it, keeping the field's package in the
name when it is not the method's. Locks on the same line that name the same place are one finding
(`tests/expected/spotbugs-arguments.json`). `tests/expected/spotbugs-places.json` holds the places
SpotBugs' SARIF gives for the fixtures, and the SARIF results of real runs match SpotBugs' on all seven code bases.

`REC_CATCH_EXCEPTION` is described under "Ignored results, reboxing and caught exceptions".

### Unsafe hash comparison (FindSecBugs)

`UNSAFE_HASH_EQUALS` (#2471, `src/java/spotbugs/taint/hashes.rs`) is a name-based taint analysis, not a class-shape
check: a local or parameter named like a hash (`hash`, `md5`, `digest` or `sha`, but not `shad`, `shap`, `shall`,
`share` or `sharp` alone) is the source, and `String.equals(Object)` or `Arrays.equals(byte[], byte[])` with a
tainted side is the sink, reported at priority 2 on the method and the line of the call's `(`. Fields, catch
parameters, `MessageDigest.digest` results and `hashCode()` are no sources; `trim`, `toLowerCase`, `substring`,
`valueOf`, `String.format` and builder calls keep the taint, other calls and a string `+` drop it. The engine
follows locals without regard to statement order and reads called methods of the same file only. The fixture
`tests/fixtures/spotbugs/hash_equals` is written from the lab measurements. Recompared with SpotBugs 4.9.8 (#2959):
the same lines; SpotBugs lists line 48 twice (two comparisons on it) and the engine once, as findings with one
pattern and message on one line of a method are one.

### Injection patterns (FindSecBugs)

`PATH_TRAVERSAL_IN`, `PATH_TRAVERSAL_OUT`, `SQL_INJECTION_JDBC`, `SQL_INJECTION_SPRING_JDBC`, `SQL_INJECTION_JPA`,
`COMMAND_INJECTION`, `LDAP_INJECTION`, `SCALA_PATH_TRAVERSAL_IN` and `SCALA_COMMAND_INJECTION` (#2528), and the SQL
patterns of other libraries (#3912, below), run on the taint layer (`src/java/spotbugs/taint/`, model in its
`mod.rs`). FindSecBugs 1.14.0 is LGPL and its configuration files were not read: the sinks in
`taint/injection-sinks.tsv` were found by calling every public method and constructor of the JDK, servlet, JPA,
Spring JDBC and Spring LDAP classes with a parameter value and keeping those it reported, together with the sink
files nitpicker hands FindSecBugs (a test checks that each of their rows is in the table). What was measured:

- A call is a sink when the class it names in the compiled code, or any supertype of it, has a row for the
  method's name and erased parameter types; overriding changes nothing, and constructors count too (`new Sub(p)`
  of a `File` subclass, and its `super(p)`). The finding names the call as compiled: that class and the JVM
  descriptor. An anonymous class's `new` is the superclass constructor call in that class's constructor, and
  a `new` of an inner or local class is no sink, since javac adds parameters to its constructor.
- With several sink arguments, the last one whose value is not safe decides the finding alone.
- Priority 1 for a tainted value, 2 for an unknown one (both are SARIF warnings). A value that comes from a
  parameter waits for the whole run: a call anywhere that hands the parameter (also a constructor's, through
  `new`, `this(...)` and `super(...)`) a tainted value makes it priority 1, and calls that only hand safe values
  drop it.
- The line is javac's: a call's is the line of its `(`, a `new` takes the line javac started last before it (the
  statement, a declaration's or `try` resource's name, a `do` loop's condition, or a call evaluated before
  it). Findings alike in all, down to the parameters they come from, collapse into one.
- `DirContextAdapter.lookup(String)` of Spring LDAP is not a sink, although its interfaces' method is.
- Scala (lab on Java stubs of the public Scaladoc surface, no scala-library jar): only the module instance is a sink,
  not the static forwarder. `Source$.fromFile(String|URI, Codec|String)` (position 0) is `SCALA_PATH_TRAVERSAL_IN`;
  `Process$.apply` (String or Seq command, and the Seq arguments or environment, not the directory) and the
  `package$` conversions `stringToProcess` and `stringSeqToProcess` are `SCALA_COMMAND_INJECTION`. `fromFile(File, ...)`,
  `fromURI`, `fromURL`, the `Process.apply(File|URL|ProcessBuilder)` overloads and the `!`, `!!`, `run` and
  `lazyLines` methods report nothing. A lower-case qualifier such as `scala.sys.process.package$` resolves to a class
  when one by that name exists and no variable takes the name.
- `CommandInjectionDetector` and `LdapInjectionDetector` are left out of SpotBugs (#2961). `PathTraversalDetector`
  is left out too (#3911). For class files of release 8 or older, javac builds a `+` of strings with a
  `StringBuilder`, and FindSecBugs then merges the taint of both sides (a constant and a parameter give priority 3,
  hidden); from release 9 the concatenation is `invokedynamic` and unknown (priority 2). The engine takes the
  release from `--release` or `--source` (`tests/fixtures/spotbugs/taint_release8`).
  `SqlInjectionDetector` is left out too (#3912): all ten of its patterns are on the engine.
- A sink row may name the method's erased return type; a call matches it only when the method it names returns
  that type, since FindSecBugs looks up the whole JVM descriptor. Hibernate 5 and 6 `Session` and OpenJPA's
  `OpenJPAEntityManager` narrow `createQuery(String)` and `createNativeQuery` to their own query types, so those
  calls are no `SQL_INJECTION_JPA`; `createQuery(String, Class)` of OpenJPA returns `TypedQuery` and is one.

#### Hibernate, JDO, Turbine, Vert.x, Slick and Anorm (#3912)

`SQL_INJECTION_HIBERNATE`, `SQL_INJECTION_JDO`, `SQL_INJECTION_TURBINE`, `SQL_INJECTION_VERTX`,
`SCALA_SQL_INJECTION_SLICK`, `SCALA_SQL_INJECTION_ANORM` and the generic `SQL_INJECTION` use the same layer and
rules. Labs called every public method and constructor of the release jars (Hibernate 3.6, 4.3, 5.6 and 6.6, JDO
3.1, Turbine 2.1 and 2.3, Torque 3.3 and 5.1, Vert.x SQL client 4.5 and SQL common 3.9, Slick 3.3 and 3.5, Anorm
2.5 and 2.7) with an unknown value, then each sink with a constant and a request parameter. Fixtures
`taint_sql_hibernate`, `taint_sql_hibernate3`, `taint_sql_libraries` and `taint_sql_scala` hold stubs with the
jars' descriptors. What was measured:

- Hibernate: `Session.createQuery(String)` returning `org.hibernate.Query` (3, 4) or `org.hibernate.query.Query`
  (5, 6), `createSQLQuery(String)` only where it returns `SQLQuery` (3, 4), and the three
  `Restrictions.sqlRestriction` overloads (position 0; `Expression` inherits them).
- JDO: the five `PersistenceManager.newQuery` overloads that take a query or filter string (the string's
  position), `Query.setFilter` and `Query.setGrouping`.
- Turbine: the six `org.apache.turbine.om.peer.BasePeer.executeQuery` overloads of Turbine 2.1 (position 0, also
  through a peer subclass). Torque's own `BasePeer` and Turbine 2.3 or later report nothing of this pattern.
- Vert.x: `SqlClient.query` and `preparedQuery`, and `SqlConnection.prepare(String)` and
  `prepare(String, Handler)` of the 4.x client (pools and connections through their interfaces). The 3.x
  `SQLConnection` reports nothing.
- Slick: the `SQLActionBuilder(Seq, SetParameter)` constructor of Slick 3.3 (position 0); Slick 3.5 changed it and
  reports nothing. `Seq$.apply` and `Predef$.wrapRefArray` keep the taint of what they are handed; `List$.apply`
  gives an unknown value.
- Anorm: the receiver of `SimpleSql.as`, `execute`, `executeInsert`, `executeQuery` and `executeUpdate`, and
  position 0 of `BatchSql$.apply(String, Seq, Seq)` (2.5 only). `package$.SQL(String)` and `sqlToSimple` keep the
  taint of the statement, so a constant statement reports nothing; `SimpleSql.on` gives an unknown value.
- Generic `SQL_INJECTION`: no API of these libraries or of Hibernate 2, R2DBC, Commons DbUtils, Jdbi, Sql2o,
  MyBatis, Spring R2DBC, jOOQ, Ebean, Querydsl SQL, Cayenne, iBATIS 2, the DataStax driver and OpenJPA reports it;
  the message was read from a run with a sink file that names the pattern.

#### Redirects and outgoing requests (#2529)

`UNVALIDATED_REDIRECT` and `URLCONNECTION_SSRF_FD` use the same layer, priorities and waiting rules (fixture
`taint_web`, labs on a fixture of servlet stubs for `javax` and `jakarta` and on every public method and
constructor of `java.net.URL`, `URI`, `URLConnection` and `HttpURLConnection`). Their messages are fixed text.
What was measured:

- `HttpServletResponse.sendRedirect(String)` is a sink on its argument, for `javax` and `jakarta` alike. The
  detectors match the class the call names exactly: a call on `HttpServletResponseWrapper` or on another
  implementation of the response reports nothing (`exact` rows).
- `setHeader` and `addHeader(String, String)` are sinks on the value only when the name is the constant
  `Location`, in any case; a constant that holds it counts, a local too. Any other constant name, and a name that
  is not a constant (a parameter, a field, a tainted value, a concatenation), report nothing. A tainted value
  handed straight to the header reports nothing either; a value that comes from a parameter waits for the run, and a
  caller that hands it a tainted value raises it to priority 1. The engine reads the constant name through the
  crypto values (`held`), so a name FindSecBugs derives from a call on a constant, such as `LOCATION.toLowerCase()`,
  is not found.
- The receiver of `URL.openConnection()`, `openConnection(Proxy)`, `openStream()`, `getContent()` and
  `getContent(Class[])` is a sink (a `this` position, after the arguments); `openConnection(Proxy)` is a sink on its
  argument too. A constant receiver reports nothing, `URLConnection.getInputStream()` is no sink, and `URL`,
  `URI` and `HttpURLConnection` have no other sink.
- Every `URL` constructor carries its string and URL arguments into the receiver (`jdk-taint.tsv`), so
  `new URL(tainted).openStream()` is priority 1; `URI.create`, `new URI(String)` and `toURL()` carry it too. A
  concatenation with a tainted part is unknown, priority 2.
- `SSRFDetector` is left out (see "Detectors for Scala"). `UnvalidatedRedirectDetector` is left out (#3917).

Measured on the labs (2,149 findings, one lab difference below) and six code bases, same / missed / extra:
commons-lang 11 / 0 / 0, mybatis 27 / 0 / 0, jackson-databind 4 / 0 / 0, javaparser-core 5 / 0 / 0, Guava
10 / 2 / 0, Nacos 246 / 0 / 3. Elasticsearch could not be built for this run. The engine needs the library jars
to resolve sink calls, so a Gradle run hands it the whole compile class path (SpotBugs there gets only the jars
the build makes, and finds most sinks by name). Known differences (#2632 for the `for` cases):

- Nacos: FindSecBugs knows the static fields of other classes it visited before, so its result depends on its
  visiting order (`TlsFileWatcher`, `SelfTrustManager`).
- Guava (`ClassPath`, `new File(entry)` over `Splitter.split(...)`): an enhanced `for` over an `Iterable` that an
  anonymous or nested class of the run implements is unknown for FindSecBugs when that class's `iterator()`
  calls other code; the engine takes the element from the value of the iterable. In the other direction, in a lab
  only, a `for` over some JDK collections made in the method (`HashSet`, `ArrayDeque`, `LinkedList`, a `keySet()`)
  is safe for FindSecBugs and unknown for the engine.

#### Servlet XSS and response splitting (#2986)

`XSS_SERVLET` and `HTTP_RESPONSE_SPLITTING` use the same layer and waiting rules (fixture `taint_xss_splitting`,
labs on servlet stubs, the OWASP encoder, ESAPI, Commons Text and Lang, Spring and Guava escapers). What was
measured:

- XSS sinks: `PrintWriter`'s `print`, `println`, `write`, `append`, `printf` and `format` with text, `char` or
  `Object` values, `ServletOutputStream.print` and `println(String)`, and the message of `sendError(int, String)`
  and `setStatus(int, String)`, for `javax` only. `PrintStream`, `Writer`, `JspWriter` and primitive values are no
  sinks. Priority 1 for a tainted value, 2 for an unknown one.
- XSS is checked only in classes that declare a field, a parameter or a local variable (a lambda's, a pattern's or
  a `for` loop's too) of a servlet response type, `javax` or `jakarta`: `ServletResponse`, `HttpServletResponse`
  and their wrappers, by name. A cast, a class literal, a returned type, an array, a type argument, a subclass, an
  abstract method's parameter and a nested class's variables do not count. A value that comes from a parameter is
  raised to priority 1 only by calls made in such classes.
- Splitting sinks: the name and the value of `setHeader` and `addHeader`, the `Cookie` constructor and
  `Cookie.setValue`. Only tainted values are reported, at priority 2, in any class.
- Encoders tag the value they return: an XSS encoder makes no XSS finding, a URL encoder neither XSS nor splitting
  (rows in `taint/jdk-taint.tsv`), and `replace` of a line break (`"\r"`, `"\n"` or the `char`) or a `replaceAll`
  pattern holding one makes no splitting finding. A tagged value handed to a parameter counts as safe for the
  waiting rule.

Real code: commons-lang 3.14.0, jackson-databind 2.17.0 and mybatis 3.5.16 (release jars, sources jars) give the
same rows for both patterns. SQL escapers (`escapeSql`, `encodeForSQL`) are not modelled as safe for SQL yet
(#3614).

#### Log forging and the other injection sinks (#2520)

`CRLF_INJECTION_LOGS`, `XPATH_INJECTION`, `SPEL_INJECTION`, `EL_INJECTION`, `SCRIPT_ENGINE_INJECTION`,
`EXTERNAL_CONFIG_CONTROL`, `SMTP_HEADER_INJECTION`, `HTTP_PARAMETER_POLLUTION`, `BEAN_PROPERTY_INJECTION`,
`SPRING_FILE_DISCLOSURE`, `STRUTS_FILE_DISCLOSURE`, `FORMAT_STRING_MANIPULATION` and `TRUST_BOUNDARY_VIOLATION` use the
same layer (fixtures `taint_log_forging`, `taint_more_sinks`, `taint_new_objects`, `taint_typed_values`,
`taint_kept_objects`, `taint_static_fields`, `handled_pages` and `expressions`). The sinks are rows of `taint/injection-sinks.tsv`, measured by handing
each public method of the libraries a tainted value at every position. `OGNL_INJECTION` and
`SEAM_LOG_INJECTION` are among them. What was measured:

- `REQUESTDISPATCHER_FILE_DISCLOSURE` is an `include` or `forward` of a `javax.servlet.RequestDispatcher`, reported for a
  dispatcher of a path that is no constant. The `jakarta` one is not reported, as by FindSecBugs.
- `XSS_JSP_PRINT` is a `print`, `println` or `write` on a `JspWriter` in a class that extends `HttpJspBase`, which is
  what a JSP compiles to. `XSS_SERVLET` is not reported in such a class, as in FindSecBugs.
- `SPEL_INJECTION` is also every constructor call of a class whose simple name ends in `SpelView`, in any case,
  `super()` and `this()` included, whatever it is given (`handled/calls.rs`).

- `CRLF_INJECTION_LOGS` is reported at priority 2 for a tainted value and 3 for an unknown one. A value counts as clean
  only with both line breaks taken out. A parameter whose callers in the run hand it only safe values stays a priority 3
  finding, since other callers (a framework, an interface) may not show in the run.
- `SMTP_HEADER_INJECTION` needs both line breaks taken out too, and `HTTP_PARAMETER_POLLUTION` a URL encoder (`url` in
  `taint/jdk-taint.tsv`; `Encode.forUri` and the HTML encoders are none).
- `FORMAT_STRING_MANIPULATION` and `TRUST_BOUNDARY_VIOLATION` are priority 3 for an unknown value, below what a run
  reports, so the engine reports tainted values only.
- A field, method result, cast or pattern of some JDK types (`Long`, `BigDecimal`, `Instant`, `java.util.Date`, `SAFE` in
  `taint/kinds.rs`) is always safe; a parameter of such a type is not, nor is a value of a subclass.
  A number or boolean is safe once it is boxed, wherever that happens.
- A method body of the run counts before the table row of a library method it overrides.
- Some JDK methods (`String.valueOf(Object)`, `Collections.max`) make an argument unknown only while it is still the
  object `new` made; the first call that adds to it ends that (`spoils-new` in `taint/jdk-taint.tsv`).
- A log call leaves the objects it takes as they were, and so does any call an object it takes among a variable number of
  arguments. Every other call without a table row makes an object it takes unknown.
- A new array of primitive values or with several lengths is unknown for FindSecBugs. It holds no text, so the hardened
  engine takes it as what it holds.
- After a method stores a value in a static field, it reads that value merged with what the class holds in the field,
  even when the store was a constant. The hardened engine reads the stored value alone, and takes a field
  as tainted when any method of the class stores a tainted value in it. FindSecBugs goes by the order it reads the
  methods in, so a few reads of a field with a constant initializer or in a lambda differ from the engine (a known
  difference).
- `toString()` of an enum is safe only where the written type is `java.lang.Enum` itself (`exact` in the table).

Real code: on 42 released libraries, among them Hadoop, Solr, Kafka clients, Hibernate, Jetty and Spring, these thirteen
patterns and the two of the next section give 8,862 rows that match SpotBugs. The engine does not report 145 findings of
`FORMAT_STRING_MANIPULATION`, `TRUST_BOUNDARY_VIOLATION`, `XPATH_INJECTION` and
`INFORMATION_EXPOSURE_THROUGH_AN_ERROR_MESSAGE` that are priority 3 and that a run hides. Of `CRLF_INJECTION_LOGS` it misses
380 and adds 31, most of the misses in five libraries whose class path lacks classes or whose sources are Kotlin, and of
`IMPROPER_UNICODE` it misses 18.

#### Case changes and printed stack traces (#2520)

`misused/` holds two checks that judge a call without following its values (fixtures `unicode_transforms` and
`error_message_exposure`):

- `IMPROPER_UNICODE` (priority 3): every call of `String.equalsIgnoreCase`, `Normalizer.normalize`, `IDN.toASCII` and
  `URI.toASCIIString`, and each `toLowerCase` or `toUpperCase` in a method that also calls `String.equals` or
  `String.indexOf` on any text, or has a `switch` over text with a label for a value.
  `languages/java/adapters/security/decisions` then drops those that decide nothing.
- `INFORMATION_EXPOSURE_THROUGH_AN_ERROR_MESSAGE` (priority 2): `printStackTrace` with a `PrintWriter` or `PrintStream`,
  on an exception whose written type is one of twelve. Known difference: the hardened engine leaves out a trace that goes
  to `System.out`, `System.err`, or through a writer made in the same method into a `StringWriter` or
  `ByteArrayOutputStream`, because none of them reaches a client by itself. One written to memory stays when the method
  uses a servlet response.

#### Uploads, templates, permissions, redirects and entities (#2520)

`handled/` holds twelve FindSecBugs detectors (fixtures `handled`,
`handled_pages`, `gadgets` and `validation`); the module comments give what was measured:

- `FILE_UPLOAD_FILENAME` (priority 2), `WEAK_FILENAMEUTILS` (3), `TEMPLATE_INJECTION_FREEMARKER` and
  `TEMPLATE_INJECTION_VELOCITY` (2), each a call judged by its class, its name and at most one constant argument.
- `DESERIALIZATION_GADGET` (2 with a call on `Method` or `Constructor`, else 3): a serializable class whose `readObject`
  or `readResolve`, or whose `invoke` as an `InvocationHandler`, makes more than three calls (#3612). Known difference:
  of the calls javac adds by itself, those of `+` and `+=` on text, `for` over a collection, `assert`, `finally`
  (twice), a bound method reference and `outer.new` are counted, and those of boxing, `switch`, `if` on a constant
  and try-with-resources are not.
- `SPEL_INJECTION` (2): a constructor of a `*SpelView` class, described with the other injection sinks.
- `JSP_INCLUDE` (1): a `JspRuntimeLibrary.include` of a path that is not a known text, even
  one joined from a text and a number.
- `MODIFICATION_AFTER_VALIDATION` (3): a `replace`, `replaceAll` or `replaceFirst` of a `String` that
  `Pattern.matcher` was handed earlier in the method's code, whatever the branches. The two are matched by what is
  written, so two calls of one method count as one value, as in FindSecBugs.
- `OVERLY_PERMISSIVE_FILE_PERMISSION` (2): a permission or a `chmod` command that grants every user access.
- `SPRING_UNVALIDATED_REDIRECT` (2): a `redirect:` target joined to a value, in a class with a request mapping.
- `ENTITY_LEAK` and `ENTITY_MASS_ASSIGNMENT` (2): a persistence class returned or taken by a request mapping method.

Known differences, also with `--spotbugs-exact`:

- FindSecBugs misses a redirect written with `+` in a class compiled for Java 9 or later; the engine reports it.
- FindSecBugs judges `PosixFilePermissions.fromString` by the last constant the method loaded; the engine judges the
  argument, and reports nothing for one that is no constant.

The hardened engine also leaves out a redirect whose `+` joins the prefix to numbers only.

#### Assertions, resource lookups, unsafe settings and tags (#2520)

`practice/` holds five detectors that judge one construct on its own (fixtures `practice_assertions`,
`practice_classes` and `practice_resources`), `misused/settings.rs` and `misused/typing.rs` two kinds of unsafe setting
(fixture `misused_settings`), and `taint/markup.rs` the check of text appended to tags (fixtures `taint_markup` and
`taint_markup_release8`). The module comments give what was measured for each. The patterns:

- `AA_ASSERTION_OF_ARGUMENTS` (priority 3), `ASE_ASSERTION_WITH_SIDE_EFFECT` and `ASE_ASSERTION_WITH_SIDE_EFFECT_METHOD`
  (3), `CI_CONFUSED_INHERITANCE` (3), `DM_NUMBER_CTOR` (2) and `UI_INHERITANCE_UNSAFE_GETRESOURCE` (1 to 3).
  `DM_FP_NUMBER_CTOR` is always priority 3 and hidden.
- `LDAP_ANONYMOUS` (3), `PERMISSIVE_CORS` (1, and 2 for a value of unknown origin), `JACKSON_UNSAFE_DESERIALIZATION`
  (1), `TDES_USAGE` (3) and `POTENTIAL_XML_INJECTION` (2).

Known differences, also with `--spotbugs-exact`:

- A static method called in an `assert` is not reported. SpotBugs reports it for some classes and not for others.
- SpotBugs takes a loop step after an `assert` that ends the loop body as part of the assertion; the engine does not.
- SpotBugs sometimes takes the stores of a constructor for part of an assertion of another method; the engine does not.
- A local that holds `DESede` and is not `final` counts for TDES_USAGE also where it is joined with a mode, as for
  DES_USAGE.
- `new Integer(x)` after `x++` or `x += 500` is reported although SpotBugs knows the value is not cached.
- A tag written with unicode escapes, and a tag held only by a constant of another file whose name has a lower-case
  letter, are not seen.
- An anonymous bind whose setting name and `none` both come from the file's own names for constants of another file is
  not seen.
- An origin read from a static field that is not final is not followed to its initializer.

The hardened engine also leaves out `assert on = true`, a method in an assertion whose first word only starts like a
verb (`address()`), `this` as an argument in an assertion, a lookup of a constant name that starts with `/`, an appended
value that was escaped in the same method and an origin that was looked up before it is sent back
(`tests/spotbugs_practice_false_positives.rs`).

Real code, the release jars of 42 open-source Java libraries with their sources, SpotBugs on the class files and the
engine with `--spotbugs-exact` on the sources, same / missed / extra: `CI_CONFUSED_INHERITANCE` 259 / 0 / 0,
`AA_ASSERTION_OF_ARGUMENTS` 283 / 15 / 1, `POTENTIAL_XML_INJECTION` 68 / 8 / 2, `DM_NUMBER_CTOR` 23 / 0 / 0,
`UI_INHERITANCE_UNSAFE_GETRESOURCE` 8 / 0 / 1, `PERMISSIVE_CORS` 3 / 0 / 0, both `ASE_*` 5 / 8 / 0 and `LDAP_ANONYMOUS`
1 / 0 / 0; `JACKSON_UNSAFE_DESERIALIZATION` and `TDES_USAGE` find nothing there. Not counted are the assertions that the
build of hibernate-core adds to its class files (853 and 1,168 findings), which its sources do not hold. The hardened
engine reports 629 of the 650.

#### Number puzzlers, static fields and unusual `equals` (#2520, #4583)

Eighteen patterns, measured on lab code; the module comments give the rules.

- `puzzlers/` (fixtures `puzzlers_*`): `IM_BAD_CHECK_FOR_ODD`, `IM_AVERAGE_COMPUTATION_COULD_OVERFLOW`,
  `ICAST_QUESTIONABLE_UNSIGNED_RIGHT_SHIFT`, `RV_NEGATING_RESULT_OF_COMPARETO` and
  `RV_CHECK_COMPARETO_FOR_SPECIFIC_RETURN_VALUE` (priority 2), `BSHIFT_WRONG_ADD_PRIORITY` and `DMI_BAD_MONTH` (1 or 2)
  and `DLS_OVERWRITTEN_INCREMENT` (1). FindPuzzlers and MethodReturnCheck have more patterns, so they stay in
  `spotbugs-left.json`. So does `UnreadFields`, which reports `ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD`.
- `static_fields/` (fixtures `static_*`): `ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD` (1 or 2),
  `SSD_DO_NOT_USE_INSTANCE_LOCK_ON_SHARED_STATIC_DATA` (2), `LI_LAZY_INIT_STATIC` (2) and `LI_LAZY_INIT_UPDATE_STATIC`
  (1 or 2). `events.rs` lists what a method does in the order of its instructions, `held.rs` what a field is known to
  hold and `always.rs` whether every way to a write passes a test.
- `equality/unusual.rs` and `equality/asked.rs` (fixture `equality_unusual`): `EQ_OVERRIDING_EQUALS_NOT_SYMMETRIC`,
  `EQ_UNUSUAL`, `EQ_COMPARING_CLASS_NAMES` and `EQ_GETCLASS_AND_CLASS_CONSTANT` (2), `EQ_ALWAYS_TRUE` and
  `EQ_ALWAYS_FALSE` (1). `testing.txt` lists the JDK classes whose `equals` tests `instanceof` the class, found by
  subclassing each one.

Known differences, also with `--spotbugs-exact`:

- A counter SpotBugs folds to a constant (`int c = 0; c++; c % 2 == 1`), `"abc".length() % 2` and a loop on a local
  copied from a parameter (`int i = n; while (i > 0)`) count as odd checks of an unknown value.
- A test for `null` of a value that cannot be `null` (`if (x.self() == null)` where `self` returns `this`) makes
  SpotBugs forget what a static field holds, so the write after it gets another priority; the engine keeps it. The same
  goes for a `finally` whose `try` cannot throw.
- A lazy start in the handler of a `try` that returns (`try { return load(); } catch (E e) { X = other(); }`) is
  reported.
- A superclass read only from a class file outside the JDK is not known to test `instanceof` itself.
- SpotBugs keeps quiet about an `equals` whose code takes 9 or 11 bytes, as the one of `Object` does. The engine knows
  the shapes that make sense (`return this == o`, `return field.test(o)`) and calls the others unusual, such as
  `if (o == null) { seen = true; } return false;`.
- `INT_BAD_COMPARISON_WITH_NONNEGATIVE_VALUE` is also reported for a local that holds a constant on one way and a
  parameter on the other (`term = found ? given : -1`, once `term >= 0` is known); SpotBugs loses such a value.
- `DMI_BAD_MONTH` names the class the variable is declared with; SpotBugs names the one of the object
  (`Date d = new java.sql.Timestamp(now)`). A line that shifts by several sums keeps one `BSHIFT_WRONG_ADD_PRIORITY`.
- Known upstream bug: once a method locked `X.class` or `getClass()`, SpotBugs says nothing about a later
  `synchronized (this.lock)` on an instance field in the same class. The engine reports it
  (`SSD_DO_NOT_USE_INSTANCE_LOCK_ON_SHARED_STATIC_DATA`, fixture `static_locks/leaked`).
- Before Java 11 javac reads a `private static` field of a nested class through a method. SpotBugs counts that call for
  `LI_LAZY_INIT_STATIC` (`if (X == null) { X = Holder.X; }`); the engine does not.

`tests/expected/spotbugs-differences.json` lists the few lab lines where the engine differs, also from other patterns.

The hardened engine also leaves out an odd check of a value the code shows is never negative, a shift of a value that
was never a `byte` or `short`, a shift by a sum in parentheses, an average of two `char`, `short` or `byte` values, a
minus before the `compareTo` of a JDK class, the end of an object (`if (X != null) { X.close(); X = null; }`), an
`equals` beside a `canEqual`, a constant `equals` that also returns something else (`try { ... } catch
(ClassCastException e) { return false; }`), and an unusual `equals` that asks `Class.isInstance` or hands its argument
to a method of the project or to one that cannot be resolved (`tests/spotbugs_puzzlers_false_positives.rs`).

The same 42 libraries, findings that are shown (priority 1 and 2), same / missed / extra: 85 / 1 / 1. That is
`ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD` 23, `EQ_UNUSUAL` 15, `RV_CHECK_COMPARETO_FOR_SPECIFIC_RETURN_VALUE` 9,
`EQ_OVERRIDING_EQUALS_NOT_SYMMETRIC` 8, `SSD_DO_NOT_USE_INSTANCE_LOCK_ON_SHARED_STATIC_DATA` 7, `IM_BAD_CHECK_FOR_ODD`
and `RV_NEGATING_RESULT_OF_COMPARETO` 6 each, `LI_LAZY_INIT_STATIC` 3, `LI_LAZY_INIT_UPDATE_STATIC` and
`EQ_GETCLASS_AND_CLASS_CONSTANT` 2 each, and `EQ_ALWAYS_TRUE`, `EQ_ALWAYS_FALSE`,
`ICAST_QUESTIONABLE_UNSIGNED_RIGHT_SHIFT` and `BSHIFT_WRONG_ADD_PRIORITY` 1 each. The missed one is a `private` field
read before Java 11 and the extra one a local with a constant on one way, both listed above. The other four patterns
find nothing there. Class files whose sources are not in the source jar are not counted.

The eighteen patterns cost 1.2 of 49.9 CPU seconds on solr-core (349,000 lines) and 0.5 of 26.1 on hadoop-common
(309,000 lines), SpotBugs rules alone on the quicker engine build.

#### Names, start order, unset fields and ignored exceptions (#2520, #4583, #4584)

Nineteen patterns, measured on lab code; the module comments give the rules.

- `naming/` (fixtures `names_*`): `NM_WRONG_PACKAGE`, `NM_VERY_CONFUSING` and their `_INTENTIONAL` twins,
  `NM_LCASE_HASHCODE`, `NM_LCASE_TOSTRING`, `NM_BAD_EQUAL`, `NM_METHOD_CONSTRUCTOR_CONFUSION` and
  `NM_CLASS_NAMING_CONVENTION`.
- `sequence/` (fixture `start_order`): `IC_INIT_CIRCULARITY` and `SI_INSTANCE_BEFORE_FINALS_ASSIGNED`.
- `attributes/` (fixtures `unset_fields`, `masked_fields`): `UWF_UNWRITTEN_FIELD`, `UWF_NULL_FIELD`,
  `NP_UNWRITTEN_FIELD`, the two `_PUBLIC_OR_PROTECTED_FIELD` twins, and `MF_CLASS_MASKS_FIELD`. Its detector was on
  the list of dropped ones (#3024); it is ported because Spring Boot lost findings of it when its modules stopped
  starting SpotBugs (#7348).
- `catches/ignored/` (fixtures `ignored_exceptions*`): `DE_MIGHT_IGNORE`.
- `puzzlers/entries.rs` (fixture `reused_entries`): `DMI_ENTRY_SETS_MAY_REUSE_ENTRY_OBJECTS`.

The other patterns of these detectors are always priority 3, so they are on `HIDDEN_AT_MEDIUM`: `NM_CONFUSING` (91
findings in the 42 libraries below and 14 in the fixtures `names_*`), `DE_MIGHT_DROP` and `MF_METHOD_MASKS_FIELD`
(none at `-low` in the libraries, and none for the shapes their descriptions name, fixture `hidden_shapes`).

A field is unset only when the run never stores into it. A store into a field of that name on an object whose type is
not known counts, also with `--spotbugs-exact`. What the hardened engine takes for a store beside that is under [Known
differences from SpotBugs](#known-differences-from-spotbugs).

Known differences, also with `--spotbugs-exact`:

- SpotBugs does not take a load or store of a `long[]` or `double[]` element for a dereference of the array; the engine
  does (`NP_UNWRITTEN_FIELD`).
- A field set to `null` only, where the `null` comes from a choice with two `null` arms, and one that a constructor may
  leave before the store, can get another priority or be missed.
- A field that only another file dereferences is `UWF_NULL_FIELD` at priority 2 in some orders of the files, 1 in
  SpotBugs.
- `DE_MIGHT_IGNORE` misses a `catch` of a try-with-resources with a `return` inside a `null` test, one in a `finally`
  right before a returned value, and one in a handler after a `switch` that always returns. It has one extra finding
  for a handler that throws its exception again after a `try` that ends with a `throw`. A `try` that ends with a
  `break` to a label around it is missed too.
- A `switch` whose other groups leave the method, and the `finally` copy javac writes before the `catch`, can move the
  end of the range `DE_MIGHT_IGNORE` reads.
- The bridge methods javac adds for generic and covariant overrides are not looked at for `NM_VERY_CONFUSING`, and a
  class of the run called `Object` is not told from `java.lang.Object` for `NM_BAD_EQUAL`.
- SpotBugs reports `OBL_UNSATISFIED_OBLIGATION_EXCEPTION_EDGE` for a lambda made while a stream is open, which cannot
  throw. The engine does not.

Compared with SpotBugs on 42 libraries, counting the findings that are shown: 93 match, 16 are missed (8 of them
`UC_USELESS_VOID_METHOD`, #7437) and 9 are extra. Of the misses, 3 are in classes older versions of javac compiled.

The patterns cost 4 to 9 of 65 CPU seconds on solr-core (349,000 lines) and about 1 of 31 on hadoop-common (309,000
lines), SpotBugs rules alone on the quicker engine build, with a few seconds between two runs of the same rules. On
Spring Boot (784,000 lines of Java with its tests) that is about 9 to 20 CPU seconds and 3 to 5 s of wall time on 4
cores, 1 to 2 % of a quick run on a project that is already compiled (an estimate, scaled by lines from solr-core).
Backstage: none, it has no Java.

#### Unrelated types, constants and classes that cannot be hashed (#3473, #7399)

Nineteen patterns, which take `FindRefComparison`, `FindHEmismatch` and `FindUnrelatedTypesInGenericContainer` off
`spotbugs-left.json`. The module comments give the rules.

- `compare/calls/` (fixtures `unrelated_equals*`): `equals` between types that are never equal.
  `EC_UNRELATED_TYPES` (1 or 2), `EC_UNRELATED_CLASS_AND_INTERFACE` (1 or 2), `EC_UNRELATED_INTERFACES`,
  `EC_BAD_ARRAY_COMPARE`, `EC_INCOMPATIBLE_ARRAY_COMPARE` (2) and `EC_ARRAY_AND_NONARRAY` (1).
- `compare/calls/collections.rs` (fixtures `unrelated_contains*`): `GC_UNRELATED_TYPES` (1 or 2),
  `DMI_COLLECTIONS_SHOULD_NOT_CONTAIN_THEMSELVES` (1), `DMI_USING_REMOVEALL_TO_CLEAR_COLLECTION` and
  `DMI_VACUOUS_SELF_COLLECTION_CALL` (2). `calls/known.rs` follows type arguments with a value, so
  `List names = names()` still holds strings (fixtures `unrelated_contains_raw*`).
- `RC_REF_COMPARISON_BAD_PRACTICE` (2, fixtures `constant_references*`): `==` between a boxed value and a constant.
- `equality/covariant.rs` (fixtures `covariant_equals*`): `EQ_SELF_USE_OBJECT`, `EQ_SELF_NO_OBJECT`,
  `EQ_OTHER_USE_OBJECT`, `EQ_OTHER_NO_OBJECT`, `EQ_DONT_DEFINE_EQUALS_FOR_ENUM` and `CO_SELF_NO_OBJECT`.
- `equality/unhashable.rs` (fixtures `unhashable*`): `HE_USE_OF_UNHASHABLE_CLASS` and
  `HE_SIGNATURE_DECLARES_HASHING_OF_UNHASHABLE_CLASS`.

Equal findings of one method are one, on the line SpotBugs meets first. `compare/visits.rs` walks the method in that
order: blocks breadth first, the failing way of a test before the other.

`EQ_ABSTRACT_SELF`, `CO_ABSTRACT_SELF`, `HE_HASHCODE_USE_OBJECT_EQUALS` and `HE_HASHCODE_NO_EQUALS` only ever get
priority 3, which is not shown: a `-low` run gives it to all their findings in the fixtures `covariant_equals*`,
`unhashable` and `hashcode_equals`, and to the 21 on the real libraries. `GC_UNCHECKED_TYPE_IN_GENERIC_CALL` was never
seen, not in the fixtures and not on the libraries, so it is in `NEVER_SEEN`.

Known differences, also with `--spotbugs-exact`:

- For a value declared as an interface SpotBugs places the finding at the `equals` of some class that implements it;
  the engine places it at the interface's.
- Of several equal findings around a `synchronized` block or a `try`, the engine may name another line than SpotBugs.
- SpotBugs takes two types for unrelated until it has read a class that is of both, so `List` and `Deque` are apart
  unless the code uses a `LinkedList`. The engine never reports types that a class of the JDK joins
  (`compare/calls/shared.txt`), and reports two common interfaces of the JDK also where SpotBugs has read no class of
  either. A class of a dependency that joins two types is not looked for.
- A field inherited from a generic class (`class Kid extends Base<String>`, `all.contains(3)`) has its type arguments;
  SpotBugs loses them. A variable that holds an anonymous class is taken for its superclass.
- In code more than two loops deep, type arguments that change inside the inner loops are not followed.
- `EC_NULL_ARG` is found for `equals(null)`, not yet for a variable known to be `null` (#2982).
- The type arguments a value came with are lost when it comes out of a `switch` expression or an array, is stored in
  the variable of an `instanceof` pattern, or was stored in the middle of a `try` that its handler reads it after.
- Known upstream bug: SpotBugs fails on a whole class in which a collection of arrays of a primitive is asked for
  another array. The engine reports nothing for that call and goes on.

The hardened engine also leaves out an `equals` the code expects to be false (`assertFalse(a.equals(b), "text")`,
`assert !a.equals(b)`), the same for a call of a collection, a
collection of `? super X`, which may hold anything above `X`, and a class without `hashCode` in an `IdentityHashMap`,
which does not call it (`tests/spotbugs_equality_false_positives.rs`).

On 41 of the libraries above SpotBugs shows five findings of the nineteen patterns, `RC_REF_COMPARISON_BAD_PRACTICE` 4
and `GC_UNRELATED_TYPES` 1. The engine reports the same five.

### Untrusted input patterns (FindSecBugs)

`OBJECT_DESERIALIZATION` (#2990, `src/java/spotbugs/serial/deserialization.rs`), `REDOS` (#2991,
`src/java/spotbugs/taint/redos.rs`) and `SAML_IGNORE_COMMENTS` (#2991, `src/java/spotbugs/xml/saml.rs`), measured
on lab code and left to the engine; fixtures `objectdeserializationdetector_deserializ` and
`redosdetector_samlignorecommentsdetector`. Real code (the projects above) gives the same rows.

- OBJECT_DESERIALIZATION (priority 1): each `readObject()` or `readUnshared()` call on an `ObjectInput`, once per
  line and method, except in a method named `readObject` of a serializable class. Method references and other
  readers (`XMLDecoder`) are no finding.
- REDOS (priority 2): a constant handed to `Pattern.compile(String)` or `String.matches(String)` whose text the
  check in `redos.rs` flags (a quantified group closed around another quantified group). The check reads the text
  character by character; on about 9,000 generated expressions it matches FindSecBugs but for one shape with
  braces after a bracket (#3613). Hardened, see "Known differences from SpotBugs". It is also the `regexp` of a
  `javax.validation.constraints.Pattern` or `jakarta` one on a field (priority 3, no line). Known upstream bug: there
  FindSecBugs prints the class's name where the expression belongs; the engine prints the expression.
- SAML_IGNORE_COMMENTS (priority 1): `setIgnoreComments(false)` on OpenSAML 2's `BasicParserPool` or
  `StaticBasicParserPool`, as the call names the class, with the constant `false` (a local holding it too).
- `DESERIALIZATION_GADGET` is in `handled/` (see "Uploads, templates, permissions, redirects and entities").

### Crypto patterns (FindSecBugs)

Crypto patterns of FindSecBugs detectors that look at one call, constructor or class (#2534,
`src/java/spotbugs/crypto/`), labs in
`tests/fixtures/spotbugs/crypto_*`. FindSecBugs 1.14.0 is LGPL: what follows was measured on labs, its code and
configuration were not read. The twelve detectors of the crypto patterns are left out of SpotBugs
(`-omitVisitors` names plugin detectors when `-pluginList` comes first) and their patterns come from the engine
(#2959); `EsapiEncryptorDetector` and `PredictableRandomDetector` are left out too (#3917, #3913).
`SSRFDetector` is left out: see "Detectors for Scala".

- WEAK_MESSAGE_DIGEST_MD5 (priority 1) and WEAK_MESSAGE_DIGEST_SHA1 (priority 2): `MessageDigest.getInstance` and
  Commons Codec `DigestUtils.getDigest(String)` of a name that is `MD2`, `MD4`, `MD5` or `SHA`, `SHA1`, `SHA-1` in
  any case (the message shows it in capitals); `Signature.getInstance` judges the part before the first `with`
  (case kept: `SHA1WithRSA` is not reported); `DigestUtils.md2*`, `md5*`, `sha`, `sha1*`, `shaHex` and the
  `get…Digest()` methods by their fixed name. Not `Mac` (`HmacMD5`), `getDigest(name, fallback)` or `new
DigestUtils(…)`.
- `Cipher.getInstance`, every overload: CIPHER_INTEGRITY unless the name starts with `RSA`, is `ECIES`, or holds
  `/GCM/`, `/CCM/`, `/EAX/`, `/OCB/`, `/CWC/` or `/GCM-SIV/`; ECB_MODE for `AES`, `DES` or `DESede` alone or
  followed by `/ECB/`; PADDING_ORACLE when the name holds `/CBC/PKCS5Padding` (all priority 1, case kept).
- DES_USAGE (`DES` or `DES/…` in any case) and RSA_NO_PADDING (`RSA/…/NoPadding`) for `Cipher.getInstance` and
  `KeyGenerator.getInstance`, priority 2. TDES_USAGE does the same for `DESede`, priority 3.
- The name is what SpotBugs' operand stack knows: constants, `+` of known parts, `toString()` and `intern()` of
  one, a `?:` with the same string on both sides, a local whose reaching stores all give one string, and a field
  whose stores in the whole run all give one string (an instance field also needs every constructor not starting
  with `this(...)` to set it, in its own code, an initializer or an initializer block; a field Lombok may set holds
  nothing known). Findings that read a field wait until every file is read. Parameters, calls such as
  `String.valueOf` or `toUpperCase`, and values captured by lambdas are unknown.
  DES_USAGE is different: it reads the string constants a method loads, so it is also reported for a literal
  handed through `new String(..)`, `String.valueOf`, `toUpperCase`, `toLowerCase`, `substring` or a method of the
  code's own (also through a local), and for a static field of the same class whose initializer does, or any static
  field a static block sets. It is not reported for an instance field, a static field of another class with an
  initializer, `w += "S"` or `"DES" + p`. A string stored in a `try` block or `finally`, on both sides of an `if`/`else`, in a `do` body or by a switch expression, a `final` local read in a lambda, and a `?:` on a constant condition are folded too (a `catch` store is not).
- CUSTOM_MESSAGE_DIGEST: a class whose direct superclass is `java.security.MessageDigest` (abstract, local and
  anonymous ones too, not `MessageDigestSpi` or a subclass of such a class), on the first line of the class.
- NULL_CIPHER and HAZELCAST_SYMMETRIC_ENCRYPTION: each call of the constructor of `NullCipher` or Hazelcast's
  `SymmetricEncryptionConfig`, also in an anonymous class and in the constructors of a class extending one.
- ESAPI_ENCRYPTOR: `encrypt` and `decrypt` called on a value written as ESAPI's `Encryptor` itself (not a
  subinterface or `JavaEncryptor`).
- BAD_HEXA_CONVERSION: `Integer.toHexString` after a call of `digest` written against `MessageDigest` in a method's
  instructions (javac's order: a `for` update after the body, a `finally` block after the `try` block and after
  each `catch` block); what is converted does not matter. Once per method, on the line of its first instruction.
- RSA_KEY_SIZE, BLOWFISH_KEY_SIZE and STATIC_IV (priority 2). A size is an `int` or `char` constant from -32768 up,
  outside -1 to 5 (values javac pushes with `iconst` or `ldc` are not seen); of a `?:` with two constant sides it is
  the second. A local that is not a constant variable is not one.
  - RSA_KEY_SIZE: each `initialize(size)` or `initialize(size, random)` written against `KeyPairGenerator` itself,
    size under 1024, when a call of `KeyPairGenerator.getInstance(name)` or `getInstance(name, provider name)` with a
    name starting with `RSA` in any case always runs before it in the method (paths of exceptions left out), on any
    generator. SpotBugs' path rule is looser than "always" in places (#2778).
  - BLOWFISH_KEY_SIZE: once per method, on the last `init(size)` or `init(size, random)` written against
    `KeyGenerator` itself, size under 128, when the method calls `KeyGenerator.getInstance` with the constant
    `Blowfish` as its last argument, anywhere.
  - STATIC_IV: each `new IvParameterSpec(..)` and constructor of a direct subclass, unless the method calls
    `Cipher.getIV()` anywhere, or calls `nextBytes` on a value written as `SecureRandom` that always runs before it.
- Calls are on the line of their `(`. Findings with the same pattern and message on one line of a method are one.

Labs: 435 findings same, none missed or extra. On the comparison code bases, SARIF results: Nacos 2 / 0 / 0
(WEAK_MESSAGE_DIGEST_MD5, BAD_HEXA_CONVERSION), commons-lang, guava, jackson-databind, javaparser-core and
mybatis-3 0 / 0 / 0. Elasticsearch could not be built for this run.

### Detectors for Scala

The engine reads Java sources only, so a detector that is left out no longer reports on Scala or Kotlin classes,
whatever it reported there.

- `XssMvcApiDetector` also fires on Java code that calls Play, and is ported: `SCALA_XSS_MVC_API` is an
  `as(contentType)` on a `play.api.mvc.Result` whose content is not known to be safe, unless the type is a constant
  other than `text/html` (fixture `play_results`). Known difference: two such calls on one line are one finding.
- `SSRFDetector`'s `SCALA_PLAY_SSRF` gave no row on any lab (stubs, Play WS 2.5 and 2.8, the standalone client, Scala
  class attributes), and `SslDisablerDetector` gave none on Java code, where its two patterns come from the engine's
  other checks. Both are left out.

### TLS patterns (FindSecBugs)

Eight FindSecBugs patterns of TLS, sockets, mail and LDAP settings (#2534, `src/java/spotbugs/tls/`), labs in
`tests/fixtures/spotbugs/tls_*`, measured the same way as the crypto patterns and left to the engine the same way.
`WeakTLSDetector`, `WeakTrustManagerDetector` and the two socket detectors are left out of SpotBugs (#2960).
`LdapEntryPoisoningDetector` and `InsecureSmtpSslDetector` are left out too (#2961, #3917).

- WEAK_TRUST_MANAGER and WEAK_HOSTNAME_VERIFIER (priority 2): in a class or interface that is an
  `X509TrustManager` (directly, through a superclass or a subinterface; `TrustManager` alone does not count), each
  `checkClientTrusted`, `checkServerTrusted` and `getAcceptedIssuers`, and in a `HostnameVerifier` each `verify`,
  whose code makes no call and reads no instance field, whatever its parameters. A call is also a `new`, a lambda or
  method reference, joined strings, boxing, a `for` over a collection, a `switch` on strings or enums, `try` with
  resources and `assert`; `throw e`, `return null`, static fields, constants, strings javac folds (`"a" + 1`) and
  stores to fields are not. A local captured by an anonymous class, `Outer.this` and a record component are field
  reads. On the line of the method's first instruction.
  Lambdas are not classes and never count.
- UNENCRYPTED_SOCKET, UNENCRYPTED_SERVER_SOCKET and DEFAULT_HTTP_CLIENT (priority 2): each call of a constructor of
  `java.net.Socket`, `java.net.ServerSocket` and the no-argument one of Apache HttpClient's `DefaultHttpClient`:
  `new`, an anonymous class, and a direct subclass's constructors (`super(..)` written or not). The socket message
  names the class whose code makes the call (the anonymous class for one, an enum constant with a body too). Factories are not calls.
- INSECURE_SMTP_SSL (priority 1, with FindSecBugs' leading space and spelling): each `setSSLOnConnect(true)` in a
  method that never calls `setSSLCheckServerIdentity(true)` written against the same class, for calls written
  against Commons Email's `Email`, `MultiPartEmail`, `HtmlEmail` or `ImageHtmlEmail` (not `SimpleEmail`, not a
  class of one's own). The argument must be what javac writes as the constant `true` (a constant `?:` or a `final`
  constant local too); a plain local holding it does not count. A lambda is a method of its own.
- SSL_CONTEXT (priority 2): `SSLContext.getInstance(protocol)` without a provider, protocol `SSL` in any case.
- LDAP_ENTRY_POISONING (priority 2): `true` as the flag of `setReturningObjFlag` or the fifth argument of the
  six-argument `SearchControls` constructor, written against `SearchControls` itself (a direct subclass's
  `super(..)` counts).
- SSL_CONTEXT and LDAP_ENTRY_POISONING judge the value as the crypto names are judged: `boolean` constants, locals
  and fields are followed as strings are. LDAP_ANONYMOUS is judged in `misused/settings.rs`.

Labs: all findings and places the same. Nacos (the comparison code base with such findings): WEAK_TRUST_MANAGER 3
and UNENCRYPTED_SERVER_SOCKET 1, same / missed / extra 4 / 0 / 0.

### Cookie patterns (FindSecBugs)

Four FindSecBugs cookie patterns (#2534, `src/java/spotbugs/cookies/`), labs in `tests/fixtures/spotbugs/cookies`,
measured and left to the engine like the crypto patterns. Servlet's `javax` and `jakarta` classes behave the same.
`CookieFlagsDetector` and `PersistentCookieDetector` are left out of SpotBugs (#2960), `UrlRewritingDetector` too
(#3917).

- HTTPONLY_COOKIE and INSECURE_COOKIE (priority 2): each `new Cookie(..)` (the class itself) stored straight into a
  local, unless `setHttpOnly(true)` or `setSecure(true)` is called later in the method's code on a local in the
  same slot javac gives it, written against that `Cookie` class. Slots, not variables: a call through an alias does
  not count, and a variable that reuses the slot later covers every cookie stored there before it. Only the
  constant `true` counts (a constant `?:` or `final` constant local too), wherever the call is. Parentheses and a
  cast between the `new` and the local do not matter; a cookie returned, passed or stored without a local is not
  followed. On the line of the `new`. Lambdas, static initializers and the initializers a constructor runs are
  methods like any other. A `catch` of a `try` whose body makes no code is left out, as javac leaves it out.
- COOKIE_PERSISTENT (priority 2): `setMaxAge(age)` written against `Cookie` itself with an age of 31536000 seconds
  or more, the age judged as the crypto names are (`int` and `Integer` fields and locals too, arithmetic of known
  numbers, `x++`, `x--` and `x op= v`, casts to `int` or `long`, `Integer.valueOf`; a `for` loop's update makes its
  variable unknown).
- URL_REWRITING (priority 1): each call of `encodeURL`, `encodeRedirectURL`, `encodeUrl` or `encodeRedirectUrl`
  written against `HttpServletResponse` itself; method references are not calls.
- COOKIE_USAGE is excluded by nitpicker's SpotBugs configuration, so CookieReadDetector is not ported.

Labs: all findings and places the same. Nacos: HTTPONLY_COOKIE 2 and INSECURE_COOKIE 2, 4 / 0 / 0.

### XML parser patterns (FindSecBugs)

Ten FindSecBugs patterns of XML parsers, factories and `XMLDecoder` (#2534, `src/java/spotbugs/xml/`), labs in
`tests/fixtures/spotbugs/xml_parsers` and `xml_factories`, measured and left to the engine like the crypto patterns.
The six detectors of these patterns are left out of SpotBugs (#2960).

- XXE_DOCUMENT `DocumentBuilder.parse`, XXE_SAXPARSER `SAXParser.parse`, XXE_XMLREADER `XMLReader.parse` and
  XXE_XPATH `XPathExpression.evaluate` with an `InputSource` (priority 2, on the line of the call): every overload,
  the call written against that class itself (a subclass, `XMLFilter`, `XMLFilterImpl` or `XPath.evaluate` is not
  reported), a parser from a parameter or a field too, once per method, pattern and line (`twice` on two lines is
  two findings). The finding is dropped when the same method (a lambda is its own, a constructor holds the
  initializers it runs) calls `setFeature` on any class, before or after the parse and on any factory, with any value,
  after the last string javac loads with `ldc` was `http://apache.org/xml/features/disallow-doctype-decl` or
  `http://javax.xml.XMLConstants/feature/secure-processing`, or calls `setEntityResolver` written against an
  interface (`XMLReader`, any other; not `DocumentBuilder`'s). Nothing else counts: `external-general-entities`
  and the other features, `setProperty`, `setAttribute` (`ACCESS_EXTERNAL_DTD`), `setXIncludeAware`,
  `setExpandEntityReferences`, `setDTDHandler`. The name is judged from the last `ldc` before the call, not from
  the argument: a constant or `final` local, `DOCTYPE.trim()` and a `?:` count, a parameter or a non-`final` field
  does not, a `println(DOCTYPE)` just before `setFeature(name, ..)` does, and an `ldc` of an `int` outside the
  `short` range, a `float` or a class literal in between does not.
- XXE_XMLSTREAMREADER (priority 2): `createXMLStreamReader`, `createXMLEventReader` and `createFilteredReader` of
  `XMLInputFactory`, every overload. Dropped by `setProperty(name, false)` in the same method with the same last
  `ldc` rule for `javax.xml.stream.supportDTD` or `javax.xml.stream.isSupportingExternalEntities`, and a value of
  the constant `false`, `Boolean.FALSE`, `Boolean.valueOf(false)` or a `?:` of such; `true`, a parameter, a
  non-`final` local or field, a string or `null` do not. The `setFeature` and `setEntityResolver` rules above do not
  apply to it, nor does this one to them.
- XML_DECODER (priority 1): each constructor call of `java.beans.XMLDecoder`, whatever its arguments and whatever
  is done with it: `new` (in a lambda or an initializer too), an anonymous class of it, and a direct subclass's
  `super(..)`; not a subclass's own `new`, a method reference or `readObject`. Once per method and line.
- Messages: `The use of DocumentBuilder.parse(...) (DocumentBuilder) is vulnerable to XML External Entity attacks`
  (`SAXParser.parse(...) (SAXParser)`, `XMLReader.parse(...) (XMLReader)`, `XPathExpression.evaluate(...) (XPath
API)`), listing `DocumentBuilder.parse(...)` as the argument; stream readers say `The XML parsing is vulnerable
to XML External Entity attacks`.

- XXE_DTD_TRANSFORM_FACTORY and XXE_XSLT_TRANSFORM_FACTORY (priority 2): reported together on the line of each call
  of `TransformerFactory.newInstance` (any overload; `SAXTransformerFactory.newInstance` too, also through an
  instance, the message naming the class written), once per method, pattern and line, whether or not the factory is
  used (`newTransformer`, `newTemplates`, `newDefaultInstance`, a factory from a parameter or a field are not
  reported, nor is a call written against a subclass). Both messages list `TransformerFactory.newInstance(...)`:
  `The use of TransformerFactory.newInstance(...) (TransformerFactory) is vulnerable to XML External Entity attacks`
  and `The use of TransformerFactory.newInstance(...) is vulnerable to XSLT External Entity attacks`. The settings
  are those of the whole method (a lambda is its own), before or after the call, on any object: the DTD one is
  dropped by `setAttribute(ACCESS_EXTERNAL_DTD, "")`, the XSLT one by `setAttribute(ACCESS_EXTERNAL_STYLESHEET, "")`,
  both by `setFeature(FEATURE_SECURE_PROCESSING, true)`. The calls are read from the last constants javac loads
  with `ldc`, like the parser calls: the attribute name is the last but one and the value must be the last, the
  constant empty string (`"all"`, `" "`, `null`, a variable or a field set nothing); the feature name is the last
  one and the value the constant `true` (`Boolean.TRUE`, a variable or a call set nothing). They can be taken back
  by a later call: `setAttribute(DTD, "all")` or with a variable, and `setFeature(secure, false)` or any value that
  javac ends with `false` (`!x`, `&&`, `||`, a comparison, a `?:` with `false` last). `setProperty`, other names
  and other features set nothing.
- XXE_SCHEMA_FACTORY (priority 1, `XML schema processing is vulnerable to XML External Entity attacks`): each
  `SchemaFactory.newSchema` call (every overload, a factory from a parameter or a field too, nothing for a call
  written against a subclass), with the same once-per-line rule and whole-method settings. Dropped by
  `setFeature(secure-processing, true)`, or by `setProperty(ACCESS_EXTERNAL_DTD, "")` and
  `setProperty(ACCESS_EXTERNAL_SCHEMA, "")` both, read like the attribute calls above (`setAttribute` and
  `ACCESS_EXTERNAL_STYLESHEET` count for nothing). A setting here is never taken back.
- XXE_VALIDATOR (priority 1, `XML validation is vulnerable to XML External Entity attacks`): each `Validator.validate`
  call (both overloads, written against `Validator` itself), dropped like the schema factory by the same calls
  on any object in the method.

Known difference: the strings of `case` labels of a `switch` on strings are not followed as loads (javac writes
them in hash order), so a `switch` between the name and `setFeature(name, ..)` is not seen.

Labs: all findings and places the same (parsers 162, factories 165 of the four new patterns, none missed or extra).

### Lombok

SpotBugs reports nothing inside the members Lombok writes when Lombok marks them with `@lombok.Generated`, which
Lombok does by default from 1.18.34 on (earlier versions only with `lombok.addLombokGeneratedAnnotation = true` in
a `lombok.config`). Real runs read the version from the `Lombok-Version` line of the jar's manifest, or from the
declared processor coordinates, and leave a module whose Lombok does not mark them to SpotBugs alone (#2595).
The orchestrator applies the same conditions as for Error Prone, from one shared function: only Lombok 1.18.30 to
1.18.48 answers on the engine, and a module whose processors run with `-proc:none` or `-proc:only`, without class
folders or without the folder they write sources to, stays whole on SpotBugs, as does Lombok next to another processor.
Generated sources (source-set generated roots and the processors' output) are read as context, as SpotBugs analyzes only
the hand-written classes next to them (`--spotbugs-context-roots`), unless `analyzeGenerated` is on and they are checked
like any other source.
What Lombok changes in hand-written code matters (`tests/fixtures/spotbugs/lombok`):

- A constructor parameter marked with Lombok's `@NonNull` makes the constructor start with a null check that
  throws: `CT_CONSTRUCTOR_THROW` on the line of the parameter, after a `this(...)` call that already throws.
- A `@SneakyThrows` constructor lets nothing out of its body; field initializers still count.
- A class without a hand-written constructor whose constructors Lombok writes (`@Data`, `@Value`, `@Builder`,
  `@AllArgsConstructor`, `@NoArgsConstructor`, `@RequiredArgsConstructor`, `@SuperBuilder`) has no constructor
  SpotBugs reports.
- An annotation is Lombok's when its name is imported from `lombok` or `lombok.experimental`, one by one or with
  `*`; a single-type import of the same name from another package wins over `import lombok.*`. A varargs parameter
  marked `@NonNull` is checked like any other.

With `--lombok` (real runs pass it for a module whose only code-changing processor is Lombok), the type model
also knows what Lombok writes that the lock and map-iterator patterns need (#2400, `src/java/types/lombok.rs`):

- The getters and setters of `@Getter`, `@Setter`, `@Data` and `@Value` on a class or a field (`isX` for a
  `boolean`, `AccessLevel.NONE` turns one off, no setter for a final field or under `@Value`, a hand-written
  method of the same name, in any case, and arity or varargs wins). `AccessLevel` sets the method's access.
  `@Accessors` on the field, else on the class, sets `fluent`, `chain` (a setter that returns the object) and
  `prefix` (a field without one of the prefixes gets none); a `lombok.config` that changes accessor names
  (`lombok.accessors.fluent`, `prefix`, `capitalization`, `lombok.getter.noIsPrefix`) runs SpotBugs alone.
- `val` and `var` from Lombok take the type of their value, like Java's `var`.

With `--classes`, a source class that has a class file takes the getters, setters, `equals` and `hashCode` from it
instead (`src/java/types/compiled_members.rs`): what the class file does not hold goes, so `lombok.config` and the
Lombok version count as javac saw them; a private accessor, which the type index does not read from class files,
stays as re-derived.

With `--lombok --classes <class directories>` (real runs pass the build's class directories of the module), the
engine reads the class files javac wrote for the sources (`src/java/types/compiled.rs`) and takes from them what
Lombok wrote, the way SpotBugs sees it (#2536, fixtures `lombok_compiled_*`, their class files in
`tests/fixtures/spotbugs-classes`, written by javac 21 with Lombok 1.18.36):

- Field access bits: `@Value`, `@FieldDefaults` and `@UtilityClass` make fields private, public, final or static.
  SS_SHOULD_BE_STATIC also needs the `ConstantValue` javac writes, which `@Builder.Default` takes away, and a
  `@Getter(lazy = true)` field is no longer a `String` or a primitive.
- The constructors Lombok writes: SING_SINGLETON_HAS_NONPRIVATE_CONSTRUCTOR takes the first constructor in the class
  file that is not private; when Lombok wrote it, the finding sits on its line (the line of the annotation that asked
  for it) and names it from its descriptor. No non-private constructor, no finding.
- A class's first line, where class findings sit, is the lowest line of any method in the class file.
- HSM_HIDING_METHOD counts the static methods Lombok writes (static getters and setters, `builder()`) on both sides:
  a hand-written static method hides a written one and a written one hides a hand-written one; a private written
  static counts as hidden, a private one in the subclass hides nothing.
- PA_PUBLIC_PRIMITIVE_ATTRIBUTE, MS_SHOULD_BE_FINAL and MS_PKGPROTECT count the loads and stores in the code of the
  written methods, after the hand-written members of the same kind. A written constructor also holds the field
  initializers, which the source already gives: only the code on the constructor's own line counts.
- A `@Synchronized` method is synchronized for SING_SINGLETON_GETTER_NOT_SYNCHRONIZED.
- CT_CONSTRUCTOR_THROW also counts a constructor Lombok wrote that starts with the null check of a `@NonNull` field
  (a `new NullPointerException` in its code), on the line of that check (#2596, fixture `lombok_written_throw`).
- UG_SYNC_SET_UNSYNC_GET also counts a getter Lombok wrote (`@Getter`, `@Data`) next to a hand-written `synchronized`
  setter of the same suffix, on the first line of the getter's code in the class file (#2654, fixture
  `lombok_written_getter`, class files compiled with Lombok 1.18.38). SpotBugs adds the getter with `addMethod`,
  which does not skip written members, and skips only private, static and native methods, so the engine does the
  same; Lombok writes no `synchronized` setter, so only the getter side needs the class file. A private or static
  written getter is not reported.
- EI_EXPOSE_REP2 is not reported for the canonical constructor of a record when Lombok wrote it (a `@NonNull`
  component), as SpotBugs skips what Lombok writes (#2596, fixture `lombok_written_record`). An `equals(Object)`
  Lombok wrote in a superclass already counts for EQ_DOESNT_OVERRIDE_EQUALS (fixture `lombok_written_equals`).

- RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT judges the methods Lombok wrote from their code in the class file: no
  store into a field (a constructor into its own class's), no `invokedynamic`, `throw` or monitor, and only calls
  to JDK methods without side effects or to methods of the run. A dropped getter, `hashCode` or builder `build()`
  is reported, a dropped `toString` (string concatenation) is not, as in SpotBugs (#2683, fixture
  `lombok_written_calls`; before, with `--classes` the dropped getter and `build()` waited for a summary that never
  came and the finding went). Compared with SpotBugs 4.9.8 on the fixture's class files: the same four rows.

On these, Lombok modules leave the singleton, hiding, field and unsynchronized-getter (UG) patterns to the engine like other modules. Measured
on mall (7 modules, Lombok 1.18.46), eladmin (5 modules, built with Lombok 1.18.36) and the 315 test sources of
Lombok 1.18.36 that compile alone: the moved patterns are identical to SpotBugs at the SARIF level; the other
differences on Lombok code are listed in #2596.

Real runs decide Lombok from the processors javac uses (#2402): the declared `annotationProcessorPaths` when a
build lists them, else the `META-INF/services` entry of each classpath jar, read without unpacking the jar.
Processors that only write new files (AutoService, AutoValue, Dagger, Immutables, MapStruct, Hibernate's
metamodel, Spring's configuration processors and others) are left out. The `@Generated` mark is read the way
Lombok reads `lombok.config`: from the outermost file to the nearest, with `clear`, `import` and
`config.stopBubbling`; a module where it is off runs SpotBugs alone.

### Class patterns

`src/java/spotbugs/classes/` looks at a class as a whole. Findings on a class are placed on its first line as
SpotBugs reports it: the lowest line any of the class's methods has code on, as `javac` writes the line table
(`classes/lines.rs`). A constructor's code starts at its `this(...)` or `super(...)` call, else at the `{` of its
body; a default constructor at the `class` keyword; field initializers at the field name (copied into each
constructor that does not call `this(...)`); a static constant needs no code; a method at its first statement
that makes code (a local variable at its name, any other statement where it starts), or the closing brace of an
empty body. `javac` also marks the test of each conditional expression (at the operator of a binary test, else
`instanceof` at its keyword, else where the test starts) and each call (at its `(`); when the first
instruction of a statement comes after such a mark (the statement starts with a conditional expression, or with a call that loads nothing before it: static,
no receiver value, first argument also leading), the statement's lowest line is the lowest of those marks. An
`if` is placed the same way by its condition; a `return` always has code on its own line. A static initializer
starts at its first statement; `while`, `for (;;)` and `if` on a condition `javac` folds to `true` or `false`
(`int` literals in any base, `boolean` and `int` fields set from a literal in any class, unary, arithmetic,
bit, shift and comparison operators in 32 bits, `&&`, `||`) start at the code of the body or branch that runs,
and a conditional expression on such a test makes only the chosen branch; a `for` starts at its initializer,
else at its condition; a `do` with an empty body at its condition; a `try` with an empty body starts at its
`finally` block, else at the next statement. Not modelled: constants set from an expression, local constants,
`long`, `char` and `String` constants, the boxing and unboxing calls `javac` adds, a `for` update or for-each
variable on a line of its own, and cloneable anonymous classes (SpotBugs reports CN_IDIOM at the `new`). A static constant needs no code only when its value reads literals
and other such constants. Enums, records, classes that hold an `assert` and classes that get a bridge method (a
method overriding one of a generic supertype whose erased parameters or result differ) also have code on the
first line of the declaration, annotations included.

Singletons (#2261, labs in `tests/fixtures/spotbugs/sing*`): a class keeps an instance in a private static field
of its own type, made with `new` of exactly that class (not an anonymous subclass) in the field's initializer, a
static initializer or the method that hands it out, and a public static method returns that field (directly, through a
cast, or through a local variable with one value other than `null`). A static method that is not private,
declares the class as its result and returns a `new` instance of it means it is no singleton. Enums, interfaces and records are not looked at.

- SING_SINGLETON_HAS_NONPRIVATE_CONSTRUCTOR: the first constructor that is not private, at its first line;
  the default constructor unless the class is private.
- SING_SINGLETON_IMPLEMENTS_SERIALIZABLE: at the class's first line.
- A `clone()` is a thrower when it has no `return` and ends by throwing a new `CloneNotSupportedException`
  (not an anonymous subclass), written in place or kept in a local. A covariant `clone()` gets a bridge, which is
  no thrower and is placed on the class's first line.
- SING_SINGLETON_IMPLEMENTS_CLONEABLE (listed in `implements`): on the `clone()` the class defines, else on the
  class; none when that `clone()` is a thrower. SING_SINGLETON_INDIRECTLY_IMPLEMENTS_CLONEABLE: on the class,
  none when its `clone()` is a thrower.
- SING_SINGLETON_IMPLEMENTS_CLONE_METHOD: a `clone()` that is no thrower, in a class that is not cloneable.
- SING_SINGLETON_GETTER_NOT_SYNCHRONIZED: a getter is lazy when a test that the field is `null` (an `if` or
  `while` on `== null`, alone or in an `&&`, or the statements after an `if` on `!= null`) leads to a store of a
  new instance before any call or `synchronized` block. With a lazy getter, the field kept is the one created
  last in the static initializer, else the field of the last getter; the last getter of that field is reported
  unless it is `synchronized` or holds a `synchronized` block outside lambdas.

Clone idiom (#2261, `tests/fixtures/spotbugs/clones`):

- CN_IDIOM: a class that lists `Cloneable` in `implements` itself, is neither abstract nor an enum, has no public
  `clone()` and holds no call of `clone()` anywhere in its declaration. At the class's first line.
- CN_IDIOM_NO_SUPER_CALL: a public instance `clone()` of a cloneable class that is public or protected, neither
  abstract nor final, that can return and does not call `super.clone()` itself. Priority 1 (the SARIF place
  then names the class too) when a class of the run extends the class, else 2.
- CN_IMPLEMENTS_CLONE_BUT_NOT_CLONEABLE: a public instance `clone()` of a class that is neither abstract nor
  cloneable, and that is no thrower; priority 1 when it calls `super.clone()`.
- CN_IDIOM is not reported either when the class has a covariant `clone()` of any access.

- A native public `clone()` counts as a `clone()` that does not call `super.clone()` and has no line: SpotBugs
  reports it without a region (line 0).

Review labs (`sing_lazy`, `sing_clone`, `sing_first`) and the line labs (#2459, `class_lines`) are exact.

On the six comparison code bases built here (Elasticsearch not built), SARIF results, same / missed / extra:
singletons 122 / 1 / 0, clone idiom 112 / 0 / 0. The missed one is SING_SINGLETON_HAS_NONPRIVATE_CONSTRUCTOR on
Nacos `AbstractProtocolNegotiatorBuilderSingleton`, an abstract class without a static field whose two
subclasses are singletons handed out as the abstract type; test classes of the same shape are not reported.
Real runs give both detectors to the engine (`MultipleInstantiationsOfSingletons` and `CloneIdiom` no longer
run in SpotBugs), except the singleton patterns on Lombok modules, whose generated constructors the engine does
not see.

Equals patterns (#2261, labs in `tests/fixtures/spotbugs/eq_*` and `bc_equals*`), all priority 2 and level `note`:

- EQ_DOESNT_OVERRIDE_EQUALS: a class (also an anonymous, local, nested or generic one) that is not abstract, not an
  enum, record or interface, declares an instance field that is not `transient` (final and volatile count; static
  fields, the hidden outer instance and captured variables do not), declares no `equals(Object)` and no public
  `equals(Self)`, and whose nearest superclass that declares `equals(Object)` (not `Object`) is not abstract and
  does not declare it `abstract` or `final`. An abstract class without `equals` on the way is skipped; a superclass
  the class path does not hold stops the search. A public class below a package-private one that declares a public
  `equals(Object)` gets a bridge from javac, which then is the class that declares it. Reported on line 1. The
  message and the SARIF arguments name the declaring class with its package, or without it when it is in the same
  package as the reported class (`Outer$Inner` kept); the place is always the full name, the file the reported
  class's.
- EQ_COMPARETO_USE_OBJECT_EQUALS: a concrete class that declares a non-static `int compareTo(Self)` or
  `int compareTo(Object)` (any access; `Comparable` is not needed), and neither it nor any superclass declares
  `equals(Object)`. `compareTo(Self)` wins over `compareTo(Object)`. A method that overrides a generic `compareTo(T)`
  of a supertype with another parameter type brings javac's bridge `compareTo(Object)`, reported at the first line of
  the class declaration (modifiers and annotations included, `tests/fixtures/spotbugs/eq_compareto3`). Otherwise
  the line is the first instruction of the method. Abstract classes are priority 3, which SpotBugs hides, and
  are not reported.
- BC_EQUALS_METHOD_SHOULD_WORK_FOR_ALL_OBJECTS: a `public boolean equals(Object)` whose first cast of the argument
  (or of a local copy of it) to a type other than `Object` comes before any `instanceof` on it, `o.getClass()`,
  `isInstance(o)` or `super.equals(o)`, and lies in no `try` with a `catch` or `finally`, nor in a `synchronized`
  block. Lambdas and classes declared inside are separate methods. A `switch` on the argument with a type pattern
  counts as a cast. The line is that of the statement (the name of the variable for a declaration, the operator of
  an assignment).

Open differences, each measured with a lab: a cast that is only reached when an `int` field or variable equals a
non-zero constant (`x == 1 && ((C) o).x == 2`) is not reported by SpotBugs, the engine reports it. A cast in a
statement that spans lines, after an argument that javac boxes, gets the line of that argument
(`both(\n y,\n ((C) o).x)` is the second line), the engine gives the line of the statement. Casts in the branches of
a `?:` over several lines were not modelled.

On the six comparison code bases built here, SARIF results, same / missed / extra:
commons-lang 1 / 0 / 0, MyBatis 1 / 0 / 0, Guava 5 / 0 / 0, jackson-databind 9 / 0 / 0, javaparser-core 1 / 0 / 0,
Nacos 13 / 0 / 0 (Elasticsearch not built). The jackson-databind results are the seven BC findings, one
EQ_COMPARETO and one EQ_DOESNT.

Serialization patterns (#2261, `src/java/spotbugs/serial/`, labs in `tests/fixtures/spotbugs/serial_*`). Both look at
a class that is `Serializable`, not `Externalizable`, not abstract, not an interface, enum or record:

- SE_NO_SERIALVERSIONID, priority 2, level `note`: a named class (not anonymous, not a `Throwable`) that declares a
  `transient` field (static ones count) and no `static final serialVersionUID` of a primitive type. Without a
  `transient` field SpotBugs gives priority 3, which it hides. Class first line, place the class.
- SE_BAD_FIELD: each instance field that is not `transient`, unless it is `final` and only ever given `null`. No line
  (the SARIF result has no region), place the field, arguments the class and the field name. Priority 1 is level
  `warning`, 2 `note`. The class _commits_ to serialization when it lists `Serializable` itself, declares
  `readObject(x)`, `writeObject(x)` or `readResolve()` (any access, static too), or a `transient` field. The field
  holds the classes of its declared type: an array holds its elements; a `Collection` or `Map` holds its type
  arguments (wildcards hold nothing) and, when it is a class that cannot be serialized, itself. When every
  non-null value the class stores in the field has one type, the field holds that type instead (an anonymous class
  that is not serializable is a sure case; a cast array holds its erased element). Each held class is judged:
  - serializable, `Object`, `Iterable`, `CharSequence`, `Comparable`, `Cloneable`, a type variable: fine.
  - a class (not abstract) that cannot be serialized: sure, unless a known serializable class extends it, then
    likely.
  - an interface or abstract class: likely, unless a known serializable class is the first class below it (its
    superclass is the judged type itself or not below it), or a known serializable interface extends it; then fine.
    Known classes are the classes of the run and the classes their compiled form names: created, cast to, tested,
    caught, named by a class literal or in a method or field signature, or holding a called method or used static
    field; member classes of the classes whose code is loaded count as known subtypes of interfaces and abstract
    classes only. A local variable's declared type is not among them.
    Priority: sure is 1 when the class commits, else 2; likely is 2 when the class commits or declares a
    `serialVersionUID`, else 3. A `Throwable` adds one; a class with an outer instance (an inner class, or a local or anonymous class
    declared in instance code) adds one unless it commits.
    Priority 3 and above are hidden.

Open differences, each measured with a lab: SpotBugs also knows JDK classes that the code of loaded JDK classes
names (`Comparator.naturalOrder()`, or a run that loads `ObjectInputStream`, makes a serializable `Comparator` known,
turning a `Comparator` field from priority 2 into 3); the engine does not, so it reports such a field at priority 2.

On the six comparison code bases, SARIF results of the patterns above except the eight MS_* ones added later (not
measured there), same / missed / extra: commons-lang 0 / 0 / 0, MyBatis 4 / 0 / 0,
Guava 41 / 0 / 0, jackson-databind 42 / 0 / 0, javaparser-core 2 / 0 / 0, Nacos 82 / 0 / 0. `SerializableIdiom`
still runs in SpotBugs for its other patterns.

### Method patterns

HSM_HIDING_METHOD (#2263, `src/java/spotbugs/methods/hiding.rs`, labs in `tests/fixtures/spotbugs/hiding*`): a
static method that is not private hides a static method of a superclass with the same name and the same erased
descriptor, return type included. The superclass's method may be private: SpotBugs counts it too (#2603), Lombok's
`@Setter(AccessLevel.PRIVATE)` statics among them. Each superclass in the chain that declares one gives its own finding,
library classes too (`Thread.currentThread()`); a package-private method of a superclass in another package counts.
`main(String[])` is skipped (`main(int)` is not); static methods of interfaces are not hidden, and a private method
of the class itself does not hide.
Priority 2, level `error`, line = the method's first line, arguments the signature with simple parameter types,
the simple binary name of the class (`N1`, `1L` for a local class, `1` for an anonymous one) and of the
superclass. The SARIF name drops the package only when the superclass is in the class's own package (`B.f()`, but
`p.T.currentThread()`). The engine writes the place as `function:p.B.f()@p.A` so nitpicker can tell. A class name
that starts with `$` keeps it (`$D`). SpotBugs reports nothing more for a class from the first `native` method that
hides one on, nothing for a class file with more than 1,000 methods (constructors, lambdas and the static
initializer count; the engine estimates this from the source), and nothing for a class whose superclass chain
cannot be resolved to `Object`. Every pattern of `FindHiddenMethod` is on the engine, so SpotBugs no longer runs
that detector, except for Lombok modules: the engine does not see the static methods Lombok writes (`builder()`).

On the six comparison code bases, SARIF results, same / missed / extra: jackson-databind 1 / 0 / 0, Guava
8 / 0 / 0, the others 0.

NN_NAKED_NOTIFY (#2263, `src/java/spotbugs/methods/notify/`, labs in `tests/fixtures/spotbugs/notify*` and
`lombok_notify`): SpotBugs reads the method's instructions in class-file order. A `synchronized` method, or any
`monitorenter`, starts a watch. While watching, instructions that read nothing keep it going: constants, stores to
locals and static fields, static calls, `new` with constant arguments, `iinc`, array creation, casts, non-capturing
lambdas, branches and returns. Reading a local, `this`, a static field or a field starts a read; a field read keeps
it going, and `notify()` or `notifyAll()` called with `invokevirtual` then is the call. Anything else during a read
ends the watch until the next `monitorenter`: `Object o = lock;`, `int y = count;`, a call on `this`, an `if` on a
parameter, `assert`. A notify call made without a read first (`"x".notify()`, `getLock().notify()`,
`R.class.notify()`) is not counted, and the watch goes on. After the call, one `return` or jump may follow, and the
end of the code reports it; in a block, a local load and `monitorexit` report it right away. Any other instruction
after the call ends the watch, as does a second call. `super.notify()` (`invokespecial`) and calls on a value of an
interface type (`invokeinterface`) do not count; on a type variable with several bounds javac calls `Object`'s
method with `invokevirtual`, whatever the erasure. There is one finding per method, at the first call reported, with
priority 2, level `warning`, the line of the call's `(`, and the method as the argument. Inner class creation reads
`this`, as does an anonymous class in an instance method; capturing lambdas and classes read what they capture,
also a local class that takes values only through the local class it extends (an anonymous subclass of it too),
and `Local::new` or `Inner::new` (the lambda javac writes takes them); only values declared outside the lambda or
class count. Local records, enums and interfaces are static and never take `this`. javac
writes the value of a constant (also a `final` instance field or a `final` local set from a constant), folds
`true ?`, `false &&` and `true ||`, turns `x += constant` on an `int` local into `iinc`, reads a static field named
through a value after dropping the value, and leaves out casts to a supertype, jumps to the next instruction and
the handlers of an empty `try` (its `finally` runs once). It copies `finally` blocks and instance initializers (into
each constructor that does not call `this(...)`). `int.class` reads `Integer.TYPE`. A `switch` on a primitive is
its selector and one instruction. Lombok's `@Synchronized` is a `synchronized` block on a
field. The engine writes the instructions from the source (`code.rs`, `values.rs`); code it does not follow
(`switch` on strings, enums and boxes, `try` with resources, `assert`, `yield`, unknown expressions) counts as a
read. Every pattern of
`FindNakedNotify` is on the engine, so SpotBugs no longer runs that detector.

Labs: 460 same / 0 missed / 0 extra (#2508 fixed the six differences; `tests/fixtures/spotbugs/notify_review_e`).
Code nested hundreds of levels deep takes time in step with its size. Known differences: a value whose type
javac infers as an intersection (`var c = m()` with `<X extends Object & I> X m()`), casts to an intersection type,
a class nested in an interface created with `new`, and a generic field or call whose substituted type makes javac
write a `checkcast`. On the six comparison code bases: Nacos 5 / 0 / 0, the others 0.

### Code idioms

Four whole detectors (#2263, `src/java/spotbugs/idioms/`), so SpotBugs no longer runs
ConfusionBetweenInheritedAndOuterMethod, IteratorIdioms, DefaultEncodingDetector and FindUselessControlFlow. All
findings have level `note`. `compiled` in `idioms/mod.rs` lists the methods javac writes for a class: field
initializers and initializer blocks go into each constructor that does not start with `this(...)` (or the one javac
writes), static ones and enum constant arguments into the static initializer, and each lambda is a method of its
own.

IA_AMBIGUOUS_INVOCATION_OF_INHERITED_OR_OUTER_METHOD (`outer.rs`, `outer_this.rs`, fixtures `ambiguous*`): a class
with an outer instance calls, on `this` (`m()`, `this.m()`, `In.this.m()`), an inherited instance method while a class
around it declares an instance method with the same name and descriptor, return type included (a private one too).
A method the class declares itself, a static or `super.` call, a method the outer class only inherits, or the very
method the outer class declares are not reported. SpotBugs looks only at classes that keep the outer instance in a
field: javac 18 and later leave `this$0` out unless the class is serializable or code outside its own constructors
uses the outer instance (an outer field or method, `Outer.this`, `new` of another inner class, also inside its
lambdas and the classes declared in it). Calls inside lambdas are not reported. One finding per method and inherited
method, at the `(` of its first call; arguments the inherited method (its declaring class, or the calling class when
an interface declares it, `java.lang.` dropped) and the calling method; priority 1 when that class is in another
package, else 2. The SARIF place is the outer method, named with its class (`B10.m()`).

IT_NO_SUCH_ELEMENT (`iterators.rs`, fixture `iterators`): a `next()` without parameters, not static, abstract or
native, in a class that is an `Iterator`, whose own code has no instance method call and no object creation (static
calls, string concatenation, array reads and `throw` of a value do not count; unboxing, a `for` over an `Iterable`, a
`switch` on anything but a primitive, `assert` and `try` with resources do). A class whose own `hasNext()` only
returns `true` is left alone (one inherited from a superclass is not). Line = the last instruction of `next()`.

DM_DEFAULT_ENCODING (`encoding.rs`, fixtures `encoding*`): the JDK constructors and methods SpotBugs lists for the
default charset, as measured (`new String(byte[])`, `getBytes()`, `InputStreamReader(InputStream)`, `FileReader`,
`FileWriter`, `PrintStream`, `PrintWriter`, `Scanner`, `Formatter` and `ByteArrayOutputStream.toString()`, see
`CONSTRUCTORS` and `METHODS`). Not `Scanner(Path)`, not commons-io, not method references. SpotBugs looks the
called method up again from the type it tracks for the receiver and names that type when the lookup still lands on
the JDK's own: what a local was given (its declared type where different values meet), what the class stores in a
field (one type only; stores of different types say nothing; a public field or one never stored keeps its declared
type), a cast's value when it fits the cast, nothing for a conditional of two types, and the class itself for
`this`, `super.m()` and `super(...)` (`new p.E$PS1(OutputStream)`; not when the class declares a constructor with
the same parameters). A class that overrides the method is not reported. A call that names a subclass counts only
in a class whose own code names a method of a listed JDK class that takes or gives an object, which a string `+`
from Java 9 on and a `switch` on a string do too (a nested class has its own code). One finding per
method and called method, priority 1, arguments the calling method and the called one; the SARIF place is the
called one, without the package when it is the class's own. Enum constant arguments belong to the static
initializer.

UCF_USELESS_CONTROL_FLOW and UCF_USELESS_CONTROL_FLOW_NEXT_LINE (`control/`, fixtures `control*`): an `if` whose
branches make no code (empty blocks and statements, declarations without a value, local classes, an `if` on a
constant that leaves nothing, a `break` or `continue` to where the code goes anyway), so its jump targets the next
instruction. Not when javac points the jump past a `goto` it writes next (the end of a `while` or of a `for` without
update, a `then` with an `else`, a `break` or `continue`, an arrow `case` before the last). SpotBugs takes the first
line after the jump, in code order, that is below the jump's line: NEXT_LINE (priority 1) when it is one line below,
UCF (priority 2) when two lines below, nothing otherwise. The line table (`control/lines.rs`) holds each statement,
each call at its `(`, loop tests and catch clauses, and what javac writes after a body: a `for` update, the jump back
of an enhanced `for` (at the header over an array, else at the body's closing brace), the exit of `synchronized` (its
closing brace) and of a `try` with catches or resources (the `try`'s last line), the inlined `finally`, its rethrow
(the `finally`'s closing brace) and the closing brace of a body that ends without `return`. The jump is on the last
line javac marks in the condition: the `if`, each call at its `(`, a protected field of a superclass in another
package read from a nested class (javac reads it through an accessor method). One finding per method and pattern.

SBSC_USE_STRINGBUFFER_CONCATENATION (StringConcatenation, `idioms/concat.rs`, test `spotbugs_string_concatenation`):
a local `String` that a loop (`for`, enhanced `for`, `while`, `do`; not a `for` initializer) keeps appending to with `+`.
What SpotBugs reports depends on how javac compiled the concatenation, so the engine run gets the module's release
(`--release`, else `--source`, from the Maven compiler settings or the Gradle plan's `release` and `source`). Before
Java 9 javac writes a `StringBuilder` chain and every concatenation whose first operand is the local counts (`s += x`,
`s += 'c'`, `s = s + x + "," + x`); from Java 9 it writes one `invokedynamic` with constants folded into its recipe, so
only a concatenation of variables alone counts (`s += x`, `s = s + i`; a literal, a constant field or a constant
expression among the operands silences it). Never reported: the local not first (`s = x + s`, `s = "[" + s + "]"`), a
field, `s.concat(x)`. One finding per method, priority 2, message `<method> concatenates strings using + in a loop`; the
line is the first concatenation in code order for the `invokedynamic` form and the last for the `StringBuilder` form.
The rules come from the lab measurements of SpotBugs 4.9.8 recorded in #2589 (same source, `--release 21` and
`--release 8`); the release is the source level the engine reads, so a module that sets `-target` apart from `-source`
is not told apart. Not yet compared on the six comparison code bases.

On the six comparison code bases (commons-lang, guava, jackson-databind, javaparser-core, mybatis-3, Nacos), SARIF
results for the five patterns, same / missed / extra: 18 / 0 / 0 (guava 8, mybatis-3 5, javaparser-core 3, Nacos 2).

### Field patterns

Field patterns (#2262, `src/java/spotbugs/attributes/`, labs in `tests/fixtures/spotbugs/attr_*`). Each file notes
every load and store of the run's fields; the run decides once all files are read. SpotBugs meets a class's
constructors and static initializer before its other methods, those in the order javac writes them, and the
methods javac makes of lambdas last; field initializers and initializer blocks count from the first constructor
that does not start with `this(...)`. A load or store gets the line of the last call made before it in its
statement, else of the statement's start (a field initializer: the field's name; `this(...)`, an enum constant and
a `switch` written as a statement each start a statement of their own).

- PA_PUBLIC_ARRAY_ATTRIBUTE, priority 2, level `note`: a public field (final or static too) of a top-level class,
  interface or record (not an enum or annotation) whose element of a non-primitive array type is stored into by a
  method of that class, also through a cast or a local holding the field. A field gets one PA row: the first store
  of the field or of an element decides between this pattern and PA_PUBLIC_PRIMITIVE_ATTRIBUTE.
  PA_PUBLIC_MUTABLE_OBJECT_ATTRIBUTE is always priority 3 and hidden.
- PA_PUBLIC_PRIMITIVE_ATTRIBUTE, priority 2, level `note`: a public non-final field (any type, static too) of a
  top-level class that is not an enum, interface or annotation, stored into by a method of that class: a lambda
  counts; a constructor, the static initializer, a method named `init` or `initialize`, and nested, local or
  anonymous classes do not. The finding sits on the first load or store of the field SpotBugs meets in the whole
  run, in the classes' visiting order (see `order.rs`), in the file of the class that makes it.
- The ten MS_* patterns of `MutableStaticFields`, level `note`: a public or protected static field of a class whose
  compiled form is public (a member class declared public or protected, or a member of an interface counts; the
  fields of an interface are final). Without a load anywhere in the run the finding has priority 3, which
  SpotBugs hides. A class of another package that loads or stores the field makes the field "abroad".
  - A final field that is an array not known to be empty (`{}`, `new T[0]`): MS_MUTABLE_ARRAY when abroad
    (priority 2 for a primitive element type, else 1), else MS_PKGPROTECT (priority 2), MS_OOI_PKGPROTECT in an
    interface.
  - A final `Hashtable`, by its declared type: MS_MUTABLE_HASHTABLE (priority 2) when abroad, else
    MS_MUTABLE_COLLECTION_PKGPROTECT, MS_OOI_PKGPROTECT in an interface.
  - A final field of a `Collection` or `Map` type set to a new `ArrayList`, `LinkedList`, `HashMap`, `HashSet`,
    `TreeMap`, `TreeSet`, `IdentityHashMap` or `Hashtable` (a subclass counts, an anonymous one too) or to
    `Arrays.asList(..)`: MS_MUTABLE_COLLECTION (priority 1) when abroad, else MS_MUTABLE_COLLECTION_PKGPROTECT
    (priority 2), MS_OOI_PKGPROTECT in an interface. Only the value counts: `Vector`, `ArrayDeque`, the
    concurrent collections, `Collections.unmodifiableList(new ArrayList<>())`, `List.of`, a local variable, a call
    to a method of the code base and a field typed `Object` are quiet, and of a `?:` the last branch decides.
  - A non-final field stored outside its class's static initializer: MS_PKGPROTECT (priority 2); when abroad
    MS_MUTABLE_ARRAY or MS_MUTABLE_HASHTABLE (priority 1) for those types, else MS_CANNOT_BE_FINAL (priority 2).
  - Otherwise a non-final array not known to be empty or a `Hashtable` is MS_FINAL_PKGPROTECT (priority 2), or
    when abroad MS_MUTABLE_ARRAY or MS_MUTABLE_HASHTABLE (priority 1). A field the static initializer stores more
    than once is MS_SHOULD_BE_REFACTORED_TO_BE_FINAL, and the rest are MS_SHOULD_BE_FINAL: both priority 1 for a
    non-array object, else 2.

  The finding sits on the first load or store of the field in any class's static initializer (field initializers
  and enum constants included), in visiting order, or on no line.

- SS_SHOULD_BE_STATIC, priority 2, level `note`: a final instance field of a primitive type or `String` set to a
  compile-time constant, in any class (nested, local, anonymous and enums too), on the first line of the field's
  declaration, annotations included. The constant may use other such fields of the class (`final int e = a + 1;`).

On the six comparison code bases, SARIF results of the patterns above except the eight MS_* ones added later (not
measured there), same / missed / extra: commons-lang 5 / 0 / 0, MyBatis 1 / 0 / 0,
Guava 0 / 0 / 0, jackson-databind 5 / 1 / 1, javaparser-core 13 / 0 / 0, Nacos 39 / 0 / 0. The jackson-databind
difference is the line of `PotentialCreators.propertiesBased`: SpotBugs visits `PotentialCreators` before
`POJOPropertiesCollector`, the visiting order model puts both off and visits them the other way round.
A `@SuppressFBWarnings` on a method also covers these patterns for the fields of its class and of the classes
nested in it (see "Suppression").
`UnreadFields` still runs in SpotBugs for its other patterns; `FindPublicAttributes` (#3914) and
`MutableStaticFields` are omitted from SpotBugs.

### Boolean reference comparisons

RC_REF_COMPARISON_BAD_PRACTICE_BOOLEAN (#2262, `src/java/spotbugs/compare/`, labs in
`tests/fixtures/spotbugs/ref_boolean*`), priority 2, level `note`: `==` or `!=` between two `Boolean` objects, or a
`Boolean` and an object of one of its supertypes. Types are those of the compiled code: a local holds the type of
what was stored in it (its declared type where stored values meet with different types), a downcast gives its
type, an upcast keeps the value's, a call gives its erased return type, a parameter typed with a type variable is
never a `Boolean`. The message names the method around (the lambda's own method in a lambda, each constructor for
an instance initializer).

SpotBugs numbers values in each method and notes the compared ones, the right one first: the first-declared local
holding the value (parameters first; a local copied from another, through a cast or a pattern too, holds the same
value), else the field it was read from (a captured local of an anonymous or local class is its `val$` field), else
the method that returned it. A field read twice from the same object is one value until that field is stored or a
monitor is entered; calls do not end it. `Boolean.valueOf(x)` that javac writes for boxing notes what `x` is (a
local as named, a field), else the call. A final field declared `Boolean` (`Boolean.TRUE`, `val$x`) is the only
value noted, the left one when both sides are such fields. A value known to be null (`null`, a final field set to
`null`) is never reported. The SARIF place is the last local noted, named in the last method noted (else the method
around); else the last field, in the class around, shown with the class that declares it; else the last method;
else the method around. Comparisons of one method with the same notes are one finding, on the first one's line.

The line is javac's: the last line mark before the comparison's branch. That is the statement's start, a local's
name, a loop condition's `(`, a lambda body's start, each call after its arguments, and the test and each branch of
a conditional whose value is kept (none for one that is itself a condition). Some comparisons leave no branch in the
class file and are not reported:

- Both outcomes jump to the same code: `if (a == b) {}`, `while (a == b) break;`, both branches breaking out of one
  loop, `a == b && false`, or a last `break` of a switch. Statements javac emits nothing for count as empty: nested
  empty blocks, `int x;`, a local class, `if (false) {…}`.
- The comparison is code javac drops after a condition it knows: `if (DEBUG) {…}`, `DEBUG && a == b`,
  `true || a == b`.
- It sits in the update of a `for` loop whose body never reaches it.

A `continue` in a `while`, a `for` without an update or a for-each, an `else` after a branch that falls back to
such a loop, and a comparison in a `finally` block still give two places. An initializer in an enum constant's body
is named after that body's constructor (`new p.E$1(String, int)`), and a record's component read in its methods is
its final field.

On the six comparison code bases, SARIF results of the patterns above except the eight MS_* ones added later (not
measured there), same / missed / extra: commons-lang 1 / 0 / 0, jackson-databind
15 / 0 / 0, the other four 0 / 0 / 0. Differences left on hand-written edge cases (final fields where values meet,
the line of a merged finding, `var` loop variables, pattern switch guards) are in #2599.

### String, boxed and unrelated reference comparisons

ES_COMPARING_STRINGS_WITH_EQ, ES_COMPARING_PARAMETER_STRING_WITH_EQ, EC_NULL_ARG (#2983), RC_REF_COMPARISON and
EC_UNRELATED_TYPES_USING_POINTER_EQUALITY (#2984) share the value numbering above (`src/java/spotbugs/compare/`,
fixtures `string_ref_comparison` and `ref_comparison_and_unrelated`). Types are those of the class file: an upcast
keeps the value's type (an array cast to `Object`, `Cloneable` or `Serializable` too), a call gives its erased
return type except `get` of the common maps, `getKey`/`getValue` of `Map.Entry` and `Iterator.next` on a receiver
declared with type arguments (or a view of one), which give the type argument, values of two classes that meet give
their first common superclass, and `c ? a : b` of two different number types unboxes and promotes them.

- Strings: one side typed `String`, the other `String`, a supertype of it or a type variable. Each `String` value has
  a kind: a constant (literal, constant field, folded expression), a static string (`intern()`, a final field, a
  captured local of a local class), a dynamic string (any `String` method of `String` but `intern`, an instance
  `toString()`), a parameter (also a lambda parameter or a local a lambda captures), or plain. Where values meet,
  `null` changes nothing except that a parameter met with `null` or with anything but a parameter is never reported;
  a static string wins, then two equal kinds stay, else plain. A loop keeps a value's kind from before the loop unless
  a parameter meets it. Any dynamic side gives ES_COMPARING_STRINGS_WITH_EQ priority 1; any parameter side gives
  ES_COMPARING_PARAMETER_STRING_WITH_EQ, priority 1 in a public or protected method (interface methods unless
  private), else 2; two constants are not reported; one constant or static side gives priority 3 (hidden); the rest
  is ES_COMPARING_STRINGS_WITH_EQ priority 2.
- RC_REF_COMPARISON, priority 1: one side `Integer`, `Long`, `Short`, `Byte`, `Character`, `Float` or `Double`, the
  other the same type, a supertype or a type variable. The message names the left side's type (`Object` for a type
  variable).
- EC_UNRELATED_TYPES_USING_POINTER_EQUALITY: neither type a subtype of the other, every class above both known.
  Two classes: priority 1; two interfaces: 2; a class and an interface: 1 when the class is final (an enum with no
  constant body is) or either is in `java.util`, else 2. An array against a non-array other than `Object`,
  `Cloneable` or `Serializable`, or arrays of different primitive types, or of a primitive and a reference type:
  priority 1; arrays of references compare their element types the same way. The message reads "compare a {right}
  with a {left}".
- A string or boxed comparison drops to priority 3 when the method (not a lambda) later calls `equals(Object)` or
  `Objects.equals` on related types one of which is `String` (or a box type) and no such call came before it.
- EC_NULL_ARG, priority 2: a call of an instance `equals(Object)` with a `null` argument, once per method.

Comparisons of one method with the same pattern, priority and notes are one finding, on the first one's line. The
SARIF place follows the notes as for the Boolean pattern. On the five comparison code bases, same / missed / extra:
commons-lang 6 / 0 / 0, jackson-databind 6 / 0 / 0, the other three 0 / 0 / 0. The `equals`-call patterns of `FindRefComparison`
are under "Unrelated types, constants and classes that cannot be hashed".

### Thread patterns

Thread patterns (#2522, `src/java/spotbugs/threads/` and `src/java/spotbugs/concurrent/`, labs in
`tests/fixtures/spotbugs/atomicity*`, `unsync_get`, `sleep_lock`, `two_lock_wait`, `mismatched_wait`, `sync_null_check` and `thread_resource`).

- SharedVariableAtomicityDetector (AT_STALE_THREAD_WRITE_OF_PRIMITIVE, AT_NONATOMIC_64BIT_PRIMITIVE,
  AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE), priority 2, level `warning`, place: the field. It looks at one class
  at a time, and only at a class that uses threads: a `synchronized` method or block, a `Runnable` subtype, a
  `volatile` field, a field of a `java.util.concurrent.atomic` type or of a `Lock` subtype, a local or parameter of
  an atomic type, a call to a method of a `Lock`, or a call to `Collections.synchronized*`. Only methods count
  (constructors, initializers, lambdas and nested classes never do). Code is locked inside a `synchronized` method
  or block, where a `lock()` or `lockInterruptibly()` on the same object is held on every path, and in a private
  method that every call in the class's methods makes from locked code (calls from constructors and lambdas count as
  locked; a private method nothing calls is locked). A write of a non-final primitive field of the class itself,
  outside locked code, on `this` (or a local set once to `this`) or on the first parameter of a static method, or of
  a static field, is reported when another method reads the field outside locked code. The write is
  AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE when the value written was computed from the field by arithmetic in
  javac's instruction order (`order.rs`), else, unless the field is `volatile`, AT_NONATOMIC_64BIT_PRIMITIVE for a
  `long` or `double` and AT_STALE_THREAD_WRITE_OF_PRIMITIVE for the rest. One finding per method, field and pattern,
  on the line of the first such write (the line of the last call or `?:` condition in the value, else of the
  statement).
- AT_OPERATION_SEQUENCE_ON_CONCURRENT_ABSTRACTION, priority 2, level `warning`, place: the method
  `ConcurrentHashMap.put(Object, Object)`: a `put` on a value whose type is `ConcurrentHashMap` itself (not
  `super.put` or an inherited `put`) inside the branch that runs when `get(key) == null` or `!containsKey(key)`,
  directly or through a local holding the result, alone or in an `&&` chain, as the condition of an `if`, `while`,
  `for` or `?:`. One finding per `put`, on the line of its `(`.
- UG_SYNC_SET_UNSYNC_GET, priority 2, level `warning`, place: the setter: a non-static, non-private method `getX`
  with a body that is not `synchronized`, in a class with a `synchronized` non-static `setX` (same suffix, any
  parameters), on the getter's first line. A getter Lombok wrote counts too, see the Lombok section above.
- SWL_SLEEP_WITH_LOCK_HELD (FindSleepWithLockHeld), priority 2, level `warning`, place: the method: a call of
  `Thread.sleep` (any overload, also through a value of type `Thread`; not `TimeUnit.sleep`, nor `sleep` through a
  subclass of `Thread`) while a monitor is held. A monitor is held inside a `synchronized` block and, for the whole
  method, by a `synchronized` method (the receiver, or the class when it is `static`; Lombok's `@Synchronized` locks
  the field it names, else `$lock` or `$LOCK`). A `lock()` on a `java.util.concurrent` lock holds nothing here. A
  lambda, an anonymous class or a local class in a `synchronized` block is another method and holds nothing of it.
  One finding per method (a lambda is a method), on the first such call.
- TLW_TWO_LOCK_WAIT (FindTwoLockWait), priority 1, level `warning`, place: the method: a `wait` call with two
  different monitors held, in a class where a method or lambda also calls `notify` or `notifyAll` with two different
  monitors held (without such a call SpotBugs reports nothing). Monitors are different when written differently
  after parentheses, casts, `this.` and a local assigned once are looked through, so a nested `synchronized (a)` in
  `synchronized (a)` is one. One finding per `wait` call.
- MWN_MISMATCHED_WAIT and MWN_MISMATCHED_NOTIFY (FindMismatchedWaitOrNotify), priority 3, level `note`, place: the
  method: in a method or lambda that has a `synchronized` block (a method whose only lock is its `synchronized`
  modifier is not looked at), a `wait`, `notify` or `notifyAll` whose receiver (`this` without one) is none of the
  monitors held there, also when none is held. One finding per method and pattern, on the first such call.
- NP_SYNC_AND_NULL_CHECK_FIELD (SynchronizeAndNullCheckField), priority 2, level `warning`, place: the method:
  `synchronized (F) { ... }` on a `static` field `F` (a name or `Class.F`) whose block starts by comparing `F` with
  `null` on the right (`F == null`, `F != null`), before anything else is evaluated: the condition of an `if`,
  `while` or `for` without an initializer, a `return`, an expression statement or a local variable's value, also
  behind `!`, `&&`, `||`, the condition of a `?:` and braces. An instance field, a local copy, `null == F`, a
  different field, a call or a statement before the check, a lambda, and a `synchronized` method do not count. One
  finding per block, on the line of the checking statement.
- AT_UNSAFE_RESOURCE_ACCESS_IN_THREAD (ResourceInMultipleThreadsDetector): reports nothing in any lab run of
  SpotBugs 4.9.8 at `-effort:default`. The labs in `tests/fixtures/spotbugs/thread_resource` use non-thread-safe
  collections, builders, I/O, JDBC and `Random` or `Scanner` fields and captured locals in lambdas, anonymous
  `Runnable`s, `Thread` subclasses and executor tasks, next to `java.util.concurrent` and atomic types, `synchronized`
  access, static and chained calls; none yields a finding. The engine therefore reports nothing for the pattern and
  only omits the detector from Java runs, so SpotBugs does not spend time on it.

The five were not re-measured offline on the seven code bases.

On the seven comparison code bases, SARIF results, same / missed / extra: MyBatis 22 / 0 / 0, Guava 16 / 0 / 0,
Nacos 70 / 0 / 0, jackson-databind 4 / 0 / 0, commons-lang 0 / 0 / 0, javaparser-core 0 / 0 / 0, Elasticsearch
server 2 / 0 / 0 on the classes javac could compile for SpotBugs. FindInconsistentSync2 is in "Inconsistent synchronization".

### Inconsistent synchronization

IS2_INCONSISTENT_SYNC (FindInconsistentSync2, #2997 #2998, `src/java/spotbugs/inconsistent/`, labs in
`tests/fixtures/spotbugs/inconsistent_sync`), priority 2, level `note`, place: the field, arguments the field and
the locked share. Measured on SpotBugs 4.9.8 with lab grids of up to 60 accesses per field and random method names;
the documented "one third, writes weighed twice" rule is not what it does.

- Fields: instance fields that are not `final`, `volatile` or `public`, declared in a class of the run. A field with
  an annotation named `GuardedBy` gets IS_FIELD_NOT_GUARDED instead, and a class annotated `NotThreadSafe` is left
  alone.
- Accesses: every read and write of the field in the run's methods, nested and other classes included. `f++` and `f
+= x` are a read and a write. An access in a `finally` block counts once per copy javac writes of the block: one
  where the `try` block or a `catch` block can end normally, one per `return`, `break` or `continue` leaving them,
  and one for the exception path; SpotBugs skips the copies no path reaches (the `catch` blocks and the exception
  path when the `try` block cannot throw), but the priority below counts every copy. Constructors, initializers,
  private methods only constructors (or such methods) call, the code of anonymous classes (their lambdas too) and
  methods named `init`, `initialize`, `close`, `dispose`, `finalize`, `readObject`, `writeObject`, `clone` or
  `toString` (any parameters) do not count. A lambda is a method of its own.
- Locked: the monitor of the very object whose field is accessed is held there. A `synchronized` instance method
  holds `this`; a `synchronized (x)` block holds `x`, where `this`, `Outer.this` and a local variable set once are
  told apart. A lock object, a field, a `java.util.concurrent` lock or a `static synchronized` method locks nothing
  here, and `other.f` is not locked by holding `this`. A private instance method is locked when every call of it in
  its class's own methods (constructors left out) is made on `this` with `this` held, directly or from a locked
  private method; a call from a lambda, another class or on another object is not locked, and a private method no
  one calls is not locked.
- Rule, with `lr`, `lw` the locked reads and writes and `ur`, `uw` the unlocked ones: reported when the field is
  both read and written outside construction, some method of the field's own class (its lambdas too, not nested
  classes) holds the lock right where it makes an access (a private method locked only through its callers does not
  count here), `lr + lw >= ur + uw`, and, when `ur > 0`, `5 * (lr + 2 * lw) >= 8 * (ur + 2 * uw) - 12`. The
  threshold is exact on 11,000 lab classes.
- Priority: 2 when `uw > 0`, or when some method that reads the field without the lock makes two heap accesses or
  more in its class file (`getfield`, `putfield`, array loads and stores; not static fields, not `length`). Javac
  adds such accesses for array initializers, arguments gathered into a varargs array, `for` over an array, a
  `switch` over an enum and the field of an outer object. Otherwise 3, which a Java run does not show.
- SpotBugs gives up on a field when the first eight accesses it meets are all unlocked. It meets the classes in its
  visiting order (`order.rs`), the methods of a class in the order of a Java hash table of the class file's methods
  keyed by name and descriptor (hash `31 * (31 + descriptor.hashCode()) + name.hashCode()`, 16 slots doubled while
  more than three quarters full, counting constructors, javac's default constructor, the static initializer (when a
  static field is set to something other than a constant expression of a primitive or `String` type), an enum's
  `$values` and lambda methods; one slot in class-file order, where javac writes the members, then the lambda
  methods last-numbered first, then the static initializer), and the accesses of a method in code order.
- Line: the first unlocked access met in that order (exact on 3,400 lab classes), with the line javac gives the load
  or store. Message `Inconsistent synchronization of pkg.C.f; locked N% of time`, N the locked share of all
  accesses, rounded down.
- IS_FIELD_NOT_GUARDED and MSF_MUTABLE_SERVLET_FIELD come from the same detector and are not on the engine yet, so
  FindInconsistentSync2 keeps running in Java runs (#3633); its IS2 rows are taken from the engine. In modules built
  with Lombok SpotBugs keeps IS2: the getters, setters and `@Synchronized` locks Lombok writes are accesses the
  source does not show.

### Naming, unread fields, random and initialization

Parts of #2263 batch 2, so these patterns leave SpotBugs while their detectors still run there for patterns that
stay silent on test code. Labs in `tests/fixtures/spotbugs/naming*`, `unread*`, `random*` and `init*`.

Naming (`src/java/spotbugs/naming/`): NM_METHOD_NAMING_CONVENTION and NM_FIELD_NAMING_CONVENTION report a name
whose first letter is upper case, second lower case and that has no `_`. Final fields, methods of interfaces,
methods named like their class and methods that override a concrete superclass method are left out. Public and
protected members of a class whose class file is public are priority 2; members of other classes and of enums are
priority 3, except when a part of the package name is a single character. A method sits on its first line of code
(a record's implicit accessor on the `record` line), a field on no line. NM_CLASS_NOT_EXCEPTION: a class whose
binary name ends in `Exception` and that does not extend `java.lang.Exception`, again unless a package part is a
single character. NM_SAME_SIMPLE_NAME_AS_SUPERCLASS (priority 1) and NM_SAME_SIMPLE_NAME_AS_INTERFACE (priority 2):
the name without the package equals that of the direct superclass or of a directly implemented interface. The names
that look like an override are under [Names, start order, unset fields and ignored
exceptions](#names-start-order-unset-fields-and-ignored-exceptions-2520-4583-4584).

URF_UNREAD_FIELD and URF_UNREAD_PUBLIC_OR_PROTECTED_FIELD (`attributes/unread.rs`): an instance field that is not
final, that the run stores into and never loads (`this.f = this.f` is no load, nor a load in code javac drops behind
a condition it knows, nor a pattern variable named like the field). Classes that are serializable (but for a field
named `serialVersionUID`) or declare a native method are skipped, and so are fields whose name starts with `_`. With
Lombok, a field that a getter, `toString`, `equals` or `hashCode` Lombok writes reads counts as loaded. A field of a class whose `Class`
object the run names (a class literal, `Class.forName` with a constant name, an `assert` in the outermost class) is
priority 3. The finding sits on the first store SpotBugs meets: classes in visiting order, then the methods in the
order javac writes them (lambdas last).

DMI_RANDOM_USED_ONLY_ONCE (`sequence/`): after `new Random(...)` or `new SecureRandom(...)` in a compiled method,
each later call that javac writes against one of those two classes is reported once per called method, until the
method runs another constructor or a `super.` call. A constructor runs `super(...)` first, then field initializers,
then its own code; a `for` loop's updates run after its body. Methods of `Object` and `ints`, `longs`, `doubles` do not
count.
Priority 1, on the call's arguments line, SARIF place the called method.

IC_SUPERCLASS_USES_SUBCLASS_DURING_INITIALIZATION (`sequence/initialization.rs`): the static initializer of a type
reads or writes a static field, or calls a static method, through the name of a strict subtype. A read is priority 1
when the subtype's class file is public, else 2; a write or call is one more. One finding per subtype, with the best
priority, on its first line.

### Ignored results, reboxing and caught exceptions

Four patterns of #2262, labs in `tests/fixtures/spotbugs/return_values*`, `no_side_effect*`, `reboxed*` and
`catch_exception*`, all level `note`.

RV_RETURN_VALUE_IGNORED_BAD_PRACTICE and RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT (`src/java/spotbugs/returns/`): a
call or `new` whose result is dropped (a call statement, the body of a lambda that returns nothing, a `for`
initializer or update, the value written before a static field or method, but not an arm of a `switch`
expression). One finding per method, called method and priority, on the first call's line. A constructor is named
as javac writes it: an inner class takes its outer instance first, a local class the captured variables last, an
anonymous class `new A$1(A, …)`. The bad-practice pattern takes the JDK
methods SpotBugs checks (`File.delete()`, `Queue.offer(…)`, `ExecutorService.submit(…)`, …), from a table measured
on every public method of the server-side JDK modules (`jdk-returns.tsv`), on a receiver that is not an interface
of the run. The no-side-effect pattern takes the JDK methods of that table and the methods of the run without side
effects. Priority 1 when the result has the type of the method around, else 2; one more when a `try` with a
`catch` or a `finally`, a `catch` of a `try` with a `finally`, a `synchronized` block or a Lombok `@Synchronized`
method covers code all on the call's line, and a finding at priority 3 is not reported. Rules measured on SpotBugs:

- A method of the run has no side effect when its body stores only into its locals (a constructor also into the
  fields of its own class, a static initializer into its own static fields), throws nothing, has no `assert` and
  no `synchronized` block, allocates nothing with an effect, and calls only methods without one. A call on an
  object needs every override with code below the called method to have none, overrides through a bridge method
  (`String get(String)` over `T get(T)`) included. A record's canonical constructor and an anonymous class's
  constructor are judged too; one created on an outer instance (`outer.new In() {}`) has an effect.
- A stub has an effect: a public or protected method of a public class (or a method of an interface), neither
  static nor final, that overrides no superclass method, returns only `-1`, `0` or `1`, `null`, `false`, `this`
  or a parameter, and is the only code of the run for each interface method it implements. A call that can run
  only a stub has an effect.
- A call of an abstract method with a `throws` clause, and of a method that implements a JDK interface method,
  has an effect.
- A reported call of a static method or a constructor also needs the static initializers of its class and of its
  superclasses to have no effect (static fields, interface constants, enum constants and their constructors; a
  class with an `assert` has one); this is not asked of the calls inside the bodies judged.
- `void` methods, `equals(Object)`, methods marked `@CanIgnoreReturnValue` (or in a class so marked) are not
  reported, nor overrides of a JDK method the bad-practice pattern takes (SpotBugs reports those at priority 3).
- A JDK method a class inherits from a JDK superclass is known only when the code of the run names that
  superclass (a call, field, `new`, cast, `instanceof`, class literal, `catch`, `throws` or supertype).
- The SARIF place of a JDK method drops a `java.lang.` prefix before the method name (`reflect.Field.getName()`);
  the message keeps the full name.

BX_UNBOXING_IMMEDIATELY_REBOXED (`src/java/spotbugs/returns/boxes.rs`): a boxed value unboxed and boxed again into
the same box type, at a store, an argument, a return or a conditional. A conditional is a box only when both
branches are that box, else the (wider) primitive; a cast to the box type counts as boxing. A cast from a wider type
to the primitive unboxes too (`(int) object`), and a lambda's result is boxed when its method returns the box.

REC_CATCH_EXCEPTION (`src/java/spotbugs/catches/`): a `catch (Exception e)` of a `try` whose code throws no
checked exception that `Exception` stands for. The exceptions are those declared by the calls and constructors of
the `try` (a call on an interface-typed receiver adds none), the `close()` of each resource that is not of an
interface type, and `Throwable` for a try-with-resources. A `try` that also catches `RuntimeException` is skipped,
and so is one that can throw `Exception` itself or that throws nothing and makes no call. Each range of the
exception table that covers the `try` is judged alone: a range ends at a `return` or at a `break` or `continue`
that leaves the `try`, and its size in bytes is worked out from the source as javac 21 writes it
(`catches/size.rs`, `code.rs`, `resources.rs`, `slots.rs`). Priority is 4, plus 1 when the handler reads the
exception and 1 when the `try` has another `catch`, minus 1 when the range throws two or more exception types,
minus 1 at 30 bytes and minus 1 more above 300 bytes; one finding per method and priority, on the `catch` line, at
priority 1 or 2.

On the six comparison code bases, SARIF results, same / missed / extra: MyBatis 4 / 0 / 0, Nacos 23 / 0 / 0,
Guava 5 / 0 / 0, jackson-databind 6 / 0 / 0, commons-lang and javaparser-core 0 / 0 / 0. Known differences, all on
labs (`no_side_effect` and the lab notes):

- Effects on objects created in the method itself (`new StringBuilder().append(…)`, a local array or list) are
  taken as effects; SpotBugs takes some as none.
- JDK methods missing from the table count as effects. The rows of `Object`, `String`, `StringBuilder`,
  `StringBuffer` and `Boolean` were measured again with the same method.
- A local class declared in a constructor of another local class, and some anonymous classes in it, can be named
  without the instance around them.
- Methods of the classpath are not judged; a call of one has an effect.
- The table is for JDK 21; another JDK can differ.
- Byte sizes leave out `ldc_w` for big constant pools and the copies javac makes of a nested `finally`.
  `switch` statements on `int`-like, boxed and enum selectors with constant labels are modelled (table or lookup
  switch with its padding, `$SwitchMap` for enums of other classes, the slots of earlier `case` groups); `switch`
  expressions and `String`, pattern, `null`-label and qualified-enum switches still count as large (`assert`, the `goto` after an `if` whose then part cannot complete, and the sizes of hex, negative and `2f`-style literals are modelled). A size next to 30 or 300 bytes can be
  judged wrong.
  The SpotBugs detectors behind these patterns still run in SpotBugs for their other patterns, except
  `RuntimeExceptionCapture`, which reports only REC_CATCH_EXCEPTION and is left out (#2962).

### Checked return values and format strings

Three patterns, labs in `tests/fixtures/spotbugs/return_checked` and `format_newline`.

RV_RETURN_VALUE_IGNORED and RV_EXCEPTION_NOT_THROWN (`src/java/spotbugs/returns/checked.rs`), level `error`, take
the dropped calls of "Ignored results, reboxing and caught exceptions":

- RV_RETURN_VALUE_IGNORED: a JDK method of `jdk-checked.tsv`, at the priority there (1 or 2). The table was
  measured by calling every public method and constructor of the JDK's `java.*` modules on a value typed as the
  class the call is made on. A method of the run or of a library marked with an annotation named
  `CheckReturnValue`, from any package, is priority 2; a mark on its class or package, or on a method it overrides,
  makes it priority 3 (not reported); `@CanIgnoreReturnValue` on the method wins.
- RV_EXCEPTION_NOT_THROWN: a dropped `new` of a `Throwable`, priority 1.
- A handler that covers code all on the call's line adds one, and one more when the code right after the covered
  range is on that line too (the next statement, the jump past a `try`'s handlers, the copy of a `finally`). In a
  `try`-with-resources or `synchronized` body the lines on the line of the resources or the lock do not count, and
  the closing of the resources or the monitor exit is on the line of the body's `}`. A `finally` holding only
  comments is no handler.
- The table rows of `ReentrantLock` and the `ReentrantReadWriteLock` locks count only when the code of the run names
  `Lock`; a call on a class of the run that inherits a JDK method is looked up on the JDK class.
- A call either pattern takes at any priority is not RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT.
- One finding per method, called method and priority, on the first call's line. The SARIF place is the called
  method; the message arguments are the called method and the method around.
- RV_RETURN_VALUE_IGNORED_INFERRED (a method whose result SpotBugs infers must be used) is not rebuilt yet
  (#3620), so MethodReturnCheck still runs on SpotBugs.

VA_FORMAT_STRING_USES_NEWLINE (`src/java/spotbugs/formats/`), level `note`, priority 2: a call of
`String.format`, `String.formatted`, `printf` or `format` of `PrintStream`, `PrintWriter` or `Formatter`, made on
that class (not a subclass, not `Console`), whose format string has a `\n`. The format string must be known: a
constant, `intern()` or `toString()` of one, a local with the same value on every path, or a field every store of
the run gives the same constant (not public or volatile; an instance field without an initializer needs every
constructor to set it). The arguments must be made in the call (varargs, `new Object[]{…}` or `new Object[n]` with
a constant `n`). A format call inside the arguments hides the outer one. One finding per method, called method,
format string and line; the line is that of the call's `(`. SpotBugs reports no other FormatStringChecker pattern:
its release leaves out the library that checks format strings, so FormatStringChecker no longer runs on SpotBugs.

### URLs in maps and sets

URLProblems' two patterns of #2532 (`src/java/spotbugs/dumb/urls.rs`), labs in
`tests/fixtures/spotbugs/url_maps*`, all priority 1 and level `note`. SpotBugs no longer runs URLProblems.

DMI_COLLECTION_OF_URLS:

- A field, method or class whose generic signature holds a type whose simple name ends in `Map`, `Set` or
  `Hashtable` (any class, by name only: `XHashtable<URL>` counts, `Dictionary<URL, …>` and `List<URL>` do not)
  with `java.net.URL` itself as first type argument, at any depth (`Map<String, Set<URL>>`, `Set<URL>[]`,
  `Comparable<Set<URL>>`, a type parameter bound, `Map<@A URL, …>`). Wildcards (`? extends URL`), a type
  variable bounded by `URL` and later arguments do not count;
  lambdas have no signature. A field has no line; a method sits on its first line of code, without one when
  abstract; the accessor and canonical constructor javac writes for a record on the `record` line; a class on
  its first line of code, an anonymous class on the `{` of its body.
- A call on a receiver tracked as exactly `java.util.HashMap` (`put`, `get`, `containsKey`, `remove`) or
  `java.util.HashSet` (`add`, `contains`, `remove`) whose first argument is tracked as `java.net.URL`; the type
  is tracked as for DM_DEFAULT_ENCODING (what was stored; a cast to `Object` keeps `URL`). One finding per method
  and called method; the SARIF place is the called method of `HashMap` or `HashSet`. Calls through `super.` and
  arguments returned as a type variable (`requireNonNull(url)`) do not count, here and in the next kind.
- A call javac writes against `java.util.Map` or `java.util.HashMap` named `get`, or `java.util.Set` or
  `java.util.HashSet` named `contains` (not `TreeMap.get`, `Collection.contains`, `containsKey`), with an argument
  tracked as `java.net.URL`, whatever the receiver holds: one finding per method, at the first, placed on the
  method. It comes on top of the previous kind and of a signature finding of the same method.

DMI_BLOCKING_METHODS_ON_URL: `equals(Object)` or `hashCode()` called on a receiver declared `java.net.URL`
(`((Object) url).equals(…)` and `Objects.equals` are not); one finding per method and called method.

Methods of enum constant bodies count like those of anonymous classes. A `final` field initialised with `null`
counts as no `URL`, as in SpotBugs, which types such a field by its `null` value.

On the six comparison code bases, SARIF results, same / missed / extra: Nacos 2 / 0 / 0 (two blocking calls),
the others 0 / 0 / 0.

### String and boxing calls

Eight patterns of DumbMethods (#2532, `src/java/spotbugs/dumb/boxing.rs`), labs in
`tests/fixtures/spotbugs/boxed_calls*`, all level `note`. Each is reported once per method (the parsing and
compare patterns once per method and box class), and of two findings the better priority is kept.

- DM_STRING_CTOR (`new String(String)`), DM_STRING_VOID_CTOR (`new String()`) and DM_BOOLEAN_CTOR (any
  `new Boolean(…)`): priority 2, on the line of the constructor call, which comes after its arguments.
- DM_BOXED_PRIMITIVE_FOR_PARSING: `Integer`, `Long`, `Double` or `Float` `.valueOf(String)` unboxed right away to
  its own primitive: `.intValue()` and the like, a primitive target (`long x = Integer.valueOf(s)` counts), an
  operand of arithmetic, a comparison with a primitive, a unary operator, an array index or size, a cast to a
  primitive, a switch selector, a compound assignment, or a ternary whose type is primitive (not one with two
  boxed branches). Not `Short`, `Byte`,
  `Boolean`, `valueOf(s, radix)`, `Integer.valueOf(s).longValue()`, nor a value stored first. Priority 1, on the
  line of the unboxing call, else where the `valueOf` expression starts; the SARIF place is `Integer.parseInt(String)` and so on.
- DM_BOXED_PRIMITIVE_TOSTRING: `toString()` on `Integer.valueOf(int)` or on a cast of an `int` to `Integer`,
  priority 1 (the same with the other boxes is not reported), or on `new Box(primitive)` of any box, priority 2.
  On the `toString` call's line, placed at `Integer.toString(int)`.
- DM_BOXED_PRIMITIVE_FOR_COMPARE: `compareTo` of a box whose receiver was boxed from a primitive (`valueOf`, a
  cast, a ternary of those, or a local that holds only such values; not `new`) and whose argument is a primitive or such a value.
  Priority 1, `Byte` 2, `Boolean` 3; on the `compareTo` call's line, placed at `Integer.compare(int, int)`.
- DM_NEW_FOR_GETCLASS: `getClass()` right on a `new` object, also through a cast, anonymous classes too, not
  arrays; priority 2.
- Known gap (#2667): SpotBugs keeps the first finding of a method in bytecode order (a `for` update after
  its body, a `finally` copy before the `catch` handlers); the engine keeps the first in source order.
- DM_STRING_TOSTRING (`toString()` on a `String`) is priority 3, which `-medium` hides, so the engine reports none.

On the six comparison code bases, SARIF results, same / missed / extra: Guava 1 / 0 / 0, jackson-databind
1 / 0 / 0, MyBatis 1 / 0 / 0, the others 0 / 0 / 0.

### Threads, exits and the collector

Eight patterns of DumbMethods (#2532, `src/java/spotbugs/dumb/threads.rs`), labs in
`tests/fixtures/spotbugs/thread_calls*` and `finalizers_on_exit` (compiled with `--release 8`, the only JDK
where the method exists).

- DM_GC: `System.gc()` or `Runtime.gc()`, priority 1, once per method; not in a method whose name starts or ends
  with `gc` (case-sensitive: `doGc` and `agcb` are reported) or starts with `test`, nor in a non-private
  `void main()` or `void main(String[])` (other `main` methods are reported).
- DM_EXIT: `System.exit(int)`, priority 2, once per method; not `Runtime.exit` or `halt`, not in a method whose
  name contains `exit`, `Exit` or `main` (`EXIT` and `Main` are reported), and priority 3 (hidden) in a static method or initializer and in
  a lambda that does not use `this`.
- DM_RUN_FINALIZERS_ON_EXIT: `System.` or `Runtime.runFinalizersOnExit(…)`, matched by name, priority 1.
- DMI_THREAD_PASSED_WHERE_RUNNABLE_EXPECTED: an argument declared exactly `java.lang.Thread` (not a subclass, not
  a call returning a type variable) for a parameter declared `Runnable` of any method or constructor, not through
  `super.`; priority 2, once per method and called method, placed at the called method as javac writes it (owned
  by the receiver's class), shown without the current class and package. Known gaps (#2669): `super(t)`
  and `this(t)`, anonymous classes (`new B(t) { }`), `(Runnable) t` and ternary arguments.
- DMI_FUTILE_ATTEMPT_TO_CHANGE_MAXPOOL_SIZE_OF_SCHEDULED_THREAD_POOL_EXECUTOR: `setMaximumPoolSize` on a receiver
  declared `ScheduledThreadPoolExecutor` itself (not a subclass, `super.` or an anonymous subclass), priority 1,
  once per method.
- DM_MONITOR_WAIT_ON_CONDITION: `wait(…)` on a receiver declared as a class that implements `Condition`; javac
  writes `Object.wait` for a receiver declared `Condition`, which SpotBugs does not report; a cast to `Object` is
  seen through. Priority 1.
- DM_USELESS_THREAD is priority 3 only, and DMI_SCHEDULED_THREAD_POOL_EXECUTOR_WITH_ZERO_CORE_THREADS is not
  reported for `new ScheduledThreadPoolExecutor(0)` or `Executors.newScheduledThreadPool(0)`; the engine reports
  neither.

On the six comparison code bases, SARIF results: Nacos 1 / 0 / 0 (a thread passed as a `Runnable`), the others
0 / 0 / 0.

### Numbers, random values and constant arguments

Seventeen more patterns of DumbMethods (and DM_CONVERT_CASE, which is never shown) and all five of
DumbMethodInvocations (#2532, `src/java/spotbugs/dumb/numbers/` and `src/java/spotbugs/dumb/calls/`), labs in
`tests/fixtures/spotbugs/dumb_*`.
With these DumbMethodInvocations no longer runs in SpotBugs. Every pattern is reported once per method and
message; of two the better priority is kept, of equal ones the first in the code. Operations sit on the line in
effect where they run (the one started last by the statement or a call before them), calls on the line of their
`(`, `new` on the line javac gives it. Findings with the same message but different places are kept apart.
A local holds the values of the stores that reach a use: the last one that always runs before it, the ones after
that on a branch, and those later in a loop around the use; where every branch stores (switch, if/else, try) is
not merged yet (#2691). A field is a known value when the method stored it earlier, or when an initializer that
runs first gave it one (a field initializer or initializer block before the use, any of them for a constructor).

- What a value is, as DumbMethods tracks it on the stack: a _signed byte_ is anything typed `byte` (element,
  field, parameter, call, `(byte)` cast, unboxed `Byte`), also through casts that add no instruction, widening to
  `long` and an `int` local holding only signed bytes; a constant is not one. _Low 8 bits clear_ is a shift left
  by a constant of 8 to 31 after javac masks it (`int`) or of 8 or more (`long`), an and with a constant whose low 8
  bits are 0, a shift right by 0 of such a value, or a local holding only such values; widening to `long` forgets
  it. _Nonnegative_ is anything typed `char`, an array length, an `int` and with a constant of 0 or more, or an
  `int` local holding only such values. A constant is treated as low 8 bits clear when it is not 0, not 256 and
  its low 8 bits are 0. Values in fields are not followed.
- BIT_IOR_OF_SIGNED_BYTE, BIT_ADD_OF_SIGNED_BYTE: `|` or `+` (also `|=`, `+=`) of a signed byte and a value with
  low 8 bits clear, either order; priority 1 on `long`, 2 on `int`. `^`, `-`, `* 256` and masked bytes are not.
- INT_VACUOUS_BIT_OPERATION: `& -1` on an `int`, `| 0` or `^ 0` on an `int` or `long`, the constant written
  second; `long & -1L` is not reported. The value is named by its local (through a local that only copies
  another, and an unboxed local), otherwise `File.java:[line N]`; a value read from a field is not reported.
  Priority 2.
- INT_BAD_REM_BY_1: `int % 1` (also `%=`); priority 1. `long % 1` and `% -1` are not.
- INT_VACUOUS_COMPARISON: an `int` `<= Integer.MAX_VALUE`, `> MAX_VALUE`, `>= MIN_VALUE` or `< MIN_VALUE`, the
  constant on either side; priority 2. `long` comparisons are not looked at.
- INT_BAD_COMPARISON_WITH_INT_VALUE: an `int` with a `long` constant outside the `int` range; priority 2 for 2^31
  and -2^31-1, else 1; not for a `byte` value. A constant is printed in hexadecimal when it has at most three
  different hexadecimal digits, is not a negative value starting `ff`, and for an `int` is 65535 or at least
  131071 in size, else in decimal (one measured miss, #2692).
- INT_BAD_COMPARISON_WITH_SIGNED_BYTE: a signed byte with an `int` constant above 127 or below -128, or with 127 by
  `>` or `<=`; priority 2 below -128, for 127, and for 128 by `>=` or `<`, else 1. `< -128` and `>= -128` are not
  reported.
- INT_BAD_COMPARISON_WITH_NONNEGATIVE_VALUE: a nonnegative value with a negative constant (priority 1) or by `< 0`
  or `>= 0` with the 0 written second (priority 2); `0 > c` is not reported. Bad comparisons are placed at the
  value's local (a postfix `x++` is not named, `Character.valueOf(c)` is `c`), field or called method, else the
  method; a local captured by an anonymous class is placed at the variable, not at `val$` (#2693).
- RV_ABSOLUTE_VALUE_OF_HASHCODE: `Math.abs(int)` or `StrictMath.abs(int)` of `hashCode()` (any receiver, not
  `super.`, a string constant, also a concatenation javac folds such as `"x" + 1`, or a receiver typed by an interface, except a type variable bounded by several types, whose first bound may be an interface) or `System.identityHashCode`, directly or
  through a local holding only those; not `Objects.hashCode`,
  `Objects.hash` or `Arrays.hashCode`. RV_ABSOLUTE_VALUE_OF_RANDOM_INT: the same of `nextInt()` or `nextLong()`
  written against `java.util.Random` or `java.security.SecureRandom` (not a subclass, `ThreadLocalRandom` or
  `SplittableRandom`). Priority 1.
- RV_REM_OF_HASHCODE, RV_REM_OF_RANDOM_INT: `int %` of such a value when the remainder is an array index (read or
  write) or the index of `get`, `set`, `remove` or `add` written against `List`, `ArrayList` or `LinkedList`, also
  through a local stored once and read with no branch in between; priority 1. Other uses (a return, a call
  argument, `Vector`, `subList`) are not reported.
- DM_NEXTINT_VIA_NEXTDOUBLE: `(int)` of a product with `nextDouble()` written against `java.util.Random` or with
  `Math.random()`; priority 2. Not through a local, not `nextFloat`, not `(long)`.
- RV_01_TO_INT: `(int)`, `(short)`, `(byte)` or `(char)` of `nextDouble()` or `nextFloat()` of `java.util.Random`
  or `Math.random()`, also through a local holding only those; priority 1.
- DMI_BIGDECIMAL_CONSTRUCTED_FROM_DOUBLE: `new BigDecimal(double)` of a constant whose `Double.toString` has no
  exponent and at most 8 characters, and that the double does not hold exactly (`0.1`, `123.456`; not `2.5`,
  `0.1234567`, `1e-4`); priority 2, placed at `java.math.BigDecimal.valueOf(double)`.
- DMI_LONG_BITS_TO_DOUBLE_INVOKED_ON_INT: `Double.longBitsToDouble` of a value that is not a `long` before
  widening (also through `(long)`); priority 1, placed at `Double.longBitsToDouble(long)`.
- DM_INVALID_MIN_MAX: `Math.min(a, Math.max(b, x))` with constants `a < b`, or `Math.max(b, Math.min(a, x))` with
  `b > a`, constants on either side, the inner call possibly in a local; priority 1. Not `StrictMath`.
- DMI_CONSTANT_DB_PASSWORD, DMI_EMPTY_DB_PASSWORD: `DriverManager.getConnection(url, user, password)` with a
  constant password; priority 2.
- DMI_HARDCODED_ABSOLUTE_FILENAME: the first `String` argument of `new File`, `FileInputStream`,
  `FileOutputStream`, `FileReader`, `FileWriter` or `RandomAccessFile`, or of `Paths.get` and `Path.of`, a constant
  starting with `/`, two backslashes or a letter and a colon, but not `/tmp`, `/proc`, `/etc/` or `/dev/`;
  priority 1 when it holds `/home`, else 2.
- DMI_USELESS_SUBSTRING, DMI_MISLEADING_SUBSTRING: `substring(0)` written against `String`, or `StringBuilder` and
  `StringBuffer`; priority 2.
- Constants of `final` fields are folded from the type index and, for `byte`, `long`, `double` and other fields
  the index has no value for, from their declaration in the same file or in another source file, also through a
  local stored once. Folded expressions such as `"x" + 1`, `ROOT + 1` and `cond ? a : b` are folded too.
- DM_CONVERT_CASE is priority 3 only, which `-medium` hides.

### Division casts, waits, thread starts, mutable enums, double-checked locking and overridable calls

Small detectors of the long tail (#2535, `src/java/spotbugs/tail/`), with examples in
`tests/fixtures/spotbugs/tail_*` and `tests/fixtures/spotbugs-guards/`.
SpotBugs no longer runs IDivResultCastToDouble, WaitInLoop, FindUnconditionalWait, RepeatedConditionals,
StartInConstructor, MutableEnum, FindDoubleCheck and FindOverridableMethodCall when the engine covers them.

- ICAST_IDIV_CAST_TO_DOUBLE: an `int` or `long` division (not one javac folds) whose result javac converts to
  `float` or `double` right away: a cast, an assignment, an argument, a return, the other operand of arithmetic or
  a comparison, a branch of a `double` conditional or switch. SpotBugs looks at the instruction just before the
  conversion, so for `(double) (c ? x / y : 1)` only the last branch counts. Priority 2.
- ICAST_INT_CAST_TO_DOUBLE_PASSED_TO_CEIL and ICAST_INT_CAST_TO_FLOAT_PASSED_TO_ROUND: `Math` or `StrictMath`
  `ceil(double)` or `round(float)` given an `int` or `long` value (an unboxed one too), converted on the way or by a
  cast; not when the last instruction of the value pushes a constant (`c ? x : 1`). Priority 1 and 2. A division
  handed to them is reported only as these. Each of the three once per method, at its first place.
- RpC_REPEATED_CONDITIONAL_TEST (#2964, RepeatedConditionals) checks adjacent tests in a short-circuit
  chain and consecutive nested guards. A repeated group with internal branches or a change of
  bytecode line between tests has priority 2. The engine ignores redundant parentheses and skips
  calls known to change state. A prefix increment or decrement of a local before the first test
  leaves the updated value for both tests. A test is reported only where the operand stack is empty when
  it starts: not as a later argument or the argument of an instance call, nor after another operand. `if`,
  `while` and `for` headers are reported unless the first statement of the body is a return, a `break`, a
  call to a static method without arguments, or an increment, decrement or small `+=` or `-=` of an `int` local
  (the update of a `for` stands in for an empty body). The test of a `do` loop ignores its last term.
- UW_UNCOND_WAIT (#3017, FindUnconditionalWait) checks the first wait reached before a conditional
  jump inside an explicit `synchronized` block. A synchronized method has no monitor entry instruction.
  An untimed wait has priority 2. A timed wait has priority 3 and is hidden. This check runs independently
  of WaitInLoop.
- WA_NOT_IN_LOOP and WA_AWAIT_NOT_IN_LOOP: only the first `wait(…)` or `await()`/`awaitUninterruptibly()` call of a
  method counts (`await` written against `Condition` itself; the timed `await` forms are not counted). Reported
  when no loop around it jumps back over it: a loop body, condition or `for` update holds it, the `for` setup
  and the iterable of a `for`-each do not, nor a loop the code after the call always leaves (`return`, `throw`,
  a `break` or `continue` out of it) or a `do` loop whose condition javac folds to `false`. `wait()` and `await` are priority 2, timed `wait` 3 (hidden).
- NO_NOTIFY_NOT_NOTIFYALL was priority 3 in every lab, so it is never shown; the engine does not report it.
- SC_START_IN_CTOR: `start()` on a `Thread` or a class below it in a public or protected constructor of a public
  (or protected member), non-final class; priority 1 when a class of the run extends it, else 3 (hidden) when the
  next instruction returns (also through `break`, the end of `do … while (false)` or of the last case of a switch
  without `default`), 2 otherwise (more code follows, a jump out of a `then` branch, a loop, `try` or `synchronized`). Same-priority calls make one finding per constructor.
  The SARIF place is the called method as javac names it, shown without the package and without the class when
  it is the constructor's own.
- ME_MUTABLE_ENUM_FIELD: each public, non-final instance field of a public enum, priority 2, no line.
- ME_ENUM_FIELD_SETTER: a public instance method of a public enum storing a parameter's value (through casts and
  locals copied from it) into an instance field of the enum before any jump: conditions, loops, switches,
  conditional values, `&&`, `||`, `!`, comparisons, `assert`, and leaving a `try`, `catch` or `synchronized`
  block; `if` and `do` conditions javac folds and empty `try` blocks write none. Static methods count, chained
  `f = g = p` sets both fields, a nested enum's public fields are left out. Once per method and field, priority 2.
  A `do` loop and `try`-with-resources are taken as jumps. Known gap: SpotBugs still reports a store after or in a
  `switch`; the engine takes the switch as a jump. With Lombok this pattern stays in SpotBugs (generated setters).
- DC_DOUBLECHECK: the first `synchronized` block of a method (SpotBugs stops looking after the first monitor)
  guarded by a check of one field just before it (`f == null` around it, `f != null` when the block is the `else`
  or follows an `if` that returns a plain value, or a `boolean` field, which needs a block of about 34 bytes of
  bytecode to count: a two-statement block on a static flag is silent), the same field checked first thing in the
  block (a local copied from the field on the line before counts, on either check), and a later `f = ...` store.
  A `volatile` field is not reported; a `String` is not. Priority 2, on the line of the outer check, one per method.
- DC_PARTIALLY_CONSTRUCTED: the same shape on a `volatile` reference or array field: the first change made through
  the field itself after the store and before the next `synchronized` block (`f.init()` of a method that may change
  fields, `f.x = 1`, `f[0] = 1`) is reported on its own line; a getter, a copy in a local, or a `volatile`
  flag is not. Priority 2. The `tail_doubles*` rows come from SpotBugs 4.9.3 (no 4.9.8 offline) and need a 4.9.8 re-run before merge.
- MC_OVERRIDABLE_METHOD_CALL_IN_CLONE and MC_OVERRIDABLE_METHOD_CALL_IN_READ_OBJECT (`tail/overridable.rs`,
  `tail_overridable*`): a target is overridable when it is not static, private or final, its class is not final and
  is the class itself or one it extends (`Object` included); one finding per target and method, priority 2, on the
  line of its first call, the SARIF place the target (with its class unless that is the calling class). In
  `clone()`, only a call without arguments on the copy `super.clone()` returned after a cast (a cast local or an
  `instanceof` binding too; a call on `this`, on another object or on an uncast copy is not reported). In a private
  `readObject(ObjectInputStream)`, a call on any object with any arguments, plus what private or final methods of the
  class called on `this` call, on the line of that call. Known gap: SpotBugs also follows lambda bodies there.
  MC_OVERRIDABLE_METHOD_CALL_IN_CONSTRUCTOR is always priority 3 in the labs, so `-medium` hides it: the engine does
  not compute it, SpotBugs just no longer runs the detector. The `tail_overridable*` rows come from SpotBugs 4.9.8.
- WL_USING_GETCLASS_RATHER_THAN_CLASS_LITERAL (`tail/locks.rs`, SynchronizeOnClassLiteralNotGetClass):
  `synchronized (getClass())` or on `this.getClass()`, also through parentheses and casts of `this`, in a class that
  is not final, not a record and not an enum without constant bodies (implicitly final). Priority 3 (hidden)
  raised one step by a class of the run extending it (an enum constant body counts) and one by a static field of the
  class, not an inlined constant, used under the lock. One finding per line.
- VA_PRIMITIVE_ARRAY_PASSED_TO_OBJECT_VARARG (`tail/varargs.rs`, VarArgsProblems): javac packs a single primitive
  array into a one-element `T[]` for generic varargs; handing it to a plain `Object...` makes an `Object[]`, which
  does not report. The same load in local slots 0, 1, 2 and 4 reports; slot 3 is silent. SpotBugs no longer runs
  SynchronizeOnClassLiteralNotGetClass and VarArgsProblems.

On the comparison code bases, SARIF results: guava 2 / 0 / 0 (WA_AWAIT_NOT_IN_LOOP), Nacos 1 / 0 / 0
(ME_ENUM_FIELD_SETTER), commons-lang, jackson-databind, javaparser-core and mybatis-3 0 / 0 / 0. The saved
Elasticsearch report has one each of the CEIL cast, WA_NOT_IN_LOOP and SC_START_IN_CTOR, not checked here.

### Bounds, helper calls and the rest of DumbMethods

The last eleven patterns of DumbMethods (#2532, `src/java/spotbugs/dumb/ranges/` and `src/java/spotbugs/dumb/calls/`),
labs in `tests/fixtures/spotbugs/dumb_ranges*`, `dumb_strings*` and the other `dumb_*` folders added with them. With
these DumbMethods no longer runs in SpotBugs.

- RANGE_ARRAY_INDEX: an element read or written (also `a[i]++`, `a[i] += v`) at a known index outside
  `0..=length-1`; placed on the method. RANGE_ARRAY_OFFSET, RANGE_ARRAY_LENGTH: `System.arraycopy`, `read` and
  `write(array, offset, length)` written against a class directly in `java.io` (not `GZIPOutputStream`, not a
  subclass elsewhere) and `new String(array, offset, length)`. An offset is allowed in `0..=size` (`0..=size-1` for
  `arraycopy`), a length in `0..=size-offset`, an unknown offset counting as 0 and `arraycopy` taking the smaller
  room of its two arrays; both offsets are checked, then the length. RANGE_STRING_INDEX: `charAt` and
  `codePointAt` need `0..=length-1`, `substring(begin)` `0..=length`, `substring` and `subSequence(begin, end)`
  `0..=length` for the begin and `begin..=length` for the end, on a receiver written as `String`. Priority 2,
  placed on the called method.
- A finding carries the broken bound: the lowest allowed value below the range, the highest above it, none when
  the range is empty (then the string message names `File.java:[line N]` instead of the method). An unknown size
  counts as `Integer.MAX_VALUE`, so only negative values break it, and size minus offset wraps as `int` does. Each
  value, bound and called method is reported once per method. Code in the branch a constant `if` or `?:` never
  takes (also a `final` local constant) is skipped, as javac leaves it out.
- Known sizes and values: a local's stores that reach the use, array creations with a size or initializer, string
  constants (UTF-16 units), `trim`, `intern` and `toString` of a known string, `new StringBuilder(s).toString()`.
  A field is followed when it is private or final and declared in the same file: its initializer, the stores in
  the file, and its default value unless it is final or every constructor (a static initializer for a static
  field) sets it; a field Lombok may set (`@Setter`, `@Data`, `@Builder` and the like) is not followed. A parameter
  holds an unknown value until a store that always runs; a store on the other arm of an `if` does not count.
  SpotBugs also follows other fields across the whole run; the engine does not (#2719).
  Compound stores to a local (`i += 2`, `i++`) keep what is known; a field holding `System.out` is named
  by its declared type (#2721).
- NP_IMMEDIATE_DEREFERENCE_OF_READLINE: a call written against `String` with no arguments right on the result of
  `readLine()` returning `String`; priority 2, once per method.
- DMI_CALLING_NEXT_FROM_HASNEXT: an instance `hasNext()` returning `boolean` that calls `next()` on `this` (not on
  another object, not in a lambda), where `next` erases to an `Object` return; once per method, placed on the
  class's `next()`.
- DMI_ANNOTATION_IS_NOT_VISIBLE_TO_REFLECTION: `isAnnotationPresent(X.class)` against a class, not an interface,
  where `X` lacks `@Retention(RUNTIME)`; the class literal may sit in a local or both arms of `?:`. Not
  `getAnnotation` and its relatives. Priority 1, once per method and annotation.
- DMI_DOH, DMI_ARGUMENTS_WRONG_ORDER: Guava's `Preconditions.checkNotNull` with a constant first argument (a
  string constant or class literal, also through a local) is wrong order when exactly one other argument follows
  and it is not constant, else D'oh. `assertNotNull` written against `org.junit.Assert` or
  `junit.framework.Assert` (not `TestCase`): one constant argument is D'oh; of two with the second constant, D'oh
  when the first is constant too, else wrong order, placed where the first comes from (a boxed primitive at its
  `valueOf`). Every call is reported.
- DMI_VACUOUS_CALL_TO_EASYMOCK_METHOD: `EasyMock.verify`, `replay`, `reset`, `resetToDefault`, `resetToNice` or
  `resetToStrict` with no mocks or `new Object[0]` written in the call; priority 2.
- SW_SWING_METHODS_INVOKED_IN_SWING_THREAD is priority 3 only, which `-medium` hides.

On commons-lang, MyBatis, jackson-databind and Guava all 48 patterns of DumbMethods give SARIF results same / missed /
extra 0 / 0 / 0, 1 / 0 / 0, 8 / 0 / 0 and 2 / 0 / 0.

### Float equality, non-short-circuit logic and static calendars

Three more detectors of the long tail (#2535): `src/java/spotbugs/floats/`, `circuit/` and `calendars/`, labs in
`tests/fixtures/spotbugs/tail_floats*`, `tail_circuits*` and `tail_calendars*`. SpotBugs no longer runs
FindFloatEquality, FindNonShortCircuit and StaticCalendarDetector.

- FE_TEST_IF_EQUAL_TO_NOT_A_NUMBER: an `==` or `!=` comparing as `double` or `float` (two boxed values compare
  references) with a side javac folds to NaN, also through a local; priority 1, once per method.
- FE_FLOATING_POINT_EQUALITY: such a comparison is left out when a side folds to a whole number or an infinity
  (`0`, `-0.0`, `1e10`, `MAX_VALUE`, `2 * D` for a constant `D = 180`; a local holding one counts, but arithmetic
  on a local that is not `final` is not folded), both fold to one number, or both read one local or one field of
  one object (a static field through any class name). Priority 1 when a side is floating point arithmetic javac
  does not fold: `+ - * / %` typed `double` or `float`, kept through casts that change nothing, conditionals and
  locals any reaching store of which is one (`+=` and `++` too), and a field not `public` that any class of the run
  stores arithmetic in, so findings wait for the whole run. A negation, a call or a conversion (`int` or `float` to
  `double`) is not arithmetic. Else, with a side folding to another number, priority 3 (hidden) when the other side
  holds a parameter as passed (a parameter, an unboxed `Double` one, a local a lambda or an inner class captures, a
  local or conditional holding only such values, a `final` field not `public` the class stores only parameters
  in) and 2 otherwise; anything else is 3. Once per method, the first of the best priority, at javac's line.
- NS_NON_SHORT_CIRCUIT and NS_DANGEROUS_NON_SHORT_CIRCUIT: SpotBugs follows the bytecode, so the engine walks each
  method in javac's order (constructors with the field initializers and initializer blocks after `super(...)`,
  static initializers with the static ones). Jumps reset what it tracks: an `else` after a branch that runs into
  it, the end of a `while`, `for` or `for`-each loop, `break`, `continue`, `switch`, `try`, `synchronized` and a
  conditional whose first value is not `0`, `1` or a boolean javac materializes (not `do` loops, `throw`, `return`
  or an `if` without `else`). In between, windows close at each boolean javac materializes (a comparison, `!`,
  `&&`, `||` used as a value, a conditional `c ? true : false` or `x == null ? 1 : …`, a switch whose branches are
  all `true` or `false`) and at each call returning `boolean` (unboxing a `Boolean` too). A window notes a call
  (any but `String.length()`, constructors and unboxing included), a null test, and an array read or an integer
  `/` or `%`. A boolean `&` (on `Boolean` values too) is judged when javac tests its value next (a condition, the
  operand of `!`, `&&` or `||`, a branch of a conditional or switch that is tested), returns it as a `boolean` or
  stores it into a `boolean` field (`&=` too); a `|` only when tested. The value right before the operator decides:
  the right side, or the right side of the `&`, `|` or `^` the right side is. A local or a constant is never
  reported, nor, after such an operator, a value that does not end with a materialized boolean or a `boolean` call.
  S is the last window closed and P the one before. A null test in an earlier window not closed by a call, with a
  call or array read in S or P closed by a call, gives NS_NON_SHORT_CIRCUIT priority 1; else a call in S or P
  closed by a call gives NS_DANGEROUS_NON_SHORT_CIRCUIT priority 1; else an array read in S gives
  NS_NON_SHORT_CIRCUIT priority 2; else priority 3 (hidden). Each pattern once per method; the line is that of the
  test, `return` (javac starts the line of a `return` again) or store after the operator.
- STCAL_STATIC_SIMPLE_DATE_FORMAT_INSTANCE and STCAL_STATIC_CALENDAR_INSTANCE: a public or protected static field
  (interface fields too) declared as `java.text.DateFormat` or `java.util.Calendar` or a class below them, or an
  array of those, written or not. Priority 1 for a date format and 2 for a calendar, one more when the field is not
  final or is protected, one more when its type is the declaring class, one less when that class has a
  `synchronized` method or block or a `volatile` field (Lombok's `@Synchronized` counts; classes declared inside
  count on their own). No line.
- STCAL_INVOKE_ON_STATIC_DATE_FORMAT_INSTANCE and STCAL_INVOKE_ON_STATIC_CALENDAR_INSTANCE: a call on the value of
  such a static field of any class and access, read straight, through casts or through a local whose one reaching
  store reads it, unless it is cast to a class above both types (`Format`). Names starting with `get`, `equals` and
  methods `Object` declares are left out; `set…`, `add`, `clear`, `format`, `parse` and `applyPattern` are
  priority 2, others 3 (hidden); one less in a class as above. The static initializer of the class declaring the
  field, `synchronized` methods and blocks are left out. Once per method, field and called method with its
  parameter types, the method named by the class it is called on when that is a class of the run, else by the class
  declaring it. The SARIF place is the field under the calling class, shown under the class that declares it.

On the comparison code bases, SARIF results: guava 4 / 0 / 0 (one FE, three NS_DANGEROUS), jackson-databind
2 / 0 / 0 (STCAL_STATIC_SIMPLE_DATE_FORMAT_INSTANCE), javaparser-core 1 / 0 / 0 (NS_NON_SHORT_CIRCUIT), commons-lang,
mybatis-3 and Nacos 0 / 0 / 0. On the Elasticsearch server sources the engine reports the three FE findings of the
saved SpotBugs report and nothing else of these patterns.

### Field self assignment and local double assignment

FindFieldSelfAssignment of the long tail (#2535): `src/java/spotbugs/assign/`, labs in
`tests/fixtures/spotbugs/tail_assign*`. SpotBugs no longer runs it.

- SA_FIELD_SELF_ASSIGNMENT: a store into an instance field of `this` (also through `super.` or a local holding
  `this`) or of the object in a local variable or parameter, of the value read from that same field of that same
  object: `f = f`, `x.f = x.f`, `f = (f)`, `f = (int) f` for an `int`, `f = g = f`, and through locals
  (`v = f; ...; f = v`, copies of copies, any type), and `x.f = x.f++`. Locals follow each path (paths that meet
  must agree, as for `c ? f : f`), but what makes the value read out of date counts for all code after it in
  javac's order, on any path: a call (`new` too, one on a path that returns or throws too, an `assert`), a store
  into the field of any object, the head of a loop that javac writes a jump back to (none when the body never gets
  to its end or a `continue`, none for `do { } while (false)`). Calls javac writes without a call in the source
  count too: boxing and unboxing (`Integer i = 1`, `int i = boxed`, `boxed++`, `-boxed`, `boxed > 2`, not
  `boxed == null` or `"a" + boxed`), a `switch` on anything but a primitive (`ordinal`, `hashCode`, a pattern
  switch) and a for-each over an `Iterable` (not an array). A lambda, a string concatenation, a cast javac writes
  no code for, a store into another field, a static field or an array, and `synchronized` change nothing. A
  `finally` block counts where javac copies it, and code after a statement that cannot complete is not there.
  Catch parameters, pattern variables and for-each variables hold a new value. A cast of `this` or of a local
  (`((B) this).f = ((B) this).f`) keeps the object and names the field by the cast's class. Static fields and
  `o.f = o.f` with `o` a field are not reported; fields of the object around are reported only in the body of a
  constructor of an inner or local class (`k = k`, `X.this.k = X.this.k`, javac reads its hidden parameter
  there), not in its initializers, its methods or a lambda. One finding per class the code names the field by,
  field, line and priority of a method; the message names the field by that class (`super.f` names the
  superclass, `b.f` the type of `b`).
- The SARIF place is the parameter SpotBugs suggests, else the field (always under the class whose code it is).
  Candidates are the parameters of the field's erased type (a varargs one is its array), javac's hidden ones
  first: the name and number of an enum constant (named `$enum$name` and `$enum$ordinal`), the outer object of an
  inner or local class (`this$0`), the captured variables of a lambda. SpotBugs looks each one
  up at slot index + 1 (index in a static method), as if no parameter took two slots: the name of the parameter
  starting there or `?`, and whether the method reads that slot (`x++` and `x += 1` read, `x = 1` does not). Of
  the unread candidates, or of all when all are read, the first without a name wins, else the nearest name to the
  field's when no other is as near (edit distance where a change of case costs half); a read one must be at most
  2 away. Priority 1 for every finding of a method when one of them has its object outside slot 0 (a local, the
  object around), else when the chosen slot is unread or for `x.f = x.f++`; else 2.
  SpotBugs also makes every finding priority 1 once the run has seen a `dup` that javac follows with a store into
  a local (`synchronized`, `x = y = 1`, `while ((n = read()) > 0)`, `y = (x += z)`), in class visiting order; the
  engine does not follow that, since both priorities have the same SARIF level.
- SA_LOCAL_DOUBLE_ASSIGNMENT: `x = x = value` (parentheses or not) for a local or parameter of one slot (not
  `long` or `double`), priority 2, when nothing uses its value (a statement, or the init or a reachable update of
  a `for`) and the stores into locals chained right after it are even in number: `x = x = 1`, `x = x = y = z = 1`
  and `x = x = x = x = 1` are reported, `x = x = y = 1`, `x = x = x = 1` and `y = x = x = 1` are not. A store
  counts when it is `=` (any type) or compound, except `+=` or `-=` of a number into an `int`, `short`, `byte` or
  `char`; the chain stops at anything else (a cast, an operator, a field, an array, a `long` or `double`, `y++`).
  Once per variable and line of a method.

On the comparison code bases, SARIF results: guava 1 / 0 / 0, commons-lang, jackson-databind, javaparser-core and
mybatis-3 0 / 0 / 0. The saved Nacos and Elasticsearch server reports have none of these patterns, and the engine
reports none on their sources.

### Self comparison and double assignment of a field

FindSelfComparison and FindSelfComparison2 of the long tail (#2535): `src/java/spotbugs/assign/same/`, on the walk
of `assign/flow/`, labs in `tests/fixtures/spotbugs/tail_selfcmp*`. SpotBugs no longer runs them. A value compared
with itself (`==`, `!=`, `<`, `<=`, `>`, `>=`, or a used `equals`, `compareTo`, `equalsIgnoreCase`,
`compareToIgnoreCase`, `startsWith`, `endsWith`, `contains` not on `super`) or combined with itself (`-`, `&`, `|`,
`^`, also `-=` and the others), never for `float` or `double`.

- FindSelfComparison follows the values javac leaves on the stack. A call changes nothing, a store into the field
  (of any object) does; a conversion javac writes an instruction for keeps the variable (binary numeric promotion
  included), not the field. Two reads of the same field of the same object (`this`, a variable or the class, not a
  `volatile` field): SA_FIELD_SELF_COMPARISON or SA_FIELD_SELF_COMPUTATION, priority 2, only when the two reads are
  on one line, or on lines next to each other with no call (also `new`, boxing) after the first read up to the
  operator (the head of a loop is not a call here). Else the same value of a variable, through copies and
  conversions: SA_LOCAL_*, priority 1, named after the first variable that held it (a value made where paths meet
  or at a loop head is named after the variable holding it). One finding per method, pattern and field or name, on
  its first line.
- FindSelfComparison2 follows value numbers: each conversion is a new value, and a read of a field gives the value
  read before only while nothing made it out of date. A store into the field does; a call does only when the
  callee has an effect, judged with the whole run: constructors of the JDK and JDK methods without effect do not,
  methods of the run do not when they write no field (throwing is fine) and are not empty `void` methods, calls
  through them included; a field stored only in constructors and initializers (Lombok setters count as stores)
  is never out of date. SA_LOCAL_SELF_COMPARISON or SA_LOCAL_SELF_COMPUTATION, priority 1, named after the first
  declared variable holding it, every one reported, not when a read of the field would still give it; `-` only on
  `long`, priority 2. Two calls compared: SA_LOCAL_SELF_COMPARISON at priority 2, named after the called method.
  A row FindSelfComparison saw on more than one line stays apart from the same row of FindSelfComparison2.
- SA_FIELD_DOUBLE_ASSIGNMENT: a store into an instance field of the same object at most 9 bytes of code after
  another store into that field ends (`f = a; f = b;`, `f = f = a`, `x = (x = 3) + 1`, `f++; f = a`, `int v = f++;
f = v`, a field initializer then the constructor: initializers and init blocks run after `super(...)`, not when
  the constructor calls `this(...)`), on the same line or the next, unless the first stores a default value
  (`null`, `0`, `false`), with no jump, no other store into an instance field and no read of that field in between
  (`try`/`finally` and `synchronized` laid out as javac writes them); static fields count for nothing. Priority 1
  when the class declares another field of the same type, else 2, one more when both stores store the same value;
  reported at priority 2 or less, once per method, field and priority, on the line of the second store.
- Known differences: SpotBugs judges a static empty `void` method by the order it analyses classes in; `new
Thread()` and other JDK constructors with an effect count as having none; a method writing an array it created
  itself counts as having an effect.

On the comparison code bases, SARIF results: Elasticsearch server 2 (SA_FIELD_SELF_COMPARISON and
SA_LOCAL_SELF_COMPUTATION, as SpotBugs), guava, commons-lang, jackson-databind, javaparser-core, mybatis-3 and
Nacos 0.

### Loop counters and boolean assignments

Two whole detectors (#3051, #3087, `src/java/spotbugs/tail/loops/` and `tail/booleans/`): FindBadForLoop and
QuestionableBooleanAssignment; SpotBugs no longer runs them. Labs in `tests/fixtures/spotbugs-conditions`.

- QF_QUESTIONABLE_FOR_LOOP: a `for` loop whose counter is initialised, tested and updated in a complicated, subtle
  or wrong way (message "Complicated, subtle or wrong increment in for-loop"). Priority 2.
- QBA_QUESTIONABLE_BOOLEAN_ASSIGNMENT: a boolean literal (or 0 or 1) assigned with `=` to a local of the primitive
  type `boolean` inside a tested expression: a condition, an operand of `&&`, `||` or `!`, a comparison with
  `false`. Priority 1, once per line. A boxed `Boolean` target is not reported, as SpotBugs does not.

### Object output streams and JDBC indices

Two whole detectors (#3060, #3061, `src/java/spotbugs/tail/io/`): AppendingToAnObjectOutputStream and
BadResultSetAccess; SpotBugs no longer runs them. Labs in `tests/fixtures/spotbugs-io`.

- IO_APPENDING_TO_OBJECT_OUTPUT_STREAM: `new ObjectOutputStream(..)`, or `super(..)` in a constructor of a direct
  subclass, fed a `FileOutputStream` opened in append mode, through any number of `BufferedOutputStream`s, a local
  or a try-with-resources variable. Priority 1. An anonymous subclass is not reported, as SpotBugs does not.
- SQL_BAD_RESULTSET_ACCESS and SQL_BAD_PREPARED_STATEMENT_ACCESS: a `ResultSet` getter or updater, or a
  `PreparedStatement` setter, with the index 0. Priority 1 for a constant, 2 for a counter that starts at 0 and is
  incremented later, as in `for (int i = 0; ..; i++)`; `rows.getInt(index++)` on a counter still at 0 is priority 1.

### Comparators and equals operand types

Three whole detectors (#2533): ComparatorIdiom (`src/java/spotbugs/comparators/mod.rs`), FindComparatorProblems
(`comparators/floating.rs`, `minimum.rs`, `values.rs`, `operands.rs`) and EqualsOperandShouldHaveClassCompatibleWithThis
(`src/java/spotbugs/equality/incompatible.rs`); SpotBugs no longer runs them. Labs in
`tests/fixtures/spotbugs/comparator_serial*`, `compare_floating*`, `compare_min*` and `equals_operand*`.

- SE_COMPARATOR_SHOULD_BE_SERIALIZABLE: a concrete class or record that is a `Comparator` (also through a
  superclass or interface, library ones too) and not `Serializable`; enums, interfaces and abstract classes are
  not, nor anonymous and local classes (a member class of an anonymous class is). `@SuppressFBWarnings` for it on
  any method of the class also hides it. Priority 2 on the class's first line, priority 3 (hidden) when a field,
  static or not, holds (or is an array of) a non-`Serializable` `Comparator` other than the class itself (a type
  variable by its bound), or a class that SE_BAD_FIELD would judge unlikely to be serializable from the whole run
  (the class itself too). `java.util` collections and maps never hide it.
- The compare methods FindComparatorProblems looks at: instance methods returning `int` named `compare` (any
  parameters) in a `Comparator`, and `compareTo` with one parameter in a `Comparable`; not `compare(Object, Object)`
  or `compareTo(Object)`, nor static methods, lambdas or `compare` in a class that is only `Comparable`.
- CO_COMPARETO_INCORRECT_FLOATING: the same two `float` or `double` operands compared twice in the same order
  (`a > b` then `a < b`, also `a > b` twice); `b > a` is another pair. A comparison counts only when nothing else of
  the statement is on the operand stack: not the right side of `+`, an argument after the first or of an instance
  call, `x += …`, a field store through `this`. Operands are the same when they are the same constant value (also a
  `final` field given one), local, field read from the same local or `this` (static fields by field, record
  components as fields), call of the same method (any receiver), or anything computed. One finding per pair,
  priority 2, on the javac line of its second comparison. Its place is the first of the left and right operands
  that is a field (fully named under the method's class) or a local (under the first called method, else
  `Double.compare(double, double)`), else the first called method (bare when it is the class's own), else
  `Double.compare(double, double)` (`Float.compare(float, float)` for `float`). Unboxing a local is the local;
  unboxing anything else (a field, an array element, a cast) is a call of `Double.doubleValue()`.
- CO_COMPARETO_RESULTS_MIN_VALUE: `return Integer.MIN_VALUE` (a constant, a `final` field of the file given it, or a
  local only ever given it), once per method at the first one, priority 2. Not reported when every path to it passed
  an `int` branch javac compiles to `if_icmp` that shows a value nonzero: `x == c`, `x > c`, `x >= c` for `c > 0`
  (and `x < c`, `x <= c`, `x == c` for `c < 0`, `0 < x`), or `x != y`, `x < y`, `x > y` between two values. A value
  counts only when it comes from an instance field: a read of one, a local only ever given one, arithmetic or a
  cast on one, `intValue()` of one. Two locals that only ever hold constants are compared as constants, and the
  branch that cannot be taken is dropped. A literal `0` written second (javac's one-operand branch), `char`, `long`,
  floating-point and reference tests, `switch` labels and a ternary result do not count.
- EQ_CHECK_FOR_OPERAND_NOT_COMPATIBLE_WITH_THIS: `equals(Object)` tests its argument with `instanceof`, a cast, an
  `instanceof` or `switch` pattern, `X.class.isInstance(o)` / `X.class.cast(o)`, or passes it to `equals` of a
  value whose type is a class (not an interface), for a type that is neither a supertype nor a subtype of the
  class. A local counts by the value last stored into it above the test, unless that store sits in a branch or loop
  the test is not in: the argument (also through casts to `Object` and through conditionals whose chosen arms all
  hold it), or a class literal. Once per type, at its first test; priority 1, or 2 for an interface outside
  `java.util` and its subpackages when the class is not final (records and enums are); one more (hidden) in an
  anonymous or local class that only extends `Object`. A `java.util` `List`, `Set` or `Map` against a class of the
  same kind is compatible. The type is shown without `java.lang.` and without the class's own package.

On the six comparison code bases, SARIF results for the four patterns are exact: Guava 2, MyBatis 1,
javaparser 1, Nacos 1, commons-lang and jackson 0.

### equals without hashCode

Three of the patterns of FindHEmismatch (#3003, `src/java/spotbugs/equality/hashcode/`). Labs in `tests/fixtures/spotbugs/hashcode_equals`, `hashcode_bridges` and
`hashcode_folds`, and the class path view case `spotbugs-visible/hash_lib`. Each looks at a class (also nested, inner, local or anonymous)
that is not an interface, enum or record, does not declare `hashCode()` (abstract counts), gets no bridge
`hashCode()` from javac and has no `equals` or `hashCode` that Lombok wrote. `hashCode()` comes from the nearest
superclass that declares it; a superclass SpotBugs cannot load ends the search and counts as declaring it, and a
superclass chain that loops (code mid-edit) is skipped.

- Which `equals` a class defines: a non-abstract `equals(Object)`, or the bridge javac writes into a class the
  source declares `public` (a protected member class gets none) whose `equals(Object)` comes from a superclass
  that is not public, through classes that are not public either, and declares it public or protected and not
  `final` (placed on the first line of the class declaration); else a public `equals(Self)`. A public class with
  such a bridge counts as declaring `equals(Object)` (or `hashCode()`) for its subclasses. `equals` of another
  type, with two parameters, static or private does not count.
- Trivial `equals(Object)`: the only statement returns `this` compared with the argument by reference (`==` or
  `!=`, either order, through parentheses, `!`, a cast to `Object`, or a `?:` of two literals), or an `if` on
  such a test that returns two literals; or `return arg instanceof T` (also `(Object) arg`) without a pattern
  variable; or a body that always returns false as javac lays it out: no conditional jump or `goto` before the
  first `return`, which returns a value javac folds to `false` (also through a `(boolean)` cast, a `?:` on a
  constant, a one-arm `switch` or a `final` local), and every later `return` (a `switch` case, a `catch`) ends
  with `false` or a test javac turns into a value. javac drops tests it folds and the dead code they leave, loops
  it never tests that return or break out, labels and `goto`s to the next instruction; a `switch` and a `catch` are
  not jumps, but a `break` out of a `switch` case, a `try` block that goes on past its handlers and a `finally`
  with code are. Lambdas and classes inside do not count.
- HE_EQUALS_USE_HASHCODE: the class defines `equals` and gets `hashCode()` from `Object`. With `equals(Object)`:
  priority 1, plus one when the class is abstract, plus one when its class file is not public (public or
  protected member classes are; local and anonymous ones are not), plus two when the method is trivial. With only
  `equals(Self)`: priority 2, 3 when the class file is not public. Priority 1 is level `warning`, 2 `note`; 3 is
  hidden. On the first instruction line of the method, the method as place.
- HE_EQUALS_NO_HASHCODE: the class defines a non-trivial `equals(Object)` (`equals(Self)` alone is not reported),
  gets `hashCode()` from a superclass other than `Object`, is not abstract and declares an instance field that is
  not `transient` (final counts; static fields and the outer instance do not). Not reported when that `hashCode()`
  is `final` or its class's name starts with `java.util.Abstract` (`AbstractList`, `AbstractMap`, `AbstractSet`,
  `AbstractMap$SimpleEntry`, ...). Priority 2, level `note`, on the first instruction line of `equals(Object)`.
- HE_INHERITS_EQUALS_USE_HASHCODE: a concrete class that defines no `equals`, whose nearest superclass declaring
  `equals(Object)` is abstract and below every `hashCode()` but `Object`'s. A trivial `equals` there still counts.
  Priority 2, level `note`, on the class's first line (the line of `{` for an anonymous class), the class as place.

On seven code bases built from their release jars and source jars (commons-lang 3.17.0, MyBatis 3.5.16,
jackson-databind 2.18.2, Guava 33.3.1, commons-collections 4.4, javaparser-core 3.26.2, joda-time 2.13.0), the
three patterns are exact: Guava 7, jackson-databind 5, the others 0.

### Declaration patterns (#4498)

Seven patterns that need no dataflow (`src/java/spotbugs/declared/`, fixtures `declared_*`), so SpotBugs no longer
runs ThrowingExceptions, PreferZeroLengthArrays, RedundantInterfaces and DateFormatStringChecker.
`SIC_INNER_SHOULD_BE_STATIC` is one of several patterns of `UnreadFields`, which stays. Measured on SpotBugs 4.9.8
with `-low` and `low-priority.xml`:

- `THROWS_METHOD_THROWS_RUNTIMEEXCEPTION` (priority 3): a `throw` whose value has the static type
  `java.lang.RuntimeException` exactly (a field, parameter, call, cast or type variable bounded by it; a local
  variable by the closest common superclass of the values stored in it; a `c ? a : b` only when both sides are); a
  subclass is not reported. One finding per method and line; a lambda is a
  method of its own (a field-initializer lambda counted once, not once per constructor) and the static initializer
  counts. A `throw` in a handler of a `try` whose body javac compiles to
  nothing is not reported, since javac drops the handler.
- `THROWS_METHOD_THROWS_CLAUSE_BASIC_EXCEPTION` and `THROWS_METHOD_THROWS_CLAUSE_THROWABLE` (priority 3): the first
  of `Exception` or `Throwable` written in a `throws` clause (a type variable there does not count), once per method
  or constructor. Not reported when a superclass or interface SpotBugs sees declares the same method or constructor
  with that class in its own clause: same name, a type variable there matches any type, a type without type
  arguments matches the erased type here, and a type with type arguments (`List<String>`, `List<?>`, `T[]`) matches
  nothing, not even the same type. Not reported either when the method's own code calls a method whose clause names
  that class (a type variable counts as its bound), the `close()` of a resource or of a Lombok `@Cleanup` local included, except through `super.`,
  `this(...)`, `super(...)` or `new`, or in a branch a constant condition rules out. A missing superclass or callee
  does not exempt. The line is the method's first line; a constructor's is its explicit
  `this(...)` or `super(...)` call, else its `{`; an abstract or native method has none.
- `PZLA_PREFER_ZERO_LENGTH_ARRAYS` (priority 3): `return null`, or `return c ? a : null` (the last branch null), in
  a method or lambda returning an array; a local, a cast or `c ? null : a` is not reported, nor a `return` javac
  separates from its value (inside a `try` with `finally`, a `try` with resources or a `synchronized` block). A `@Synchronized` method and a
  `return` after a Lombok `@Cleanup` local count as separated too. Once per method, at the first such return.
- `SIC_INNER_SHOULD_BE_STATIC` (priority 2): a member class that keeps its outer instance and never uses it, also
  not in its constructors. javac 18 and later keep the outer instance only in serializable classes, so then only
  those are reported. Not reported: an outer class that is itself inner or generic, a superclass declared inside
  another class (static or not), a class extended elsewhere in the run. The line is the class's first line in javac's line table.
- `RI_REDUNDANT_INTERFACES` (priority 3): a class that lists an interface its superclass already implements, other
  than `java.io.Serializable`. The place is the one such interface whose name sorts last.
- `FS_BAD_DATE_FORMAT_FLAG_COMBO` (priority 2): a known pattern string given to `new SimpleDateFormat`,
  `applyPattern`, `applyLocalizedPattern`, `DateTimeFormatter.ofPattern` or `FastDateFormat.getInstance` that mixes,
  outside quotes, `h` or `K` without `a`, `H` or `k` with `a`, or week year `Y` without `w` beside `M` or `d`. Every such
  call is reported, identical rows merged; the string may be a constant, a final local, a sum of constants that is
  a `String`, an `int`, `char` or `boolean` literal in such a sum, or `.trim()` of one of these.

Compared with SpotBugs 4.9.8 on the `spring-boot` 3.4.1 release jar and its sources jar (782 files), the engine
reports the same 69 findings of these patterns (35 `THROWS_METHOD_THROWS_CLAUSE_BASIC_EXCEPTION`, 23
`THROWS_METHOD_THROWS_RUNTIMEEXCEPTION`, 10 `PZLA_PREFER_ZERO_LENGTH_ARRAYS`, 1 `SIC_INNER_SHOULD_BE_STATIC`), none
missed and none extra.

## Names the compiler makes up

SpotBugs reads class files, so a finding inside a lambda or an anonymous class names a method that is not in
the source: `p.A.lambda$run$3(String, int)`, `new p.A$2(A, List)`. `src/java/javac/` works these names out from
source, as `javac` 21 makes them (#2138; the open differences are in #2140). The rules were learned from the
class files `javac` writes for `tests/fixtures/javac`; `tests/expected/javac.json` holds what `javap` shows for
them, and `parity/javac/run.sh` writes it again. `--rules _JavacNames` lists the names of a source list, and
`parity/javac/compare.py report.json <classes dir> [-v]` compares them with compiled classes.

`--rules _JavacLint` reports the `-Xlint:rawtypes,unchecked,deprecation,removal,cast` warnings and the categories
javac keeps on by default from the type index instead of a second compile (#2430), without honoring
`@SuppressWarnings`, and hands a file back for the categories it cannot settle. It matches javac 17, 21 and 25, the
major of the `--jdk` JDK: javac 25 names the value-based lock category `identity` instead of `synchronization`, and
javac 25 also checks the type of the `var` in `for (var row : rows)` for raw types and prints the type annotations of a
compiled method's parameter types, and
javac 17 does not take `? extends Object` as `?` when it checks whether a type is reifiable (a cast to a class type
still does). JDK 22 and later also report the deprecated classes in the types javac works out for lambda parameters and
for such a `var`, where older ones name no file (#6617). Such a declaration is handed back for `deprecation` and
`removal` when the engine does not know its type or the type is an inner class of a generic one, and, when the type
holds a deprecated class, when it also holds a wildcard or a type variable, when the declaration spans lines or when
the message would print type annotations. The annotations of a package are checked in its `package-info.java`: it is
handed back unless each is an annotation without arguments whose type, with the classes around it, is known and not
deprecated (#6591). A file is also handed back for both when the bound of a type variable in it names a deprecated
class as a type argument (`T extends List<Gone>`), since the engine drops these arguments. Known difference: where
such a bound stands in another file, the row for a type inferred from it is missed (#6748). `tests/javac_lint.rs`
compares it with the warnings each of those javacs gives for `tests/fixtures/javac-lint`, with the JDK of
`NITPICKER_JDK_<major>`, `JAVA_HOME_<major>_X64` or `JAVA_HOME` (a major with no JDK is skipped, and fails the test
under `CI`); `parity/javac/lint.sh` writes `tests/expected/javac-lint.json` (javac 21) or `javac-lint-<major>.json`
again with the javac of `JAVA_HOME`.

Known differences from javac:

- A cast to a raw type that the code does not compile without is not reported (#5113), when the engine can show it: a
  branch of the `?:` or `switch` it is on does not fit the type arguments the place wants
  (`List<Integer> x = (List) (f ? raw : names)`), or the call it is on returns a type javac infers and fits two
  overloads (`new EnumMap((Class) load())`). javac calls such a cast redundant because the operand has that type once
  it is there. The report names each as `needed-cast`, so that nitpicker drops the row javac gives for a file handed
  back to it. Needed casts that only a full type inference can tell are still reported, as javac does.
- With `--lombok` (#4519) the members Lombok writes come from the class files of the compile (`--classes`), and a row on
  a field is given once, where javac gives it once more for each member Lombok wrote from the field. A type annotation
  that is part of a raw type's name (`found raw type: @lombok.NonNull List`) is left out. A file with
  `@Getter(lazy = true)`, `@Delegate`, `@ExtensionMethod` or a Lombok annotation the engine does not know is handed back.

`parity/javac/lint.sh --lombok lombok.jar` writes `tests/expected/javac-lint-lombok.json` and the class files of the
`lombok` fixtures, and a test in `tests/javac_lint.rs` lists what differs on them.

- Anonymous and local classes (`Outer$1`, `Outer$1Local`) are numbered per enclosing class and simple name, in
  the order the compiler works through the code: members in source order, and inside a call the plain
  arguments, then the receiver, then the arguments whose meaning depends on the chosen method (a lambda, a parenthesized
  or conditional expression, a `switch` expression, a call without written type arguments, a `new` with `<>`).
  An anonymous class gets its own number between the two groups of its arguments, or after both with `<>`.
  When the called method infers type arguments of its own, two kinds of late arguments wait until after the others:
  a class body on `<>`, and a lambda without parameter types whose parameter types mention an inferred type
  variable. The engine reads that from a method of the same file called without a qualifier or on `this`
  (`src/java/javac/classes/callee.rs`); any other method counts as inferring, with no lambda that waits.
- A lambda becomes `lambda$<place>$<n>`: `n` counts per class in source order, an inner lambda before the one
  around it; the place is the method, `new` for constructors, initializer blocks and instance fields, `static`
  for static initializers and fields, and the class name for a field of a local class (empty for an anonymous
  one: `lambda$$0`). A serializable lambda carries a hash of its signature instead and takes no number; only
  its class is listed.
- A method reference takes a number like a lambda when the compiler turns it into one: `super::m`,
  `Outer.super::m`, `int[]::new`, `array::clone`, the constructor of a local or inner class, a varargs method
  that is not handed one array, a protected method of a class in another package, and a target that is an
  intersection of types.
- A lambda's hidden method takes the local variables it uses from around it, in order of first use, then its
  own parameters. Variables with a constant value are not taken. A pattern variable counts where it is in
  scope: inside the statement or `case` of its pattern, or after an `if` or `while` that tests the negated
  pattern; flow rules beyond that are not rebuilt.
- An anonymous class constructor takes the enclosing instance (unless the code is static), the instance written
  before `.new` if there is one, the parameters of the superclass constructor it calls, and the local variables
  the class uses. A local class constructor takes the enclosing instance, its written parameters and the
  variables it uses. A class that extends a local class takes that class's variables first, last one first.

Measured against the class files of the seven code bases (same / missed / extra, by kind, line, name and
parameter types). Listing the names takes 11.1 s wall, 35.7 s CPU and 0.6 GB for Elasticsearch `server`:

| Code base              | Anonymous classes | Local classes | Lambdas         | Method references | Serializable lambdas |
| ---------------------- | ----------------- | ------------- | --------------- | ----------------- | -------------------- |
| Elasticsearch `server` | 1,867 / 0 / 0     | 18 / 0 / 0    | 7,501 / 94 / 89 | 248 / 0 / 1       | 0                    |
| Nacos                  | 475 / 0 / 0       | 0             | 704 / 3 / 3     | 2 / 0 / 0         | 0                    |
| javaparser-core        | 34 / 0 / 0        | 1 / 0 / 0     | 920 / 0 / 0     | 1 / 0 / 0         | 0                    |
| Guava                  | 383 / 0 / 0       | 25 / 0 / 0    | 242 / 0 / 0     | 1 / 0 / 0         | 0                    |
| jackson-databind       | 27 / 0 / 0        | 0             | 3 / 0 / 0       | 0                 | 0                    |
| commons-lang           | 17 / 0 / 0        | 0             | 286 / 0 / 0     | 11 / 0 / 0        | 36 / 0 / 0           |
| MyBatis                | 10 / 0 / 0        | 0             | 72 / 0 / 0      | 1 / 0 / 0         | 0                    |

12,885 names are the same. The 97 that differ:

- A parameter type the engine cannot work out, 83 lambdas: the name and number are right and a type is listed
  as `?`, as `Object` or as a wider type. Most are implicitly typed lambda parameters whose type comes from a
  generic method.
- A method reference on a value whose type is two types at once (`Stream.concat` of streams of two classes
  that share a superclass and an interface), 14 in one file: the compiler turns such a reference into a
  lambda, the engine does not see the second type, and the lambdas after it get a number that is too low.

All 29 SpotBugs findings inside lambdas on the seven code bases name a method the engine produces.

Not rebuilt, found on test code only: two implicitly typed lambdas handed to a generic method of another file, or
where the type of the first depends on the result of the second, can be numbered in the opposite order, and so can
the other calls whose method the engine does not settle (#5866); an anonymous class written with `<>`
whose argument holds another anonymous class skips a number; a lambda parameter typed with an anonymous class.
