# Making the full check of this repository faster: conclusions and attempts

This records what was tried to bring the full, uncached check of this repository under a minute on a small laptop, what
worked, what did not and why. It keeps conclusions and summary tables; raw profiles and run logs are left out.

The check is `node core/cli.mts --all --quick --no-cache`, the one `keep-clean` runs. The laptop has 2 cores, 4 threads
and 15 GB of memory. Findings had to stay the same, for other projects as well as for this one, and a cache did not
count as an answer.

## Where it stands

| Full run | Wall time | CPU seconds | What it adds |
|---|---|---|---|
| Baseline | 9 min 26 s | 1,086 | |
| Round 1 | 2 min 50 s | 387 | type checker linked into the engine, Knip ported, needless parsing removed |
| Round 2 | 2 min 03 s | 367 | type-aware lint rules in the engine's own session, cheaper start |
| Round 3 | 1 min 50 s | 330 | lookups per node type, lint runner and lint plan reworked |
| Round 4 | 1 min 33 s | 309 | lint starts early, only the rules that are on for a file run |

**The target of one minute is not reached.** It needs about 225 CPU seconds with all four threads busy to the end.

How far these numbers can be trusted:

- They are single runs with an engine built without link-time optimization and profile recording.
- They are not fully cold: the copy of the repository that the check works in and Node's compile cache were reused. A
  fresh copy alone costs about 5 CPU seconds. The run that counts has to start with both empty.
- Compared with the baseline's 106 enforceable findings, 7 are gone, all in two files this work rewrote. The last run
  has 96 new ones in files changed here. They are not cleaned up yet.

Of round 4's 309 CPU seconds, the engine takes about 200, Node 87 and other native tools with git 22. The lint engine
alone takes 102 and runs from second 16 to second 89, so it decides the wall time.

## What worked

The biggest savings came from work nobody needed, not from faster code.

| Change | Effect |
|---|---|
| Link the TypeScript 7 checker (tsrs) into the engine and ask it directly instead of through JSON over a pipe | lint engine on all 8,950 files: 242 to 101 CPU s, 4.1 to 2.6 GB, 79,700 findings identical |
| Run a rule only on files that hold a word it needs (248 of 351 rules) | part of the step above; `--debug rule-gates=check` names any finding this would lose |
| Tell the engine which rules are on for each file | 300 to 239 G instructions (-20 %), all 4,307 findings identical |
| Port Knip to the engine | about 42 to 13 CPU s, no difference on both configs of this repository and 12 small projects built to break it |
| Leave plain metric records out of full checks (`--metrics` brings them back) | reports 236 to 2 MB, about 13 CPU s. Only before/after comparisons read them |
| Look for a needed word in the text before parsing a file | test-runtime 39 to 22, coding standards 28 to 11, structure rules 35 to 8 CPU s |
| Run the type-aware lint rules in the engine's session instead of a second program | about 25 CPU s for that pass before; 62 rules on 1,134 files identical |
| Let oxfmt settle scripts and give Prettier only what may differ | Prettier files 111 to 46 |
| Correct the memory estimates that decide which checks may overlap | checks run side by side instead of one after another |
| Start the lint engine before its questions are known | it opens the project while the plan is still being made |

## What did not work or was dropped

| Attempt | Outcome |
|---|---|
| Carry the type check inside lint as first built | Dropped. It shared nothing: one extra root file changed the file order and opened a second program. 151 instead of 127.5 CPU s |
| Share types between lint and the type check by using one file order | Open. Saves about 5 CPU s, but a duplicate declaration (TS2717) can be reported on the other file. Stays only if it saves at least 4 |
| Filter files in front of jscpd by shared token runs | Dropped. The filter cost 2 to 4.5 CPU s to save 2.6 |
| Memory allocator settings | No effect, only 5 of about 133 CPU s are kernel time |
| Stop loading packages once all are found | No effect, the first round costs the most and the last package is found in the last one |
| Not asking for types ahead of need, now that the checker is linked | Only 1 % fewer instructions. Correct and small, kept |
| Share one parse between engine commands | Not done. Syntax trees can't cross threads, so five commands would need a rewrite for about 3 CPU s |
| Port Prettier's YAML and remaining JSON handling | Not worth it for about 1.2 CPU s |
| Update jscpd from 5.0.16 to 5.5.0 while linking it | Ruled out. It changes findings, here from 3 to 21. The crates of 5.0.16 are linked instead |
| Update oxlint from 1.88 to 1.98 while linking it | No change here, but 26 findings lost and 102 new of about 15,700 on other code. Linking 1.88 comes first |
| Link oxfmt's older formatter (0.78) to keep the parser version | Prints differently from 0.83, so the parser has to move first |

## What limits it now

1. **The lint engine runs long.** Its profile is flat: about 200 rules at 0.3 to 1 % each. Questions to the linked
   checker still travel partly as JSON and text handles. Four sessions instead of two took lint alone from about 60
   to 40 s; a full run with four is not measured yet.
2. **The runners are in TypeScript.** They cost about 76 CPU s in round 3, much of it for loading modules and for moving
   data between Node and the engine.
3. **Each check is its own process** and loads the TypeScript project again, up to 3 CPU s each time.
4. **A full check works in a copy of the repository.**
5. **The engine measured here is not the shipped kind.** The same type check takes 22 % fewer instructions in a
   release build of the checker. For the whole run that would be about 45 CPU s, which is an estimate.

## Experiments in this branch

Each one is its own commit on top of the measured state. They were built and compared in separate copies. The combined
source passes the type check; the combined engine has not been compiled, tested or timed.

| Experiment | What is known | What is missing |
|---|---|---|
| Ask the checker only for the types a rule needs | 1 % fewer instructions, all 79,722 findings identical | nothing on its own |
| Structure and reuse checks in the engine | findings identical here and on two copies with planted near duplicates (391, 1,590 and 1,425) | the design rules as a whole, a rerun of the Java tests with a JDK, a speed number |
| jscpd 5.0.16 linked into the engine | same copies as the program in all 29 compared cases, its own engine tests pass | the TypeScript side is only type-checked |
| Dependency graph in the engine, removing about 10,300 lines of TypeScript | the first build failed five of its own tests; two more bugs were found and fixed | the second build |
| Lint plan made by the engine | plan identical for this repository and 128 rule combinations; 24.6 to 15.5 G instructions for the plan | a rerun of 20 engine tests, most of which lacked a JDK |

Two more are not in the branch:

| Experiment | State |
|---|---|
| Shipped lint policy as data in the engine | identical on 203 generated projects after three fixes, the full comparison is still running. It lands only together with deleting the TypeScript policy |
| oxfmt and oxlint linked into the engine | both resolve with one shared parser version; the cost of the parser update is open and nothing is proven |

## Decisions the maintainers took

- A missing engine is an error with exit code 2. There is no silent fallback to a JavaScript original.
- Checks move into the engine one runner at a time, and the TypeScript is deleted in the same change.
- After structure and lint, the Rust program becomes the entry point for checks, and the rule that orchestration stays
  in TypeScript changes with it.
- One process loads the TypeScript project once, a full check reads the repository in place, and CI uses an optimized
  engine when one exists for exactly that source.
- Windows on arm64 gets an engine. BSD and 32-bit arm stop with a clear message.

## Behaviour that changes

- Without an engine, checks that moved into it fail instead of falling back. Installing straight from git no longer
  works, because only a release carries the engine.
- Full checks leave out plain metric records unless `--metrics` is given.
- With the experiments: names are sorted in one fixed order instead of the machine's language, key tables with keys such
  as `constructor` can be reported (an old bug hid them), and a file broken beyond any syntax tree gives no definitions.

## Lessons for the next attempt

**Measuring**

- Count instructions, not CPU seconds. The same lint took 101 CPU s on a quiet machine and 126 on a busy one, while the
  instruction count stayed within 1 %.
- A sample undersells what grows with the repository. One file in ten promised 26 to 14 CPU s, all files gave 237 to
  175.
- A sampled profile with short stacks looks flat when rules follow calls. Time per rule showed the expensive ones.

**Proving that findings stay the same**

- A clean repository proves little. Mutated copies of the real code, made with a fixed seed, gave more than a thousand
  findings to compare.
- "Identical" with no findings on both sides proves nothing. Plant errors and check that they appear.
- Pin a ported behaviour to what the original tool prints, not to what its source seems to say.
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
- Clean up the 96 new findings.
- Run `--debug rule-gates=check` on real projects of other styles.
- Run the full test suite, `npm run check:coverage`, `npm run check:engine` and two reviews.
- Run the changed workflows once; they have never run in CI. The Windows arm64 build needs jscpd linked first.
- Measure a truly cold run with a release build.
