# Inside `adapters/`

Part of the [TypeScript strict preset guide](../typescript-strict-preset.md).

- Throw only for unexpected failures, using `Error` subclasses that preserve `cause`. Convert
  library exceptions into domain results at the boundary. `nitpicker/preserve-error-cause` checks
  `Error` and every class whose name ends in `Error`: one thrown in a `catch` is reported unless
  it passes `{ cause: error }` as an option or the caught value itself as an argument (also inside
  an array, as in `new AggregateError([error, closeError], message)`, or through a
  `const cause = error`), whether or not it mentions the caught value (`throw new AppError('range')` and
  `new AppError(String(error))` are both reported).
- `nitpicker/no-silent-catch`: a `catch` must handle the failure. The caught value is swallowed when
  everything it flows into ends in a log:
  - through locals (a cast, a destructuring, `.message`, `String(...)`, a template, a converter such as
    `toError`, a local array or string that is only logged). A list or map the catch did not make itself (one fetched
    from a field or another call) keeps the failure;
  - through a check of its shape (`instanceof Error`, `typeof`, `'message' in error`) whose branches
    only log. A check of any other member (`error.code`, `error.isOperational`) or of its class
    (`instanceof RangeError`) tells failures apart and passes;
  - into a helper that only logs. A helper of the same file or class is judged by its body, one out of
    sight by its name (`log`, `logError`; not `logout` or `logAndExit`). A helper that counts in a
    field, calls a function it was given or is an empty method a subclass may override is not a log.
    A function inside a log call (`console.error(red(String(error)))`) is part of the log, unless its
    name says it sends or records the failure (`captureException`);
  - into any form of a logger: `console`, a receiver with `log` as a word (`this.#logger`, `appLogger`,
    not `dialog`), `logger[level]?.()`, `debug.warn`, a function made by the `debug` package or
    `process.stderr.write`.

  A `catch` that is empty, or only logs, also passes when the statement right after the `try` in the same
  block is a failure answer: a `throw`, `Promise.reject(...)` or `reject(...)`, `process.exit` with a code
  other than 0, a status of 400 or more, or a returned failure call, constant, `...Error` or
  `{ ok: false }`. A default, `null`, a success, or a failure that comes later or under an `if` does not count.

  A `catch` passes when the value is returned, stored or sent on, or when its body (nested functions and
  classes aside) does one of these:
  - throws, or returns a failure result: an object with a value or `ok: false`, a `new` value other than
    an empty collection, a constant, enum member or text that says failure (`EXIT_FAILURE`, `ExitCode.Failure`, `'failed'`; not a name with `default`, `fallback`, `max`, `limit` or `ignore`), or a call named `err`, `error`, `fail*`, `failure`, `left` or `reject*`;
  - records the failure by assigning or updating a variable or member declared outside the `catch`,
    passes a `new <Something>Error(...)` on, or answers with an error response (`.status(`,
    `.sendStatus(`, `process.exit(`, `reject(` and the like) or with UI failure state;
  - recovers with another call: a returned call (`return fromCache(id)`), a call awaited into a local
    that is then returned, or a statement call with no receiver or on `this` (`restart()`). A `get...`
    call counts when it is awaited or returned, unless it only reads a field or a constant (a helper
    of the same file that does, or a plain `config.getFallback()`). Default factories (`defaultText()`, `emptyPage()`,
    `Promise.resolve(null)`), formatters, setters and helpers that only log or count don't count;
  - ends another object's connection or request (`abort`, `destroy`, `terminate`, `close` with
    arguments, but not on `fs` or a type such as `IO`, which close their argument), or calls what always
    throws (`assertNever(...)`; not `signal.throwIfAborted()`, which may do nothing);
  - sits in a retry loop: the last statement of the `try` flips the flag the loop waits for, and the
    catch neither breaks nor returns, and the
    flag is the whole loop condition or is read after the loop, so giving up shows;
  - keeps the failure: `push`, `add` or `set` on a collection named for failures (`failed`, `rejected`,
    `errors`, `invalid`, `skipped`) or of an object that says so (`{ id, ok: false }`);
  - tells a listener: a call named `on...Error`, `on...Failure`, `handle...Error` or the like.

  It also passes when its `try` only parses text the code already holds (`JSON.parse`, `new URL`,
  `new RegExp`, `decodeURIComponent`, `BigInt`, `atob`, `parse...`), perhaps followed by a check or a
  return. Returning `undefined`, `[]`, `{}`, `new Map()` or an object of empty values is a default, not
  handling. Carry the caught value only where something reads it; a field added just so the binding is
  read is slop. A deliberately dropped error needs an exception in the config file.

- `nitpicker/no-log-and-rethrow`: a `catch` must not log the failure at `warn`, `error` or `fatal` level
  (`console.warn|error`, or `.warn|error|fatal(...)` on a logger receiver whose last name is `debug` or has `log` as a word (not `dialog` or `catalog`), awaited or not) and then throw it in a later
  statement of the same block. The log must mention the caught value (the value, a member of it, a template
  or an object property holding it), and the throw must be the value itself or a call or `new` that takes it
  as an argument or as `{ cause: error }`. A throw under an `if`, a loop or a nested function is not matched,
  and `debug`, `trace`, `info` and `log` calls are left alone. Throw with the cause and let the handler that
  deals with it log it once, or log it and handle it here without throwing. One failure is reported once:
  `structured-catch-logging` on the same log call is dropped.
- `nitpicker/no-dev-dependency-in-production` (all production code): a value import (`import`,
  `export ... from`, `import()`, `require`) of a package that package.json lists only under
  `devDependencies` is reported. Move the package to `dependencies` (zod included). Type-only imports
  are not reported. An app a bundler builds (a bundler config or `build` script, and no `main`,
  `module`, `exports` or `bin` in package.json) and test support files (`setupTests.*`,
  `test-utils`, `testing/`, `test-support/`, `__mocks__/`, stories) are skipped. So is a file under `scripts/` when the package's `files` list leaves
  that folder out and no `main`, `module`, `exports` or `bin` points into it. A private package, or one whose `start` or install script runs
  from `scripts/`, is not skipped. Imports of a script from shipped code are not traced. The nearest package.json that lists
  dependencies is used; one that is not a JSON object is reported. Unlisted packages and unused dependencies are reported by the
  `dead-code` analyzer, see [Dependency and repository checks](../usage.md#dependency-and-repository-checks).
- `nitpicker/no-unvalidated-schema-field` (all production code): a schema field that accepts any
  value, and an object schema that keeps unknown keys, in every validation library the preset
  knows. A schema that only checks the shape hands the field on unchecked, and `domain/` then
  re-validates it by hand. Validate the field in the schema (`z.string().trim().min(1)`,
  `z.email()`). The library is known from the import or `require`: a namespace or default import,
  a named (also renamed) import and a destructured `require` all count, and the message names that
  library's own allowed form. For zod: no
  `z.unknown()` or `z.any()` (also with `.optional()`, `.nullable()`, `.default()` and similar
  wrappers, `z.optional(...)`, `z.nullable(...)`, `z.nullish(...)` and `z.readonly(...)`) as a field
  of `z.object`, `z.strictObject` or `z.looseObject`, or of a shape passed to `.extend`,
  `.safeExtend` or `.augment`. `z.array(z.unknown())` or `z.unknown()` as a whole schema, and
  `z.unknown().refine(...)`/`.pipe(...)`, are not reported. The check looks through `z.record`,
  `z.array`, `z.set`, `z.map` and `z.tuple` elements and `.array()` (a `z.record` of
  `z.unknown()` and `z.unknown().array()` as a field are reported) and through a same-file `const`
  (`const anything = z.any()`). `z.custom<T>()` without a check function is a cast, and
  `z.looseObject()`, `.loose()`, `.passthrough()` and `.catchall(z.unknown())` let unknown keys
  through: use `z.object({...})` or `z.strictObject({...})`. The other libraries, with the same
  kind of wrappers, containers and aliases (field forms first, then the object forms):
  - valibot: `v.unknown()`, `v.any()` in `v.object`, `v.strictObject`, `v.looseObject` and
    `v.objectWithRest`; `v.looseObject(...)` and `v.objectWithRest(..., v.unknown())`.
  - yup: `mixed()` without a check argument, `.test(...)`, `.oneOf(...)` or another check, in
    `object({...})` or `.shape({...})`.
  - joi: `Joi.any()` without `.valid(...)`, `.custom(...)` or another check, in `Joi.object({...})`,
    `.keys(...)` or `.append(...)`; `.unknown()`, `.unknown(true)`, `.pattern(key, Joi.any())` and
    `allowUnknown: true` in `.prefs`, `.preferences` or `.options`.
  - typebox: `Type.Unknown()`, `Type.Any()` in `Type.Object`; `additionalProperties: true` (or an
    unchecked schema) on `Type.Object`.
  - io-ts: `t.unknown`, `t.any` in `t.type`, `t.strict` and `t.partial`.
  - superstruct: `unknown()`, `any()` in `object`, `type` and `partial`.
  - runtypes: `Unknown` in `Object`, `Record` (with an object) and `Partial`.
  - valita: `v.unknown()` in `v.object`; `.rest(v.unknown())`.
  - effect: `Schema.Unknown`, `Schema.Any` in `Schema.Struct` (also as the `value` of
    `Schema.Record`); a `Schema.Struct` index signature (a `Schema.Record` or a plain
    `{ key, value }`) whose value is `Schema.Unknown` or `Schema.Any`.
  - arktype: `"unknown"`, `"any"` and their arrays as a property of `type({...})`, nested objects
    included (tuple expressions such as `['string', '=', 'any']` are left alone).
  - ajv: a property schema `{}` or `true` in `properties`, and `additionalProperties: true` or `{}`
    or a `patternProperties` entry of `{}` or `true`, anywhere in the schema (through `items`,
    `allOf`, `anyOf`, `oneOf`, `prefixItems`, `$defs` and `definitions`). The schema is a literal,
    or a same-file `const` (also with `as const` or `satisfies`), passed to `compile`,
    `compileAsync`, `compileParser`, `validate` or `addSchema` of a `new Ajv()`, or of an imported
    or parameter receiver whose name contains `ajv`.
  - class-validator: a class property or `accessor` whose only class-validator decorators are `@Allow()`,
    `@IsOptional()`, `@IsDefined()` or `@ValidateIf()`. class-transformer and `@nestjs/swagger`
    decorators are ignored; any other decorator may validate, so the property is left alone.
  - typia: a property typed `unknown` or `any` (also in an array, a union or a `Record`, `Map`,
    `Set` or `Partial`) in the type argument of a typia call whose name starts with `assert`, `is`,
    `equals` or `validate` (or `create` and one of them), `typia.json` and `typia.http` included,
    through same-file interfaces and type aliases, and through arrays, unions and `Record` values
    of them (`typia.assert<Item[]>`).

  An object form is reported only when it is an explicit choice to keep unknown keys and the
  library also offers an object that drops or rejects them. yup `object()`, io-ts `t.type`,
  superstruct `type`, arktype and `typia.assert` keep unknown keys by default, so reporting that
  default would report almost every schema; prefer the stripping or strict form the library offers
  (`.noUnknown()` or `stripUnknown`, `t.exact`/`t.strict`, `object`/`mask`, `"+": "delete"`,
  `typia.assertEquals`). class-validator leaves unknown keys to the `whitelist` options of the
  validation pipe, which the rule cannot see.

- `nitpicker/no-eager-relation` (all production code): a relation mapped to load on every query of
  the entity. TypeORM and MikroORM `eager: true` on `@ManyToOne`, `@OneToOne`, `@OneToMany` and
  `@ManyToMany` (also imported by namespace or under another name, and through a same-file `const`
  or spread of the options), on an `EntitySchema` relation, and MikroORM's `defineEntity`
  `.eager()`; a Sequelize `defaultScope` that `include`s associations (`Model.init`,
  `sequelize.define`, `addScope('defaultScope', ...)` and sequelize-typescript's `@DefaultScope`).
  Load the relation on the queries that need it: TypeORM `relations` or `leftJoinAndSelect`,
  MikroORM `populate`, a Sequelize `include` on the query or a named scope. A small lookup
  relation that every read needs is the exception. Port of the Java and Kotlin `JpaLazyFetching`.
- `nitpicker/no-many-to-many-cascade-remove` (all production code): a cascade that removes on a
  many-to-many relation (TypeORM `cascade: true`, `'remove'` or `'soft-remove'`; MikroORM
  `Cascade.ALL` or `Cascade.REMOVE`, also through `defineEntity` `.cascade(...)`) deletes the
  related rows that other owners still share. Cascade only `['insert', 'update']` (TypeORM) or
  `[Cascade.PERSIST]` (MikroORM); the join rows already go with the owner. Sequelize is not
  checked: `onDelete: 'CASCADE'` on a `belongsToMany` only removes rows of the through table, which
  is the allowed form. Port of `JpaManyToManyCascade`.
- `nitpicker/no-unordered-query` (all production code; report-only: its findings print as design notes and
  never fail the change, because about one in six is still wrong on public applications): a page of rows, or a nested list, whose
  order the database picks. A query-builder chain (Kysely `selectFrom`, Knex, TypeORM and MikroORM
  `createQueryBuilder`, Drizzle `select().from()`) with `limit`, `offset`, `take` or `skip` and no
  `orderBy`, `addOrderBy` or `orderByRaw` (also when a local builder variable gets the order in
  another statement); the options of Prisma or Drizzle `findMany`, TypeORM `find`/`findAndCount`,
  Sequelize `findAll`/`findAndCountAll` and nested Prisma `include`/Drizzle `with` relations with
  `take`, `skip`, `cursor`, `limit` or `offset` and no `orderBy`/`order`; and SQL text (a `sql`
  tagged template, a string that starts a SELECT, or text a SQL sink takes) with `LIMIT`,
  `OFFSET` or `FETCH` and no `ORDER BY` at the same level. The second form is a list built by
  `array_agg`, `json_agg` or `jsonb_agg` without `ORDER BY` inside, Kysely `fn.jsonAgg` or
  `fn.agg('array_agg', ...)` without `.orderBy(...)`, and `jsonArrayFrom` over a subquery with
  no `orderBy`. A Mongoose `Model.find()` (on a model the file makes with `mongoose.model`) with
  `skip` and no `sort` counts too, and options kept in a `const` are read. The order is
  not asked for when it cannot change the result: `limit(1)` (or `LIMIT 1`) on a query that selects
  only a constant, or only an aggregate such as `count()` or `MAX(...)`, without a `groupBy` or `union`; a query that asks for one row by its `id` or by a unique key of a
  Drizzle table, with any limit and no offset; rows that are only counted or
  tested for presence (`rows.length`, `if (row)`, or `select({ n: count() }).from(...)` around the
  page); rows that are used only after a check that fewer came back than the limit asks for, so
  that they are all there are (`limit(2)` and `rows.length === 1 ? rows[0] : null`, or `limit(MAX + 1)`
  and `if (rows.length > MAX) throw ...`;
  not with `selectDistinctOn`, `distinctOn` or Prisma's `distinct`, which keep one row of each group); and a batch of ids that the same function
  uses up, so that the query no longer finds it: it deletes those rows, or updates a column that
  the filter of the query reads. Rows are followed through `await`, `yield*`, `Promise.all`, `Promise.allSettled` and `Effect.all`, a
  callback that a call runs as its first argument and gives on (`retry(() => query)`,
  `Effect.tryPromise(...)`, but not `map` and the like, a call that gets a second function, or a
  callback that reads page by page with `gt(table.id, after)` or `offset(from)`), and `.pipe(...)` with steps such as
  `Effect.mapError` or `Effect.map`. A single row (`limit(1)`) counts as such a batch only inside a
  `while`, `do` or `for` loop, because elsewhere the other matching rows are never reached. The
  unique keys are read from the table declaration, in the same file or behind an import:
  `.primaryKey()` and `.unique()` on a column, and `primaryKey(...)`, `unique()` and `uniqueIndex()`
  over several. The filter has to compare every column of one key with a value. An index with
  `.where(...)` counts only when the filter repeats that condition (`isNull`, `isNotNull`, `eq` or
  `inArray` with constants, or the same as SQL text), or when it rules out what the index leaves out
  (`ne`, `notInArray`, `<>`, `not in`), and each joined table has to give one row too. `isNull` fixes a column only for a key with
  `nullsNotDistinct()`. A table can be read from an object that lists tables (`schema.users`). A filter that a
  function builds is read when returning it is all the function does; it can be in another file, and
  what the call passes to it counts as if it was written there. A value that a function builds is read
  in the same way. A method is not followed.
  When the filter has a condition (`a ? b : c`, `a && b`), each way it can go has to give one row.
  Rows grouped by columns that the filter fixes are one row too.
  `id` counts as a key unless the declaration states another primary key.
  In Prisma, a list of a relation
  with `take: 1` has one row when its `where` and the parent row fix a unique key; the keys come from
  the schema in a folder above the file. The unique columns of a TypeORM entity are not read. A chain
  that goes through `$call`, `$if`, `modify` or `$dynamic`, or a builder passed to another
  function, is not checked. Order on a unique key, or add a tie-breaker after a non-unique
  one; a nested list that is a set takes an exception. Same rule as Java and Kotlin
  `UnorderedQuery` and Python `unordered-query`.
- `nitpicker/no-unbounded-query-array` (all production code): a runtime array expanded into one
  bound parameter per element: Kysely and Knex `where(column, 'in' | 'not in', array)` (also the
  expression builder `eb(column, 'in', array)`), Knex `whereIn`/`whereNotIn`, TypeORM `In(array)`
  and `whereInIds`, Drizzle `inArray`/`notInArray`, and multi-row inserts (Kysely and Drizzle
  `values(array)`, Knex `insert(array)`, TypeORM `insert(array)`). It also reads placeholders built by
  hand (`` `in (${ids.map(() => '?').join(',')})` ``, also `$1`, `$2`) and TypeORM's
  `where('u.id IN (:...ids)', { ids })`. An empty array is a syntax
  error or a thrown error, and PostgreSQL rejects more than 65,535 parameters in one statement.
  Allowed: the enclosing function reads the array's `length` (or the length of the array it was
  mapped, filtered or copied from), the array is a chunk (`for (const part of chunk(ids, 1000))`,
  also when a variable holds the chunks, a callback of a helper whose name says chunk, batch or
  partition, a method decorated with one, or the keys of a `DataLoader` with a `maxBatchSize`),
  a literal, a choice between literals, an imported constant (`ROLES`) or a fixed-size window
  (`ids.slice(0, 100)`), a list whose elements are an enum or a union of literals, a list from a
  query of the same function with a `limit` or `take` (also the rows of `findAndCount`), a value
  parsed by a zod schema of the same file whose array has `.max(...)` or `.length(...)`, the parameter
  of a function that is not exported and only gets chunks from its callers in the file, a subquery, and one array parameter
  (`` sql`id = any(${ids}::uuid[])` ``). A list put together from parts (`[id, ...ids]`,
  `flag ? ids : []`, or one that grows by `push`, `unshift`, `splice` or a set's `add`) is allowed
  only when every part is, and a list that grows in a loop only when it is a `for...of` loop or a `for`
  loop that counts to a number or a constant (`step < 10`). Inserts are reported only when the value is known to be
  an array (its type, an array annotation, or a `map`/`filter` result). Same rule as Java and
  Kotlin `UnboundedQueryArray` and Python `unbounded-query-array`.
- Untrusted input is parsed once, at the boundary, with a schema library (zod by default). Hand-written
  type guards for external data are not allowed (`nitpicker/no-handwritten-boundary-guard`, in `adapters/`, `shared/` and
  the other layers outside `domain/`): a predicate whose parameter is `unknown`, `any`, `object`,
  `{}` or `Record<string, unknown>`, an `unknown` value narrowed inline with `typeof x ===
'object'` or `'key' in x`, and an overload whose implementation returns `unknown` or `any`. A
  predicate over a union (`(result): result is Ok => result.kind === 'ok'`) is fine, and so is
  `error instanceof Error` (or another class named `...Error` or `...Exception`, such as
  `z.ZodError`) on a caught value, including the checks it narrows: later in the same `&&` chain,
  inside the `if` or `?:` it guards, or after an earlier `if (!(error instanceof Error))` exit
  (`error instanceof Error && 'code' in error`). `instanceof Object` or any other class does not
  count as a guard.
  `JSON.parse(JSON.stringify(value))` as a copy is reported: use `structuredClone(value)`.

## Libraries follow the project

The rules keep their reason (validate at the boundary, keep the caught error on the log call) and
only the library follows the project. Nitpicker reads `dependencies`, `peerDependencies`,
`optionalDependencies` and `devDependencies` (presence, not a vote over files).

- **Where it reads.** The head policy carries the libraries of the head checkout:
  `libraries: { validation, logger, packages }`, where `validation` and `logger` come from the root
  `package.json` and `packages` maps each project-relative directory with a `package.json` (`.` for
  the root; `node_modules` and excluded folders are skipped) to the libraries it declares. A base
  run with its own `nitpicker.config.json` still takes the head's libraries, like the other facts of
  the head checkout, so base and head are checked against the same libraries, and the policy hash
  and cache key include them. The rules that report per file (the boundary guard, `unknown` in
  `domain/`, catch logging) pick, from `packages`, the entry of the directory nearest the file and
  every one above it up to the project root, so a monorepo package that declares valibot is
  checked against valibot; they read no `package.json` while linting. Within the list
  `dependencies` come before `devDependencies`, nearest package first; the first entry names the
  library in messages. The static `as`, `any` and JSDoc-cast messages read the root list only, so
  they name the root's library.
- **Validation library.** Recognised: zod, valibot, yup, joi (and `@hapi/joi`), io-ts, arktype,
  class-validator (with class-transformer), ajv, typebox, superstruct, runtypes, typia, effect
  (`effect`, `@effect/schema`) and valita. With none found the preset names zod.
  `nitpicker/no-handwritten-boundary-guard` accepts a parse of any detected library, matched by
  receiver and method. Calls on a schema built from the library (a value whose chain starts at an
  import or `require` of it) count for the library's parse methods: zod `parse`/`safeParse` and
  the async forms, yup `validate`/`validateSync`/`isValid` and the `At` forms, joi `validate`/
  `validateAsync`, io-ts `decode`, arktype `assert` and calling the schema, ajv `validate` and
  calling a function from `compile`, typebox `Decode`/`Parse` on a compiled type, runtypes `check`/
  `parse`/`assert`/`guard`/`validate`, valita `parse`/`try`. Functions of the library namespace or
  named import count too: valibot `parse`/`safeParse`/`assert`/`is` and `parser(schema)(data)`,
  `Joi.attempt`/`Joi.assert`, typebox `Value.Parse`/`Decode`/`Assert`, superstruct `create`/
  `assert`/`validate`/`mask`/`is`, typia `assert`/`is`/`validate`, effect
  `Schema.decodeUnknownSync(schema)(data)` and the other `decode` forms, class-validator
  `validate`/`validateSync`/`validateOrReject` (with `plainToInstance` in between). The forms
  `const { parse } = schema`, `schema['parse']`, `schema.parse.bind(schema)`, `pipe(data, codec.decode)`,
  casts (`as`, `!`) and `await` around the `JSON.parse` call are followed.
  A receiver the file cannot resolve (imported from your own module, a parameter, `this.schema`,
  a class field) counts for those same methods when type information shows a type declared by the
  library, or, without it, when its text matches `schema`, `codec`, `validat`, `type`, `ajv`,
  `struct` or `parser`. Other calls with the same names (`console.assert`, `form.validate`,
  `Value.Check`, yup `cast`) do not count. The guard and `unknown` messages are grammatical
  per library ("an io-ts codec", "an ajv schema") and the guard messages say how to add an
  exception. `nitpicker/no-unvalidated-schema-field` covers the same libraries, each known from its
  import.
- **Logger.** `nitpicker/structured-catch-logging` is never turned off; it checks the shape each
  detected logger reads. pino, nestjs-pino, pino-http and bunyan take the caught value as
  `logger.<level>({ err: error, ...context }, message)`. winston, log4js, loglevel, consola, tslog,
  roarr and signale take the caught value itself, passed as an argument or as a field of an object
  argument (`logger.error('message', error)`, `logger.error('message', { error })`), not its
  `.message` or a template string. With several loggers any of their shapes passes; with none
  found both shapes pass, since an in-house or framework logger may take either, and only an error
  flattened into text is reported. `nitpicker/no-production-console` and `no-silent-catch` apply to
  every logger.
