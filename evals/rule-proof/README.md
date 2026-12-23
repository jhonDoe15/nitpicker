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
compiles them with `javac`. It needs `git`, `curl` and, for `effects`, a JDK.

## proof.json

Write it before building the rule.

| Field        | Meaning                                                                                                                                                                                                          |
| ------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `issue`      | The issue number.                                                                                                                                                                                                |
| `language`   | `java`, `typescript` or `rust`.                                                                                                                                                                                  |
| `rules`      | Rule ids under proof.                                                                                                                                                                                            |
| `expect`     | What should improve.                                                                                                                                                                                             |
| `runner`     | Omit for the language's engine command. `effects`: compile, run `effects`, read its violations. `command`: your own engine command. `script`: a module of this repository, for rules outside the engine.         |
| `command`    | For `command` and `script`: the engine arguments, or the module and its arguments, with `{list}` (every file of the case), `{dir}`, `{base}`, `{baseList}` and `{out}`. They write the engine's findings report. |
| `engineArgs` | Extra engine flags, such as a debug switch for a fact's probe.                                                                                                                                                   |
| `cases`      | See below.                                                                                                                                                                                                       |

A case has `name`, `kind`, `repo` (https), `commit` and `files` (files or folders at that commit). Optional:
`classpath` (`[{"url", "sha256"}]`), and `base` (a commit, `command` and `script` runners only) for rules that compare two
versions.

| Kind     | Needs                                | Passes when                                    |
| -------- | ------------------------------------ | ---------------------------------------------- |
| `fix`    | `fixed` (the fix commit), `at`       | reported at `at` before the fix, gone after it |
| `seeded` | `patch` (a file in the folder), `at` | reported after the patch, silent without it    |
| `sample` | nothing                              | every finding is judged                        |

`at` is `[{"file", "lines": [first, last]}]`. Use `seeded` only when no real fix commit exists. Keep cases small.

## judgements.json

`{"<key>": {"verdict": "...", "reason": "..."}}`. A finding of the rule under proof is `true`, `false` or
`debatable`. A finding of another rule on the `at` lines is `same` (that rule already finds the problem) or
`unrelated`. The key is made of the rule, the file and the reported line's text, so moved lines keep their
judgement and a changed line asks again. A case with more than 30 findings judges those on `at` and a fixed
selection of the others.

## evidence.json

Generated and committed. `supported` needs a `fix` case whose problem the other rules miss, silence without the
problem, no `false` finding and nothing unjudged. `supported-seeded-only` has only seeded cases that do.
Everything else is `not-supported`, with the reasons.

## Limits

It does not compare with tools that run outside the engine (clippy, the TypeScript lint preset, the Java tools).
It cannot show that a design finding makes code better: only that the shape is there, that a reader judged it
with a reason, and, with a `fix` case, that maintainers made that change. No false finding in n judged ones
bounds the false share only to about 3 in n. It measures no run-time gain of a performance fix.

`locale-case-conversion/` is a worked example. Its status is `not-supported` on purpose: another rule already
finds the same problem.
