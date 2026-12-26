# Proof that a rule helps

One folder per rule or engine fact: `evals/rule-proof/<id>/`. It shows, the same way on every run, which real
problems the rule reports that the other engine rules miss, which reports are wrong, and what it costs.

```
cargo build --release --manifest-path engine/Cargo.toml
npm run proof -- run <id>       # writes evidence.json
npm run proof -- pending <id>   # findings still to judge
npm run proof -- check <id>     # fails when the findings differ from evidence.json
npm run proof -- cost <id>      # instructions executed, needs valgrind
```

`--engine <binary>` (or `NITPICKER_ENGINE`) picks another engine build, to compare before and after. Sources are
fetched by commit into `~/.cache/nitpicker-rule-proof` and only parsed, except by the `effects` runner, which
compiles them with `javac`, and by `gate`, which runs tools that run code. It needs `git`, `curl`, and a JDK for Java proofs.

## proof.json

Write it before building the rule.

| Field        | Meaning                                                                                                                                                                                                                                           |
| ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `issue`      | The issue number, for readers.                                                                                                                                                                                                                    |
| `language`   | `java`, `typescript` (or `typescript-lint`) or `rust`.                                                                                                                                                                                            |
| `fact`       | `true` for an engine fact that several rules read. Its rows are judged, nothing is compared, and a `gate` is refused.                                                                                                                             |
| `rules`      | Rule ids under proof.                                                                                                                                                                                                                             |
| `expect`     | What should improve, for readers.                                                                                                                                                                                                                 |
| `runner`     | Omit for the language's engine command. `effects`: compile, run `effects`, read its violations. `command`: your own engine command. `script`: a module of this repository, for rules outside the engine.                                          |
| `command`    | For `command` and `script`: the engine arguments, or the module and its arguments, with `{list}` (every file of the case), `{classpath}` (the pinned jars), `{dir}`, `{base}`, `{baseList}` and `{out}`. They write the engine's findings report. |
| `gate`       | Analyzer names of the gate, such as `eslint-lint`, `typescript-typecheck` or `rust` (clippy), to compare with as well.                                                                                                                            |
| `types`      | `true` for TypeScript rules that need types: the engine gets a strict `tsconfig.json` of the case's files.                                                                                                                                        |
| `engineArgs` | Extra engine flags, such as a debug switch for a fact's probe.                                                                                                                                                                                    |
| `cases`      | See below.                                                                                                                                                                                                                                        |

With `effects`, list the settings files a rule reads, such as `application.yml`, in the case's `files` too: the
folders of all files that are not Java source are given to the engine as resource folders.

A case has `name`, `kind`, `repo` (https), `commit` and `files` (files or folders at that commit). Optional:
`classpath` (`[{"url", "sha256"}]`), `runtimeClasspath` (the same form, given to the engine as `--main-classpath`) and
`fixedRuntimeClasspath` (the one of the `fixed` commit, when the fix changes a dependency), `processors: true` (`effects` runs the annotation processors of the
`classpath`, such as Lombok, which runs code from those pinned jars), and `base` (a commit, `command` and `script` runners only) for rules that compare two
versions, and `gateFiles` (more files or folders the gate needs, such as `.` for a whole Rust workspace).

With `types`, a case also takes `packages` (`[{"name", "url", "sha256"}]`, npm archives that are unpacked into its
`node_modules` and never installed or run) and `paths` (the aliases of its own `tsconfig.json`, such as
`{"@/*": ["src/*"]}`). A type the case's files and packages do not declare is `any`, and a rule is usually silent on
`any`, so give a case what declares the types on its `at` lines. The gate does not get the packages.
Both are refused without `types`.

With `gate`, each `fix` and `seeded` case also runs nitpicker itself on a copy of the case's files (`--all --quick
--analyzer ...`, so what needs a full test run, such as coverage or mutation, is left out and cannot be named in
`gate`), and its findings on the `at` lines are judged `same` or `unrelated` like those of other rules. The copy
gets the language's default preset in place of the project's `nitpicker.config.json`, so its exceptions hide
nothing. For TypeScript every folder is a source root and `tsconfig.json` is a plain strict one; a problem under an
example, docs, benchmark or build output folder counts as not checked. Without its own `node_modules` a TypeScript
case borrows this repository's, so types from the project's dependencies are missing. A Java case with no build file
gets an empty `pom.xml` when `gate` does not name `java`. To compare with the Java tools, a case uses `gate:
["java"]` and needs `gateFiles` that build, such as `["pom.xml", "src"]`; without the build wrapper files, the
installed Maven or Gradle builds it. The tools may run code from the case, such as a Rust build script, with your
environment variables: use `gate` only on repositories you trust with them.

| Kind     | Needs                                | Passes when                                     |
| -------- | ------------------------------------ | ----------------------------------------------- |
| `fix`    | `fixed` (the fix commit), `at`       | reported at `at` before the fix, gone after it  |
| `seeded` | `patch` (a file in the folder), `at` | reported after the patch, silent without it     |
| `sample` | nothing                              | the judged findings (see below) hold no `false` |

`at` is `[{"file", "lines": [first, last]}]`. Use `seeded` only when no real fix commit exists. Keep cases small.

## judgements.json

`{"<key>": {"verdict": "...", "reason": "..."}}`.

| Finding                                                         | Verdicts                                                                                          |
| --------------------------------------------------------------- | ------------------------------------------------------------------------------------------------- |
| Of the rule under proof                                         | `true`, `false`, `debatable`                                                                      |
| Of the rule under proof, new in the version without the problem | `other` (a different, real problem), `same` (the problem is still reported), `false`, `debatable` |
| Of another rule on the `at` lines                               | `same` (that rule already finds the problem), `unrelated`                                         |

The key is made of the rule, the file, and the reported line with the lines before and after it, so a moved block
keeps its judgement and an edited one asks again. A case with more than 30 findings judges those on `at` and a
fixed selection of the others.

## evidence.json

Generated and committed; `check` fails when a run would write it differently. A problem counts as reported only by
a finding judged `true`. `supported` needs a `fix` case whose problem the other rules miss, silence in every `fix`
and `seeded` case without the problem, no `false` finding, nothing unjudged and no file the engine could not check.
`supported-seeded-only` has only seeded cases that show a new problem. A fact is `fact-holds` when a row is judged
`true`, none `false`, nothing is unjudged and every file was read: the rows are right on these samples, which says
nothing about what a rule built on them finds. The comparison skips TypeScript rules that need types, so a file they
alone could not check does not count against a proof. Neither does a file outside `at` that some, but
not all, other rules gave no answer for. Everything else is `not-supported`, with the
reasons. A problem that is not reported does not block support; `missed` names it.

## Limits

Without `gate` it does not compare with tools that run outside the engine (clippy, the TypeScript lint preset, the
Java tools).
What the gate reports also depends on the installed toolchain (clippy, `tsc`, this repository's
`node_modules`), so `check` can differ between machines.
It cannot show that a design finding makes code better: only that the shape is there, that a reader judged it
with a reason, and, with a `fix` case, that maintainers made that change. No false finding in n judged ones
bounds the false share only to about 3 in n. It measures no run-time gain of a performance fix.

`locale-case-conversion/` is a worked example. Its status is `not-supported` on purpose: another rule already
finds the same problem.
