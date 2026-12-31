# Engine, Java

## Repeated conditions and conversions (`engine/src/java/repeats/`)

`nitpicker-engine java-repeats --out <file> --project <folder> --files <list>` (with the Java settings flags of
`call-sites`) reads the Java files of `--files`, resolves types as `call-sites` does and writes `repeated-condition`
and `repeated-conversion` findings from one parse of the project (`repeated-condition` is enforceable, `repeated-conversion`
report-only). For a condition, `data.subject` is the simple name of the type and what is decided, `Loan
isClosed()|!getStatus()=Status.HELD`: the operands in a fixed order as an `||` chain, without the receiver, layout and
packages, so a rewritten condition or a moved type keeps its identity. Its anchor keys leave out the type or one operand's
names, which covers a renamed type or member; two names of one condition renamed at once make it new. A condition is an `&&` or `||` chain (a
parenthesised group under the other operator is read on its own) whose operands all ask one receiver expression: a
boolean method without arguments, or a field or no-argument method compared with a constant of an enum in the listed
sources. A receiver is a name, a field or a chain of `get…()` calls. Its static type is declared once in the listed
sources. A `&&` chain is compared as the `||` chain of its negations, so both forms meet. Two files are needed. A
method of the type whose only statement returns that condition or its negation is not reported; the others are told
to call it (with `!` when it answers the opposite), or to make it reachable when they cannot call it. Generated files
and types, types declared twice and tests are not reported. The run passes `--lombok`, so accessors that Lombok
annotations in the sources add resolve.

Rust has `repeated-condition` too: `rust --depth` writes the findings as `repeats` (`engine/src/rust/repeats/`), with
the grouping, the messages and the homes of the Java rule (`engine/src/repeated/`). The differences:

- An operand is a path of fields and calls without arguments that starts at a variable or `self`, or such a path
  compared (`==`, `!=`) with a literal or with a constant or variant the crate model resolves. Every operand of `&&` is
  a `bool` in Rust, so its type is not asked for.
- The type asked about is the last part of the path that all operands share and whose type is a struct or enum
  declared once in the listed sources. `engine/src/rust/typed/` reads types without a build: from parameters, fields,
  `let` with a type or a value it can follow, `Some(..)` and `Ok(..)` patterns, struct literals and the return types of
  functions and methods, through `&`, `Box`, `Arc` and `Rc`, and through `Option` and `Result` where the code opens
  them. A closure or `for` variable without a type is unknown, and a condition on it is left alone.
- A name declared inside a function (an item of a block, a type or `const` parameter) is unknown, and so are a constant
  with two declarations and a value read with `*` through a type that implements `Deref`.
- A condition is left alone when an operand calls a method that takes `&mut self` or consumes its value, one a trait of
  the sources declares with `&mut self` when the type has none of that name, one the type declares twice (`impl W<u8>`
  beside `impl W<u16>`), or, on a type outside the sources, an advancing one such as `next()` or `pop()`; when it stands
  beside a `let` in an `if let` chain; and in `examples` folders. Conditions inside macro calls are not read.
- A method of the type is offered for a call when it takes `&self`, or `self` on a `Copy` type, has no type parameters,
  is not `async` or `unsafe`, stands behind no `cfg` and not in an `impl` for one type argument, and its visibility
  reaches the caller: `pub`, `pub(crate)`, `pub(super)`, or private in the same module and the modules inside it. For a
  method of a trait impl the visibility of the trait counts. Any other one is named as not callable from there.

A converter is a method with one parameter of a listed, non-generic type whose body only returns another one, which
is also its declared return type: a constructor, a builder chain from the type's own `builder()` or `newBuilder()`
without arguments to `build()`, or `new` without arguments followed by `set…` calls on it. Every value it writes is a
literal, an enum constant, or a chain of fields and `get…`/`is…` calls on the parameter, at least three of them from
the parameter, and no name is written twice. Generic methods, methods with annotations other than nullness, `@Override`
and `@SuppressWarnings`, and methods of anonymous or local classes are not converters. A construction of the same type
and shape, not an anonymous class, is reported when it writes exactly those values the same way from one variable of
the source type. The converter is in the same module and source set (the path up to the folder after `src/`) or is a
public method of the source or target type. The message says to call it only when it is static and visible from the
site; two converters are told to keep one, unless either overrides a method. Its `data.subject` is the source and
target type.

## Collection sizes (`engine/src/java/effects/size/`)

The effects analysis can answer, for a collection at a point in a compiled method, whether its size comes from data: `data` (with the call it came from, and whether that query had a filter), `fixed` or `unknown`. A rule asks through `Sizes::of` and treats `unknown` as `fixed`. The answer is `data` only when every value that can reach the point is data, and only what is proven is answered.

- `data`: a repository query with no `Pageable`, `Limit`, `Top<n>` or `First<n>` right after the query verb (or `Distinct`), collection parameter, `Distinct`, or narrowing `@Query` text (`limit`, `top`, `rownum`, `fetch first` or `next`, `distinct`, `group by`, an aggregate); a JPA `createQuery` or `createNativeQuery` with constant, not narrowing text and no `setMaxResults`; a JDBC list query with such SQL; a `@RequestBody` collection, or a plain getter of a `@RequestBody` object; `Files` and `BufferedReader` line reads and directory listings; `RestOperations.getForObject` of an array; `findAllById` or `saveAll` of data; a list filled from one of these.
- `fixed`: collection factories with listed elements, enum `values()`, a new array of constant length, a constant `static final` list, a constant `limit`, `subList`, `Arrays.stream` range or a `setMaxResults` that always runs, a `Top<n>` or `First<n>` query.
- `unknown`: everything else, including a page, a named or criteria query, an entity's relation, `Set.copyOf`, a method of a repository fragment the project implements, a collection the method removes from or hands to a method that may change it, a set or grouped map, and a call with more than one implementation (lambdas count).

A MyBatis mapper method (an interface method with no body) is `data` only when all of this holds:

- It returns an array, `List` or `Set`, and takes no collection, `RowBounds` or `Page`.
- Every `<select>` with its namespace and id, in the XML files under the module's class and resource folders and its same-build dependencies (third-party jars are not read), or in `@Select`, is known. `@SelectProvider` is `unknown`.
- With `<include>`s expanded (same namespace only; an unresolved one is `unknown`), the text has no narrowing words, window ranking functions, `id = #{...}` or `<foreach>` over a request's own list, and no `${...}` other than the `${criterion.condition}` and `${orderByClause}` of generated example queries. An `id` or list filter inside `<if>` is accepted when the call passes `null` for every argument.
- The querying method calls no `andIdEqualTo`, `and...In` (`NotIn` is fine), `setDistinct` or narrowing or unknown `setOrderByClause`, and hands no criteria object to another method. For that reason the `<if test="distinct">` block of generated statements is skipped.
- A statement with `${criterion.condition}` also needs its example object to be built in the querying method and used only there.
- No paging applies. When PageHelper is on the class path, `startPage` and `offsetPage` page everything their method and its callers reach. A query is open only when every call chain to it starts at a request mapping, a scheduled or message listener method or `main`. When a chain that sets up paging starts anywhere else (a filter, interceptor, aspect or other framework hook), every query is paged.

Paging set up in a module or library that is not analyzed, PageHelper's `supportMethodsArguments` and MyBatis-Plus are not read.

A new `ArrayList` or `LinkedList` is followed only when every use of it is known to leave it alone: reads, `add` and `addAll`, a return, a repository or `java.util` call that copies it, and a project method that only reads it. It is `data` when an add that grows with data runs without a condition, in loops that have no `break`, no `return` and no other exit than the bound of their collection, and before the list is returned or handed on. A removal, a `subList`, a store in a field or a guarded add makes it `unknown`.

A helper is followed with the arguments of the call that reached it, so the same helper answers differently for two callers. A parameter asked about on its own is followed to its call sites only when the method is private or the parameter is a `@RequestBody`.

A private instance field is followed to everything written to it, and is only ever `data` or `unknown`. Its class and the field have no runtime-visible annotation, and the class has no subclass. The answer is `data` only when every write is data. A write of `null` or of an empty collection that nothing fills on the way is left out, as is a write by a method nothing calls in a class with no no-argument constructor. Parameters on the way to a write are followed to every analyzed call site, also for public constructors, static methods and methods of a class that extends and implements nothing; a public method with a runtime-visible annotation is not followed. Every read of the field, and every parameter and field it is handed on to, must only read it or add to it. A getter that returns it must be private, static or in a class that extends and implements nothing, and is never used as a method reference. Writes are merged over all objects of the class, so an object that was never written still holds its empty default although the answer is `data`. Code that is not analyzed, such as a caller in a dependent module or reflection, is not seen.

`--debug effects-sizes` writes `<output>.sizes.tsv`, one line per looped, streamed, saved or returned collection (class, method, line, site, answer, source, `whole` or `filtered`), and adds a `DataSizedCollection` row to the report for each `data` answer. A `loop` line answers for the collection the loop iterates, not for how many rounds it runs. It is there to check the answers and is not a rule of any preset. `engine/tests/effects_sizes.rs` runs each case of `engine/tests/fixtures/sizes/` with little and with much data and fails when a returned `data` collection does not grow or a `fixed` one does.

## Lost updates (`engine/src/java/effects/lost_update/`)

`effects/LostUpdate` walks each request of a module once, forwards, from its root methods, and asks at every store whether the stored number was computed from an unprotected read of the same row.

- **Roots** (`roots/`): methods no project code calls, and methods a framework calls. Start-up code is skipped. The changes of a root that runs alone (a scheduled job or a listener) count only when another root writes the same column (`kinds.rs`; annotations are followed to the annotations on them, `annotated.rs`). A plain `@EventListener` runs in the transaction and under the locks of its publisher, so nothing is reported in one whose event the project makes itself, but its writes count for other roots. Two kinds are taken for one of these too often: `@TransactionalEventListener` carries `@EventListener`, although one that opens its own transaction after the commit has left the publisher's locks, and a Redis `MessageListener` counts as running alone, although its container starts a task per message by default. `reach.rs` spreads two facts over the call graph, whether any path adds to a number and whether any path calls a data library. A root without data is never walked, and one without a sum only when a root that runs alone has a finding, for the columns it writes. The same holds for a root whose walk stopped at a lock: it is walked again, to its end, only while such a finding still has no other writer. `world()` reads the entities, the settings and whether code sets an isolation level or builds a pool.
- **Walk** (`walk/`): project calls are followed into their body, with the callee's parameters bound to the caller's values, and both sides of a branch are kept as alternatives. The context holds the open transaction (`scopes/`, with propagation, calls on `this` that skip the proxy, and `TransactionTemplate`), and whether a lock is held. `owners.rs` remembers per class what its calls are: a repository, a mapper, a lock, a transaction template. A call or annotation that could lock or wrap and is not known makes the rest of the walk silent. A lock outside a `synchronized` method does so too, so the walk stops there when it has found nothing yet: nothing after it can be reported (`has_nothing_to_find`). A walk also stops after 60,000 instructions, and then reports nothing. `scopes/aspects.rs` finds the annotations that an aspect of the project turns into a lock: those its pointcuts name when its code takes one. A locking aspect without an annotation in its pointcut silences every method called through a proxy.
- **Values** (`values/`): a value is a row of a numbered read, a field of one, a number read by a query, a sum, or unknown. A value of more than 256 parts becomes unknown, because the time to hash it would double with every step that uses it twice. `changed` accepts only sums and differences with the stored number in them, so a replaced value, a maximum or a status is not a change. `names.rs` leaves out columns that are no counted amount, such as a version, a position or a retry count.
- **Data** (`data/`): what each library reads and stores: Spring Data repositories (derived names, `@Query`, `@Lock`), `EntityManager`, `JdbcTemplate`, MyBatis and MyBatis-Plus mappers, `MongoOperations`. `same_row` compares keys, so a read of another row is never the source. A row lock covers later reads by the same key, and reads whose key comes from an unknown call. A new object that is saved gets an id of its own, and a read by that id in the same transaction is a row no other request can see.
- **Judge** (`judge/`): a managed entity is judged at the commit, everything else at the store. `protection.rs` gives the reason a number is lost, or nothing. Without a transaction it is always lost. Inside one, `settings.rs` finds the databases from `spring.datasource.url`, else the driver, and the isolation level from the pool (also a pool in Spring XML, `settings/pools.rs`), its first statement or the URL, and `databases.rs` says which of them lose it: PostgreSQL up to read committed, MySQL up to repeatable read. Every database named has to lose it. A specific reason (a lock taken too late, a query that skips the version) goes before the level in the message.

A finding is placed on the line that changes the number, in the lowest method that has both the change and the store. `alsoReportedBy` names `CheckThenWriteWithoutLock` when that rule has a finding on the line of the store; the reader (`languages/java/adapters/effects/effects-findings.mts`) then drops the row. While the rule is report-only its findings are `descriptive`.

## Last days left out (`engine/src/java/effects/left_out_day/`)

`effects/LastDayLeftOut` starts at every pair of conditions that bounds one column from below and from above, and asks where the upper bound was made. It does nothing in a module that never converts a `LocalDate`.

- **Values** (`exprs/`, `eval/`): a value is a numbered, shared expression (`Midnight` of a day, a step on a day, a field, a parameter, one of several ways). `eval/` answers what a place in the code holds, once per place, and follows project calls into their body. A question deeper than 120 steps, an expression deeper than 40 or one with more than 8 ways is `Unknown`, which silences the rule, also when only the start of the range is unknown. A value whose name says that the end is left out (`eval/names.rs`: `toExclusive`, `nextDay`, `until`) is marked `LeftOut` and is never the start of a last day. A `Date` or `Timestamp` that is changed in place, also in a helper that gets it (`eval/times/changed.rs`), is unknown. `$deserializeLambda$`, which the compiler adds for a serializable lambda such as a Spring `Specification`, is no caller.
- **Conditions** (`queries/`): derived names, `@Query` text, SQL, `setParameter`, criteria, QueryDSL, MyBatis `@Select` and `@Delete` texts and wrappers, and comparisons in the code that drop a row. Two conditions make a range only when both must hold for the same row: `text/joined.rs` compares the alias and the brackets around them, and comparisons in the code have to read the same object. `apart/` does the same for conditions that are built in code: the same criteria root or wrapper, not on two sides of an `or` or `anyOf` (`held.rs` follows what a call gets through lists, arrays and builders), not under a `not`, also one that a caller adds (`turned.rs`), and no QueryDSL query that ran in between. A derived `Between` of MongoDB leaves both ends out, so it counts as `<`.
- **What a column holds** (`columns/`): a moment, only a day, or unknown. A moment needs evidence: a creation or change timestamp annotation, or a write from the clock. All writes are followed through their callers, and one write that stores the start of a day, a `date` column or `@Temporal(DATE)` makes it a day. A write whose value cannot be read is no evidence either way. A question deeper than 60 values or longer than 20,000 leaves the column unknown. Only a moment is reported.
- **Judge** (`judge/`): the pair of bounds is handed up to every caller, with the caller's arguments put in place of the parameters, at most 600 states for a range. The finding is placed where the day is converted: in the caller when a helper only converts its parameter. One caller that adds a day silences the place. So does a method that refuses a range of one day (`measured.rs` works out which way a test takes when both days are the same), a method that walks the days up to but without the last one or names the day before it (`walked.rs`), a start that is computed from the end, and a last day that is read by a range of its own. A range whose two ends are the same day is empty, or one moment, whatever that day is and however the end is compared, so it is reported (`SameDay`) before the questions about picked days, today and `<`.

A module that another module of the build uses may have callers that are not seen, so a day that comes from the parameter of one of its public methods is unclear there and the rule is silent.

## Reuse rules (`engine/src/java/reuse/whole/`)

`java-reuse-rules --in <file> --out <file>` reads the Java and Kotlin files of a project once for `duplicate-definition`, `exported-name-collision` and `sibling-copy-edit`, for the rules over functions (`near-duplicate`, `decided-condition`, `duplicate-branch`, `result-slip`, `integer-slip`, `shorter-condition`), and for the facts that rules in TypeScript still read. `languages/java/adapters/reuse/units/engine-reuse.mts` starts it.

- **Input:** the first line is `{"packages": [{"root"}], "exceptions": [...], "baseline": {"root", "moved"}}`: the folders of the build modules, the policy's exceptions and, in a run that compares with an earlier state, the folder of the earlier project with the path each moved file had there. Each other line is a file: `{"path", "display", "module", "functions"}`, `module` being the folder of its build module. `functions` stands only on a Kotlin file, which the engine has no parser for: its functions with their trees, as `languages/java/adapters/reuse/kotlin/kotlin-functions.mts` reads them (`name`, `start`, `end`, `tokens`, `final`, `tree`).
- **Output:** the header, then the findings about functions, one a line: `{"nearDuplicate": ...}` holds a line of `near-duplicate-report`, `{"condition": ...}` a line of `condition-rules`, and `{"function", "file", "name"}` names the function that condition lines point to by number. The last line holds the rest, so an answer without it is not whole: `findings` (rows as every runner writes them, without `tool`), `modules` and `imports` (what `shared-used-by-one-feature` and `public-alternative-bypass` read), `unread` (the files whose definitions a crash kept from being read), `unreadFunctions` (`{"file", "reason"}` of those whose functions could not be read, by a crash or because they nest too deep), `functions` (how many were read), and `nearDuplicateFailures` and `conditionFailures` (why those rules could not run). Each of these four becomes a notice that names only the rules it is about.
- **Functions** (`whole/functions.rs`): each function is turned into the tree of the near-duplicate search as soon as its file is parsed. That search runs first; then each tree is taken apart into the one of the condition rules (`conditions/node/neutral.rs`), so the two kinds are never both in memory for a whole project. The input line, the text and the source of a file are dropped before the rules start. A character from U+10F800 up stands for half a surrogate pair inside the engine, so such a character of the source is split into its halves first, once for each file. Near duplicates among files that hold benchmarks or helpers of tests, although they are listed as production code, are left out.
- **Definitions** (`definitions/`): one file read from its tokens; the command `java-reuse`, which nitpicker itself no longer starts, writes the same per file. **Links** (`links/`): what names stand for. An import wins over the file's package, the package over a wildcard import; of several types with one name the one in the same build module wins, else the first listed. A name a file declares itself never leads to another file.
- **Keys** (`links/keys.rs`): the digest of a definition covers its text and what each name in it stands for: a file and name in the project, the value of a literal constant, the path of an import that leads out of the project, or the wildcard imports a type may come from. A name written like a constant that nothing explains may be inherited, so the supertypes count too.
- **Kotlin:** the top-level functions of a file are also declared by the class Java sees (`TextKt`, or the name of `@file:JvmName`), and a `typealias` of a type in a folder below its own file is a re-export (`links/aliases.rs`).
- A file whose reading panics is left out and listed in `unread` or `unreadFunctions`. The run then has an engine notice that names it. When its definitions are missing, the rules that count who uses a file do not run, because the file would look like one that uses nothing.

## Source rules (`engine/src/java/review/`)

`java-review --in <file> [--out <file>]` finds what the review rules of Java and Kotlin sources look for that need no build. The TypeScript side (`languages/java/adapters/review-rules/engine-rows/`) lists the files, starts the command once for all rules and words the messages; `review-rules/<rule>/` holds the text and the test cases of each rule.

- **Input:** the first line is `{"checks": [<rule>, ...]}`, each other line a file for a part of the rules: `{"path", "display", "part"}`, with a `module` for `context-tests`. `CopyPastedTest` reads the part `test`, `CopiedConstantInTest` the parts `constants` (production files) and `constant-tests`, which leave out other folders than the rest, `SpringContextPerMockSet` the part `context-tests` (the Java tests, those of one module after the other, `module` being its place in the build), and every other rule the part `main`. `UntestedRoundTrip` reads `round-trip-tests` (the Java tests) besides `main`. A file listed for several parts is read once. A file whose path ends in `.kt` is Kotlin.
- **Output:** the header line of every command, then `{"rule", "file", "line", "data"}` per finding, those of one rule in the order the files are listed. `data` holds what the message names: `name` for all but `UntestedRoundTrip` and `CopiedConstantInTest`, which has the value as `text` or `number` and the constants that hold it as `copied`, a list of `{"name", "file"}`; `method` for the value checks; `count` for `CopyPastedTest`; `kind` (`int` or `long`) and `text` for `MaxValueOverflow`; `use` for `NullBranchFallThrough`; `timer` and `millis` for `UninjectableDelay`; `text` for `NegativeCountArgument`; `owner` and `rejects` for `IndexBoundOffByOne`; `other` and `mutual` for `SelfRecursion`; `kind` and `method` for `PatternTranslation`; `call` and `method` for `ExpandingReplacement`; `method` for `UnescapedHtmlValue`. `NullableReturnUse` has the method as `name`, the `variable` that holds its result, how that is used as `form` or `passedTo`, and as `origin` why the method can return `null` (`why`, `line`, `file`, `peers`) or how many callers check it (`checked`, `callers`). `UntestedRoundTrip` has no `name` but the `owner` type (empty for a function of a Kotlin file), the names of the `earlier` and `later` function, and the calls that the example shows as `inner` and `outer` (`{"name", "static"}`). `SpringContextPerMockSet` has `contexts`, `sharing`, `alike`, `example`, `mocks`, `module` and `applications`; `MutatingMethodInDomain` has `type`, `kind` and `method`; `DelegateSkipsDefaultMethod` has `contract`, `delegate` and the names `missing`; `HiddenInheritedField` has `kind`, `owner`, `type` and `scope`. The rules of `call_texts/` have a `key` that tells two findings of a file apart, and what else their messages name.
- **Tokens** (`engine/src/java/tokens/`): the rules read tokens, not a syntax tree, so unfinished and mixed sources are read too. What counts as white space, a letter or a line end is what `\s`, `\w` and `.` match in JavaScript, because the rules were written there first and keys of findings hold the texts of tokens. `source/` pairs the brackets and finds the methods (`frames.rs`); Java and Kotlin methods without a body are left out.
- **Maximum values** (`max_values/`) reads all files together: it spreads "can hold the maximum" from constants through fields, parameters and calls until nothing changes, then looks for the sums.
- **Copied constants** (`copied_constants/`) reads the constants of all production files first (`engine/src/java/members/` finds them, the search the reuse definitions use too) and keeps them by value, so a literal of a test only meets the constants that hold its value.
- **Nullable returns** (`nullable_returns/`) reads all Java files together as well: first the types of each file with the methods that can return `null` (a `return null`, a local that some path leaves `null`, or the Javadoc), then every call whose receiver has a type of the project. A use is reported when enough of the other callers check the result.
- **Call texts** (`call_texts/`) holds six rules about the texts and collections that calls are given. They share the list of a file's calls with their receivers and arguments (`calls.rs`). What makes query text malformed is in `engine/src/query_text.rs`, which the TypeScript lint uses too. The escapes of a query string are read as Java writes them (octal, `\s`, repeated `u`), those of `source/member_calls.rs` as the rules about string calls always have.
- **Declared types** (`types/`): the types of all Java files with their methods and fields, and which one a name means at a place: a type around it, a single import, the own package, then a wildcard import. A name that fits several types means none. `DelegateSkipsDefaultMethod` and `HiddenInheritedField` follow classes to their superclasses and interfaces with it.
- **Round trips** (`round_trips/`): the engine drops the pairs that one Java test calls together, also through other methods of its file. TypeScript then asks the Kotlin tests about the pairs that are left (`round-trips/kotlin-tests.mts`), because it finds Kotlin tests for the other Kotlin rules as well. The names that make a pair are in `engine/src/round_trip_names/`, which the TypeScript lint uses too.
- **Spring contexts** (`spring_contexts/`): tests that name no configuration classes find those of their package, so in a module with several applications such tests of two packages never share a context. Whether a module has several takes all its production files, also those that `policy.exclude` leaves out of the part `main`, so the engine gives such rows for both cases (`applications` is `one` or `several`, or `any` when the tests hold an application themselves), and TypeScript reads the production files only when there are any.
- **Null branches** (`null_branches/`): the engine gives every branch that falls through. TypeScript then drops those that end in a call that never returns (`reporting/null-findings/ending-calls/`), which the other null rules use as well, and reads the Java sources only when there is a row to ask about.

When the engine is off or fails, the run says that these rules did not run and reports nothing for them.

## google-java-format and palantir-java-format (`engine/src/java/formatter/`)

`nitpicker-engine java-format --files <list> --out <file> --left <file> [--aosp | --palantir]
[--formatter-version <version>] [--formatter-jdk <n>] [--skip-javadoc-formatting] [--skip-reflowing-long-strings]
[--replace]` says which Java files google-java-format 1.35.0, or with `--palantir` a release of palantir-java-format,
2.90.0 unless `--formatter-version` names another, would write in another way: their paths, one a line in the order of the
list, as the original prints them with `--dry-run`. `--replace` writes the files as well.

`languages/java/builds/format/engine-formatter.json` lists the versions that the engine is asked for:

- google-java-format 1.28.0 to 1.35.0. They format 12,139 files of open-source libraries alike, and 1.24.0 and 1.36.0 and
  later do not.
- palantir-java-format 2.89.0 to 2.103.0. Between them only two releases changed the output: since 2.91.0 a comment that
  is broken repeats all its slashes and not two (`KEPT_SLASHES` in `doc/comments.rs`), and since 2.99.0 a `switch` that is
  the value of a variable starts on the line of the `=` (`PLAIN_SWITCHES` in `visit/mod.rs`). 2.88.0 and older search for
  line breaks in another way.

**A file is answered only when the answer is certain.** Every step gives nothing for a file it does not fully read, and
the path then goes to `--left`, for the original to judge. Nothing in the engine reports an unreadable file: the original
does, with javac's message. Left are:

- a file that the engine's parser, or `syntax/strict.rs` behind it, refuses. The parser reads what javac 21 reads and
  must never read more, because the original fails on such a file. `strict.rs` holds what javac's parser refuses although
  it has the shape of Java, such as an expression that is no statement or a constructor with another name;
- `import module`, which JDKs before 25 do not read, and a file with a `///` comment, unless `--formatter-jdk` names a JDK before 23. From 23 on the original reads such a comment as Markdown;
- a file that is not UTF-8;
- Javadoc with something the port cannot tell for certain (`javadoc::is_ambiguous`);
- a method reference whose type has an annotation, which palantir-java-format never writes and google-java-format writes
  only for some types;
- a file with more nesting than the parser follows;
- a modifier list out of order with a line break behind a `/* name= */` comment in it, where the original fails;
- a comment behind a last `};`, where the original adds a line;
- a long string where the original fails on its own result. Known upstream bugs: it takes the `\t` in `\\t` for a tab and
  may break the line between the two backslashes, and it splits a literal that is an operand of another operator
  (`(Object) "long"`), sees that this changes the code, and gives up.

The steps are those of the original: `modifiers.rs` orders modifiers, `input/` splits the text into tokens with the
comments and blank lines around them, `syntax/` parses, `visit/` turns each construct into a document of breaks and
levels, `doc/` chooses the breaks that fit and writes the text, `javadoc/` formats doc comments, `imports/` removes unused
imports and orders the others, and `strings/` wraps long strings and indents text blocks, which lays the file out again.

**palantir-java-format** started as a copy of google-java-format, so both share all steps, and `Options::is_palantir` picks
where they differ:

- **Breaks.** google-java-format breaks a level as soon as it does not fit. palantir-java-format tries, for a level that
  does not fit, whether its last part can stay on the line while only what is inside it breaks, and keeps the better
  result. `doc/explore/` holds this search: `Opening` says what a level may do, and `Slots` records what an attempt changed
  so that it can be taken back.
- **Constructs.** `visit/` gives other levels to method chains, lambdas, `switch` rules, annotations and records.
- **Text.** The width is 120 columns and Javadoc is not formatted, a `/***` comment counts as Javadoc, `$NON-NLS-1$`
  comments stay behind their line, and long strings are wrapped only when one is too long; the file is then laid out again.
- **Left.** Besides the files above: a class without a declaration around it, a `_` pattern, a `;` alone in a class body or
  right behind an import, a sign in front of a negative literal, a tab or form feed behind the last token, and a rewritten
  string in the label of a `case … : { … }`. The original fails on most of these, and writes the others in a way the port
  does not follow. A file whose levels lie so deep in each other that trying all ways takes too long (`MOST_LEVELS`) is
  left too: about ten lambdas in each other's calls, where the original needs seconds as well.

`engine/tests/java_format.rs` compares the command with files that the original wrote. To renew them, run google-java-format
1.35.0 and palantir-java-format 2.90.0 on copies of `engine/tests/fixtures/java-format/cases` with `--replace` and the
flags named there, and each release that `expected/java-format/release-*` names on a copy of
`engine/tests/fixtures/java-format/releases`. Before a newer release is added to `engine-formatter.json`, compare the
published sources of `palantir-java-format` and `palantir-java-format-spi` with those of the last release listed, port what
changed, and compare the output of both on real files. The engine fails for a version it does not know (`command.rs`), so an
older engine never answers for a newer release.

## Inline suppressions (`engine/src/java/suppressions/`)

`java-suppressions --in <file> [--out <file>]` finds the annotations of Java sources that silence PMD, SpotBugs or Error Prone. The TypeScript side (`languages/java/adapters/suppressions/`) lists the files, words the messages and builds the identities.

- **Input:** the first line is `{"suppressible": [<check>, ...], "accepted": [<marker>, ...]}`: the check names Error Prone takes in `@SuppressWarnings` (`languages/java/gradle/errorprone/checks.json`) and the PMD markers a method may carry. Each other line is a file: `{"path", "display"}`.
- **Output:** the header line of every command, then `{"file", "tool", "line", "found", "key"}` per suppression, in the order the files are listed and, in a file, of the annotations. `key` is what the identity hashes: `found`, the declaration after the annotation and its line with literals and comments blanked.
- **Blanked views** (`views.rs`): literals and comments are blanked with one space per UTF-16 unit, because the key holds these spaces and identities from before the port must stay.
- **Invalid source:** an annotation without its `)` is read up to the last UTF-16 unit of the file. A `\u` escape that names half a surrogate pair reads as U+FFFD, which only a message that quotes it can show.

When the engine is off or fails, the run says that this check did not run and reports nothing for it.

## PMD's counting rules (`engine/src/java/pmd/coded/metrics/`)

`CyclomaticComplexity`, `CognitiveComplexity`, `NPathComplexity`, `NcssCount`, `ExcessiveParameterList`, `ExcessiveImports`, `ExcessivePublicCount`, `SwitchDensity` and `AvoidDeeplyNestedIfStmts` are off in nitpicker's own rulesets. They are ported for projects whose ruleset sets their limits, because one rule left to PMD sends every rule there.

- **Properties.** `properties/mod.rs` lists the limits and options each rule reads. `TUNED_RULES` (`languages/java/builds/rulesets/engine/ported/pmd-tuned-rules.mts`) names the ported rules whose properties a project may override and still get the engine; an override on any other ported rule keeps it on PMD. PMD keeps the first of two properties of one name in a `<properties>` block and the last of a rule's blocks, and prefers `<value>` to the attribute; `pmd-rule-parts.mts` reads them the same way. A property the port does not know, a limit PMD refuses (not a positive `int`) or an unknown or empty option hands the rule back to PMD.
- **Sums.** Cyclomatic complexity and NCSS add up in one pass from the last node to the first (`sums`), so nested types cost nothing extra. A node PMD does not look into, such as a lambda for the cyclomatic complexity, gives its parent only its own count.
- **NPath** (`npath/`): a port of `NPathMetricCalculator`. Its `CfPoint` objects are shared between states and changed in place, so points are indexes into one list, and the steps keep PMD's order.
- **Oddities kept.** `NcssCount` shows `Highest = -2147483648` for a type without methods. `AvoidDeeplyNestedIfStmts` counts down for every `if` it leaves but up only for one without `else`. An enum constant counts as a public member.
- **Fixtures.** `engine/tests/rules/metrics/` lists the rules at very low limits, with their options and at the defaults; `engine/tests/expected/metrics/` is what PMD 7.16.0 reports for `engine/tests/fixtures/pmd-metrics/` (`engine/parity/pmd-coded-expected.py`).

**Known upstream bugs** (`expected/metrics/limits-pmd-wrong.json`, with what the engine reports in `limits-pmd-missed.json`):

- `CognitiveComplexity` adds one for a recursive call, and PMD takes some calls of another method for recursive, or misses a recursive one. It picks the wider overload of a generic method for a narrower argument (`add(List<E>, List<E>)` beside `add(List<E>, Collection<E>)`), picks `Runnable` over `Callable` for a lambda that never returns, and takes `Name.super.run()` for a call of the own method. The engine picks what `javac` picks.
- `NPathComplexity` loses the paths out of a switch expression that tests another switch expression.

## PMD's rules with settings (`engine/src/java/pmd/coded/`)

Projects set the properties of these rules to their own taste, so nitpicker's own rulesets leave them all off and the engine reads the properties as PMD does: `CommentSize`, `CommentContent`, `CommentRequired`, `CommentDefaultAccessModifier` (`comments/`), `FieldNamingConventions`, `ClassNamingConventions`, `MethodNamingConventions`, `LocalVariableNamingConventions`, `FormalParameterNamingConventions`, `LinguisticNaming` (`naming/`), `AtLeastOneConstructor`, `FieldDeclarationsShouldBeAtStartOfClass`, `OnlyOneReturn` (`shape/`), `LocalVariableCouldBeFinal`, `MethodArgumentCouldBeFinal` (`flow/`), `SignatureDeclareThrowsException`, `ExceptionAsFlowControl`, `AvoidThrowingNullPointerException` (`exceptions/`), `GodClass`, `DataClass`, `CouplingBetweenObjects` (`metrics/classes/`), `ImmutableField`, `PrematureDeclaration`, `InsufficientStringBufferDeclaration` (`values/`), `InvalidJavaBean` (`beans/`), `ImplicitFunctionalInterface`, `UnitTestContainsTooManyAsserts`, `UnitTestAssertionsShouldIncludeMessage` (`bestpractices/`), `AvoidInstantiatingObjectsInLoops` (`loops/`), `LoosePackageCoupling` (`imports/`), `UnnecessaryBoxing`, `UnnecessaryCast`, `UseDiamondOperator` (`conversions/`) and `LawOfDemeter` (`demeter/`).

- **Properties.** `properties/mod.rs` lists what each rule reads and how. A property that is not listed, or a value that PMD would refuse or that the engine cannot read the same way (a pattern outside the Java patterns the engine translates, an empty name in a list, a pattern with `${`, which PMD fills in when it prints the pattern), hands the rule back to PMD.
- **Comments** (`comments/list.rs`). Consecutive `///` lines are one comment, even with code between them, and it documents the declaration behind its first line; `CommentDefaultAccessModifier` reads each line by itself. A finding in a comment is reported at the comment's line, but PMD asks for `@SuppressWarnings` on the innermost node around it. A declaration counts from its documentation comment on; a package and a compact constructor don't, so an annotation on those does not silence their comment.
- **Suppression.** `Hit.place` is where a finding is shown when that is not where its node starts. `NOPMD` goes by the shown line, annotations by the node.
- **Coupled types** (`metrics/classes/coupling.rs`). PMD counts types, not names: `List<String>` and `List<Integer>` are two, `? extends Object` is `?`, type variables of different methods are different, and an inner class counts once per type arguments of the class around it. Types PMD cannot resolve go by the name as written.
- **Fixtures.** `engine/tests/rules/tuned/` lists the rules at the defaults, with their properties set (`set.json`) and with checks switched off (`off.json`), so that every property is set in one of them; `engine/tests/expected/tuned/` is what PMD 7.16.0 reports for `engine/tests/fixtures/pmd-tuned/`. The rules in `values/`, `beans/`, `bestpractices/`, `loops/` and `imports/`, and the last two of `exceptions/`, have theirs in `usage/`; those in `conversions/` and `demeter/` in `conversions/`.
- **What a place asks for** (`conversions/context/`). `Place` is PMD's `ExprContext`: the type that an assignment, an argument, a cast, an operand or a returned value wants there, and by which conversion. A `?:` passes on what its place wants unless PMD gives it a type of its own (`stands_alone`), which depends on whether PMD settled its type with that of a call or lambda around it. `Types` reads types with bounded wildcards kept, as the javac lint does. A cast or a boxing call is redundant when the place accepts the value without it, and a diamond is offered when inference gives the type arguments that are written.
- **Distance of an object** (`demeter/`). `Degrees` counts how many calls and fields lie between a value and the class; a variable has the largest count of the values that reach it. A getter whose result has a supertype in common with its receiver, other than `Object`, adds nothing. `Shapes` compares them as PMD does: each `?` of a receiver is a type of its own, and a variable's type is captured where it is read but a call's is not. So `check(s).isNotNull()` on a `TextCheck<?>` adds one, and the calls after it add nothing.
- **Assertions without a message.** `UnitTestAssertionsShouldIncludeMessage` needs to know which overload is called. When an argument of unknown type leaves several that fit equally well, PMD marks the choice as failed and says nothing, and so does the engine (`resolve_call_surely`).

**Known difference (#7320).** `InsufficientStringBufferDeclaration` reads a constant of another source file only when it is made of string literals, so a buffer created from any other one is not reported.

**Known differences (#7406).** Two casts in rare places are not reported (a `switch` with results of different types, a variable assigned in its own initializer), and a `LawOfDemeter` message shows less of a new array or an assignment that a call is made on.

**Known upstream bugs** (for the rules in `usage/`: `expected/usage/defaults-pmd-wrong.json`, with what the engine reports in `defaults-pmd-missed.json`):

- PMD takes a method for an override of a `static` interface method with the same signature, which Java does not inherit, so `CommentRequired` misses its missing comment. The engine reports it (`Overrides.java`).
- `ImplicitFunctionalInterface` counts a private interface method as abstract. It misses an interface with one abstract and one private method, and reports one whose only method is private (`Funs.java`).
- It counts an abstract `clone()` or `finalize()` as inherited from `Object`, although both are protected there. It misses an interface that has only that method, on which `javac` accepts `@FunctionalInterface`, and reports one that has a second abstract method (`Funs.java`).
- It does not see that a default method implements a generic one whose type variable is bounded by a type variable of the interface (`AnswersBound` in `Funs.java`).
- `UnitTestAssertionsShouldIncludeMessage` misses an assertion on some generic calls, lambdas and conditional expressions whose type PMD fails to infer and `javac` infers: 13 in Commons Lang and one in Kafka's clients (`Inferred.java`, `Chosen.java`).
- `InsufficientStringBufferDeclaration` stops with an exception on an `append` in the selector of a `switch` statement (`Crash.java`), and drops the findings of the rule in that file.
- `InsufficientStringBufferDeclaration` counts a `boolean` constant of a class file as one character.

For the rules in `conversions/` and `demeter/`: `expected/conversions/defaults-pmd-wrong.json` and `defaults-pmd-missed.json`.

- `UnnecessaryCast` reports the cast of a call whose type variable has a recursive bound (`<E extends Enum<E>>`) to a raw type, although `javac` refuses the code without it (`COL` in `Bounds.java`; one in Guava).
- `UnnecessaryCast` overflows the stack, and PMD stops without a report, on types that name each other without end, such as `class C implements N<N<? super C>>` (`fixtures/pmd-endless/`). The engine stops comparing at a limit and then says nothing.
- PMD takes `Outer.this` for a raw type and does not follow a bound that names its own variable, so `UseDiamondOperator` misses type arguments that `javac` infers (`Diamonds.java`, `Untyped.java`; 5 in Guava) and `UnnecessaryCast` misses `(T) Outer.this.field`. `UseDiamondOperator` also misses raw creations of inner and local classes.
- PMD does not infer the types of `Comparator.comparing(x -> ...)` and of `Comparator.reverseOrder()` as an argument. `UnnecessaryBoxing` and `UseDiamondOperator` miss findings there, and `LawOfDemeter` reports a field of the wrong degree or nothing (`Untyped.java`).
- `LawOfDemeter` says nothing about other calls that PMD fails to resolve: one on the result of an overload chosen for an enum, or on the parameter of an implicitly typed lambda in a variable number of arguments of type `Start<?>` (`Fluent.java`; 4 in Spring Boot).

## Checkstyle checks (`engine/src/java/checkstyle/`)

Rule `Checkstyle` answers the checks of the Google configuration that stay on for formatted code, and of `rules/checkstyle-*.xml`. Rules `CheckstyleLayout2`, `CheckstyleLayout4` and `CheckstyleLayout` answer the 13 layout checks that `java.formatter: none` adds: with `Indentation` at two or four spaces, and without it for files indented with tabs. `checkstyleShare` (`languages/java/builds/checkstyle/checkstyle-share.mts`) picks the rules by comparing the configuration with the ones nitpicker writes, and drops the rows of checks the configuration does not hold. Rule `CheckstyleAdded` (`added/`) answers the modules that projects add most often in a configuration of their own; see [below](#checkstyle-modules-of-a-project). For such a project `checkstyleShare` takes the rules that leave Checkstyle the fewest modules, and Checkstyle does not start when none is left. `UnusedImports` and the modules that parse Javadoc (all but `JavadocStyle` and `JavadocType`) go to Checkstyle together when one of them, or a class of the project's own, is left. A file the engine cannot read the way Checkstyle does gets one row of rule `CheckstyleUnparsed` and goes to Checkstyle.

Checkstyle is LGPL, so the checks are written from its documentation and from what it prints and reports, never from its source.

- **Syntax tree** (`tree/`): the tokens, nesting and positions that `checkstyle -t` prints, built from the parsed file. The layout checks read it, since Checkstyle defines them on these tokens.
- **Layout** (`layout/`): braces, blanks around tokens, blanks in parentheses, generics and tabs; `text/` holds `UnusedImports`, which counts names in Javadoc as uses, and `JavadocTagContinuationIndentation`.
- **Indentation** (`indentation/`): walks the tree down with the columns that the lines of each construct may start at (`Levels`). A line is reported once: the first report of a line wins, so the order of the checks is part of the behaviour. A construct checks its own tokens and lines before the constructs inside it. Columns are counted with tabs expanded to every eighth column. A line that the end of a text block starts is left out, as the `SuppressionXpathSingleFilter` of nitpicker's configuration does.
- **Fixtures** (`engine/tests/fixtures/checkstyle-layout/`): short snippets with one line at an odd column each. The expected rows are what Checkstyle 13.5.0 reports for them with the configuration nitpicker writes.

### Checkstyle modules of a project

`CheckstyleAdded` answers `EmptyStatement`, `EqualsHashCode`, `IllegalImport`, `JavadocStyle`, `JavadocType`, `LocalFinalVariableName`, `RedundantImport`, `RedundantModifier`, `Regexp`, `SimplifyBooleanExpression`, `SimplifyBooleanReturn` and `UnusedImports`, with any of their properties, an `id` and replaced messages, and as often as the configuration holds them. `addedModule` (`languages/java/builds/checkstyle/project/added-modules.mts`) says which module the engine can read; one with a value it does not know stays with Checkstyle, together with the others of its name and `id`. `checkstyle-modules-readable.json` in `engine/tests/rules/` lists values that both sides must judge the same. The modules go to the engine as a JSON list, `--checkstyle-modules`: `[{"name": "Regexp", "id": "noPrint", "properties": {"format": "print"}, "messages": {"illegal.regexp": "..."}}]`. Without that flag the rule runs eight of them as they are without properties (`WITHOUT_PROPERTIES`).

- **Patterns** are translated from `java.util.regex` (`engine/src/java/java_regex/`, shared with the PMD naming rules). For a pattern it cannot translate, the rule hands every file back, as it does for a list it cannot read.
- **`Regexp`** searches the text of the file with `MULTILINE`. Three things hand a file back: a pattern with `^` or `$` on a text with U+0085, U+2028 or U+2029, which end a line for Java; a `\b` that falls elsewhere when only ASCII letters count as letters; and a search that needs too much backtracking. The engine reads `\r\n` as `\n`, so a file with `\r` goes to Checkstyle when the pattern can tell them apart (`seesLineEnds`).
- **Columns**: Checkstyle counts a character outside the Basic Multilingual Plane, such as an emoji, as one column in some places and two in others. A file with one on a line that holds a comment is handed back by `JavadocType`, `JavadocStyle` and a `Regexp` that ignores comments.
- **Broken Javadoc**: `javadoc/unread.rs`, which all rules share, hands a file back for `<!` that opens no comment and for a name outside ASCII in a tag, element or reference, since the parse errors that Checkstyle words for them are not modelled. So is one with a stray `-` or `<` that Checkstyle's lexer drops.
- **`JavadocType` and `JavadocStyle`** read the comment as lines of text, not as a Javadoc tree. It is the one that ends on the nearest line above the declaration, past blank lines, line comments and a block comment that stands alone, even when code stands before it on its line. The engine hands a file back where two comments share such a line. Unknown tags inside `{@code`, `{@literal` and `{@snippet` are not reported; a brace left open before one keeps it open.

A file that starts with a byte order mark is not sent to the engine: Checkstyle cannot parse it and reports only its tabs. It goes to Checkstyle when it holds a tab and the configuration checks tabs, and has no findings otherwise.

**Known differences (#7252).** On about 12,800 copies of modern Java with one random edit each, about 40 of 250,000 findings differ, all on code split, joined or commented where nobody does by hand. On unchanged projects (jsoup, Commons Lang, Guava, Kafka and Spring Boot, at both widths) every finding is the same. The modules of a project, with 44 sets of properties, gave the same 1.54 million findings on 2,716 files of those projects; on 5,000 generated files, of which the engine handed back a third, they gave the same 380,000. `UnusedImports` differed on one comment with broken HTML in about 1,000 files (#5862).

**Known upstream bugs.** Checkstyle stops with an exception, and reports nothing else for the file, when `RedundantImport` reads `import Name;`, an import of a type without a package, and when `RedundantModifier` reads the constructor of a `public` class declared directly in the body of an anonymous class. The engine goes on, and takes the latter as a constructor nobody outside can call. `UnusedImports` names an import with a comment inside by the comment (`java.util./*.`); the engine names the type. The messages of Checkstyle's XML report hold `#x9;` where the line had a tab; the engine writes the tab.

## Generic type inference for the lint (`engine/src/java/types/expr/infer/solve/`)

A resolver that reads members as declared (`Resolver::linting`, used only by `_JavacLint`) types a generic call, a
diamond and the parameters of an implicitly typed lambda the way JLS 18 does: one set of bounds for the outermost call
and the calls, lambdas and method references nested in it (a call with written type arguments is typed on its own).
Other resolvers keep the simpler inference, which follows
what PMD and Error Prone infer.

Solving gives no answer for anything it does not model, and the simpler inference then answers as before. Not modelled:

- the written type arguments of a type variable's bound (the index keeps the erased bound). A call is left unsolved
  where the type found for such a variable may meet the bound only raw, since javac then converts unchecked and erases
  the result;
- a least upper bound that is an intersection, or whose type arguments differ between the lower bounds;
- throws constraints, and capture as a variable of its own;
- a method reference that is not exact and takes a type nothing else bounds, or one to a method whose own type variables
  give its result;
- a variable that a captured wildcard fills, or a captured type argument of the receiver that a parameter names;
- the choice of an overload, which is made before solving.

A method without type parameters of its own may override a generic one, which javac can report as unchecked. Each
method of that name and arity in any supertype is compared, also one that a nearer supertype declares again; only a
parameter whose written type is not a type variable, or an array of one, and whose erasure differs rules the override
out. A method reference on a type variable with one bound is read as one on the bound, unless another type variable
of the same name is declared around it.

A type read from a class file drops the arguments written on a class around a member class
(`Outer<String>.Inner` is read as `Outer.Inner`). The lint leaves a lambda parameter of such a type to javac, which
checks those arguments for deprecated classes, unless the lambda is an argument of a method whose class file writes the
type that the functional interface hands to the parameter, and none of the dropped arguments it records
(`Detail::outer_arguments`) is deprecated or a type variable. The interface must extend nothing and declare that
parameter as one of its own type variables, as `Consumer` does.

The index reads the bound of `T` in `<T extends B> T`, with `B` a variable of the class, as `Object`. Every resolver
types such a call as the receiver's type in one case: a method of a class `C<B extends C<B>>` returning some `C`, in a
chain that starts at a method declared to return `C<?>`, whose result is only called on.

- **Back references** (`adapters/jpa/back-references/`, `engine/src/java/back_references/`). The engine command `java-back-references --request <list> --out <json>` judges the `JpaLazyFetching` findings of a module (#7367): the list has `source\t<file>` lines, the entity model's files in Node's order, then `finding\t<line>\t<file>` lines, and the answer is `{ "dropped": [finding index] }`, or `{}` where Node has to judge them (a source that is not UTF-8, a pattern that gives up). Java and Kotlin text is read with JavaScript's idea of white space (U+FEFF is one, U+0085 is not) and of what an escape in a string may cover, so both versions answer alike. Node's version stays for that and for `NITPICKER_ENGINE=off`; `back-references.test.mts` runs both.
- **Doc comments** (`adapters/doc-comments/`, `engine/src/java/doc_comments/`). `java-doc-comments --files <list> --out <json>` answers `{ "<file>": [comment] }`, each comment as `javaDocComments` writes it, for the Java main sources (#7367). Node reads a file the answer leaves out, Kotlin files, and every file without an engine. The Node reader stays: the fix recipes and two Checkstyle stand-ins use its scanner. Known difference: JavaScript also ends an HTML tag name before U+017F and U+212A.
- **Top-level types** (`adapters/review-rules/source-declarations.mts`, `engine/src/java/declarations/`). `java-declarations --files <list> --out <json>` answers `{ "<file>": [[className, { line, entryPoint }]] }` for Java files, as `readDeclarations` reads them, for the class graph, test runtime, test-only and duplicate class checks (#7367). Node reads a file the answer leaves out, Kotlin files, and every file without an engine.

## Sources of the build modules

`java-reuse-ahead` picks the Java files of a build's modules (`engine/src/java/sources/`) as `projectSourceFiles` and `isGeneratedJvm` do in Node. The files come from the engine's own listing (`engine/src/listing/`), which answers as `projectFilePaths` does: tracked and untracked files git does not ignore, registered submodules, nothing of nested repositories, and a walk outside a repository. The listing keeps no cache and takes no patterns.

- Change both sides together: the generator texts and folder names are shared (`shared/limits/generator-texts.json`, `languages/java/gradle/generated/generated-roots.json`), but how they and the generator configurations are applied is written once in Node (`languages/java/adapters/generated/`) and once in `engine/src/java/sources/`.
- `java-reuse-ahead` runs the computation in a second process of itself, so that a crash writes `status.json` with `passed: false` at once instead of looking like a slow run.
- A plan's test roots are left out of a `java-reuse-ahead` run, since the request it is checked against has none.
- An engine that does not start writes no heartbeat, and the runner gives its run up after 5 s.
