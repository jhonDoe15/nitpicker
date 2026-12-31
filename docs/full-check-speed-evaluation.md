# Making the full check of this repository faster: conclusions and attempts

This records what was tried to bring the full, uncached check of this repository under a minute on a small laptop, what
worked, what did not and why. It keeps conclusions and summary tables; raw profiles and run logs are left out.

The check is `node core/cli.mts --all --quick --no-cache`, the one `keep-clean` runs. The laptop has 2 cores, 4 threads
and 15 GB of memory. Findings had to stay the same, for other projects as well as for this one, and a cache did not
count as an answer.

## Where it stands

| Full run | Wall time                 | CPU seconds | What it adds                                                                                        |
| -------- | ------------------------- | ----------- | --------------------------------------------------------------------------------------------------- |
| Baseline | 9 min 26 s                | 1,086       |                                                                                                     |
| Round 1  | 2 min 50 s                | 387         | type checker linked into the engine, Knip ported, needless parsing removed                          |
| Round 2  | 2 min 03 s                | 367         | type-aware lint rules in the engine's own session, cheaper start                                    |
| Round 3  | 1 min 50 s                | 330         | lookups per node type, lint runner and lint plan reworked                                           |
| Round 4  | 1 min 33 s                | 309         | lint starts early, only the rules that are on for a file run                                        |
| Round 5  | 1 min 33 s                | 326         | structure checks, jscpd, dependency graph and lint plan in the engine                               |
| Round 6  | 1 min 45 s                | 284         | lint answers the type check, lint policy as data, Knip matches faster                               |
| Round 7  | 1 min 20 s and 1 min 22 s | 292         | structure checks of TypeScript in one engine call that parses each file once, fewer lookups in lint |

**The target of one minute is not reached.** It needs about 225 CPU seconds with all four threads busy to the end.

### With a release build, truly cold

Round 7 as of 8ea22428c5, with an engine built like a release (link-time optimization and profile recording):

| Run                                                               | Wall time              | CPU seconds | Instructions |
| ----------------------------------------------------------------- | ---------------------- | ----------- | ------------ |
| Truly cold: no checkout, no Node compile cache, no file in memory | 1 min 32 s, 1 min 30 s | 251, 247    | 492, 493 G   |
| Right after it, everything warm                                   | 1 min 14 s             | 233         | 478 G        |
| For comparison: warm, engine without a release's optimizations    | 1 min 20 s, 1 min 22 s | 292         | 575 G        |

- Another program compiled beside these runs and the machine was swapping, so their wall times are too high by an unknown
  amount. The instructions are not affected. The runs will be repeated on a quiet machine.
- The release build saves about 59 CPU seconds (20 %) but only 6 to 8 s of wall time.
- A cold start costs 16 to 18 s. The checks start after 19 s instead of 9, because the copy of the repository is written
  first. The lint engine then needs 4 to 7 s more to start and runs 10 s longer.
- The lint engine alone takes 91 to 94 CPU seconds, more than a third of the run. In the cold runs it decides the end.
- In the warm run it was done after 58 s, and the run went on for another 16 s. The unused code, duplicate and coding
  standards checks started only after 55 s, when lint and structure gave back memory. In a cold run the unused code
  check started with them. This wait is the cheapest thing left to look at.
- No tool failed. Four enforceable findings of the earlier round 7 runs are gone and two are new, the lost ones all in
  files that changed between the two.
- Work merged after 8ea22428c5 is not in these numbers.

How far these numbers can be trusted:

- Rounds 1 to 6 are single runs, round 7 is two. All used an engine built without link-time optimization and profile
  recording, and reused the copy of the repository that the check works in and Node's compile cache.
- Other programs ran on the machine during rounds 5 and 6. Counted in instructions, which other programs hardly
  change, round 6 did 17 % less work than round 5 (725 to 604 G).
- Compared with the baseline's 106 enforceable findings, 7 are gone, all in two files this work rewrote.
- Round 7 did 575 G, 5 % less than round 6, with all four threads busy from the tenth second to the last few. What is
  left is work, not waiting: a full machine needs 73 s for 292 CPU seconds.
- The first two runs of round 7 were thrown away. A wait left over from a merge made every lint fail, and a failed lint
  took about as long as a good one. Only the comparison of findings and tool errors showed it.
- The wall time of round 6 is worse than its work: a full machine needs 77 s for 284 CPU seconds. Lint and structure
  reserve 6.7 GB of memory together and use 4.8 GB, so the small checks waited for them.

## What worked

The biggest savings came from work nobody needed, not from faster code.

| Change                                                                                                       | Effect                                                                                                         |
| ------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------- |
| Link the TypeScript 7 checker (tsrs) into the engine and ask it directly instead of through JSON over a pipe | lint engine on all 8,950 files: 242 to 101 CPU s, 4.1 to 2.6 GB, 79,700 findings identical                     |
| Run a rule only on files that hold a word it needs (248 of 351 rules)                                        | part of the step above; `--debug rule-gates=check` names any finding this would lose                           |
| Tell the engine which rules are on for each file                                                             | 300 to 239 G instructions (-20 %), all 4,307 findings identical                                                |
| Port Knip to the engine                                                                                      | about 42 to 13 CPU s, no difference on both configs of this repository and 12 small projects built to break it |
| Leave plain metric records out of full checks (`--metrics` brings them back)                                 | reports 236 to 2 MB, about 13 CPU s. Only before/after comparisons read them                                   |
| Look for a needed word in the text before parsing a file                                                     | test-runtime 39 to 22, coding standards 28 to 11, structure rules 35 to 8 CPU s                                |
| Run the type-aware lint rules in the engine's session instead of a second program                            | about 25 CPU s for that pass before; 62 rules on 1,134 files identical                                         |
| Let oxfmt settle scripts and give Prettier only what may differ                                              | Prettier files 111 to 46                                                                                       |
| Correct the memory estimates that decide which checks may overlap                                            | checks run side by side instead of one after another                                                           |
| Start the lint engine before its questions are known                                                         | it opens the project while the plan is still being made                                                        |
| Build the rule reference's ESLint inventory in one child process                                             | a cold build 11 to 7 CPU s, same files; wall time unchanged; fresh clones and CI only                          |
| Let git write the checkout with four workers                                                                 | full run 42.3 to 40.7 s on 4 cores, four runs each, no earlier checkout, same findings                         |
| Load the compute code of the JVM reuse helpers only where it computes                                        | each idle supervisor: 0.78 to 0.13 CPU s, 116 to 75 MB (#7175)                                                 |
| Read each imported file once in `ignored-falsy-value`                                                        | that step: 0.79 to 0.56 CPU s here, 1.61 to 1.49 on Backstage (5 alternating runs, 4 cores); Spring Boot none  |
| `request-without-route` walks the repository only for a package that may be in an app (#7186)                | Step CPU s in full runs: Backstage 115 to 2 (about 3 % of the run, estimated), Cal.com 14 to 3, here 0.2 to 0  |

## What did not work or was dropped

| Attempt                                                                           | Outcome                                                                                                                                                                           |
| --------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Carry the type check inside lint as first built                                   | Dropped. It shared nothing: one extra root file changed the file order and opened a second program. 151 instead of 127.5 CPU s                                                    |
| Read the repository in place instead of a copy                                    | Dropped. A tool that looks for one file finds ignored build output, so an import of `../dist/made.ts` that is an error in the copy passes                                         |
| Filter files in front of jscpd by shared token runs                               | Dropped. The filter cost 2 to 4.5 CPU s to save 2.6                                                                                                                               |
| Memory allocator settings                                                         | No effect, only 5 of about 133 CPU s are kernel time                                                                                                                              |
| Stop loading packages once all are found                                          | No effect, the first round costs the most and the last package is found in the last one                                                                                           |
| Not asking for types ahead of need, now that the checker is linked                | Only 1 % fewer instructions. Correct and small, kept                                                                                                                              |
| Share one parse between engine commands                                           | Not done. Syntax trees can't cross threads, so five commands would need a rewrite for about 3 CPU s                                                                               |
| Port Prettier's YAML and remaining JSON handling                                  | Not worth it for about 1.2 CPU s                                                                                                                                                  |
| Update jscpd from 5.0.16 to 5.5.0 while linking it                                | Ruled out. It changes findings, here from 3 to 21. The crates of 5.0.16 are linked instead                                                                                        |
| Link oxlint 1.88 into the engine                                                  | Dropped. Saves about 0.1 CPU s per call for about 90 more crates and 15 MB. Version 1.98 also loses 26 and adds 102 of about 15,700 findings on other code                        |
| Cut the largest structure command (`typescript-runner`)                           | Dropped. 13.6 of 23 CPU s, about 45 % of it typed checks, no large waste. No symbols ahead: no gain. Facts in memory: 0.5 s at most                                               |
| Give structure's memory back once its engine call has ended                       | Not done. The check ends about 1 s after its engine call since the structure checks became one call                                                                               |
| Lower what the small checks reserve                                               | Not done. No gain measured here, and on other projects some of them use close to what they reserve                                                                                |
| Load fewer modules at start                                                       | Not done. The shipped build imports the main program's 885 modules in about 0.2 s, so dropping the 250 unused ones would save about 0.05 s                                        |
| Hash the configuration in a worker                                                | Not done. The hash costs 0.1 to 0.2 s, and starting a worker takes back part of that                                                                                              |
| Make convention checks cheaper by reusing each file's code lines                  | Not done. About 0.1 of the 1.1 s that convention detection takes here                                                                                                             |
| Parse each file once in the copied-code step                                      | Not done. All 23,207 TypeScript files here parse in 0.21 s on one core, so it saves 0.1 CPU s at most (#7201)                                                                     |
| Put the checkout into `/dev/shm`                                                  | Dropped. 40.8 s against 40.7 s with four workers on disk, about 300 MB more memory and some 600 lines                                                                             |
| Keep Java syntax trees from one engine request to the next                        | Not done. Kafka: 7,264 files, 24,929 parses, about 28 of 1,740 CPU s to save, partial run. All trees would stay in memory                                                         |
| Share parses between the steps of the import graph and structure checks           | Not done yet (#7189, #7190). Time spent reading files again here: about 0.25 s in the import graph and 0.7 s in the structure checks, besides `ignored-falsy-value`               |
| Record real Java code for the release build (#7149)                               | Dropped. Adding a quarter of Spring Framework to the recording gave no gain on Kafka, commons-lang and commons-cli (202.8 against 206.8 CPU s)                                    |
| Cut the encoding of file trees for type lookups                                   | Not done. Trees are already shared between the type checkers, 0.5 CPU s                                                                                                           |
| Faster selector matching for `no-restricted-syntax`                               | Not done. All of it is 1.4 CPU s of the lint call, so a part of that would be saved                                                                                               |
| Give the lint config the type check's root files, so both use one program (#7167) | Taken out again. A declaration in an added file changes the lint's types, so type-aware findings were lost and added. The saving stays open in the issue                          |
| Build the rule reference as an `--all` run starts (#7159)                         | Taken out. 4.6 s of 49 s in a fresh clone only; slower failed and clean runs, one build per monorepo project                                                                      |
| Lint in one oxlint run instead of three                                           | Dropped. The two large file groups run alone on purpose: one run costs 4.6 instead of 1.7 to 2.1 CPU s                                                                            |
| Answer the coding-standards check in the lint's engine call (#7146)               | Taken out again. About 4 of 127 CPU s, but a failure of the check's engine call was reported under the lint and an empty report cached, and a lint timeout took the check with it |

## What rounds five to seven showed

| Change                                                                                       | Effect                                                                                                                                                                                             |
| -------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Typed structure checks and call sites judged in the engine                                   | that step 107 to 81 G instructions                                                                                                                                                                 |
| Knip: exclude patterns tested on whole paths, exports collected once                         | 51 to 24 G                                                                                                                                                                                         |
| The lint answers the type check, one program instead of two                                  | about 14 G                                                                                                                                                                                         |
| Lint policy as data in the engine                                                            | the Node process that planned the lint is gone, about 10 G                                                                                                                                         |
| Eleven smaller changes to lint rules and type lookups                                        | about 12 G together, a fifth of what was expected                                                                                                                                                  |
| oxfmt's formatter linked into the engine                                                     | 18.4 to 20.4 G, so no gain. Over 90 % of it is printing, starting Node was a small part. Its git dependency also broke the Windows build, whose path limit it exceeds. Open: fix it or take it out |
| Checks and type checkers follow the number of cores (both stopped at four)                   | helps larger machines, not measured there                                                                                                                                                          |
| Structure checks of TypeScript read and parse each file once                                 | 113 to 98 G for eleven former engine calls, which are now one                                                                                                                                      |
| Rust checks of one project asked in one engine run that parses each file once (#7153, #7155) | 70 to 71 s became 58 to 61 s on 1.4 million lines of Rust, CPU 151 to 119 s, same findings, about 0.25 GB more memory                                                                              |

Two bugs came to light on the way: a hanging check crashed its host on Node 26 instead of stopping at its deadline
(fixed), and the cache key of findings did not hold the engine, so a rebuilt engine of the same version could reuse old
findings (fixed: the key holds a build id the engine reports).

## Fewer Node starts

| Change                                                                          | Effect                                                                                                                                                                                            |
| ------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Keep loaded Node hosts that the memory ledger refuses for a moment (#7213)      | a monorepo of 24 small packages with an unoptimized engine: 35.9 to 30.9 s, 135 to 115 CPU s, 270 MB more at the peak; with 4 GB of memory 49.7 to 42.2 s. The run started 37 instead of 80 hosts |
| Type check and entry points on the run's shared hosts (#7069)                   | in the line above. Alone it gained nothing there, since its hosts were ended too                                                                                                                  |
| List a shared checkout from its folders, without git's slower questions (#7194) | 1.4 to 0.9 s for each shared base or head of this repository's size; a run of one project has none                                                                                                |
| Compiled modules of the main process kept for the next run (#7156)              | 0.37 to 0.31 s for each start of the shipped package                                                                                                                                              |

## Unfinished work

Three branches hold work that is not in this one. None is proven.

| Branch                                   | What it holds                                                                                                              | What is missing                                                                                                                                         |
| ---------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `experiment/open-one-typescript-program` | the lint's type checkers share one program; design, cost split and memory plan for one process that loads the project once | never built into the whole engine, no findings compared. Also a formatter change that must be checked on real templates, because it could hide findings |

`experiment/open-one-typescript-program` was then built into the whole engine and is not merged
([#7147](https://github.com/jhonDoe15/nitpicker/issues/7147)). With four checkers on one program the checker panicked,
and all five full runs of this repository ended with tool errors and other findings, so no time or memory saving is
proven. Its second commit, parsed files shared between config folders, was not measured on its own.

## Ideas not started

"Counted" was measured, "sampled" comes from a profile, "guess" has no evidence yet. Each has to help other projects
and languages, not only this repository.

| Area       | Idea                                                                            | Evidence                                                                             |
| ---------- | ------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------ |
| Memory     | Estimates for Java, Kotlin, Rust, Go and Python checks                          | they reserve nothing today                                                           |
| Memory     | Less memory per type checker                                                    | 1.8 GB at its peak, counted; what fills it is unknown                                |
| Lint       | Ask questions about single reports in a smaller program                         | 4.5 to 5.3 CPU s, 2.7 s of them in sequence, counted                                 |
| Lint       | Profile the Node runner, the largest Node process left                          | 30.7 G, counted                                                                      |
| Start      | Load fewer modules: 975 of our own, about 250 for commands the run does not use | Measured again and not done, see the dropped attempts above                          |
| Start      | Cheaper convention checks, configuration hash in a worker                       | Measured again and not done, see the dropped attempts above                          |
| End of run | Start the search for loaded packages and Knip earlier                           | both run alone at the end                                                            |
| Rust       | `no-unused-public-item` reads every file once per root                          | read in the code                                                                     |
| Python     | The rule script stays at three worker processes on any machine                  | read in the code                                                                     |
| Structure  | One pass over the files for Java                                                | 21, 34 and 13 G on 10,093 test files, counted; about 10 G per saved parse, estimated |
| Structure  | Judge near duplicates in the engine for all languages                           | guess                                                                                |

## Repeated work in the unused code check

Counted on this repository with callgrind, both builds `--profile dist`.

- Kept: globs are grouped by the folder they start with, each path's gitignore answer is kept for the process, and the
  searches for loaded folders and packages hash their main maps with Fx. The report went from 17.5 to 15.2 G and the search for packages
  from 9.7 to 9.3 G. Reports on 1,274 package folders and the findings of the full check are the same. Three alternating
  full runs show no difference outside their noise.
- Dropped: parsing each file once in the search for packages. All parsing there is 2.5 G, and keeping trees from one
  stage to the next needs trees that own their memory and stay on one thread.
- Dropped: one engine call instead of four. The calls repeat at most about 1.2 G of work, and joining them needs a new
  protocol between the engine and Node, which loads config files that are code.
- Already done: a file's facts are read once for all configs of one call. A second config still costs about half of the
  first one.
- Kept: the fast matcher holds paths of up to 255 characters, so paths of 128 to 255 no longer reach the JavaScript
  matcher (#7162). The report went from 14.9 to 14.2 G on a replay of the same request. Unlike the numbers above, both
  builds here had no link-time optimization. Reports on the 1,274 package folders are the same.
- On the reference runs, both changes together: Backstage under 5 CPU s of about 4,400, under 0.2% of CPU, and under
  1 s of wall time, under 0.2% of the run's (guess: at most a fifth off the engine's part of the unused code check,
  which the benchmark breakdown does not list on its own). Spring Boot none, Knip does not run there.

## Where the work of a full run is now

Instructions of round 7, 575 G in all.

| Part                                      | G   |
| ----------------------------------------- | --- |
| Lint and type check, engine               | 249 |
| Structure checks, engine                  | 98  |
| Unused code (Knip), engine                | 34  |
| Main process                              | 27  |
| Lint, Node side                           | 26  |
| Copied code, engine                       | 13  |
| Import graph, engine                      | 12  |
| Formatter, engine                         | 10  |
| Everything else, about 20 small processes | 106 |

Lint is the only part large enough to bring the minute on its own: it needs a third less, or the release build has to
give that much.

## Decisions the maintainers took

- A missing engine is an error with exit code 2. There is no silent fallback to a JavaScript original.
- Checks move into the engine one runner at a time, and the TypeScript is deleted in the same change.
- After structure and lint, the Rust program becomes the entry point for checks, and the rule that orchestration stays
  in TypeScript changes with it.
- One process loads the TypeScript project once, and CI uses an optimized
  engine when one exists for exactly that source.
- Windows on arm64 gets an engine. BSD and 32-bit arm stop with a clear message.

## Behaviour that changes

- Without an engine, checks that moved into it fail instead of falling back. Installing straight from git no longer
  works, because only a release carries the engine.
- Full checks leave out plain metric records unless `--metrics` is given.
- Names are sorted in one fixed order instead of the machine's language, key tables with keys such
  as `constructor` can be reported (an old bug hid them), and a file broken beyond any syntax tree gives no definitions.

## Lessons for the next attempt

**Measuring**

- Estimate from instructions as well. Estimates in cycles were five times too high for the lint rules of round six,
  partly because one instruction took 1.7 cycles.
- Count instructions, not CPU seconds. The same lint took 101 CPU s on a quiet machine and 126 on a busy one, while the
  instruction count stayed within 1 %.
- A sample undersells what grows with the repository. One file in ten promised 26 to 14 CPU s, all files gave 237 to 175.
- A sampled profile with short stacks looks flat when rules follow calls. Time per rule showed the expensive ones.

**Proving that findings stay the same**

- A clean repository proves little. Mutated copies of the real code, made with a fixed seed, gave more than a thousand
  findings to compare.
- "Identical" with no findings on both sides proves nothing. Plant errors and check that they appear.
- Pin a ported behaviour to what the original tool prints, not to what its source seems to say.
- Compare findings and tool errors before looking at the time. A check that fails can look like a fast one.
- The type check does not see a deleted variable whose name is also a browser global, such as `closed`, when any
  package brings the browser types in.
- A test that passes does not show that the new path ran. Check that the new engine call was made.

**Porting**

- A port that stops at the first thing it can't read costs one build per reason. Let it collect every reason first.
- Moving a judgement does not need the whole judge. Dropping only pairs that can never match shrank one answer from 84
  to 2 MB; a pair kept by mistake costs time, never a finding.
- Silent fallbacks hide the cost: one unknown Knip option made the original run twice, 45 CPU s, without a word.

**Building on a small machine**

- One compile of the engine crate needs up to 8 GB. A plain `cargo test` compiles the program and the unit tests side by
  side; with 15 GB of memory both nearly stopped. Build the program first, then the tests.
- Copies of the engine that share one target folder can run each other's binary. Touch `src/main.rs` before each build,
  or give each copy its own folder.
- When several people change one checkout, carry work over with a three-way merge against a saved base.

## Before any of this can merge

- Split it into changes with an issue each, and one commit per issue.
- Clean up the new findings: 53 enforceable ones in round 7, about 30 of them in the engine build scripts that came in
  from `integration`. The rest are style, no bug among them.
- Close the known gap of the formatting step added here (the design is #6381): oxfmt accepts two forms that Prettier
  would change, so they are no longer reported. They are an array of strings split over several lines that fits on one,
  and a block comment directly after a type.
- Follow-up: the step now also runs under followed conventions and project configs (#6381). It had not, so Prettier read
  every file of most projects. On about 34,000 scripts of five projects it passes none that Prettier would change, after
  two more forms are left to Prettier. Those projects' formatting findings are unchanged. The formatting check alone
  takes 9 s instead of 19 s on one, 53 s instead of 66 s on Backstage, and as long as before where many files are not
  formatted.
- Follow-up: the engine now judges JSON too, so one command settles everything that does not go to Prettier.
  Plain block-style YAML is settled there too: 33 of 53 YAML files on Backstage that used to reach Prettier.
  Projected for a full run: Backstage about 13 s less wall time, about 1 % of an 1,152 s run, and no clear change in
  CPU time (estimated: the formatting check measured on its own). Spring Boot: none, the Java run does not use
  Prettier. JSON and YAML: under 1 s on both (guess; no timing of their own).
- Run `--debug rule-gates=check` on real projects of other styles.
- Run the full test suite, `npm run check:coverage`, `npm run check:engine` and two reviews.
- Get the changed workflows green. Their first run in CI found four causes: the wait left over from the merge, Rust code
  that was not formatted, jobs that now need an engine and did not get one, and the Windows path limit. The jobs that
  start the check with the engine off (old C libraries, container samples) still need one.
- Measure the work merged after 8ea22428c5 the same way.
