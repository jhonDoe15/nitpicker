import type { RuleNote } from '../typed/entry-types.mts';

export const STRUCTURE_NOTES: Readonly<Record<string, RuleNote>> = {
  'unused-prop': [
    'A prop the project declares that no caller passes (a spread of a non-literal passes all).',
    'An option or prop nobody sets is dead surface that every reader has to understand.',
    'Remove the prop, or pass it from a real caller.',
  ],
  'unused-option': [
    'A property of the options parameter of an exported function that no call sets; in Kotlin, a defaulted parameter of a private or internal function that no call names or fills.',
    'An option nobody sets is dead surface that every reader has to understand.',
    'Remove the option, or set it from a real call.',
  ],
  'test-only-export': [
    'An export, module or main class that only tests use (a re-export is not an import).',
    'Code that only tests call is not part of the product, and its tests prove nothing about it.',
    'Remove `export` or make the declaration private, move a test-only module to a test-support folder, or use it from production code.',
  ],
  'shared-used-by-one-feature': [
    'A module under a shared root that exactly one feature reaches and nothing else uses.',
    '`shared` is for code several features use; code with one user belongs with it.',
    'Move the module into the feature that uses it.',
  ],
  'feature-internal-import': [
    'A production module outside a feature that imports a module behind the public face of that feature.',
    'A feature that others reach into cannot change its internals without breaking them.',
    "Import the feature's public face (its index file, package `__init__` or Rust root module), or export what you need from it.",
  ],
  'shared-imports-feature': [
    'A production module under a shared root that imports a feature module.',
    'Shared code that depends on one feature ties every other feature to it.',
    'Move the code into the feature, or move what it needs from the feature into the shared root.',
  ],
  'feature-cycle': [
    'A runtime import between two features that closes a cycle of features.',
    'Features that depend on each other cannot be understood, changed or removed one at a time.',
    'Break the cycle: move the shared part to a shared root, or invert one dependency through an interface.',
  ],
  'duplicate-definition': [
    'A used literal constant, function or type with the same name and text in two modules of a package.',
    'Two copies of one definition drift apart.',
    'Define it once in one module and import it where it is used.',
  ],
  'sibling-copy-edit': [
    'A function or class edited so that it drifts from its same-named copy in another module while that copy is left unedited.',
    'Editing one of two near-identical copies leaves the other with the old bug.',
    'Edit the copy as well, or merge the copies into one.',
  ],
  'near-duplicate': [
    'Two functions proved to be copies from their syntax trees: the same apart from renamed locals, apart from up to four values or types, sharing a run of statements, or the same logic written another way.',
    'A copy keeps a second place to fix every bug and grows apart from the first; agents copy a function and change one literal more often than they extract one.',
    'Extract one function, with the differing values as parameters, and call it from both places. Where the copies differ in a type that cannot be passed as a value (a TypeScript or Python annotation, or any type in Rust, Java, Kotlin or Go), use a type parameter or a shared trait or supertype. Java and Kotlin overloads that differ only in primitive, boxed or generic types, and Go functions that differ only in the number type, are a type-specialized family and are not reported.',
  ],
  'decided-condition': [
    'A condition that the guards before it in the same function already decide: always true (a redundant check) or always false (dead code).',
    'The same holds for a coercion of the tested value inside the branch the test decides (`x ? Boolean(x) : d`, `bool(x)` under `if x:`): it is always true there, so either the coercion or the test is wrong.',
    'The dead case is often a real bug: the branch the author meant to run never can.',
    'Remove the check, or fix the condition that was meant. The message names the guard that decides it.',
  ],
  'shorter-condition': [
    'A condition with an exactly equivalent form that has fewer operands: an operand that a later one implies, two operands that merge (complement, absorption, adjacent or overlapping ranges).',
    'The longer condition says the same thing twice; agents repeat range checks and guards more than people do.',
    'Write the printed shorter form. The message prints it from the original operands, in order, and names the operand that makes the other redundant.',
  ],
  'duplicate-branch': [
    'Two arms of one branch (an `if` chain, a ternary, a `switch`, a `select` or a `when`) with the same body; report-only, the same statements at the start or end of every arm, adjacent guards that end in a jump with one body (one `a || b`), and a nested `if`/`else` that repeats the outer `else` (one `a && b`).',
    'Equal arms are a copy-paste left-over: either the condition is pointless or one arm was meant to differ.',
    'Merge the arms (their conditions or labels into one), or change the arm that was meant to differ; move shared statements before or after the branch.',
  ],
  'result-slip': [
    'A comparison that cannot test what it was written for: a sign-only result (`compareTo`, `localeCompare`) compared with a value other than 0, or an index search tested with `> 0`.',
    'A comparator may return any positive or negative number, and `indexOf(x) > 0` skips a match at position 0; both pass most tests and fail on the first unlucky input.',
    'Compare the result with 0, or test `>= 0` (or use a containment check).',
  ],
  'integer-slip': [
    'Integer arithmetic that gives the wrong answer for some inputs a solver can name: a difference compared with 0 or returned from a comparator (it overflows), `Math.abs` of a value that can be the smallest integer used as an index or bucket, and a remainder compared with a positive value on a value that can be negative (Kotlin).',
    'These pass tests on small numbers and fail on a large or negative input, with a wrong order, a negative index or a missed match.',
    'Compare the operands (`Integer.compare`), use `Math.floorMod`, or compare the remainder with 0.',
  ],
  'exported-name-collision': [
    'Two different exports with one name, imported by the same module, which keeps the name for one of them.',
    'Two things with one name make an import ambiguous to read.',
    'Rename one of the exports.',
  ],
  'redefined-library-component': [
    'A component named like one the project already renders from a dependency.',
    'A second copy of a library component diverges from the real one.',
    "Use the library's component.",
  ],
  'new-icon-asset': [
    'A new icon-sized `.svg` file while an icon package is a dependency.',
    'Icons from one package look consistent; one-off files pile up.',
    'Use an icon from the icon package instead of adding a file.',
  ],
  'component-story-missing': [
    'A component file without a story, in a package that has Storybook.',
    'When most components have a story, a component without one is an oversight.',
    'Add a story for the component. The rule is enforced only when more than half of the component files have one.',
  ],
  'javascript-in-typescript-project': [
    'A `.js`, `.mjs`, `.cjs` or `.jsx` file in a project that has a `tsconfig.json`.',
    'JavaScript in a TypeScript project has no type checking.',
    'Write the file as `.ts` or `.tsx`.',
  ],
  'committed-env-file': [
    'A committed `.env` file with secret-looking values (templates, secret-manager references and placeholders are fine).',
    'An env file with real secrets leaks them to everyone with repository access.',
    'Remove the file from version control, ignore it, and commit a `.env.example` template.',
  ],
  'committed-private-key': [
    'A committed private key: a key file, or any text file holding a private-key block (test and fixture folders are skipped).',
    'A key in git is a leaked key.',
    'Remove the key from the repository, rotate it, and load it from a secret store or the environment.',
  ],
  'committed-binary': [
    'A committed archive or compiled binary (`gradle-wrapper.jar`, a tarball that a package.json dependency spec names and fixtures in test folders are allowed).',
    'Binaries bloat the history, cannot be reviewed and go stale.',
    'Remove the file; fetch or build it in the build instead.',
  ],
  'large-file': [
    'A committed file larger than the limit (lockfiles are exempt).',
    'Large files bloat every clone for ever.',
    'Keep large data outside the repository (artifact storage, Git LFS).',
  ],
  'committed-build-output': [
    'A committed build output folder (`dist`, `build`, `out`, `coverage` or `target` next to a project manifest; `.next`, `.nuxt`, `storybook-static`, `.turbo` or `.parcel-cache` anywhere).',
    'Build output is generated, so committing it creates noise and merge conflicts.',
    'Remove the folder from version control and add it to `.gitignore`.',
  ],
  'committed-minified-bundle': [
    'A tracked `.js`, `.mjs`, `.cjs` or `.ts` file of at least 20 KB that looks minified (an average line over 500 characters, or one line holding over 90% of the bytes), outside build output, `node_modules`, vendored and test folders.',
    'Analyzers treat a minified bundle as code: it slows every run by orders of magnitude and produces findings nobody can act on.',
    'Move the file out of the source root, load it as a dependency, or exclude it in the layout.',
  ],
  'migration-order': [
    'A migration the change adds that sorts before the newest migration on the base branch, or an Alembic or Django migration that forks the history.',
    'A database that already ran the newer migration skips the older one or refuses to start.',
    'Create the migration again with a current version, or point it at the latest migration.',
  ],
  'migration-hardcoded-name': [
    'A migration that names the `public` schema, a database or an owner role.',
    'Another install keeps its tables in another schema, or has another database name or roles.',
    'Leave the schema out, target the current database, and leave out the owner or use `CURRENT_USER`.',
  ],
  'migration-changed': [
    'A migration the base branch already has, edited, renamed or deleted by the change.',
    'A database that ran it keeps the old result or refuses to start, while a new database gets the new one.',
    'Restore the file and add a new migration.',
  ],
  'migration-not-null': [
    'A new migration that adds a `NOT NULL` column with no value for existing rows.',
    'It passes on an empty test database and fails on deploy as soon as the table has a row.',
    'Give the column a `DEFAULT`, or add it nullable, fill it and then set `NOT NULL`.',
  ],
  'test-asserts-a-mock': [
    'A Java test whose every assertion reads what a mock returns.',
    'The mock answers from its stubbing or its defaults, so the test passes whatever the code under test does.',
    'Assert what production code returned or changed; mock only its collaborators.',
  ],
  'foreign-key-index': [
    'A foreign key a migration (SQL, Liquibase or Alembic) or an sqlc schema file adds, or a Prisma relation, with no index that starts with its columns, in a project that does not use MySQL or MariaDB.',
    'PostgreSQL does not index a foreign-key column by itself, so deleting a referenced row and every join or lookup by the column scan the whole table.',
    'Create an index that starts with the foreign-key columns in a migration (or `@@index` in the Prisma schema); a composite index counts when the columns come first.',
  ],
  'start-schema-push': [
    'A `start`, `prestart`, `serve` or `start:*` script (not `start:dev`, `start:local`, `start:watch`, `start:debug` or `start:test`) in `package.json`, or a script it runs, that pushes the ORM schema (`prisma db push`, `prisma migrate dev`, `drizzle-kit push`, `typeorm schema:sync`, `mikro-orm schema:update`).',
    'A schema push changes the database on every start without a migration, so a deploy can drop columns and their data.',
    'Apply migrations in the deploy step (`prisma migrate deploy`, `drizzle-kit migrate`, `typeorm migration:run`) and keep schema pushes for local development scripts.',
  ],
  'musl-default-allocator': [
    "A Rust binary crate that runs work on several threads (`rayon`, `threadpool`, `tokio` with the multi-thread runtime, or `std::thread` in its own or its path dependencies' sources) and is built for a `*-musl` target, with no `#[global_allocator]` for that target.",
    "musl's allocator takes one lock for every allocation, so threads that allocate queue behind each other: a lint run took 13.4 s on the musl build against 1.3 s on the glibc build of the same code.",
    'Declare a global allocator that scales across threads for the musl target (`#[cfg(target_env = "musl")] #[global_allocator] static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;`). An exception fits when the binary is single-threaded in practice or does not allocate on its hot path.',
  ],
  'lint-check-suppressed-everywhere': [
    "A Checkstyle `<suppress>` that matches every file (no `lines` or `columns`) for a module the project's Checkstyle configuration enables, or a PMD ruleset that includes a rule and excludes every file or sets `violationSuppressRegex` to `.*`.",
    'The check still runs on every file and can never report anything, so it only costs time.',
    'Remove the module from the configuration instead of filtering its output.',
  ],
  'pmd-xpath-rule-mistake': [
    'A project-owned PMD XPath rule that names an element the PMD 7 Java tree has no node type for (it selects nothing), scans from the document root inside a predicate (a `//X` path or `ancestor::CompilationUnit//` in `[...]`; a cheap `/CompilationUnit/X` child path is not reported), or applies a single-item function or `eq`/`ne` to an unguarded `FormalParameters/FormalParameter`, `ArgumentList/*`, `ClassBody/*` or `Block/*` path.',
    'A root scan inside a predicate is evaluated again for every candidate node; a single-item function over several nodes is a type error, so PMD skips the rule for that file without failing the build.',
    'Bind the nodes once or walk from the candidate; pick one node with `[1]`, guard with `count(...) = 1`, or compare with `=`.',
  ],
  'unused-dependency': [
    'A dependency in `package.json` that nothing imports or runs.',
    'Unused dependencies add install time and attack surface.',
    'Remove it from `package.json`.',
  ],
  'unlisted-dependency': [
    'An import of a package that `package.json` does not list.',
    'An unlisted package works only by accident of what else is installed.',
    'Add the package to the right dependencies of `package.json`.',
  ],
  'unresolved-import': [
    'An import that resolves to no file and no package.',
    'It fails when the code runs.',
    'Fix the path, or install the package and list it in `package.json`.',
  ],
  'mutable-state-escape': [
    'A caller in another module that changes (push, add, put, an element assignment) a private mutable field of a class through the value an exported member of that class returned.',
    'An owner that hands out its own mutable state no longer controls it, so its rules can be broken from anywhere.',
    'Return a copy or a read-only view, or add an operation to the owner that makes the change.',
  ],
  'context-threading': [
    'A parameter of a project type with 5 or more fields passed whole through 2 or more callables, one in another module, that together read one field of it.',
    'Passing a whole context for one of its fields makes every caller build all of it and hides what the code really needs.',
    'Pass only that field, or a narrower type that has it.',
  ],
  'caller-protocol': [
    'The same 3 or more steps on one value of a project class, repeated by 3 or more callables in 2 or more modules.',
    'A sequence every caller has to repeat is knowledge the class should own; each copy can get the order or the cleanup wrong.',
    'Give the class one operation that runs the steps, and call that.',
  ],
  'protocol-contract': [
    'A call that breaks a lifecycle the project lists in `protocols`: an `open` member without a `close` member on every exit, or a listed step before `open`.',
    'A resource used out of order or left open leaks or fails at run time.',
    'Call the steps in the listed order and close on every exit, for example in a `finally` block.',
  ],
  'forwarding-chain': [
    'Two or more forwarding hops in a row, each into another module, that pass the same parameters in order and return the result unchanged, with the same parameter and return types.',
    'Layers that only forward add indirection without hiding anything, so every reader has to follow them to find the code that works.',
    'Call the last function directly, or give the middle layers work of their own.',
  ],
  'disjoint-consumer-groups': [
    'The exported members of one class, used from other modules, that split into 2 or more groups that no caller module uses together, that share no field or helper, that each use a field and that each have 2 or more members calling other project code.',
    'A class that serves unrelated groups of callers with separate state is several classes in one, so a change for one group touches the others.',
    'Split the class along the groups.',
  ],
  'data-clump': [
    'The same 3 or more typed parameters (names and types) in 3 or more exported functions of 2 or more modules.',
    'Values that always travel together are a concept with no type, so their rules are checked in many places or nowhere.',
    'Give them one value type that owns their rules, and pass that instead.',
  ],
  'repeated-policy-decision': [
    'Two decisions in different modules over the same enum or field that group its constants the same way, with an arm covering 2 or more constants.',
    'A grouping repeated in several places is a rule of its own; a new constant has to be added to every copy.',
    'Give the type one function that answers the question, and call it from each place.',
  ],
  'field-limit-mismatch': [
    'A bounded string column (`VARCHAR(n)` in a schema or migration, `@Column(length = n)`, Prisma `@db.VarChar(n)`, TypeORM, Drizzle, SQLAlchemy, GORM `size:n`) whose field is bound from a request with no validation bound at or below `n`; a validation bound or pattern (`@Size`, `@Pattern`, `@Digits`, zod, class-validator, pydantic, Go `validate` tags) that admits more than the column holds; or an OpenAPI or JSON Schema `maxLength`, `minLength` or `maximum` that differs from the validation of the same field. A generated DTO counts the spec as its validation.',
    'Input that passes validation then fails at the database as a 500 instead of a 400, or the published contract accepts values the server rejects. Fields are matched by entity or table name and field name; enum fields and columns with no source declaration are skipped; a column wider than its validation is never reported.',
    'Give the field a validation bound equal to the column width (`@Size(max = 30)`, `.max(30)`, `Field(max_length=30)`, `validate:"max=30"`) and make the spec state the same bounds; only fields whose limits changed are reported on a change.',
  ],
  'parallel-modules': [
    'Three or more production modules in different folders that share four or more top-level parts, two of them functions or classes: types and constants with the same tokens and functions of one name with at least 65% of the same tokens in any order, once the words of each module path are left out of the names (`goProbe` in `go/`, `pythonProbe` in `python/`).',
    'One module written again for each case, with reordered statements or renamed helpers, drifts copy by copy, and the near-duplicate check, which compares one pair of functions at a time, does not see the family.',
    'Keep one module with the shared parts, and pass it the parts that differ.',
  ],
  'repeated-format': [
    'One regex with the same pattern and flags written in two or more production files of one package, when the pattern states a format.',
    'A format written twice drifts: one copy learns a new case and the other does not.',
    'Define the regex once and import it. Share the source text of a global or sticky JavaScript regex, not one instance.',
  ],
  'restated-list': [
    'A TypeScript union that writes out the strings of a constant array, `Set` or string enum, or a Java string list that writes out the constants of an enum, when one file can see the other.',
    'A value added to one of the two is silently missing from the other.',
    'Derive one from the other: `type Role = (typeof ROLES)[number]`, or build the Java list from `values()`.',
  ],
  'repeated-condition': [
    'One condition on a type of the project, such as `loan.isClosed() || loan.isOverpaid()`, written in several Java files.',
    'It is a decision about the type; when the decision changes, a copy is missed.',
    'Give the type one method that answers it and call that.',
  ],
  'repeated-conversion': [
    'A Java type built from another field by field where a method already converts one to the other the same way.',
    'A field added later reaches one of the two and is missing from the other.',
    'Call the converter.',
  ],
  'restated-schema': [
    'A TypeScript interface or object type that writes out, field by field, what a zod schema of the same name and package already infers.',
    'A field added to one of the two is missing from the other, and an added optional field does not stop the build.',
    'Declare the type from the schema: `type User = z.infer<typeof userSchema>`.',
  ],
  'helper-copy': [
    'A small function written again under another name or in another package, with the same body, parameter types and free names as one it can call.',
    'A fix or a new case reaches one copy and not the others.',
    'Delete the copy and call the named function.',
  ],
  'second-library': [
    'A file that imports a second library for a job that another library of the package does in more files, such as Day.js beside date-fns.',
    'Every reader has to know both, and the same helper gets written once for each.',
    'Use the library most files already use. Adapters and files that import both are not reported.',
  ],
  'list-item-fetch': [
    'A list over runtime data whose rendered component, or a component or hook below it, asks TanStack Query or SWR for data keyed by the entry.',
    'A list of 100 rows sends 100 requests, and the list and the fetch are usually in different files, so neither looks wrong.',
    'Fetch the data for all entries in one request above the list, or return it with the list, and pass it down.',
  ],
  'repeated-key-table': [
    'A top-level constant object literal, or an object literal directly inside one, whose values are all of one kind and whose keys are all but one or two of a key set that the tables of four or more other modules spell out in full.',
    'A closed set of names kept by hand as the keys of many tables means every new name has to be added to each table, and a missed one fails without an error.',
    'Keep the names in one registry and derive the tables from it, or type the table as `Record<Name, ...>` over a union of the names so that the compiler finds a missing key.',
  ],
  'pass-through-module': [
    'A class or module whose 3 or more public functions each pass their parameters unchanged to one and the same project collaborator and return the result, while other production code already calls those functions of the collaborator directly. Left alone: a type with a supertype or a subtype, an annotation or decorator, `@deprecated`, state, static members, wiring or private members of its own, a different generic signature, a module nothing imports, and a layer between a web controller and a repository.',
    'A layer that adds nothing has to be read, followed and changed with what it wraps.',
    'Call the collaborator directly, or give the layer something to own.',
  ],
  'repeated-caller-step': [
    'A function whose callers all finish its work the same way (TypeScript and JavaScript): 3 or more calls in 2 or more files, and each one only falls back to the same constant (`safePath(url) ?? "/"`) or only hands the result to the same project function (`remembered(parse(text))`). Judged only when every caller is known. Left out: a fallback to `null` or `undefined`, a second function that mostly serves others or gives nothing back, a second function that also takes a value of the caller, a step that some path skips (an `if`, a `try`, an earlier `return`), a kept result used in another loop or function, published exports.',
    'Each caller has to know the second step, and the one that forgets it is a bug.',
    'Do the step inside the function and return the finished result.',
  ],
  'unread-result-field': [
    'A field of the object a function or hook returns that none of its callers reads (TypeScript and JavaScript). Judged only when every caller is known and only reads fields. Left out: a written return type, returned objects with different fields, a spread, an object whose own methods use `this`, a result that is stored, passed on whole or taken with a rest pattern, a field a test reads, callers in Vue, Svelte, Astro and MDX files, published exports.',
    'The field is part of what every caller has to understand, and the code that fills it is kept alive for nobody.',
    'Remove the field and what only it needs. When it reports a failure, consider reading it instead.',
  ],
  'needless-parameter': [
    'A parameter that no caller chooses (TypeScript and JavaScript): an optional one that no call passes, or one that gets the same constant at every call while the body branches on it. Judged only when every caller is known and there are two calls or more. Left out: functions held by a typed constant, published exports, spread arguments, destructured parameters.',
    'Every caller and reader pays for a parameter, and the branches it guards are code that never runs.',
    'Remove the parameter and fold what it always is into the body.',
  ],
  'shallow-module': [
    'A package (in Rust, a module with its `pub` items) whose exported interface (4 or more members, a cost of 12 or more counting one per member and one per parameter, overloads once) has under 2 statements of implementation behind each unit of cost, with 4 or more method, function and constructor bodies of which half are one statement or less and 3 in 10 pass their parameters on unchanged. Overrides, accessors, value factories, constants, data types, framework entry points (request mappings, listeners, `@Bean` methods) and abstract members that the package does not implement are left out; an override counts where it implements an interface of another package that nobody implements there. In Rust an `impl Trait for` block is an override, functions that are `main`, `extern` or exported by an attribute (`#[no_mangle]`, `wasm_bindgen`, routes and the like) are entry points, a method that forwards to a wrapped standard collection is an accessor, and test code is left out. In TypeScript and JavaScript a package is a workspace package whose entry files export something (its interface is what they export, through its own re-exports), and otherwise a folder (its interface is what its files export); decorated methods are entry points, `override` members never count, and CommonJS exports are not read.',
    'A module is worth its interface when it hides more than it asks callers to learn. A layer that repeats the interface below it makes every reader learn two interfaces for one piece of work.',
    'Merge the layer into the one it forwards to, or move the work its callers do around these calls behind it.',
  ],
};
