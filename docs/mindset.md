# Mindset

What nitpicker is for, and how it decides what to enforce. Read this before adding, loosening or
removing a rule.

## The purpose

Flexible languages let code be written many ways. Coding agents use all of them and repeat the same
mistakes, and so do people. nitpicker narrows each language to roughly one allowed way of doing each
thing, so the quickest way to a green build is also the right way.

Take a function that can fail. In TypeScript it can throw, return `null`, return `undefined`, return an
empty list, or log the error and carry on. Each one is defensible where it is written. Together they mean
that every caller has to open the function to learn what a failure looks like, and the empty list hides
the failure from everyone. With one allowed form, the reader knows the answer before opening the file.

A rule earns its place when it blocks a pattern that makes code wrong, slow, fragile or hard to change,
and when the allowed alternative is clear.

## The ideas behind it

- **One way leaves no room for slop.** An agent copies what it finds. Where a codebase holds five forms, it
  adds to all five, and a wrong one looks like one more variation. Where it holds one, the agent copies that
  one, and anything else stands out.
- **Rules, not taste.** "I would have written it differently" is not a reason to block a change. A rule names
  the problem it prevents. It then applies to everyone, so a review is not spent on preferences. Where both
  ways are equally right, nitpicker
  [follows the project](#follow-the-project-where-both-ways-are-right).
- **Verified, not trusted.** An instruction in a prompt or a guide can be forgotten; a check runs on every
  change. That covers the code, and also the tests: whether they run the changed code, and whether they would
  notice it breaking.
- **A correction is made once.** When the same review comment comes up again, it becomes a rule instead of
  another reminder.

These follow Lauren Tan's talk
[All Code Is Slop (Except Mine)](https://aiengineerguide.com/til/all-code-is-slop-except-mine-by-lauren-tan/) and
the Dune framework it describes, whose constraints and lint rules play this part for one team's app. nitpicker
applies the idea to ordinary projects in several languages. No code is reused. The part about taste is our own.

## What we strive for

The first goal wins when another one pulls the other way:

1. **Findings you can trust.** A finding on correct code costs more than a missed one: people learn to
   ignore the report, and an agent "fixes" code that was right. Precision comes before reach.
2. **Problems that reading does not show.** The most useful finding is one that a careful reviewer would
   miss: the cached promise that keeps its first failure, the query made once per item through two
   helper functions, the sort whose order depends on the engine.
3. **Code that is easy to change.** Small interfaces that hide real work, no copy of something that
   already exists, no module that reaches into another one, functions short and
   simple enough to read in one go.
4. **A clear next step.** A finding names the form to write. If we cannot say what to do instead, we do
   not have a rule yet.

Formatting and naming are in there too, because one way includes them, but they are not the point.

## "Noisy" is not a reason to turn a rule off

Other linters leave many rules out of their defaults because they are called noisy: they flag code
that is sometimes legitimate, they encode a choice, or they are about performance rather than
correctness. Those rules are often exactly the ones nitpicker exists for. Saving one entity per
loop iteration, missing optimistic locking, IDENTITY ids that disable batching, broad or swallowed
catches, deep nesting, magic values, fire-and-forget async and tests that sleep are all called
noisy somewhere. They are also patterns agents produce a lot, and none of them is a style preference.

This does not contradict the first goal. Turning a rule off removes the wrong findings and the right
ones. Making it more precise removes only the wrong ones, so that is what we do. A rule's default is
decided by what it prevents, not by how often other teams disable it:

1. **On by default.** The message names the allowed form, in one or two sentences.
2. **Flags correct code?** That is a bug in the rule. Make it narrower and more precise, so it still
   blocks the bad shape (for example: a repository call inside a loop, not every call inside a loop).
3. **Right almost everywhere, but the code cannot show the exception?** It stays on, because the shape is
   wrong far more often than not, and its message says how to add a reviewed exception in `nitpicker.config.json` (rule, paths, reason). Every exception shows in the
   report.
4. **Off, or report-only, only when the noise is structural**: the tool cannot know the answer
   and no exception could make the finding right, such as generated code. An equivalent mutant
   of Java, Kotlin, Python or TypeScript code is not that case: a `mutant-survived` exception with
   the function accepts it, after review.
   Write the reason down where the rule is configured.

When in doubt between making a rule more precise and turning it off, keep it on, make it more precise,
and make the exception easy to find.

## Exceptions are explicit and reviewed

- An exception lives in `nitpicker.config.json`, with paths and a reason, where review sees it.
- Inline suppressions (`eslint-disable`, `// NOPMD`, `@SuppressWarnings("PMD")`, coverage or
  mutation ignore comments) are not an exception route: they hide the decision in the diff. The
  rare per-location case is a named marker for one rule (native SQL in a Spring Data repository).
- A project's own tool configuration never silently switches nitpicker's rules off. Using the
  project's config for a tool is an explicit, per-tool opt-in.

## One way lives in the code, not the tooling

The allowed way is about code and architecture. Which test runner, build tool or framework version
a project uses is not: nitpicker supports the common options and moves toward the preferred one
over time, so adopting it on an existing project is never blocked by tooling. For the same reason,
rules target code shape, not framework versions.

## Follow the project where both ways are right

Some choices have two equally valid answers that well-known style guides disagree on: 2 or 4
space indentation, line width, quotes, import order, which build tool or formatter a project uses.
nitpicker does not pick one of those for the project. It measures which one most files already use
on the base branch (so a change cannot flip it) and checks with that; a project can pin the value
in `nitpicker.config.json`. Which construct to write (a loop form, a function form, `null` or
`undefined`) is not such a choice: that stays one allowed way.

## Clear over clever

Prefer the slightly more verbose form when it is clearer and less complex: an explicit `@Query`
with JPQL over a query derived from a method name, a named constant over a repeated literal, a new
function over another branch in an old one.

## Tests are fast, and mostly unit tests

- Most tests, by count, are unit tests that run in milliseconds, so a project's suite stays fast.
  Slow or over-complex test and CI patterns count as slop too.
- State and logic are separated, by class or at least by method, so logic is tested without
  starting anything.
- Tests that start an application context, a database or a server (for example `@SpringBootTest`)
  are integration or component tests, and live in their own package or folder.
- A test that cannot fail is worse than no test: no sleeps, no conditional assertions, no
  assertion-free tests, no partial matches where the whole value can be pinned.

## People must want to use it

- Only problems a change adds fail. Existing problems are recorded and left alone, and a function
  that was already over a limit may be edited as long as it does not get worse.
- Every message is short and says what to do. A rule that can flag legitimate code says how to add
  the exception.
- The skill teaches agents the allowed way before they write code; the gate is the backstop, not
  the teacher.

## A rule gets it for free, or it gets forgotten

The same idea shapes how nitpicker itself is built. When every rule of a kind needs the same thing
to be right (see inside macro arguments, skip generated code, follow a renamed import, shift an
offset), put it in the tree, fact or runner all of those rules already go through, so a new rule
has it without asking. Do not hand rules a helper each one must remember to call: the rule that
forgets still passes its own tests, and is wrong where nobody looks.

- Choose this even when the existing callers must be rewritten first. That cost is paid once and
  is smallest today; every rule added on the other design raises it.
- This is not a reason to add an abstraction. It applies when a missed step is silent (a wrong or
  missing finding, no failing test) and several callers share the step. One caller, or a miss that
  fails loudly, stays local.
- When the step cannot be made automatic, make forgetting loud: one test that walks every rule
  and fails for the one that skipped it.

## Our own code, and other people's

- Code we write is under the MIT License; code we copy or port is under a permissive license. A
  tool we run unmodified, downloaded at run time or installed as an unmodified npm package, may be
  weak-copyleft (LGPL, EPL, MPL): SpotBugs, find-sec-bugs, Checkstyle, JaCoCo, the JUnit launcher,
  PMD's Saxon-HE and axe-core are. GPL, AGPL and source-available licenses
  (SSPL, SSALv1, BSL, Elastic) never are, so SonarJS and SonarJava, and OpenRewrite's Spring
  recipes, are not used, and their implementations are not read when we write similar rules. A test
  checks a license entry for every pinned Java tool and the declared license and LICENSE text of
  every locked npm package (see [CONTRIBUTING.md](../CONTRIBUTING.md#licenses)).
- Ideas from MIT-licensed projects (for example Taikai's ArchUnit rules) are welcome when they fit
  this mindset, with credit.
