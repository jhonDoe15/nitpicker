# Edited code

Part of the [TypeScript strict preset guide](../typescript-strict-preset.md).

A finding is new when its comparison key is missing from the base. The key
(`core/diff/comparison/fingerprint.mts`) holds no line number, so an old violation in an edited file
still matches the base. A strict rule therefore also fails on the lines the change touched
(`readChangedLines` in `core/diff/git/patches/changed-lines.mts`, applied by `compareFindings` in
`core/diff/comparison/compare.mts`):

- The changed line ranges of each file on the head side come from
  `git diff --unified=0 --find-renames <base>...HEAD`: the hunk header
  `@@ -a,b +c,d @@` gives the range `c..c+d-1`.
- A finding moves from `unchangedFindings` to `newFindings` when its rule is in the strict set
  (`core/diff/comparison/snapshots/strict-rules.mts`) and its head `location.line` falls inside a changed range of its file.
  Findings with no `location` (file- or graph-level findings) move only when the file is
  newly added, not merely edited, to avoid blocking on whole-file metrics.
- A pure rename or move without content changes has no hunks, so rename-stable fingerprints still
  baseline it. A line whose only change is formatting (a Prettier run: whitespace, line breaks,
  quotes, semicolons, trailing commas, arrow parentheses), or that git shows as deleted and
  re-added because code went in above it, is not a changed line (see "Changed lines" in
  `docs/internals/core.md`), so running the formatter over a legacy file does not promote its findings.
- Scope is rule-level, not tool-wide: only rules marked `strict` in the preset promote, so
  descriptive metrics (CRAP, duplication) keep their delta logic.

Edited legacy lines are judged "only if worse". A strict finding inside a named function carries a
count ratchet (how many times its rule and message fire in that function). When such a finding sits
on a line the change edited but did not add (the first lines of a hunk, up to the number of lines it
replaced), it is not promoted: it stays baselined while the function has no more of that violation
than on the base, and fails once the count rises. Lines the change added, and every line of a new
file, stay fully strict. Formatting is the exception: `prettier/prettier` is strict on every edited
line (`mustMeetOnEditedLines` in `languages/typescript/preset/strict-rules.mts`).
A finding that fails in a function whose base already had findings of the same rule and kind can carry
`ratchet.growthAdvice` and `ratchet.growthAllowedForm`, the part of the advice that names the allowed
form; the report puts the advice in the message before its exception sentence, with `{base}` replaced
by the base count, and adds `growthAllowedForm` to the finding's `allowedForm`.
`nitpicker/no-throw` uses it to say a new failure can go through an existing throw statement.

Prettier findings use the same promotion: the formatter reports one finding per differing region
(identity from the region's own text, `location.line` to `location.endLine` in the head file), and
`isStrictRule` includes `prettier/prettier`, so a legacy unformatted region stays baselined until an
edit overlaps it.
