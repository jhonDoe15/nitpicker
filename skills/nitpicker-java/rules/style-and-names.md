# Style, names and Javadoc

Part of the [nitpicker-java](../SKILL.md) skill. Write these forms from the start; the gate is a backstop.

- Style follows the formatter the project declares, pins in `java.formatter`, or that 75% of at
  least 10 measured files follow: google-java-format (100 columns, 2 spaces or 4 with `--aosp`),
  palantir-java-format (120 columns, 4 spaces) or Spring Java Format (120 columns, tabs, run by the
  build, not by nitpicker). Otherwise no formatter runs, `--fix` rewrites no Java file, and the line
  limit is the measured width or 120. Indent like the files around you; with a formatter a
  misformatted file is one finding, so let `npx nitpicker --fix` format it rather than fixing layout
  by hand. With no formatter, nitpicker still reports unused
  imports and bad indentation or whitespace; in a tab-indented project it checks neither tabs nor
  indentation.
- Names and declarations: abbreviations are words (`parseUrl`, `HttpClient`, `userId`, never
  `parseURL`). Declare a local next to its first use, one variable per declaration, and keep
  overloads next to each other. Mark overrides `@Override`. Never reassign a loop variable, and
  never call `System.exit`. A trailing array parameter is varargs (`String... names`).
- Name types and packages for what they do (`PriceRounder`, `order.pricing`), never `Utils`,
  `Helper`, `Manager`, `Common` or `Misc`; pure logic shared between features goes in the shared
  package under such a name (`pmd/GenericTypeName`, `pmd/GenericPackageName`). `CacheManager`-style
  framework roles are fine.
- Literals: compare against named constants (`quantity >= BULK_THRESHOLD`), not literals in an
  `if`; `-1`, `0`, `1` and `2` are fine.
- Parameters and loops: never reassign a parameter or a catch variable; copy to a local. Use
  for-each where the index is unused. Remove unused fields, locals, parameters, private methods,
  assignments; a parameter that a signature fixes, with no annotation or `@Override`, is named
  `unusedX` or `ignoredX`.
  Wait for a task that uses a resource inside its try block, after starting it and not under an `if` or loop
  (`get()`/`join()`, `awaitTermination`, `take()`, a latch `await()`, or declare the executor as a later
  resource); `pmd/TaskOutlivesTryResource` reports a task that can outlive the close.
- A local, parameter or field never takes the name of a field the class inherits from a project superclass
  and still uses (`pmd/HiddenInheritedField`): `int size = by * 2; return size + this.size;` makes one short
  name mean two things. Name the local after its own role (`doubled`, `processorName`); constructor and setter
  parameters assigned to the field keep the field's name.
- Boolean logic in its shortest exact form: `return a == b;`, not an `if` that returns `true` or
  `false`; `ready` and `!ready`, not `ready == true`; `c || x` and `c && x`, not a ternary with a
  `true` or `false` branch; `a != b`, not `!(a == b)`; one `if (a && b)`, not an `if` alone inside
  another; `x instanceof Foo` with no null check before it; `if (c) A else B`, not
  `if (!c) B else A` (and `c ? b : a`, not `!c ? a : b`); `!(a || b)`, not `!a && !b`. These stay:
  `if (a != b)` with an else, an else-if chain, and `!(a < b)` on a `float` or `double` (NaN).
- Utility classes: a `final` class of static methods with a `private` empty constructor.
- Remove a `@SuppressWarnings("PMD.SpringDataNativeQuery")` the method no longer
  needs (`pmd/UnnecessaryWarningSuppression`).
- Javadoc is optional; when you write it, the first sentence is a real summary (not `@return`),
  every `@param`/`@return` has a description, in that order, and paragraphs start with `<p>`.
  It says what the name cannot (a unit, a limit, an edge case or why), never only restates the
  name, and keeps the description to 5 lines, tags and `<pre>` blocks not counted
  (`doc-comment-content`).
- A `TODO` or `FIXME` names its issue (`TODO(#123): ...`), and commented-out code is deleted
  (`pmd/TodoWithoutIssue`, `pmd/CommentedOutCode`).
- Code that a comment calls a stand-in ("in a real application ...", "simulate the API call", "placeholder
  implementation") does the real work or throws `UnsupportedOperationException`: no fixed return value, bare
  `Thread.sleep`, unchanged copy or empty method under such a comment (`pmd/PlaceholderImplementation`).
- nitpicker runs its own PMD rules (errorprone, bestpractices, performance, multithreading,
  security, a broad-catch rule, the boolean simplification rules and its own guard rules),
  forbiddenapis, javac lint and Google checks. A project's `config/pmd/ruleset.xml` or
  `config/checkstyle/checkstyle.xml` counts only when `nitpicker.config.json` opts in under
  `tools`; then read it too.
