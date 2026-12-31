# Reuse rules

Part of the [Java preset guide](../java-preset.md).

`duplicate-definition`, `sibling-copy-edit`, `exported-name-collision`, `near-duplicate`,
`decided-condition` and `duplicate-branch` are the shared rules of the TypeScript preset (see `typescript-strict-preset.md`), written once over neutral facts
(`shared/rules/facts/`). The Java and Kotlin presets produce those facts from source, on Gradle and
Maven alike, in the project-wide step (`builds/project-wide.mts`), so they need no build output.
The findings have tool `structure` and are lifted with the top-level `exceptions`.

- **Producer.** `adapters/reuse/jvm-reuse-facts.mts` reads every `.java` file (and `.kt` file with
  `preset: "kotlin"`) under the main source roots the build reports for each module, leaving out
  roots under `build/` and files matched by `exclude`. One tokenizer
  (`adapters/reuse/source/tokens/jvm-tokens.mts`) serves both languages: each string, text block, raw string
  or character literal is one token, comments are dropped, Kotlin block comments nest and Kotlin
  string templates are read for the names they use. The engine's `java-reuse` command reads the
  definitions and imports of `.java` files from a port of the same tokenizer and definition reader
  (`engine/src/java/reuse/definitions/`), in the same run that gives their near-duplicate units;
  Kotlin files, `.java` files the engine hands back, base-snapshot text and every file when the
  engine is off or fails go through the TypeScript scanner. A source file is a module and a Gradle or Maven
  module is a package, so copies are compared within one build module.
- **Definitions.** Top-level types (Java `class` and `record` as `class`, `interface`, `enum`,
  `@interface` as `type`; Kotlin classes and `object`s as `class`, `interface`, `enum class`,
  `annotation class` and `typealias` as `type`), and the members that need no instance: Java
  `static` methods and `static final` fields (every interface field), Kotlin top-level `fun`, `val`
  and `const val`, and the functions and `val`s of a top-level `object` or of a class's `companion
object`. Instance methods are left to the duplicates check, as class methods are in the
  TypeScript preset. A member is named `Owner.name` (`Money.of`), with its parameter types when it
  is overloaded (`Money.of(long)`), so two classes' copies of a helper stay apart in findings;
  copies are grouped by the plain name. Everything but `private` counts as exported, since
  package-private Java code is usable from the package. A package-private `static` number or a Kotlin
  `internal const val` of at most 10,000 (either sign) is a tuning value of its own class and is not compared by `duplicate-definition`. A `main` function, a type that holds
  one, and a type that a framework finds by annotation (`@Extension`, `@Mojo`, `@Plugin`,
  `@AutoService`, on the type or on a member or nested type in it) is an entry, which
  `sibling-copy-edit` skips and `test-only-export` counts as used in production.
- **Uses.** A name in a file resolves the way javac and kotlinc resolve it: an explicit import
  first, then a type (or Kotlin top-level declaration) of the same package, then a star import; a
  fully qualified name (`shop.billing.Money`) resolves directly. `Type.member` and `Type::member`
  uses a static member, a Kotlin extension call (`order.toDto()`) uses the imported or same-package
  function, and a static or `object` import (`import static shop.util.Strings.trim;`) uses that
  member. These uses decide whether a definition is used (an unused one is the dead-code checks'
  business), and the free names of each definition, resolved this way, are part of its identity,
  so two copies that use different library types (`java.util.Date` and `java.sql.Date`) are not
  duplicates. A name of the copy's own file other than a literal constant (a helper, a mutable
  field, a nested type) is its own, so two `capped()` copies that call their class's `limit()`
  are not duplicates either; the helper is reported, if it is a copy. A static member that reads an
  upper-case name the file does not declare (an inherited constant) also takes its class's
  supertypes into its identity. Kotlin `expect` and `actual` declarations and `override` members
  are left out.
- **`exported-name-collision`.** In Java a file cannot import two classes of one simple name, so the
  collision is a class imported (or of the same package) while another class of that name is
  written fully qualified; in Kotlin it is that too, or an `import ... as` alias, as in TypeScript. The Java
  message tells to rename one or to use both by their fully qualified names. Functions are left out
  in both languages: two same-named functions imported into one file are overloads, and extension
  functions of one name on different receivers are idiomatic Kotlin.
- **`near-duplicate` on `Object` methods.** Two `equals`, `hashCode` or `toString` methods of different classes that
  differ only in their class names, their own fields and those names inside string literals are not reported: a shared
  function could not express them. The same fields read through the cast argument (`that.id` next to `id`), the name
  of that local and a library type written with or without its package (`Objects`, `java.util.Objects`) are no
  difference either. Some equal lines inside `equals` or `hashCode` of two classes are not reported,
  unless a loop holds them or they hold one: that is logic to share. Equal lines in `toString` are reported, since
  they only match when their labels do. An `equals` that compares a field with another field of the argument is
  reported too. The form of a comparison is no difference (`contracts/plain-contract.mts`): `Objects.equals(a, that.a)`,
  `a.equals(that.a)`, `a == that.a`, `Arrays.equals`, `Double.compare(...) == 0` and a getter all compare one field, and
  a `hashCode` may start from another number. A tolerance, a loop, a lookup or a helper of the project is logic, so
  such methods are reported, and so are the methods of two classes with one name, where the class is the copy.
- **`sibling-copy-edit`.** On the head run of a change the runner reads each changed file of the
  base checkout (`--baseline-root`) again, following renames from `--baseline-moves-file`, and
  compares the edited definition with its base copy and its same-named siblings in the module.
- **`result-slip`.** The same trees feed the engine's `condition-rules` command: an `indexOf` or `lastIndexOf` on a
  list or set whose declared type is known, tested with `> 0` (or `>= 1`, `<= 0`, `< 1`), misses a
  match at position 0. Use `>= 0`, `!= -1` or `contains`. SpotBugs `RV_CHECK_FOR_POSITIVE_INDEXOF`
  keeps the `String` case and Error Prone `CompareToZero` keeps `compareTo`/`compare` results
  compared with a value other than 0, so the two do not overlap.
- **`integer-slip`.** The same trees and the same solver with fixed-width integers: a difference
  compared with 0 (`a - b > 0`) or returned from `compareTo`/`compare` overflows for some inputs, and
  `Math.abs(x)` of an `int` or `long` used as an index or `% n` bucket stays negative for the
  smallest value; the message names the inputs, for example `a = 2147483647, b = -1`. Guards before
  it (and sizes, which are bounded) rule a case out. Use `Integer.compare`, `Math.floorMod`, or mask
  with `& Integer.MAX_VALUE`. The remainder slip `x % 2 == 1` is left to SpotBugs
  `IM_BAD_CHECK_FOR_ODD` on Java.
- **`decided-condition`.** The same trees feed the engine's `condition-rules` command, which walks each method body
  with what the guards before a condition tell (enclosing `if`s and their `else`, guard clauses that
  return, throw, break or continue, earlier `when` arms, the arms of a `switch` or `when (subject)` (the label in its arm, the earlier
  labels excluded in `default`, nothing for fall-through or pattern arms) and a `case` label the
  facts before the switch rule out, precondition calls matched by their import (`Objects.requireNonNull`, Guava `Preconditions`,
  Spring `Assert`, commons-lang `Validate`, Kotlin `require`, `check` and `requireNotNull`) and
  `assert` (which only removes a redundant check, since assertions can be off), the left side of
  `&&` and `||`, the test of
  a counted `for` loop or Kotlin `until`, `..` and `downTo` range, the branches of a ternary, and
  facts about names a lambda captures when they cannot change; `equals` and `Objects.equals` on a
  string, a boolean or an enum constant, and on an `Integer`, `Long` or `Character` given a literal
  of its own type, count as `==`, and a local declared or assigned a literal
  equals it until the next write) and asks
  the solver whether the condition can still be both true and false. Only a proof reports: always
  false is dead code, always true a redundant check, and the message names the guard that decides
  it. It also reports `Boolean.TRUE.equals(x)` under a test that holds `x` present and true
  (`if (x != null && x)`), which is always `true` there. A write to a name, or a call that is not pure on a field or a name a lambda captures, forgets
  what was known; `int` and `long` locals and parameters are integers, and arithmetic is an
  exact to the solver, which follows the 32-bit and 64-bit wrap-around of `int` and `long` (typed
  from declarations, literals, casts and the sizes of collections), so `n + 1 > 0` is decided only
  where `n` cannot reach the maximum. Value models add what every caller knows about a
  call on a name whose declared type is a known `String`, collection, `Optional`, array or
  floating-point type: sizes and lengths are whole numbers that are never negative, `isEmpty()`
  means a size of 0, `indexOf` returns at least -1, `Math.abs` of a `double` is not negative,
  `Math.random()` is in `[0, 1)`, and a known pure method or a same-file getter that only returns a
  field gives the same value until a write or a call may change it. A project method named `size()`
  on another type gets no fact. A call of a same-file method that cannot be overridden (`private`,
  `static` or `final`) and only returns a side-effect-free condition is read as that condition with
  the arguments bound, through at most 2 levels and never through recursion; the message names the
  helper ("and `valid` tests `n > 0`"). SpotBugs `UC_USELESS_CONDITION` reports a few of
  these in bytecode only at low confidence, which the preset leaves out, so the two do not overlap.
- **`shorter-condition`.** The same trees again, over each maximal `&&`/`||`/`!` condition whose
  operands have no effect, cannot fail and number at most 6 distinct atoms. It drops one operand or
  merges two operands of one chain, and reports the shorter condition when a truth table or the
  solver proves it equivalent: `n > 3 && n > 5` is `n > 5`, `(a && b) || (a && !b)` is `a`,
  `(x >= 0 && x < 10) || (x >= 10 && x < 20)` is `x >= 0 && x < 20`. The form is printed from the
  original operands in their order. An operand that guards a later one (a null check before a member
  read, bounds before an index) stays, a float comparison is never negated into another, and an
  operand that the operands before it decide is left to `decided-condition`. PMD
  `SimplifyBooleanExpressions` only sees boolean literals, so the two do not overlap.
- **`duplicate-branch`.** The same trees again: two arms of an `else if` chain, two `switch`
  cases (not one that falls through or that a case falls into; arrow cases never do) or two `when`
  arms whose bodies have the same canonical tree, with the locals declared in the arm renamed,
  fail. When a Java or Kotlin case matches `default`, `else` or `case null`, the finding asks whether the cases should differ.
  Only ordinary case labels get merge advice. A matching arm can guard the conditions
  that follow it. The rule compares across an intervening condition only when that condition and
  the matching tests read independent inputs and have no apparent side effects, or when they compare one value with different literals. The finding
  then suggests sharing the code while keeping the conditions in order.
  Arms picked by a type test (`instanceof`, `is`, a type pattern) are not compared because the
  same call can pick a different overload for each type. Error Prone
  `DuplicateBranches` keeps the two-arm `if`/`else` and the ternary. Report-only: the statements
  every arm of a complete `if` chain or `when` starts or ends with, when moving them before or after
  it keeps behaviour (pure conditions over locals that the moved statements do not write; a tail
  that reads no local declared earlier in the arm).
- **`near-duplicate`.** The engine's `java-reuse` command reads the `.java` files with
  tree-sitter-java into one tree per method, constructor, accessor and field lambda;
  `adapters/near-duplicates/jvm-trees.mts` does the same for `.kt` files, for `.java` files the
  engine hands back, and for every file when the engine is off or fails, with tree-sitter
  (`web-tree-sitter` and the vendored `tree-sitter-java` and `tree-sitter-kotlin` grammars in
  `core/tooling/tree-sitter/grammar/`, in a child process; the `--fix` modes always use it). The shared engine (`shared/near-duplicates/`)
  proves which pairs of those trees are copies,
  also when one copy is a loop and the other its stream call, one calls a `private`, `static` or
  `final` helper of the same file that the other spells out, or a solver proves their guards and
  locals equal (reordered guards; arithmetic is an opaque value, since `int` and `long` overflow). Functions that
  one function with at most 4 parameters can replace are reported once, at the copy whose
  `file#name` sorts last, with every other one named, and functions that share only a run of statements
  are reported once per run, with the lines of each. A group the base already had is never new, also when one of its copies goes away. A type-specialized family is left out: copies that
  differ only in primitive, boxed or generic types (`int[]`/`long[]`, `Integer`, `Object`, `T`),
  in the own helpers or classes named after those types (`Ints.reverse`/`Longs.reverse`) and in
  number literals next to them, in one file or in sibling files whose names carry the types
  (`Ints.java`, `Longs.java`), and a run shared by two members whose signatures differ only that
  way. Java cannot merge them into one method without boxing (`type-families.mjs`). The platform
  variants of one Kotlin Multiplatform declaration are left out too: two units in different
  `src/<platform>Main/` source sets with the same name or the same path below the source set
  (`jvmMain` and `nativeMain` copies of `FileSink.write`), which the platform APIs keep apart
  (`platform-variants.mts`). Two files with the same path apart from the version of a folder
  (`spark/v3.5` and `spark/v4.1`, `http-ee9` and `http-ee10`) belong to a module kept once per supported version.
  Their copies give one finding for all versions of the module (`versions/version-modules.mts`), which names the
  modules and how many functions they share. Copies inside such a module are left out when a newer version
  repeats them with the same code, so each is reported once, in the newest version that has it
  (`versions/version-twins.mts`). A number counts as a version after a `v`, with a dot or underscore in it, or
  at the end of the name of a folder that holds a `src/` folder.
  Two example programs are not compared with each other (`example-programs.mts`): a folder such as
  `demo` or `shop-quickstart` is one program, each folder or file in a folder such as `examples` or
  `samples` is one, and so is each file below a `benchmarks` folder. Below `src/main/java` only the
  packages `examples` and `samples` count, so an app in the package `com.example.demo` is still
  compared. Copies inside one program are reported, and so is a copy of library code. Translations are left out (`translations.mts`): functions that differ only in string literals, in
  two files below a `locales`, `i18n`, `lang` or `translations` folder whose paths differ only in the
  language (`en.ts` and `pt-BR.ts`).
  Two functions whose body is one plain call are left out (`bodies/plain-calls.mts`): the arguments are
  parameters, constants, fields, casts and further plain calls, so a shared function would be one more
  call of the same size. A `try` around the call is plain when each `catch` only throws, returns or logs
  such values. An operator, a condition, a lambda or a `finally` is logic. A long chain is worth
  sharing too: two functions with at least 6 calls each are reported, and so are two equal functions with
  at least 3 calls. Functions count as equal when only the name of their own class differs (`Orders.fetch`
  and `Returns.fetch`). Rust has its own form of this (`rust/plain-bodies.mts`).
  Constructors of two classes are left out when the lines they share only fill fields with a value or
  one plain call (`this.shop = requireNonNull(shop)`), or pass values on to `super` or `this`
  (`bodies/field-stores.mts`): final fields can only be set there. Two constructors of one class are
  reported, since one can call the other.
  Two overloads of one method are left out when each parameter whose type differs is only an argument of
  other calls (`bodies/overloads.mts`), as in `write(char[])` and `write(String)`: every call picks another
  overload, so one body cannot serve both. They are reported when the method reads or compares that
  parameter, when it has two or more branches or loops, when a value differs too, when one type is the box
  of the other or takes any object, and when they are constructors.
  Two files with tests or benchmarks that sit among the main sources are not compared with each other
  (`languages/java/adapters/reuse/units/test-code.mts`): a file counts as one when it imports JMH, or when it
  imports a test library (JUnit, TestNG, Hamcrest, AssertJ, Mockito, Kotest) in a module named for tests or
  benchmarks, such as `testsuite` or `shop-test-support`. A helper there that uses no test library is still
  compared.
- **`shared-used-by-one-feature`.** The same facts feed the feature rule: a source file under a
  folder that `layout.sharedRoots` matches (default `**/shared`, such as
  `src/main/java/com/acme/shared`) that only the files of one feature use, directly or through
  other shared files, is reported with tool `coupling`. Each folder directly under a
  `layout.featureRoots` folder (default `**/features`) is one feature, and a use from any other
  file keeps the shared file where it is. Uses are the ones above, so a class of the same package,
  a fully qualified name and a static import count; only the main sources are read, so tests never
  count. Without a feature folder the rule finds nothing; `"featureRoots": []` turns it off.
