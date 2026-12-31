# Working on nitpicker

These are the standing rules for everyone who changes this repository: people and coding agents, in
any harness. [CONTRIBUTING.md](CONTRIBUTING.md) explains how the code is laid out, how the checks
run and why; read [docs/mindset.md](docs/mindset.md) before adding, loosening or removing a rule.
If the two disagree, this file wins: fix CONTRIBUTING.md in the same change.

## Purpose and priorities

- nitpicker narrows flexible languages to roughly one way of doing each thing.
- Java with Spring, TypeScript with React, and Rust come first. Kotlin, Go and Python are on hold.
- Static analysis moves onto the Rust engine (`engine/`). Orchestration stays in TypeScript.

## Issues first

- File a GitHub issue before you implement anything, with the context, the evidence and the chosen
  design, so the reasoning outlives the change.
- A problem or idea you notice while working on something else becomes a new issue with its
  evidence. Don't investigate or fix it in the change you are working on.
- Every issue carries one `lang:` label, one `kind:` label and one or more `tool:` labels, plus
  `status:` when it is on hold or waiting and `framework:` where one applies. Don't create `batch:`
  labels; the old ones stay on work in progress until it merges, then they are deleted. A batch is a
  filter over facets, such as `lang: java` + `tool: error-prone` + `kind: false-positive` (see
  [Batching issues](CONTRIBUTING.md#batching-issues-into-pull-requests)), at most 10 issues at a
  time. A batch whose issues can all start now is started.
- Impact labels say what an issue is worth on its own, never what it unblocks:
  - `impact: high`: a large measured saving on its own.
  - `impact: medium`: saves some real time.
  - `impact: small`: a modest saving or a real but uncommon false positive.
  - `impact: negligible`: an edge case no real build hits, or a saving too small to notice.
- Every issue also carries one `size:` and one `confidence:` label, and work that needs another
  issue done first is linked to it as blocked-by, not only named in a comment. These set the issue's
  `Score` field: impact x confidence x code / size, with size growing for each open blocker, plus a
  share of the score of every open issue it blocks (see
  [Scores](CONTRIBUTING.md#batching-issues-into-pull-requests)). The `issue-score` workflow
  keeps every score current; nobody sets one by hand.
- An issue whose fix changes how complex the code is also carries one `code:` label. It rates how the
  code ends up; size stays the work of getting there. An issue with no `code:` label scores as neutral.
  - `code: much simpler`: removes an outside tool, a second implementation or a parallel path.
  - `code: simpler`: removes a process, a cache, a fallback or a special case.
  - `code: more complex`: adds a process, a cache, a fallback or a special case.
  - `code: much more complex`: adds an outside tool, a second implementation or a parallel path.
- Pick the next issue by its `Score`, highest first. An `impact: small` issue starts only when
  no `impact: high` or `impact: medium` issue is available to start. An `impact: negligible` issue
  starts when its score puts it first, like any other: one that blocks open work, or one so small and
  clear (`size: XS`, `scope: clear`, about one line) that its score is high enough. Most negligible
  issues are too big for their worth and stay on hold (#4472, #4574, #4585). A tiny, clear issue can go to a
  small, cheap model, one issue per unit, so trying it costs little.
- Fixed on `integration` is not fixed on `main`: closing keywords only close issues once the fix
  reaches `main`. So:
  - A pull request names every issue it fixes, each with its own closing keyword (`Fixes #1`,
    `Fixes #2`), including the ones its fix covers without being about them.
  - When it merges into `integration`, each of those issues gets the `status: fixed-on-integration`
    label and a comment ``Fixed on `integration` by #<PR>.`` The `fixed-on-integration` workflow
    does this on every push to `integration`. Add both by hand for an issue the pull request fixes
    but doesn't name.
  - Picking work skips issues with that label. Before starting an issue, check the label and
    `git log origin/integration --grep='#<N>\b'`.
  - When `integration` merges into `main`, the workflow closes the labelled issues and drops the
    label, a few hundred per hourly run when there are many, so a large backlog takes several. To do it by hand, run
    `git fetch origin` in a full clone, then
    `node scripts/release/fixed-on-integration/cli.mts close --apply`.
- Engine speed-ups and engine bugs become rules too, with an issue filed first.
- Don't link issues in other projects' trackers from text in this repository.

## Rules and parity

- A rule ported from another tool matches that tool exactly, finding for finding.
- Two exceptions to exact parity:
  - A rule that gives false positives is hardened, even when that breaks parity. Record it as a
    known difference.
  - A proven bug in the original tool is not copied. List it as a known upstream bug, with a test.
- A rule that silently never fires (for example, because it needs types it never gets) is fixed by
  porting it to the Rust engine (`engine/`) with what it needs.
- A coverage gap that the self-gate reports is closed by adding tests, with the rule unchanged.
- A fix or insight for one preset, build tool or runtime is applied to every other one where it
  fits (Gradle and Maven, each language, each test runner and package manager). Say in the pull
  request where it doesn't apply and why.
- Every new rule needs its labels in `core/reference/labels/tables/<language>/*.json`.
- A new rule or engine fact is shown to help on pinned real code before it is on by default:
  [rule proofs](evals/rule-proof/README.md).
- Custom rules: simple ones are YAML or JSON, with no logic or loops in the format. Complex ones are
  WASM plugins.
- Don't split work into several programs or processes to save memory. It adds run time. Avoid it
  unless there is no other way.
- The shared TypeScript server stays on by default. Reduce its memory instead of turning it off.

## Code

- Layout: `core/`, `shared/`, `languages/<language>/` and `engine/`, as
  [CONTRIBUTING.md](CONTRIBUTING.md#repository-layout) describes.
- Source files carry no comments. Formats and protocols that names cannot express go in
  [docs/internals.md](docs/internals.md), an index of one file per area and language. The notes for a new
  rule go in the file of the code that runs it, such as `docs/internals/engine/<language>.md` for a rule of the Rust
  engine or `docs/internals/presets/<language>.md` for a rule of a preset's own tools; the index says where else.
- Size limits, which the self-gate enforces in the code and test folders: 300 lines per source
  file, 500 per test file, 120 characters per line and 6 files per folder. Put new code in a new
  file or subfolder instead of growing a full one.
- Dependencies (see [Licenses](CONTRIBUTING.md#licenses)):
  - Code copied or ported into nitpicker must be permissive (MIT, Apache-2.0, BSD, ISC), with its
    notices kept. An Apache-2.0 port also adds its notice to `NOTICE`.
  - Only a tool that nitpicker runs unmodified may be weak-copyleft (LGPL, EPL, MPL) or GPL-2.0
    with the Classpath exception. Nothing else under GPL or AGPL, and no source-available licenses.
  - A port of an LGPL tool's checks is behaviour-only: from its documentation and observed output,
    never from its source.
  - Never port code from Sonar analyzers or from OpenRewrite's Spring recipes.

## Branches and pull requests

- All unmerged work targets the `integration` branch. A finished pull request merges into
  `integration` right away, and whoever owns a change fixes what it breaks there, on `integration`.
- `integration` is always the most advanced branch: merge `main` into it whenever `main` moves.
- `integration` merges into `main` only on the maintainers' explicit go, through a pull request,
  never with auto-merge. The [release skill](.claude/skills/release/SKILL.md) covers that step.
- Connected issues ship as one pull request, with one commit per issue whose message names it. See
  [Batching issues into pull requests](CONTRIBUTING.md#batching-issues-into-pull-requests).
- Pull requests never edit `CHANGELOG.md`. Its entry is written when a release is cut.
- CI always runs on pushes to `main`, and once per push to `integration` (a newer push cancels the
  older run). The `keep-clean` and `keep-covered` workflows are the exception: they finish a started
  run. For now, the only pull request that runs CI is the one from `integration` into `main`.
  A pull request into `integration` merges without a CI run of its own: run the focused local checks
  and, for a code, rule or workflow change, `npm run check:coverage` before it merges, and fix forward what the
  `integration` run finds.
- A change to the Rust engine builds without compiler warnings before it merges: the `engine` workflow fails on any,
  such as an unused import. `npm run check:coverage` and `npm run check` look for them. To run that check alone:
  `npm run check:engine`.
- Review before merging. A pull request that changes rule or other program logic gets two
  independent adversarial reviews: one tries to break it with real reproductions, the other checks
  it against these rules, compares the docs with the code, and looks at maintainability. A
  documentation or configuration change gets one. Fix the real findings before it merges.
- When a review catches a real bug, the change's owner asks whether a static rule could catch
  that class of mistake, in any codebase or in nitpicker's own self-gate. If one could, they file a
  rule issue with the finding as evidence before the pull request merges, and don't build the rule
  in that change. If not, they say why in the pull request (for example: a missed process step, or
  a choice only the change's purpose explains).
- Don't add a stop-gap patch for a problem that a bigger planned fix will solve before the next
  release.

## Measurements

- Don't run timings or benchmarks on big projects as part of ordinary work. They are slow and
  costly. Run one only when the maintainers ask for it, or when the task cannot be finished
  without it (for example, a parity check with no other way to run it), and then on the smallest
  sample that answers the question.
- Every speed result also says what it means for a big project. A small-sample number ("4 s
  instead of 6.5 s") does not show what is at stake on its own. Next to it, give the projected
  saving on the reference runs, Spring Boot for Java and Backstage for TypeScript:
  - in seconds of wall time, and as a share of the whole run's wall time and CPU;
  - with how sure the projection is (measured, estimated or guess) and what it rests on: which
    part of the reference breakdown it scales, and by how much;
  - as "none" for a reference run the change does not touch, with the reason. A Rust, Kotlin, Go
    or Python change with no reference run of its own says so.
  - projected from the per-tool breakdown of the latest release benchmark round, without a new
    big benchmark run. Issues, pull requests and reports all follow this.

## Writing in this repository

This repository is public. Code, docs, commit messages, branch names, and issue and pull request
text must read as if an outside contributor wrote them:

- No personal names. Write "the maintainers decided" and link the issue that records the decision.
- No links to private tools or chats, and no internal ids from them.
- No confidential names: employers, companies, products, colleagues, private repositories or
  tickets. Describe the pattern generically.
- Commit as a GitHub noreply address, never a personal email.
- Keep private notes, status and plans out of the repository.
- `scripts/check-public-text.sh` checks commit messages and pull request text for private links,
  ids and paths. Run it on your branch before you push.

## Skills

Agent skills for maintaining this repository live in `.claude/skills/`. Claude Code loads them on
its own. In other harnesses, read the matching `SKILL.md` when its description fits the task:

- [`release`](.claude/skills/release/SKILL.md): getting `integration` green, merging it into
  `main`, cutting the release, and the benchmark and optimisation round after it.

The `skills/` folder at the root is different: it ships in the npm package and teaches agents in
other projects how to work with nitpicker.
