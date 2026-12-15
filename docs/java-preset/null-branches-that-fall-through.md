# Null branches that fall through

An `if (x == null)` branch that handles the null case, does not leave, and is followed by a use of the same
value is an enforceable `pmd/NullBranchFallThrough` finding
(`languages/java/adapters/review-rules/null-fall-through/`), in the Java and Kotlin presets alike. On the null
path the later use throws a `NullPointerException`, or the value is handled twice: the Defects4J
jackson-databind `BeanPropertyWriter.serializeAsColumn` bug writes `null` and goes on to serialize the value
again, and the fix adds the missing `return`. The rule is read from the main sources of every module and
printed as a PMD rule, so it runs the same on Gradle and Maven builds. The finding is on the `if` line.

- **The branch:** `if (x == null)` (also `null == x`, `this.x == null`; Kotlin `x == null`) with no `else`,
  where `x` is a local, a parameter or a field, and the condition is only that comparison. The branch does
  something with the null case (a call, an append, a log, an assignment to another variable) and does not leave:
  no `return`, `throw`, `break`, `continue`, `System.exit`, Kotlin `exitProcess`, `error(...)` or `TODO(...)`, no
  Java call that never returns (see [Never-returning calls](#never-returning-calls)), and no assignment to `x`.
- **The use:** the first of these in the same block after the `if`: a member access `x.m()` or `x.f` (in Kotlin
  `x!!`, or `x.m()` for a platform type), an array access `x[i]`, unboxing (`x + 1`, `x < limit`, `x++`),
  iteration (`for (T e : x)`), `Objects.requireNonNull(x)`, or `x` passed to a call with the same name as a call
  of the branch (`out.append("null")` then `out.append(x)`).
- **Allowed forms, not reported:** `return` or `throw` in the branch, an `else`, assigning `x` in the branch,
  a `x != null` guard or any other comparison of `x` before the use, null-safe uses (`String.valueOf(x)`,
  `Objects.toString(x)`, `"" + x`, `x == other`, Kotlin `x?.m()`, `x ?: other`, `x.orEmpty()`), a branch that
  only does nothing, a later assignment to `x` before the use, and a field (`this.x` or a name that is not a
  parameter or local) whose branch calls a method other than a logger or writer (`connect()`), since that call
  may set it.
- **Not covered:** test sources and files under `exclude`; a null check that is part of a larger condition
  (`x == null && flag`); a use in a later block, in a lambda, or behind a call that dereferences `x` for the
  caller. A branch that only logs and then continues on purpose is still reported, because the use after it
  fails on the same path.

The message names the value, the first later use (shortened to 40 characters) and the allowed forms, and ends with the exception sentence for
`{ "rule": "pmd/NullBranchFallThrough", "paths": ["<file>"], "reason": "..." }`. Tests:
`adapters/review-rules/null-fall-through/null-fall-through.test.mts`. The Go counterpart is
`go-rules/nil-branch-fall-through`; the TypeScript, JavaScript and Python counterparts are listed in their
presets.

## Never-returning calls

Some calls are declared `void` and still never return: they always throw. A Java branch that has such a call as one
of its statements ends there, for this rule and for the SpotBugs null findings `NP_NULL_ON_SOME_PATH`,
`NP_NULL_ON_SOME_PATH_EXCEPTION` and the `NP_NULL_PARAM_DEREF` family: a null value that only such a branch could
carry is not reported. One module, `adapters/reporting/null-findings/ending-calls.mts`, decides it for all of them:

- **Project methods:** a method of the main sources with no `return` whose last statement is a `throw` or another
  never-returning call, followed through any number of helpers. An unqualified call resolves in its class, the
  project superclasses of that class and the enclosing classes; `super.name()` starts at the superclass; a call
  qualified by a class name (`Checks.reject(...)`, `Outer.Checks.reject(...)`) uses that class. Class names resolve
  as javac does: enclosing classes, single-type imports, the package, then wildcard imports. A name that two
  wildcard imports or two source files offer stays unresolved, and the finding is kept. Every overload of the name
  in the class that declares it must never return, and when the method can be overridden (not `static`,
  `private` or `final`, in a class that is not `final`) every override in a project subclass must never return
  either. A local variable that holds a lambda (`Consumer<String> fail = m -> ...;` then `fail.accept("...")`)
  counts when it is assigned once and the lambda's body has no `return` and ends that way.
- **Play 1.x:** `render`, `renderJSON`, `renderText`, `renderBinary`, `renderTemplate`, `notFound`, `forbidden`,
  `badRequest`, `unauthorized`, `ok`, `redirect`, `error`, `todo` and other `play.mvc.Controller` methods that end
  the request by throwing its result, called from a `static void` method (how Play 1 actions and helpers are
  written) of a class that extends `play.mvc.Controller` directly or through project superclasses. They do not
  count when one of those classes uses Play 2's `play.mvc.Result` or `Results`, or `Result` as a return type
  (also inside `CompletionStage<Result>`), where the same names return a value.
- **`java.neverReturns`:** your own entries, as `"<binary class name>.<method name>"` (a nested class written with
  `$` or a dot), such as a framework's: `"java": { "neverReturns": ["com.example.web.Responses.fail"] }`. A call
  counts unqualified from a class that extends that class or qualified by its name. An entry wins over what the body
  of a project method shows. The entries add to the Play list.

Not covered: a call on a value (`responses.fail()`), since its type is not known here; a branch that throws only on
some paths (`if (strict) { renderJSON(...); }`); and a method with any `return`.
