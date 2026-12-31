# Engine, shared context

## Repeated formats, restated lists, libraries and defaults (`engine/src/stated/`)

`nitpicker-engine stated-values --out <file> --project <folder> --files <list> [--rules <ids>]` reads the listed
TypeScript, JavaScript, Java and Rust files and writes `repeated-format`, `restated-list`, `second-library`,
`restated-schema`, `repeated-hook-logic`, `repeated-block`, `conflicting-default`, `library-copy` and `unread-setting` findings; each carries `data.subject`
(the `/pattern/flags`, the restating declaration's name, the module, key and default, the function's name, the hash of the block's tokens, or the variable's), which the finding's identity hashes.
Test folders and files, generated files and Rust `#[cfg(test)]` and test-attributed items are not read, and files compare only within one
language family and one package (the nearest folder with a `package.json`, `pom.xml`, Gradle build file or
`Cargo.toml`).

- A format is compared by its written pattern and flags. It needs 12 characters, 4 of them literal (not escapes,
  classes, quantifiers or punctuation), and more than one anchored word. `RegexBuilder` calls are left out, since
  the options set on the builder are part of the format.
- A list is restated only when the value sets are equal (3 values or more) and the two declarations are in one file
  or one file imports the other (Java: also the same folder). A union built from the constant
  (`(typeof VALUES)[number]`) is not a literal union, so it is never reported.
- A schema restates a type (`shapes/`) only when every field's zod call chain infers exactly the written type and
  optionality, both are top-level declarations of one package, the type has two or more fields and their names match
  once a leading `Z`, `T` or `I` and a trailing `Schema`, `ZodSchema`, `Validator` or `Type` are left off. The schema
  is exported or in the type's file. Any call the engine does not know keeps the pair silent, as does `refine` unless
  it checks an object or says it returns `boolean`, and a field that refers to a schema not read as required.
- A type, constant or enum named on either side must come from the same module on both: declared in the file, or
  imported by it (a relative path is followed; a package path only to the one declaration whose file ends with its
  subpath; barrels are not followed). A field that names another schema matches only that module's `z.infer` alias.
- Generic types, interfaces with `extends`, names declared twice in a file, declaration files and scripts are not
  read. Under `exactOptionalPropertyTypes` (read from the `tsconfig*.json` files of the folder and its parents and
  what they extend) an optional field must say `| undefined`. The engine assumes `strict`, which zod requires.
- Hook logic (`hooks/`) reads the top-level components and custom hooks of a file whose text imports `react`,
  `preact/hooks` or `preact/compat`. State, refs, handlers and effects that use each other's bindings form one group.
  It has 30 tokens or more, state or a ref, and an effect, a handler of two or more statements that are not all
  calls of the component's own state setters, or a handler that starts with `try`. Two groups are copies when their
  token streams are equal after their own bindings are numbered; props and other locals are compared by name, not
  value. Imports are written as module and name, a name declared at the top of a file carries that file, and a
  relative path in a string carries the file's folder. Type annotations are left out. The non-effect statements are
  sorted, effects keep their order. A group is not read when it holds JSX, writes a binding outside itself, uses a
  value computed or written from itself or declared after an early return, or has another effect or hook call between
  its effects.
- Repeated blocks (`blocks/`) are found in two steps. The first hashes every run of one to four statements of a
  function that has 28 tokens or more (layout, comments and trailing commas left out). Only runs whose hash stands in
  three files of one package are read again, with `parts/` giving TypeScript and Java one tree for the definition in
  `worth/`. `names/` compares what the names mean: the module of an import, the declaring file, and in Java the
  written type of every variable declared outside the run. A run with an untyped one (`var`, a lambda parameter) is
  left alone.
- A block inside a copy that `duplicate-clone` reports is left to that rule, so `blocks/copies.rs` counts as jscpd
  5.0 does: 50 equal tokens with the text around the block, over a start and an end line that are 5 or more apart.
  With more than 50 tokens the end is the line of the token after the copy. In TypeScript and JavaScript a
  token is one of the parser (`===`, a string, a regular expression, a piece of a template) and comments are
  nothing. In Java every sign is a token, so are a word, a number, the suffix of a number and a line comment. The `/*`
  and the `*/` of a block comment are one token each, and so is each character between them except line ends. A
  comment that differs ends the copy, so the parts before, between and after such comments are each compared. Places are
  sorted by the text after them, and in large groups also by the text before them, and each is compared with the next 60.
- Libraries are grouped by job in `libraries/table.rs`, keyed by the module imported: a package name in TypeScript and
  JavaScript, a package prefix in Java (for `java.time`, its date types only), a `use` path in Rust (a `mod` of the
  same file wins; a path written without `use` is not read). The library imported by the most files of a package is
  the one kept, and each file that imports one that fewer files import is reported; a tie reports nothing. A file that
  imports two of a job converts between them and is not counted. Type-only imports, declaration files, `build.rs`,
  `*.config.*` files, files named or filed as adapters (`adapters`, `backends`, `interop`, `resolvers`, `scripts`) are
  not counted, and a date library that a picker of the package requires (antd with Day.js, the MUI adapters) is never
  reported. Declared dependencies are not read: an unused one is the unused-dependency check's finding.
- A default is a `${key:default}` of an `@Value` string, or the literal fallback of `System.getProperty`,
  `System.getenv().getOrDefault` or `getProperty` on a variable or field declared with Spring's `Environment`
  (imported from `org.springframework.core.env`). Environment variables and properties are separate keys. A default
  with a `{` in it is computed or nested and is not read.
- Reads compare within one module: the folder above `src/main/`, else the package above. Source sets other than
  `main`, `*ITCase` files and `example`, `examples` and `samples` folders above `src` are not read.
- Values are compared by meaning: letter case, `-` and `_`, `on`/`yes` and `off`/`no`, numbers, durations (`5s`,
  `PT5S`, `5000`), sizes and spaces in lists. The default most reads use is the usual one; on a tie it is the
  first by file and line. One finding names the first read of each other default.
- A copy of a library function (`provided/`) is a function whose canonical near-duplicate tree equals the one of a
  reference body in `provided/catalogue.json`, with types left out, parameters in order and the characters of a regex
  class sorted. An entry holds the `bodies`, the `parameters` (`text`, `list`, `size`), `marks` (a file or body
  without one of them is skipped) and the `libraries` that have the function, `since` which version. A Java method
  counts only when it is private, returns `boolean` from one `return`, takes one `String` and has one of the entry's
  `names` in its name. A new body or library is a new line there.
- `library-catalogue.test.mts` runs each TypeScript body against the installed lodash and es-toolkit on edge inputs.
  By hand, `evals/rule-proof/library-copy/script-bodies.mts` does so for the oldest version each library entry
  accepts (not `lodash-es`, whose old versions only load in a bundler; it is built from the code of `lodash`), and `java-bodies.mts` beside it runs the Java bodies against old and new Commons Lang and Spring. The
  Java functions have been there since the first release of each package name, so Java versions are not compared.
- The library must be imported, not only for its types, by a production file of the package, the function's own file
  included. In TypeScript `package.json` must declare it outside `devDependencies` and not as an optional peer. The
  lowest version the range allows is compared with `since`; a pnpm `catalog:` version counts as recent, and any other
  version that is not a range of numbers gives no finding. In Java an import in another source set than `main` counts
  only for files of that set, and a wildcard import does not count. A library the function's own file imports is named
  first, then the one most files import.
- A size is known when each use of the function is a call with a whole number of at least 1: a literal, a `const` of
  one, or a `readonly` field without a written type, read as `this.name` from a private field of the same class or as
  `Class.name` from a static one. An exported function, and a top-level one in a file without imports or exports, has
  uses the file does not show, so its sizes are unknown. For a private method every member of that name in the file
  counts as a use.
- `escape` of lodash before 4.17 and of the `lodash.escape` package also replaces backticks, so they are not offered.
- Known difference: `chunk` of lodash fills holes of a sparse array with `undefined`, a `slice` keeps them.
- A setting (`settings/`) is a key of capitals, digits and `_`, four characters or more, of a zod object (`z.`) that is
  parsed from `process.env`, `import.meta.env` or `Bun.env`, or of the `server`, `client` and `shared` groups of a
  `createEnv` call; objects are followed through constants, spreads and `.extend`, `.merge` and `.and` within the file. A
  key that two schemas of the repository list counts as read by the other. Only the listed files declare settings, but
  every file of the repository (the folder with `.git`, else the outermost `package.json`) is searched for reads, apart
  from `node_modules`, caches such as `.next` and `.turbo`, and `dist`, `coverage` and `target` beside a manifest.
- A name in a code file, test, patch or component is a read (`settings/mentions/`). In a configuration file, shell
  script or `.env` file it is one where it is used (`$KEY`, `$(KEY)`, `${env:KEY}`, `env(KEY)`, `%KEY%`), unless that
  sets the same key, and where it is the whole value of another key (`password_env = "KEY"`; not `name:` or `key:`). In
  a compose file each variable of a service that runs an image not named after the repository is a read. Documentation
  and declaration files are not searched, and MDX only for `env.KEY`. Text such as `_PORT` beside a `${}` or a quote
  reads every key with that ending. Python names match in small letters too.
- The parsed object is followed (`settings/objects/`) through constants, returned values, promises, exports, re-exports,
  imports (`require`, path aliases and `import()` included) and the parameters of functions the repository declares.
  Listing its keys, spreading it into something else or giving it to a function of a package silences the schema, and so
  does listing the schema's own keys (`schema.shape`). `env[name]` does when the name is a plain `string` or the result
  of a call; a name with a narrower type is written out somewhere. Tests are not followed. A key whose first word names
  a dependency (`SENTRY_` with `@sentry/nextjs`) or the platform (`NODE_`, `AWS_`) is left alone, as are packages with an
  entry point that are not `private`, and a repository with an empty submodule. A comparison with a base checks both
  sides in temporary worktrees, where submodules are always empty, so such a repository gets no finding.

## Engine call sites (`engine/src/context/calls/`)

What every caller does around each call, for rules that judge an interface from all of its callers.
`nitpicker-engine call-sites --out <file> --project <folder> --files <list> [--language typescript|java|rust]
[--tests <list>] [--entries <list>] [--callers <list>]` reads TypeScript and JavaScript (the default), Java or Rust.
`--files` must list every source file of the project: a caller in a file that is not listed cannot be seen.
`--tests` lists the test files and `--entries` the files whose functions a framework or a tool calls by name. The output
is the engine header with `handBacks`, then `language`, `functions` and `library`; with `--rules-only` the last two are
left out and only the rows of the rules are written. TypeScript also takes `--packages`,
the file the code model takes, and `--callers`, files outside the list that may call a function: the scripts and
components of other workspace packages and of the repository root that import this one by any path, and pages and page
templates (`.html`, `.php`, `.ejs` and the like), of which the inline scripts are read. A function that such a file
imports, by name, through a barrel or with its whole module, is left incomplete (`imported by a file outside the
project`), and so is one it names when it cannot be parsed.
See [Java call sites](#java-call-sites) and [Rust call sites](#rust-call-sites); the fields
below are shared.

- `functions`: function declarations and functions held by a variable. Methods of classes and objects are not listed.
  Each is `{ file, line, name, exported, params, returnType, asynchronous, incomplete, calls }`. `params` holds
  `{ name, optional, rest }`. `returnType` is `null` without an annotation, else `{ text, named, shared }`: `named`
  for a type referred to by name, `shared` when that name is imported, exported or used more than this once.
  `asynchronous` is an `async` function or one annotated `Promise`.
- `incomplete`: `null` when every caller is in `calls`. Otherwise the first reason found, and a consumer must report
  nothing: `used as a value`, `used as a type`, `reassigned`, `declared more than once`, `published`, `called by a
framework or tool`, `declared in a namespace`, `its module is used as a whole` (a namespace passed around,
  `require`, `import x = require()`, `import()`, `typeof import()`, `requireActual`, `importActual`,
  `import.meta.glob`), `imported by a path that does not resolve` (also a bare name that is no built-in, installed or
  declared package; a dependency declared as `workspace:`, `file:`, `link:` or `portal:` is not one), `imported by a
file outside the project`, `named by a file that was not read`, `declared in a
file that is not a module` or `only tests call it`.
- A call is `{ file, line, caller, test, args, uses, catch, awaited }`.
  - `args`: `constant` (`value` as written, a named constant or enum member resolved, across files too), `derived`
    (`from` the argument at that position, through `path`), `spread` or `opaque`. An omitted argument has no entry.
    Every argument after a spread is `opaque`.
  - `uses`: what happens to the result. Empty means discarded. `returned`, `field` (`name`), `method` (`name`,
    `constants`), `default` (`operator`, `value`), `check` (`against`, `null` for a truth test), `passed` (`into`
    which function, by the name it is declared under, its `file` when it is a project function imported by name or by default or declared in the same
    file, `position`, `others`) or `opaque`. A result kept in a constant lists what each use of the constant does. A consumer that does not
    understand one entry must treat the result as unknown.
  - `catch`: the `.catch()` on the result, else the `try` around the call: `only` (the block holds just this
    statement), `substitute` (the constant, `[]` or `{}` it gives instead), `rethrows` and `other` (it does anything
    else, gives something unknown, or a `finally` returns). `null` for an asynchronous function that is not awaited.
- `library`: calls into installed or built-in packages, `{ package, member, constructs }` and the fields of a call.
  A member of a value built from the package in the same file (`const api = axios.create(); api.get()`) is listed
  under the package. Type-only imports are not calls, and calls through `require()`
  or `import()` of a package are not listed.

- `unusedResults`: `{ file, line, name, calls, failure }` for a function outside the test files whose callers are
  all known and all discard a result it builds (`unused-result`). Built means a returned value that is not `this`,
  `undefined`, a parameter handed back, a function (unless another path returns something else) or a new promise, under a written type that is not `void`, `never`, `any`,
  `unknown` or a type parameter; without a written type, a call that is returned on does not count. `failure` is
  the member of the value that reports a failure (`error`, `errors`, `failure`, `failed`, `ok`, `success`), else
  `null`.

- `needlessParameters`: `{ file, line, name, parameter, value, calls, exported }` for TypeScript, over
  functions with every caller known, two calls or more and no stated type on the value that holds them. `value` is
  the constant every call passes to a parameter the body branches on, or `null` when an optional parameter is
  never passed (`needless-parameter`).

- `repeatedSteps`: `{ file, line, name, step, calls, files, exported }` for TypeScript: every production call, three
  or more in two or more files, makes one use of the result and it is the same `step` (`repeated-caller-step`).
  `step` is `default` (`operator`, `value`, never `null` or `undefined`) or `passed` (`into`, `file`): the same project
  function with the same constants beside the result. That function has every caller known, its result is read
  somewhere and at least half of its production calls take this function's result. A step that may run at another
  time than the call or be skipped after it (another function, loop, branch or `try`, an earlier `return`) does not
  count, and neither does one that also takes the value of another branch (`(on && find(id)) ?? '/'`).
- `unreadFields`: `{ file, line, name, fields, calls, exported }` for TypeScript, over functions without a written
  return type whose returned objects are all written out with the same fields (`null` and `undefined` aside), without a
  method or getter that uses `this`. Every
  call, tests included, only reads fields of the result, and `fields` are the ones none of them reads
  (`unread-result-field`). At least one field is read.

Both skip a function that a Vue, Svelte, Astro or MDX file calls, since a template can use the result.

A function whose `bind`, `call` or `apply` is read counts as `used as a value`. A load through a path that is partly built
at run time (`import(`./${name}.js`)`, `'./' + name`, a glob) marks every module that its fixed start and end allow, in any
folder below the start, as used as a whole. Constants, both sides of a condition, `new URL(path, import.meta.url)`, the
usual `node:path` and `node:url` calls on the file's own folder, `process.cwd()`, a `createRequire` result and a query
after the path are read. An outside import that does not resolve, such as one through a bundler alias, marks the files
whose path ends as it does.

Known limits: a module loaded through a path with neither a fixed start nor a fixed end (`import(name)`) is not seen, and
neither is a call by name from configuration, a script in a Markdown page, nor a file of a folder that no workspace lists.
A function that returns a promise without saying so keeps the `catch` of a call that does not await
it; `awaited` tells them apart. Pass such files with `--entries`.

`evals/rule-proof/call-sites/oracle.mts <project> <files> <facts>` checks the answers against the TypeScript compiler:
every reference the compiler resolves to a function with a complete caller list must be one of its calls.

### Java call sites

Java takes `--published <list>` (files whose public and protected methods code outside the project may call),
`--other <list>` (files that are not Java sources but can name a method: Kotlin, XML, templates, properties),
`--library <list>` (package or class name prefixes to limit `library` to) and the compile's `--classpath`,
`--module-path`, `--release`, `--source` and `--lombok` flags. The JDK is read from `JAVA_HOME`.

- `functions`: the methods of classes, interfaces, enums and records. Constructors are not listed. `name` is
  `Outer.Inner.method`, `exported` is a public or protected method, `rest` marks a varargs parameter and `returnType`
  is `null` for `void`, and its `shared` means the simple type name is written more than once in the sources.
  `asynchronous` is a method returning a future; its calls carry no `catch`. `awaited` is always `false`.
- A method and the methods that implement or override it, all declared in the sources, are one family with one row:
  the interface method, or the topmost declaration, lists the calls to every member, and the others are `judged with
the method it implements`. A reason on any member stands for the whole family. Members match by name and parameter
  types, or by name and count where a type variable stands.
- `incomplete` reasons: `overrides` (the method, or one a subclass adds through it, is also declared outside the
  sources), `overloaded and overridden`, `implemented by a generated method` (a record or Lombok accessor), `unknown supertype`, `annotated` (any annotation but nullness, deprecation
  and similar markers), `published`, `called by a framework or tool` (`main`, serialization methods, JUnit 3 tests,
  `--entries` and non-private methods of a class with a framework annotation), `used by a record pattern`, `bean
accessor` (a public getter or setter, any getter or setter of a persisted class), `used as a value` (a method reference), `named in a string`, `named in
another file`, `named by a file that was not read`, `a call to it does not resolve`, `only tests call it` and
  `judged with the method it implements`.
- A class annotation that only registers or describes the class (`@Service`, `@Repository`, `@Component`,
  `@Controller`, `@Configuration`, `@Entity`, `@Transactional`, Lombok's and the like) does not make its plain
  methods framework-called. `close` and `shutdown` with no parameters, JAXB's marshal callbacks and the written
  methods of a `@Mapper` type stay so.
- `library`: resolved calls of methods and constructors that are not in the sources: `package`, `member`
  (`Class.method`, or the class for a constructor) and `constructs`. Calls that do not resolve are not listed.

Known limits: reflection by a name built at run time, calls from annotation processor output and from files that are
listed neither in `--files` nor in `--other` are not seen.

`evals/rule-proof/call-sites/oracle-java.mts <classes> <facts>` checks the answers against the invoke instructions of
the compiled classes (compile with `-g`): every instruction that calls a method with a complete caller list must be one
of its calls, and every listed call must have an instruction. A call to a joined method must be listed by a family row
of the same name and parameter count.

### Rust call sites

Rust takes `--published <list>` (files whose `pub` functions code outside the project may call) and `--other <list>`.
Modules and `use` paths are read from the sources and `Cargo.toml`; nothing is compiled.

- `functions`: free functions of modules. Methods and associated functions are not listed, and neither is a function
  declared inside another function. `exported` is any `pub`, `asynchronous` an `async fn`, `catch` always `null`.
- `uses`: a `?` is a `method` named `?`, followed by what happens to the value. A block's last expression takes the
  block's use; in a function body it is `returned`. A `match`, `if let` or `let ... else` that binds part of the
  value is `opaque`; one that binds nothing is a `check`.
- `incomplete` reasons: `annotated` (any attribute but lint, `cfg`, `inline`, documentation and similar), `called from
outside Rust`, `called by a framework or tool` (`main` of a crate root and `--entries`), `published`, `its module is
not found`, `declared more than once`, `used as a value`, `named in a string` (in an attribute), `named in a macro`,
  `named in another file`, `named by a file that was not read`, `a use of it does not resolve` and `only tests call
it`.
- `library`: calls by path into crates outside the sources: `package` is the crate, `member` the rest of the path and
  `constructs` a tuple struct or variant. Method calls are not listed, and neither are calls into path
  dependencies.
- Calls written in the arguments of the usual expression macros (`assert!`, `format!`, `vec!`, `matches!` and the
  like) are read, with literal `args` only and `uses` `opaque`. A function named in another macro is incomplete.

Functions of the same name in separate crates of a package are kept apart. A file that no module declaration reaches
has no known module, and a path into a crate or module the model cannot place leaves the functions of that name
incomplete.

Known limits: code a procedural or declarative macro writes is not seen, and the time grows with the square of the
statements in one function, so generated functions with thousands of them take tens of seconds.

`evals/rule-proof/call-sites/oracle-rust.mts <project> <facts> <lsif>` checks the answers against the references of
`rust-analyzer lsif <project>`.

## Engine code model (`engine/src/context/`)

One model of the code that every language fills from its own parse, so rules that judge a design ask one place.
`nitpicker-engine context --language <java|rust|typescript> --out <file> --project <folder> --files <list>
[--packages <file>]` reads the listed
project-relative files (one per line) and writes the header every engine output starts with, then:

- `handBacks`: `{ file, reason: "unparsed", detail }` for a file it cannot read, that the grammar rejects, that imports a module other than `java.base`, that
  nests too deeply or whose path is absolute or leaves the project. Such a file is in no unit, and the package its
  `package` line names (in Rust, the module the file is) gets no `depth` row, so a package is never judged from part
  of its files.
- `language`: the `--language` value: `java`, `rust` or `typescript`, which covers JavaScript (#4771 lists the next
  providers). The members, shapes and visibility below are Java's; the Rust and TypeScript sections say where those
  differ.
- `units`: one entry per file, `{ file, package, types }`. A type is `{ name, kind, line, visibility, data,
supertypes, members }`: `kind` is `class`, `interface`, `enum`, `record`, `annotation` or `module` (Rust and
  TypeScript); `data` is true for
  records, enums, annotations and classes that extend a type named `*Exception`, `*Error` or `*Throwable`;
  `supertypes` holds the simple names of the `extends` and `implements` clauses, without type arguments. Nested
  member types are types of their own, after their owner; local and anonymous classes, lambdas and the bodies of
  enum constants belong to the member or enum that holds them (an enum constant's methods are members of its
  enum). A member is `{ name, kind, line, visibility, parameters, statements, abstract, overrides, entry, shape }`:
  `kind` is `method`, `constructor`, `field` or `initializer`; `parameters` counts a compact record constructor's
  record components; `statements` counts the statements of its body (lambdas and anonymous classes inside it
  included; blocks, empty and labeled statements not), and for a field 1 plus those of its initializer when it has
  one; `overrides` means `@Override`; `entry` means a framework calls it: an annotation whose simple name ends in
  `Mapping` (Spring MVC and GraphQL), or `Scheduled`, `EventListener`, `KafkaListener`, `RabbitListener`,
  `JmsListener`, `SqsListener`, `ExceptionHandler`, `Bean`, or JAX-RS `Path`, `GET`, `POST`, `PUT`, `DELETE`,
  `PATCH`.
- `visibility`: `exported` when code outside the package can use it: a `public` top-level type; a nested type or a
  member of an exported type that is `public` or `protected`, or sits in an interface or annotation and is not
  `private`. `hidden` when `private` or inside a hidden type, `module` otherwise.
- `shape`, where a field means `this.<name>`, or a bare name that a field of the same type declares and no
  parameter shadows:
  - `accessor`: a method with no parameters that returns a field; a method with one parameter that assigns it,
    unchanged, to a field, alone or followed by `return this`; a constructor whose statements only call
    `super(...)`/`this(...)` or assign a field a parameter, a literal, or `new X(...)` of parameters and literals;
    a compact record constructor with no statements.
  - `factory`: one `return new ...`.
  - `pass-through`: one call, on no receiver, `this`, `super` or a field, whose arguments are exactly the member's
    parameters in order, returned or not. A call on a class name or a parameter is a `body`.
  - `constant`: a `static final` field or an interface field.
  - `body`: everything else.
- Rust: a package is a module, named by its crate (`crate::a::b`; `crate[src/bin/x/main]::..` for a second crate
  root), inline modules included, and `#[cfg]` variants of one module are one. Test files and items are left out.
  Structs, enums and unions are `class` types, traits `interface` types, and the free functions and constants of a
  module the members of a `module` type with an empty name. The methods of an `impl` block are members of its type;
  those of `impl Trait for` are `overrides`, and `supertypes` keeps a trait only when one type of the module
  implements it, so a family of implementations adds no interface. `visibility`: `pub` is `exported`, `pub(..)` is
  `module`, none is `hidden`, capped by the type's. `data` marks a struct with fields and no inherent methods, and a
  type that implements `Error`. `entry`: `main`, `extern` functions, and functions or `impl` blocks marked
  `no_mangle`, `export_name`, `proc_macro*`, `wasm_bindgen`, `pymethods`, `pyfunction`, `napi`, `command` or
  `get`, `post`, `put`, `delete`, `patch`. A method that only forwards to a field holding a standard collection
  (`Vec`, `HashMap`, `String`...) is an `accessor`: a newtype, not a layer.
- `depth`: one row per package, `{ package, file, line, files, interfaceMembers, interface, implementation, bodies,
thinBodies, passThroughs, depth, shallow }`.
  - Interface members: members of exported, non-`data` types that are exported, not initializers, not `entry`, of
    shape `body` or `pass-through`, and declared here: an abstract member only when some non-interface type of the
    same package lists its type in `supertypes`; an `@Override` member only when its type lists an interface of
    another package that declares a method of that name and that no type of its own package implements (the
    `service` / `service.impl` split, judged where the code is). Overloads (same type and name) are one member.
    `interface` sums 1 per member plus its widest overload's parameters (fields cost 1).
  - `implementation`: the statements of every member of the package, data types included. `bodies`: methods and
    constructors with a body, of shape `body` or `pass-through`, in non-`data` types; `thinBodies` those of 1
    statement or less; `passThroughs` those of shape `pass-through`.
  - `depth` = `implementation` / `interface`, rounded to 2 places (0 with no interface).
  - `shallow`: 4 or more interface members, `interface` 12 or more, 4 or more bodies, the unrounded depth under 2,
    half the bodies thin and 3 in 10 pass-throughs.
  - `file` is the file of the package with the most interface members (the first by path on a tie), `line` its
    first type with one (1 when none).

### TypeScript in the code model

`src/typescript/context/` reads each file with oxc. A file the parser rejects is handed back and its package gets no
row.

- **Packages.** `--packages` names a JSON file, `[{ "name", "dir", "entries" }]`: the workspace packages inside the
  project, with `dir` and the `entries` files relative to it. A file belongs to the package of the longest `dir` that
  holds it. A package is one unit, named `name`, when one of its entry files has an export; every other file belongs
  to its folder, named with a trailing `/` (`./` for the project root). Node sends the list only for a workspace (two
  or more packages), with the entries `publicEntryGlobs` names, or else the `index` source. A package that declares
  `exports`, `types`, `typings` or `module` and has neither (its entries are build output) is sent as `unmapped`: it
  stays one unit and gets no row, since what it shows is unknown.
- **Visibility.** In a folder, every export of its files is `exported`. In a package, what the entry files export is,
  followed through `export ... from`, `export *` and re-exported imports, resolved as the TypeScript compiler does;
  a re-export that leaves the listed files is not followed, nor is one written with a `package.json` `imports`
  name (`#...`) or the package's own name. `private` and `#` members are `hidden`; `protected`
  ones count as public. CommonJS `module.exports` is not read, so such files export nothing.
- **Types and members.** A class is a `class`; so is an object literal that holds functions. The top-level
  functions and variables of a file are the members of one `module` type with an empty name; its other statements
  are one `initializer`. Interfaces, type aliases, enums and namespaces are left out. `statements` counts an arrow function's
  expression body as 1 plus the statements of the functions inside it. Without interfaces in the model, a member
  with `override` never counts in the interface, and a member that implements an interface without the keyword
  does. `overrides` is the `override` keyword and `entry` is a decorator. A class that extends a
  class named `*Error` or `*Exception` is `data`. Overload signatures are not members.
- **Shapes.** As above, with these differences: a field is `this.<name>` or a name the module binds (an import or a
  top-level declaration) that no parameter hides; a `pass-through` calls such a name, a member of one, `this` or
  `super`, with exactly its parameters, awaited or not; a `factory` returns `new ...` or an object literal; a
  `constant` is a `const` or `readonly` value that is no function. A `readonly` property without a value is a
  `constant`.

For Rust, the same `rust --depth` call also writes `design: { types, callables }`, which `repeated-policy-decision`
reads (`engine/src/rust/design/`). `types` are the enums declared in modules outside test code. `callables` are the
functions with an or-pattern, in a `match` arm or a `matches!`, whose alternatives are all whole variants of one of
those enums, found through the [crate model](#engine-code-model-enginesrccontext). Left out: an arm with a guard, a literal or
constant inside a variant, an arm that does nothing or only panics, code behind `cfg(test)`, a name that does not
resolve or that two declarations share, and matches inside other macros.

For `caller-protocol` (`design/steps.rs`) the same lists also hold the functions that run steps, with their `calls`, the
methods they call (`kind: "method"`, with their `owner`) and the types of the receivers (`kind: "class"`). A step is a call of a method that takes
`&mut self`, or that takes `self` by value on a type that is not `Copy`, and that does not return the type itself (a
builder). The steps of one run are statements of one block on one variable or field: a call as a statement of its own,
with any `?`, `.await`, `.unwrap()` or `.expect(..)` after it. The last step may give a result: the value of a `let`, a
`return` or the end of the block, and that result may be read further (`x.close().total()`). An `if` without an `else`
that holds only steps on the same receiver is an optional step: it neither counts nor ends the run. Between two steps, a
statement ends the run when it uses the receiver or a value it is part of (another field of the same value does not
count), also as `{name}` in a format text; when it holds a `return`, `break`, `continue` or `?`, or a macro other than
the usual printing, formatting, logging and assert ones, which may hide one; or when it carries an attribute. A run of
fewer than three calls is left out, and so are calls on `self`. Steps on an enum of the sources are not reported.

Each call carries its run as `run`. For calls with a run, the rule compares only steps of one run that directly follow
each other, setters included. `published` stays unset, because a method can
be added to a published type without breaking its users.

The Java design facts bundle (`produceDesignFacts`) carries the rows as `depth`, from one `context` call over the
same main files as the design facts (paths normalized as they are written there), for Gradle and Maven alike.
With the engine off or missing, or when the call fails, the list is empty, so `shallow-module` makes no finding and
the other design rules run as before (#4778 adds a notice). For TypeScript the design rules run in the
engine themselves (`engine/src/typescript/structure/typed/model/`) and read the same model over the files whose
declarations they judge.

## State facts (`engine/src/context/state/`)

Each language lowers a method body to the same steps (`Step` in `facts.rs`), and `paths/` follows them. An owner is a class,
enum, record, struct with named fields, or a function that calls `useState`.

- `fields`: `initial` value, `open` with its reason, `shared` when the value itself may be changed by other code. A
  rule reports nothing on an open field.
- `writes`: field, index of the method, line, `value`, `other_instance`, and two lists of conditions: `checks` held
  before the write, `later_checks` are established after it on every path that completes. A condition is
  `subject`, `operator`, `other`, with the branch taken already applied to the operator.
- `value.class`: `true`, `false`, `null`, `literal`, `constant`, `present`, `default`, `derived` (a cheap read of a field
  or a named local: `same`, `copy`, `member`, `length`, `empty`, `compare`), `call`, `changed` (changed in place), `source`
  (a condition operand kept as text) and `opaque`.
- `methods`: `reads` (with `before_write`), own `calls` as `name/arguments`, `always_throws`, and `groups`: the writes
  visible when control leaves by `return`, `throw`, `suspend` or a `call` that may fail. `deferred` methods (lambdas,
  callbacks, nested types) run at a time of their own.
- More than 256 distinct paths in a method, or a loop whose paths do not settle, opens the fields it writes.
- A write through a field's value (`this.table[i] = x`, `this.config.name = x`) is a write of that field with value
  class `changed`. A change made by calling a method on the value only marks the field `shared`, unless the method is
  one of the known mutating names, which list it as `changed`.

In Rust a struct literal that is not lowered (a `static`, a `const`, inside a macro) opens every field, a field a
macro may write is `unrecognised`, a derived `Default` is a write of every field by the method `<default>`, and a field
of a `Cell`, lock or atomic type is `shared`.

Without `--whole-project` only the file that declares a type is read, so a field other files can write is `visible`
and open. A Java superclass name is not resolved. TypeScript `private` is a compile-time promise, so writes through a
cast are not seen. A Rust type with an out-of-line child module is open (`child-module`).

### The whole project (`--whole-project`, Java)

The caller states that `--files` lists every Java source that can write the fields. `--other` lists the files that are
not read (Kotlin, XML and the like), `--published` the files of a public API, and `--classpath`, `--jdk` and the other
Java settings resolve types as in `call-sites`.

- Each access to a field name in any listed file is resolved to the declaring class. A method of another class that
  writes it is listed with its `file`, `deferred`, and never as `construction`.
- A receiver that does not resolve opens every field of that name (`unknown-receiver`), or marks it `shared` when the
  access is not a write. A write in a place that is not lowered, such as a field initializer of another class or a
  local class, opens the field (`unrecognised`).
- A field stays `visible` when a file that was not read names it, or when it is public or protected in a published
  file. A non-private field named in a string literal, or of a class named by a file that uses reflection, is
  `reflective`. A private field is `reflective` when a file that uses reflection names its class, and only the accesses
  of its own file can open it through a receiver that does not resolve.
- The fields of a class that a framework or data binder can fill are `serialized`: parameters of annotated methods, of
  annotated parameters and of types annotated `*Mapper` (with the return types of such methods), type tokens, mapper calls, and, in a project that names a binding
  library, class literals that are passed on; with the classes their fields hold.

Not seen: a library that writes a field by reflection from a name it builds at run time.

### The whole project (`--whole-project`, TypeScript)

The same flag reads the public and protected class fields across `--files`. Components keep their own state: a setter
handed to another file is already `passed-on`.

- A write is listed when the receiver is the class or a subclass: `this` in a subclass, a `const` made with `new`, a
  declared type, an injected `this.member`, or the class name. Imports resolve through relative paths only.
- Types are structural, so any other receiver may hold the class and opens the field of that name
  (`unknown-receiver`), or marks it `shared` when it is not a write and the value leaves. A receiver is excluded only
  when it is an object or array literal, `this` of an unrelated class, `new` of an unrelated class, a static field of
  an unrelated class, or a declared class with a private or protected instance member.
- A write the walk finds but does not list, such as one outside any function, is `unrecognised`, and so is a field a
  subclass declares again.
- A computed write through a receiver of the class, or `Object.assign` onto it, is `reflective`, also for the classes
  it extends and those that extend it. `Object.assign`, `Reflect.set` and `Object.defineProperty` with literal names
  onto any other receiver count as writes of those names.
- A class handed to a call as a value is `serialized`, with the classes it extends. A file that was not read and
  names the field, or `--published`, keeps it `visible`. So do anonymous classes and two classes of one name in a
  file, which are not matched across files.

Not seen: a computed write, or `Object.assign` of names that are not literals, through a receiver that is not known to
be the class.

### The whole project (`--whole-project`, Rust)

The same flag reads the writes of struct fields across `--files`, which lists every Rust source of the project. A field
with a visibility modifier is read in every file, a private one in the files under its module.

- Structs are matched by name. A name that is declared twice, is an enum variant, or takes part in `use .. as` or a
  `type` alias is not matched, and its visible fields stay `visible`.
- A write is listed when the receiver is `self` in an `impl` of the struct, a local or field declared with its type, or
  a struct literal of its name. Any other receiver opens the field (`unknown-receiver`), except one of another matched
  struct that does not implement `Deref`.
- Associated types do not count as aliases. A `::` path that starts with a type name or a generic parameter does not
  resolve.
- A field stays `visible` when a file that was not read names it, or its struct's file is in `--published`. A
  module below the file that is not listed keeps the private fields `child-module`, and so does any out-of-line module
  of a struct that is not matched.

Not seen: writes made by code that a macro generates. A struct of another crate with the same name as a listed one is
taken for it, which can add writes but not hide one.

### Skipped construction checks (`engine/src/context/state/skipped_check.rs`)

A type has a condition on a field only when every constructor that stores the field does so on every path that
completes, and holds each stored value to a condition. So a branch that merely picks a value, or a second constructor
that stores anything unchecked, means there is no condition; a constructor that leaves the field alone does not count.
Null checks, and conditions on a length or another derived value, are left out.

A writer is reported when it stores one of its parameters as it is and uses that parameter for nothing else, calls no
method of its own class and does not always throw, no method of the class tests the field (in a condition, an `assert`
or a call named `check`, `require`, `validate`, `verify` or `ensure`), and something uses it: a caller outside
`src/test`, or an annotation or framework call. Writers in `src/test` are not reported.

Not seen: a writer that overrides or implements a method, a writer in a lambda, and a write to another instance. Java
only.

## Helper index (`engine/src/helpers/`)

`helpers --language java|rust|typescript` answers which functions have the same body, which file may call which, and which code writes a short function out inline. `--findings` prints the proven answers as findings (`helper-copy`, `helper-spelled`) for the proof tool, and `--ask` takes a JSON list of `{from, helper}` to answer for chosen pairs. It is a fact for the reuse rules, not a rule of any preset.

- A row is a function or method (the flags `instance`, `test`, `generated`, `async` and `generator` say which kind). Two functions that start on the same line get no row. Two rows are equal when the canonical near-duplicate tree of parameters and body is equal, with locals numbered, parameters in order and every other name replaced by the declaration it resolves to. A name that no import or declaration resolves is tied to its own module (Rust) or class (Java), so two files never share it by spelling alone.
- `--findings --rules helper-copy` builds rows only for the signatures that two functions with equal tokens have (`rows_of_copies`): an exact group has no other members, and the canonical trees are most of the cost.
- `exact` says the written tokens are equal too. Canonicalisation makes forms such as `var` and `let` or `..` and `..=` equal, so only an exact group gets a `shared` helper. The token key is separate from the tree key because the tree has already dropped those differences.
- Rows with different asserted guard types or different written result types never group. Type names in parameters, results and bounds, and `Self`, are resolved to the declaration they stand for. Forwards, constants, field reads, bodies that return a parameter, `equals`/`hashCode`/`toString`, instance methods and generated code never group.
- `may` is `yes` (with the import), `no` (`not-exported`, `not-visible`, `not-exported-by-package`, `cycle`, `no-dependency`, `test-code`) or `unknown`. An unresolved or aliased import on the way of a possible cycle, a Java module dependency that was not supplied, a Rust module chain that is not open and code behind a `cfg` all give `unknown`.
- Modules come from the `package.json` or `Cargo.toml` above each file, and from the folder before `src/` for Java. `--modules` replaces them with a JSON list of `{name, dir, dependencies, devDependencies, entries, aliases}`.
- Only a helper whose body is one expression is matched inline, and not one with an assignment, a lambda, `await` or `yield`, or one that is `async` or a generator. A match needs every parameter bound. `pure` says the argument can be passed ahead of the body: a name or literal, or a read without calls that the body evaluates unconditionally and before any call. `ordered` says each parameter is read once in declaration order, `fits` that the argument's written type equals the parameter's (`null` when either is not written), and `callers` how many other files call the helper. A finding needs `yes`, every argument `pure`, no `fits` of `false` and two callers.
- `helper-copy` is one finding per group of equal rows in different files that are neither tests or fixtures, generated, wired, platform variants nor `equals`, `hashCode` or `toString`, and that do two operations or reads and hold a literal or a free name. Wired covers decorated, overloaded and `use client` or `use server` code. A TypeScript parameter needs a written type, and a type guard needs a built-in type that its body really checks. JavaScript is never told to call TypeScript, and a file that runs code on import is never a target. It names the row the most others may call without pointing into a layer they do not use: a target in another folder of the same package needs an import that already runs into the target's folder from the caller's folder, not counting files inside the target folder, and, unless the target folder is named `shared`, `common`, `core`, `util`, `utils`, `lib` or `helpers`, none that runs back. Packages with a declared dependency need no such evidence. `--rules helper-copy` skips the inline lookup.
- The presets run `helper-copy` for TypeScript and JavaScript only. The engine also answers it for Java and Rust, where a call can change behaviour in ways the index does not read yet: trait imports, build and example targets, file-level `cfg`, Java source sets and inherited nested types.
- `evals/rule-proof/helper-index/oracle.mts <project> <list> <facts>` checks a TypeScript index against the TypeScript compiler: equal bodies it did not group, and suggested imports that do not compile.

## Local engine builds (`scripts/build-engine/`)

`npm run build:engine` stores host binaries in `<git-common-dir>/nitpicker-engine/binaries/<key>/` and
Cargo artifacts in the sibling `target/`. Linked worktrees share both. The SHA-256 key hashes relative
input paths and file contents from the CI engine action's `SOURCES` patterns, plus the local builder,
Cargo configuration files and `engine/build.rs` when present. It includes platform, architecture,
`rustc -vV`, `cargo -V` and the effective Cargo, Rust and native-compiler environment variables.
The fixed build uses `--release --locked --target <compiler host>`, cross-crate LTO disabled and
16 codegen units; other profile overrides remain part of the key.

The existing file-lock helper serializes misses across keys, so parallel worktrees cannot compile
engines simultaneously through this command. The builder rechecks the key after acquiring the lock
and after compilation. A miss cleans only the engine package before compilation, retaining dependencies;
Cargo freshness alone cannot distinguish worktrees or older-mtime embedded files. A failed build or changed inputs publish nothing. Successful binaries are
copied through temporary files and renamed into the cache and each worktree's release directory;
these are independent copies, using reflinks where supported. The installed `.d` file lists the
current worktree's inputs for the test runner's stale-binary warning. Test setup restores cache hits
only; it does not compile on a miss. CI keeps its existing engine action and cache.

## Analyzer reports (`engine/src/fitted_report/`)

`report-write --in <plan>` writes an analyzer's report to stdout with the bytes the TypeScript runners write. `fitted_report::write` does the same for a caller inside the engine. No runner calls it yet: a command of its own would add a process and a second copy of the findings, so it is for the run's one engine process (#7407, #7425). The plan is one JSON object:

- `analyzer`: the preset's name, used in the note about findings that are left out;
- `limitBytes`: the analyzer output limit, or `null`;
- `findings`: the parts of the findings list, in report order. A part is `{"items": [...]}`, or `{"file": "<path>"}` naming a file with one compact JSON finding per line;
- `sections`: the rest of the report, an object whose members keep their order. It must not hold `findings`: the report starts with them.

Findings and sections are copied as the text they arrive in. `fit.rs` cuts the findings as `shared/report-output/fit-findings.mts` does, with the room `languages/java/adapters/reporting/output-limit/output-limit.mts` keeps for the note, and `pieces.rs` lays out lines as `compactJsonLines` of `shared/values/json/pieces` does. A change to any of these TypeScript files needs the same change here; `engine-report.test.mts` next to `output-limit.mts` compares the two. An object with a lone surrogate in a key is written as it arrived, and rule names are ordered by the root locale.
