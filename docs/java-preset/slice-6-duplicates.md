# Slice 6: duplicates

Part of the [Java preset guide](../java-preset.md).

- **Where it runs.** jscpd is a Node tool, so it is not in the Gradle init script (which this slice
  does not touch). After the Gradle task has written `manifest.json` in the report directory,
  `languages/java/adapters/metrics/java-duplicates.mts` runs the package's own pinned jscpd (`runJscpd` in
  `core/tooling/jscpd/run-jscpd.mts`, shared with Python and the one the TypeScript `duplicates`
  check uses; its version is appended to the analyzer version as `jscpd@x.y.z`) once per existing
  main source root with `--format java --mode mild` and a nitpicker-owned `--config` (a project's
  `.jscpd.json` is not read). It ignores the folders named `build`, `generated`, `target` and `out`
  at any depth; the config key `duplicates.skippedFolders` replaces this list (an empty list
  ignores nothing) and reaches the runner as `--duplicate-skipped-folders`. Clones made only of
  `package` and `import` lines (the clone may end on the line where the following declaration
  starts) are not reported (`core/tooling/jscpd/import-only/jvm-imports.mts`). The message names
  both files and tells to add either to `exclude`, and a glob that matches either file of the pair
  lifts the finding. It runs once for the whole build, over the source roots of every Gradle project.
  Reports go to `jscpd/<n>/` in the report directory and are merged into its `duplicates.json`.
  Clones across two source roots, and so across two Gradle projects, are not detected (running jscpd once over all roots would detect them, at the price of changing the identity of every existing Java clone finding). A jscpd
  failure is a tool error like a Gradle failure.
- **Findings.** The same normalizer as the TypeScript check (`normalizeDuplicates`), tool name
  `duplicates`: `duplicate-clone` (enforceable, one per clone) and `duplicate-clone-size`
  (descriptive metrics `lines` and `tokens`). There is no extra threshold:
  jscpd's defaults (5 lines, 50 tokens) apply, as for TypeScript.
- **Renamed copies.** A second jscpd run (100 tokens, 5 lines), on Gradle and Maven alike, goes over
  a normalized copy of the `.java` files of each source root, where names, strings, characters,
  numbers and comments are one token each, `package` and `import` lines, literal-only `List.of`,
  `Map.of` and `Arrays.asList` calls and array initializers are blanked and generated files are left
  out, so a copy with renamed locals and changed literals fails too, with `duplicate-clone` and an
  identity starting `renamed:`. It replaces a plain clone over the same two ranges, and drops clones
  made of declarations only (fields, constructors, getters and setters) and clones that only repeat
  one or two statements (DTO mappers, enum `switch` tables). The copy lives under the report
  directory while the run lasts. The message names the same route as for any clone: add either file
  of the pair to `exclude`.

| Tool                 | Report                      | Ingester                                              | Classification                                                    | Identity                                                                                                                                                              |
| -------------------- | --------------------------- | ----------------------------------------------------- | ----------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| jscpd (`duplicates`) | jscpd JSON, per source root | `normalizeDuplicates` (TypeScript `duplicates` check) | `duplicate-clone` enforceable; `duplicate-clone-size` descriptive | Sorted file pair, a hash of the cloned text, and the n-th occurrence of that text in the pair; the size metrics use pair, occurrence and metric name. No line number. |

Editing the cloned text changes its hash, so a clone that was changed (not only moved) counts as a
resolved plus a new finding, as in the TypeScript check.

## Known differences from jscpd and CPD

The maintainers decided in #3900 that a rule is hardened against false positives even where its result then
differs from the original tool's. jscpd and PMD CPD report a copied license header with the `package` and `import`
lines below it as a clone. nitpicker drops a Java or Kotlin clone made only of comments (including a comment the
clone starts or ends inside), `package` and `import` lines, and the CPD guard counts `package` and `import`
lines as boilerplate. A clone that reaches into a method body is still reported.

nitpicker also drops these clones of `.java` files, from jscpd and from CPD alike, where the original tool reports
them. Each needs both copies to have the shape:

- A clone that crosses a member boundary and has fewer than 5 code lines both in any one member and in the whole
  members it holds: the end of one method with the next Javadoc and header, Javadoc text, or annotations with a type
  header (#4144, #4156). Comments and annotations are not code lines. A clone inside one member is not affected.
- A clone of declaration rows only (fields, enum constants, `put`, `add` and `register` calls) that share fewer than 5
  rows once names and literals are compared, or all of them when there are fewer: two generated tables with different
  columns, or two parts of a long enum (#4148, #4152).
- A clone that touches only pure forwarding methods: `@Override` methods whose whole body calls the method of the same
  name on another object with the same arguments in the same order (#4169).
