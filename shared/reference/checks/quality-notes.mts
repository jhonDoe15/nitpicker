import type { RuleNote } from '../typed/entry-types.mts';

export const QUALITY_NOTES: Readonly<Record<string, RuleNote>> = {
  'co-change': [
    'Two folders of production code that changed together in most of the commits of the less-changed one, which the history check reads when `history.coChange` is on.',
    'Folders that keep changing together usually share knowledge that has no single owner, so every change has to touch both.',
    undefined,
  ],
  'undefined-client-env': [
    'A read of an environment variable, in code that the browser runs, that the bundler leaves undefined: a name without the public prefix, or in Next.js a public name that is not spelled out as `process.env.NEXT_PUBLIC_NAME`.',
    'The build passes and the server renders the right value; only the browser gets `undefined`, often through a shared module that a client component imports.',
    'Read a private value on the server and pass on what the browser needs. Spell a public one out as `process.env.NEXT_PUBLIC_NAME`, or give the name the public prefix when its value may be public.',
  ],
  'request-without-route': [
    'A request from a Next.js app to an address of its own that no route serves, or with a method that the route file does not export.',
    'The request always fails, with 404 or 405. The compiler sees only a string, so nobody notices until a user clicks the button.',
    'Correct the address or the method, or add the route or the handler.',
  ],
  'server-action-without-auth': [
    "A Next.js server action (an exported function of a `'use server'` module) that updates or deletes the record whose id it is given and never asks who is signed in, in an app where most writing actions do ask.",
    'Next.js gives every action that browser code imports a public address. A protected page around the button does not protect it, so anyone can change or delete the record of someone else.',
    'Check who is signed in first, as the other actions do, and check that this user may change this record, for example with the user id in the `where`.',
  ],
  'payment-amount-from-request': [
    'A server handler that charges an amount it took from the request, for something the request shows is bought, without comparing it with a price the server knows.',
    'Anyone can edit a request before it is sent, so the buyer chooses what they pay. The page that shows the right price does not protect the payment.',
    'Read the price from what the server stores for the item, or compare the requested amount with it before the payment is created.',
  ],
  'lost-update': [
    'A stored number that the code reads, adds to or subtracts from, and writes back, where no lock, version or transaction level of the database in use stops a second request from doing the same in between.',
    'Both requests start from the same number, so one of the two changes is lost: money, stock, a quota or a count of failed sign-ins. Tests send one request at a time and never show it.',
    'Let the database do the sum (`{ increment: n }`, `$inc`, `balance = balance - ?`), or lock the row in a transaction before reading it, or compare a version or the old number in the write.',
  ],
  'stored-secret-in-response': [
    'A stored record that goes to the client with its password hash, reset token, second-factor secret or refresh token still in it: the query did not leave the column out, and nothing on the way to the answer removes it.',
    'The page shows only the name, so nobody notices, but everyone who opens the network tab can read the rest. A hash can be cracked and a reset token takes over the account.',
    'Leave the column out of the query (`omit`, `columns`, `select`, `attributes`), or send only the fields that the client needs.',
  ],
  'row-change-without-effect': [
    'A change to a Mongoose document or a Sequelize instance that the library drops: `delete user.password`, or `user.token = token` where the schema has no `token`.',
    'The row is a wrapper that keeps the data inside, so the password is still sent and the token is neither sent nor saved, and nothing fails.',
    'Change a plain copy, such as `user.toObject()` or `user.toJSON()`, or add the field to the schema.',
  ],
  'unverified-token-trusted': [
    'A token the caller sends that is only decoded, never verified, and then says who the caller is or what they may do.',
    'Decoding reads a token without looking at its signature, so anyone can write one with any user id or role. Everything works in tests, because real tokens decode too.',
    'Verify the token with the key of whoever signed it, such as `verify` of `jsonwebtoken` or `jwtVerify` of `jose`, and use only what the check returns.',
  ],
  'query-outside-transaction': [
    'A query inside a database transaction that runs on the outer client: on another connection, outside the transaction.',
    'The types are the same, so it compiles and works in tests. When the transaction rolls back the write stays, and a read misses the rows written before it or waits for their lock.',
    'Run the query on the transaction: call it on the callback parameter, or pass `transaction` in its Sequelize options, and hand it to the functions called there.',
  ],
  'stale-prop-copy': [
    'A component that keeps the first value of a prop (in `useState`, a form library or `defaultValue`), rendered without a `key` where its parent can hand it another record while it stays on screen, such as an edit form beside a list of records.',
    'React and the form libraries read a starting value once, so the form goes on showing the first record, and saving it can write the first record over the second.',
    'Give the component a `key` that changes with the record, such as its id, or read the prop instead of a copy.',
  ],
  'no-imported-state-change': [
    'A function that changes an object, array or class that another module exports, such as `settings.verbose = true` or `languages.sort()` on an imported list.',
    'Every module that uses the value now depends on who ran first, and nothing in the module that owns it shows that others change it.',
    'Let the owning module change it through a function it exports, or work on a copy.',
  ],
  'lossy-json-type': [
    'A value read from JSON that is given a type with a `Date`, `Map`, `Set` or other thing JSON cannot hold in it, and is then used as one.',
    'JSON has no such values: the date arrives as a string and the map as a plain object, so the first `getTime()` or `has()` throws although the types are right.',
    'Convert the member where the value is read, such as `{ ...raw, at: new Date(raw.at) }`, or declare what JSON holds.',
  ],
  'failed-read-as-empty': [
    'A read whose failure becomes `[]`, `null` or another empty value, where the code then acts as if nothing had been found.',
    'Nobody can tell "there is nothing" from "I could not look": the user reads that all devices are signed out while no session was removed, a second row is made, or the stored settings are replaced by one new entry.',
    'Let the failure through, stop with an answer that says it failed, or return a result that tells "none" from "could not load". A log line alone does not change what happens next.',
  ],
  'rescanned-stream-text': [
    'A message that arrives in chunks and is searched, copied or parsed again from its start for every chunk.',
    'The work grows with the square of the length, so one long message blocks the event loop for seconds.',
    'Search only the new chunk for the end of the message, keep the parts in a list and join them once.',
  ],
  'work-outlives-timeout': [
    'Work that the code stops waiting for after a time limit (`Promise.race` with a timer, `p-timeout`, a `withTimeout` helper) and that then does harm: it runs a second time beside the first, uses a connection or lock that was given back, takes a connection or lock that nobody gives back, or goes on asking a paid model.',
    'A timeout only ends the waiting. The mail that is sent again arrives twice, and each connection that comes too late is missing from its pool until the pool is empty.',
    'Stop the work: hand it an `AbortSignal` that the timeout aborts and check it before each step, use the time limit of the client itself, give each try the same idempotency key, or wait for the work before its connection or lock goes back.',
  ],
  'hidden-job-failure': [
    'A consumer of a queue that hides the failure of its own work, by logging it, dropping it or returning it as a result, and then settles the message as done.',
    'The queue takes that as success, so the job is never tried again and never shows up as failed or in a dead-letter queue: the email, payment or index update is lost.',
    'Let the error reach the queue: throw it again, or use the way of that library to fail or dead-letter a message without repeating it.',
  ],
  'unchanged-search-in-loop': [
    'A function that searches a graph or tree, such as everything below a folder, called on every turn of a loop with inputs that the loop never changes.',
    'Every turn walks the same graph to the same answer, so the time grows with the size of the graph times the length of the loop.',
    'Call the search once before the loop, keep its answer in a variable and read that in the loop.',
  ],
  'overwritten-optional-spread': [
    'Two optional spreads in one object that set the same key to two halves of one condition, such as `...(from && { at: { gte: from } })` before `...(to && { at: { lte: to } })`.',
    'An object holds one value for each key, so when both are given the second replaces the first without an error, and the query answers with more than was asked for.',
    'Put both halves into one value: `...((from || to) && { at: { ...(from && { gte: from }), ...(to && { lte: to }) } })`; two lists go into one `$and` or `AND` list, each as an item of its own.',
  ],
  'overwritten-merge': [
    'A key whose value is made from `options.key`, such as merged headers, followed by `...options` in the same object or element.',
    'The spread sets the key again with the value of the caller alone, so what was merged in, such as a token or a class name, is gone only for callers that pass the key.',
    'Move the key after the spread, so that defaults before the spread can still be replaced.',
  ],
  'skipped-request-validation': [
    'class-validator rules on a class that a NestJS handler takes, which never run: the field that holds the class has no `@ValidateNested` or no `@Type`, the handler takes a list of the class or a type such as `Partial<Item>` that the compiled code does not keep, or no `ValidationPipe` reaches the handler or the message. A websocket handler is reported only below NestJS 12.',
    'The decorators read as if the input were checked, while a request with wrong values in it reaches the service.',
    'Write `@ValidateNested()` and `@Type(() => Item)` on the field, read a list with `new ParseArrayPipe({ items: Item })`, and register the pipe with `app.useGlobalPipes(new ValidationPipe())`.',
  ],
  'unrounded-cents': [
    'A price multiplied by 100 and cut off with `Math.floor`, `parseInt` or `| 0`, or sent, stored or compared as cents without `Math.round`.',
    '`19.99 * 100` is `1998.9999999999998`, so the customer pays a cent less, the payment service refuses the request, or a paid order looks unpaid, for some prices only.',
    'Round the product: `Math.round(price * 100)`, or keep prices in whole cents or a decimal type.',
  ],
  'skipped-month': [
    'A date moved by months with `setMonth(getMonth() + 1)` or `new Date(y, m + 1, d)` that can start on the 29th, 30th or 31st.',
    'The extra days carry over, so one month after 31 January is 3 March: a chart names a month twice and leaves one out, and a due date jumps past the end of February.',
    'Set the day first, `date.setDate(1)`, or go back to the last day with `date.setDate(0)` when the day has changed.',
  ],
  'ignored-falsy-value': [
    'A `0`, `false` or empty text from a caller that `if (body.stock)`, `body.price || row.price` or `body.active || true` treats as not given.',
    'The request succeeds and the old value or a default stays, so an item cannot be sold out, a flag cannot be switched off and a note cannot be cleared.',
    'Test whether the value was given, `body.stock !== undefined`, or use `??` in place of `||`.',
  ],
  'library-copy': [
    'A small function written by hand, such as one that escapes text for a regular expression, splits a list into chunks or tests for blank text, that gives the same results as a function of a library the package already imports.',
    'The project tests and maintains code that it already has, and each file tends to get its own copy.',
    'Delete the function and call the one of the library. A library the package does not use yet is never suggested.',
  ],
  'conflicting-default': [
    'One setting read with two different literal defaults in one module, such as a placeholder default of `10` in one `@Value` and `100` in another.',
    'When nothing sets the key, two parts of the program run with two values.',
    'Give the setting one default, in its configuration file or in one constant both reads use.',
  ],
  'unread-setting': [
    'A setting that is declared and bound, and that nothing in the build or repository reads: a field of a Spring `@ConfigurationProperties` type, or an environment variable in a zod or `createEnv` schema.',
    'Whoever sets it sees no effect and no error, and it stays in every example file and document.',
    'Use the setting where it was meant to apply, or delete it.',
  ],
  'crap-score-limit': [
    'A function whose CRAP score (its complexity combined with how little of it the tests cover) is at or above the limit.',
    'Complex code that tests do not cover is the code most likely to break unnoticed.',
    'Test the uncovered branches, or split a branchy part into its own function.',
  ],
  'crap-coverage-unknown': [
    'A function with unknown coverage and so no CRAP score, because no test runs it.',
    'A function no test runs cannot be scored, and is the riskiest kind.',
    'Add a test that calls it; for inline composition-root wiring, move it into a named function and test that.',
  ],
  'changed-branch-coverage': [
    'A branch the change added or touched with coverage below the minimum.',
    'Only changed code is held to coverage, so a change cannot add code that no test exercises.',
    'Cover the branch with a test. When a branch cannot be reached from a test, accept it with an exception that names its function; it applies to that function only.',
  ],
  'mutant-survived': [
    'A mutant (a small deliberate change to production code) that every test survived.',
    'A mutant that survives shows a test that runs the code without checking what it does.',
    'Strengthen the test so that it fails for the mutant: assert the exact value instead of only running the code. An equivalent mutant is accepted with an exception after review.',
  ],
  'mutant-nocoverage': [
    'A mutant in code that no test runs.',
    'Code no test reaches is not protected against change.',
    'Add a test that runs the code and asserts its result.',
  ],
  'duplicate-clone': [
    'A new block of code that repeats another block, also when only the names and literals differ.',
    'Copies drift apart and each fix has to be made twice.',
    'Extract the shared code into one function or module and call it from both places. When the copies are meant to be copies, the message names the files to add to `exclude`.',
  ],
  'stability-direction': [
    'A package that depends on a less stable package.',
    'Stable code that depends on volatile code breaks whenever the volatile code changes (the Stable Dependencies Principle).',
    'Depend on an abstraction in a more stable package, or move the dependency inward. An import that exists only for the type checker is never the reported dependency.',
  ],
  'package-cycle': [
    'Packages that depend on each other in a loop.',
    'A cycle makes the packages impossible to change, test or release apart.',
    'Move the shared types down into a package both can use, or invert one dependency behind an interface.',
  ],
  'slow-test': [
    'A test the change adds or edits that takes longer than the limit for its kind (unit or integration).',
    'Slow tests slow every run and are the first to be skipped; most tests should be fast unit tests.',
    'Make the test fast: inject a clock or a fake instead of waiting, or move it to the integration tests, which have a higher limit.',
  ],
  'test-console-output': [
    'A test file that prints console error or warn output the base run did not print.',
    'Console noise hides real warnings and usually points at a leaked timer or an unhandled error.',
    'Fix the cause of the output, or allow a third-party message in `testConsole.allow` of nitpicker.config.json.',
  ],
  'no-production-runtime': [
    'A test that runs no production runtime code.',
    'A test that never runs the code it is named for cannot fail when that code breaks.',
    'Import and run the production code the test is about.',
  ],
  'type-only-production-dependency': [
    'A test whose only link to production code is a type-only import.',
    'A type import proves nothing at runtime, so the test cannot fail when the code breaks.',
    'Import and run the production code the test is about.',
  ],
  'baseline-expansion': [
    'A change raises an allowance in the legacy baseline (`nitpicker.legacy.json`).',
    'The baseline records old problems so that they can shrink; raising it would hide new ones.',
    'Fix the new sites instead of baselining them.',
  ],
  'public-alternative-bypass': [
    'An import that goes around the public entry point of a package.',
    'Importing internals defeats the entry point that keeps a package replaceable.',
    'Import from the public entry point.',
  ],
  'doc-comment-content': [
    'A doc comment that only restates its declaration name, or whose description is longer than the limit.',
    'A comment that repeats the name adds noise; a long one belongs in names and types.',
    'Delete the comment, or say what the name cannot: a unit, a limit, an edge case or why. TypeScript and JavaScript report this as `nitpicker/no-comments`.',
  ],
  'refused-member': [
    'A member of a project interface that two or more production implementations answer only by throwing `UnsupportedOperationException` or `NotImplementedException` (TypeScript and JavaScript: `NotImplementedError`, or an `Error` whose literal message says not implemented or not supported).',
    'A caller of the interface can call something that only fails at run time, so the interface promises more than its implementations can do.',
    'Split the interface, so that an implementation declares only what it can do.',
  ],
  'foreign-state-decision': [
    'Two or more functions outside a class with behaviour that branch on the same 2 or more of its fields.',
    'Decisions over the state of a class made outside it spread its rules across the code base.',
    'Give the class a method that answers the question, and call that.',
  ],
  'unused-result': [
    'A function that builds a value none of its callers reads (TypeScript and JavaScript). Judged only when every caller is known: not published, not used as a value or a type, not a method. Left out: `void`, `any` and `unknown` results, `this`, a parameter handed back, a type parameter, a function (such as an unsubscribe callback), a new promise, a forwarded call without a written type, and a value a test reads.',
    "The value costs a type, the code that builds it and a reader's attention, and a result that carries an error hides a failure that every caller ignores.",
    'Stop building the value, or make the callers handle what it says.',
  ],
  'only-end-to-end-covered': [
    'A line that end-to-end tests run, that unit or integration coverage measures, and that neither runs. Read from the reports in `NITPICKER_TEST_LAYERS`; without it the rule does nothing.',
    'End-to-end tests fail late and point at no particular line, so a mistake there costs more to find than in a unit or integration test.',
    'Cover the behaviour in a unit or integration test where one can check it; keep the end-to-end test for what only the whole system shows.',
  ],
  'new-member-hits-default': [
    'A `switch` that named every member of an enum or a union of texts, and whose `default` now takes the member that the change adds. The default is the same as before the change, and neither throws nor logs.',
    'The compiler asks for a missing case only when there is no default, so nobody is told that the new member is handled like an unknown one.',
    'Add a case for the new member, also when it does what the default does, and let the default throw or call an exhaustiveness helper.',
  ],
  'pass-through-module': [
    'A class or module whose 3 or more public functions each pass their parameters unchanged to one and the same project collaborator and return the result, while other production code already calls those functions of the collaborator directly. In Java, protected and package-private methods count too. Left alone: a public Java class in front of package-private code, a type with a supertype or a subtype, an annotation or decorator, `@deprecated`, state, static members, wiring or private members of its own, a different generic signature, a module nothing imports, and a layer between a web controller and a repository.',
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
};
