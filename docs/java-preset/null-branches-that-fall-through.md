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
carry is not reported. One module, `adapters/reporting/null-findings/ending-calls/ending-calls.mts`, decides it
for all of them, and it only counts calls whose target the source fixes by construction. A call statement ends
the path when one of these holds:

- **`java.neverReturns` lists it:** entries written as `"<binary class name>.<method name>"` (a nested class written
  with `$` or a dot), such as `"java": { "neverReturns": ["com.example.web.Responses.fail"] }`. A call counts
  unqualified from a class that is or extends that class, qualified by its name, or as `super.name()` from a
  subclass, as long as the call binds there: when a nearer class (a nested class around the call, or the calling
  class itself) declares its own method of that name or inherits one from an interface, when a library superclass
  or interface on the way may, and when the call sits in an anonymous class, enum or interface body, the entry
  does not apply. An entry wins over what the body of a project method shows. This is the answer for every call the code
  cannot prove, and it is required for a helper a subclass inherits, a helper a subclass may override (an
  instance method that is not `private` or `final`, in a class that is not `final`) and any `super.name()` call.
- **Play 1.x:** `render`, `renderJSON`, `renderText`, `renderHtml`, `renderXml`, `renderBinary`,
  `renderTemplate`, `notFound`, `forbidden`, `badRequest`, `unauthorized`, `ok`, `notModified`, `redirect`,
  `redirectToStatic`, `error` and `todo`, the `play.mvc.Controller` methods that end the request by throwing its
  result. They count only when called from a `static void` method (how Play 1 actions and helpers are written)
  of a class that extends `play.mvc.Controller` directly or through project superclasses, when no class on the
  way declares the same name, and when no source of the project uses Play 2's result type: none names
  `play.mvc.Result` or `play.mvc.Results`, or uses `Result` as a type under `import play.mvc.*`. In Play 2 the same
  names return a value.
- **A project method no other method can stand in for:** the call is unqualified (or through `this`), or
  qualified by a class name that resolves to exactly one class as javac does (enclosing classes, single-type
  imports, the package, then wildcard imports; a name two wildcard imports or two source files offer counts as
  unresolved). The call sits directly in the body of a named class, not inside an anonymous class, a local class,
  an enum or an interface. The method is declared in that innermost class (or the class the call names) and is
  `static`, `private` or `final` (its own modifiers; a `final` parameter does not count), or its class is `final`.
  That class declares exactly one method of that name, the call has as many arguments as it has parameters, and no
  project superclass or interface of these classes declares a method of that name. A superclass or interface
  outside the sources may declare an overload javac picks instead, so a helper whose lineage has one does not
  count, private ones included; the exception is Play 1's `play.mvc.Controller`, whose method names are known. A
  name `Object` declares never counts. Its body has no `return`, and its last statement is a `throw` or another
  call that ends the path by these same rules.
- **A lambda in a local variable:** `Consumer<String> fail = m -> { ... };` declared with its initializer in the
  method's outermost block before the call, assigned only there, with no other variable, parameter or lambda
  parameter of that name anywhere in the method, and a block body with no `return` that ends in a `throw` or
  another such call. The call must be the single abstract method of a JDK functional interface the declared type
  resolves to (`Runnable.run`, `Callable.call`, and `accept`, `apply`, `get`, `test` and their primitive forms in
  `java.util.function`); a default method, an `Object` method or a project interface's method does not run it.

A helper a subclass inherits, such as `static void finish(String page) { renderText(page); }` declared in a
base class `web.Pages`, is still reported until you list it: `"java": { "neverReturns": ["web.Pages.finish"] }`.

For the SpotBugs findings, the null check must also run on every path to the dereference: a plain `if`
statement of a block that encloses the dereference, not an `else if`, a branch of an earlier `case` of a
`switch`, or the body of another `if` or loop; and `x == null` must be a term of the condition's outermost `||`,
not part of an `&&`.

When two `if` statements share a line, a NullBranchFallThrough finding is checked against the one that tests its
value against `null`; when that cannot be told, the finding is kept. Not covered: a call on a value
(`responses.fail()`), since its type is not known here; a branch that throws only on some paths
(`if (strict) { renderJSON(...); }`); and a method with any `return`.
