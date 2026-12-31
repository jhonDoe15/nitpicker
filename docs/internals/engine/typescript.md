# Engine, TypeScript

## List rows that fetch (`engine/src/typescript/row_fetches/`)

`nitpicker-engine list-item-fetch --out <file> --project <folder> --files <list>` reads the listed `.tsx` and
`.jsx` files and reports, at the element inside the list's `.map`, a row that asks for its own data. It starts at a
list over runtime data, follows the elements the row renders and the hooks they call into other project files, and
tracks which values hold data of the list entry.

A finding needs all of this:

- A `useQuery`, `useSuspenseQuery`, `useInfiniteQuery`, `useSuspenseInfiniteQuery` of TanStack Query, or `useSWR`,
  whose key holds a field of the entry that tells rows apart (the entry itself, or a field named like `id`, `ids`,
  `slug`, `key`, `name`, `sha`, `email`, `url` or `handle`).
- A request the project could answer in bulk: a path of its own server (`'/...'`) or `fetch`/`axios` reached from
  the query's arguments, and no `http://` or `https://` URL.

It stays silent for literal and constant lists and `slice(0, n)` with `n` up to 5; for elements behind a condition
on anything but the entry and query answers, passed as a prop, or wrapped in a component whose name says it may not
render yet (dialog, tooltip, menu, tabs, details and similar); for `enabled` that reads more than the requested
value; for `initialData`, `placeholderData` or `fallbackData`; and in files that fill the query cache or batch
lookups. It does not see requests made in effects, render props, class components or other query libraries.

## Environment variables in browser code (`engine/src/typescript/client_env/`)

`nitpicker-engine undefined-client-env --out <file> --project <folder> --files <list>` reads the listed files of each
app and reports, at the read, an environment variable that browser code reaches and the bundler leaves undefined, when
nothing gives the browser a value of its own. The app of a file is the nearest folder above it with a `next.config.*`,
a `vite.config.*` or a `package.json`. Without a bundler config it is a Next.js app when `dependencies` lists `next`,
and a Create React App when the `package.json` uses `react-scripts`; otherwise nothing is read. Each finding carries
the variable in `data.subject`, which is what identifies it.

Where the browser code starts:

- Next.js: modules with the `'use client'` directive (a text that only mentions it does not count),
  `instrumentation-client.*`, and the default export and `getInitialProps` of pages.
- Vite: `import.meta.env` in every module, except in files that a server run by Bun is made of. `process.env` counts
  only in what the script of `index.html` reaches.
- Create React App: `src/`, without `setupProxy`, `setupTests` and tests.

From there it follows, through up to 7 imports, only what is used: named exports, members of objects and of what
functions return, called methods with what their class sets up, and `import()`. Loading a module also runs its top
level, so a variable without which that certainly throws is reported there: an explicit throw, a required schema key,
a lookup helper that throws, also over a list of names, or a use such as `.split()` or `new URL()`. One statement that
throws is one finding: it is for the variable whose test settles the throw, and names the others that the same check
wants. A module imported only for its side effects (`import './monitor'`) also runs what its statements use, unless
they do without the value. Modules that never load in the browser are not read: type-only imports, imports that
nothing uses in a TypeScript file (unless `verbatimModuleSyntax` keeps them), imports that only `getServerSideProps`
and `getStaticProps` use, unused modules of a package with `"sideEffects": false`, and modules that import
`server-only`, `next/headers` or a Node built-in. What a name of another module gives is remembered for the run.

A variable is left out when it lacks the public prefix (`NEXT_PUBLIC_`, Vite's `envPrefix` or `VITE_`, `REACT_APP_`),
and in Next.js also when a public name is not spelled out as `process.env.NEXT_PUBLIC_NAME`: copied, exported, handed
on, a default parameter or looked up by name. Names that `env`, `define`, `DefinePlugin` or `EnvironmentPlugin` spell
out are there, and so are names that a replace plugin lists and names that the app's own code assigns. An app whose
configuration takes names from somewhere it does not show is not judged: that includes a Babel plugin that puts
variables in, and a Vite plugin of the project that sets `envPrefix` or `define`. A package whose `vite.config.*` is
for its tests or a library build, with no page and no script that runs Vite, is judged as part of the app that
imports it.

It stays silent for:

- modules with `'use server'`, and code behind a test that only the server passes, such as
  `typeof window === 'undefined'`, `NEXT_RUNTIME`, or a name like `isServer` or `req`;
- a read next to a public variable or a browser value, a path of the same site (`?? '/api'`), and in a shared module
  any other real default; `''` and a `localhost` address are not real defaults;
- an entry of a settings object, unless browser code takes it out or the object is handed to a request client from a
  package as its address;
- `process?.env`, `import process from 'process'` and `const { env } = process` with a public name, which differ
  between bundlers;
- `process.env` in a Vite app whose code sets `window.process`, or that lists `electron` or `nw`, and the whole of
  other apps that list one of these;
- a value that a check on load cannot settle, such as a parameter that is set again, or an object or list that any code
  of the module may change. A list that code only adds to counts once an entry surely went in
  (`missing.push(name)`, then `if (missing.length) throw`);
- tools' own names (`NODE_ENV`, `CI`, `LOG_LEVEL`, test runners' names).

It does not see `globalThis.process.env`, and `.vue` or `.svelte` files. Other frameworks on Vite (Astro, SvelteKit,
Nuxt, Wasp and similar) have their own rules for names and are not read.

## Requests without a route (`engine/src/typescript/missing_routes/`)

`nitpicker-engine request-without-route --out <file> --project <folder> --files <list>` reads the requests of the
listed files and the routes of the repository's Next.js apps. It reads the folders from the disk, from the nearest
folder above `--project` that holds `.git`, because the list leaves out folders such as `build`, in which routes can
live.

An app is a package that depends on `next` and has a `next.config.*`, a script that runs Next.js, or an `app` or
`pages` folder. Only requests in the files of an app are judged, and calls there to a function that hands its argument
to `fetch`, axios, `sendBeacon` or `EventSource` in one step, also from another package.

A finding is one of two kinds. Every route that Next.js may pick for the address refuses the method: an `app` route
file accepts what it exports, and a `pages/api` handler takes every method unless a check of the method, alone and at
its start, ends in an error, or its last branch does. Or nothing serves the address although the app has another route
under its first segment. `data.subject` is `PATCH /api/templates/*` or `/api/teams`.

A value in an address that is named like a record id stands for the dynamic segment beside it. Any other value may
also name a fixed route or hold several segments. A method and an address that depend on the same condition are paired.

It stays silent when something else may answer: a rewrite or redirect of the Next.js, Vercel or Netlify settings
that covers the address or cannot be read, a page, public file or static file name, a static export, a mock server,
a Vercel function in `api/` or a Netlify function, a middleware that rewrites, names the address or imports a package other than a few
that only let through or refuse, and another JavaScript server or Next.js app with the route. A server or app in
another package silences only a missing route. It is silent too for an address, method or `fetch` it cannot read for
certain.

It does not follow objects of helper methods, forms, chat hooks or `Request` objects, other frameworks with file
routes, or addresses that lack the `basePath`.

A middleware also silences the addresses its matcher covers when it calls `fetch`, answers with `NextResponse.json`
and no status, or reaches more than 8 files, and an Auth0 middleware silences `/auth/`. A `pages/api` handler behind
wrappers is judged only when every wrapper is a function of the repository whose file and local imports never say
`method`.

## Server actions without a sign-in check (`engine/src/typescript/server_actions/`)

`nitpicker-engine server-action-without-auth --out <file> --project <folder> --files <list>` reads the listed files
that start with `'use server'`, by the package they belong to, and follows each exported function through the
project's own modules: everything it mentions, and what that mentions in turn. An action of an app falls into one of
these groups:

- it asks who is signed in: something it reaches calls a function named like `auth`, `requireUser`, `withAuth` or
  `getSession`, or `getUser()` without arguments;
- nobody can tell: it reaches a name or package that may have to do with the caller (`cookies`, `permission`, `owner`,
  `token`), or calls an import that cannot be resolved;
- it asks nothing, and it changes stored records.

The actions of the last group are reported when three or more writing actions of the app ask, and they are more than
half of all that write. Such an action must also itself update or delete a record by an id (`id`, `userId`, `slug`)
that comes from its parameters. The rule knows Prisma, Drizzle, Kysely, Mongoose, Supabase, Firestore's
`collection().doc()` and SQL text. Each finding has the name of the action in `data.subject`, or the name of its file
for a default export without one.

It stays silent for:

- an action that no component or hook imports, also through a barrel, because Next.js gives it no address;
- an action that only creates, or only moves a counter (`views: { increment: 1 }`, `lastSeenAt: new Date()`);
- a filter on a secret (`token`, `code`, `password`), and an action that reads one or runs in development only;
- names that start like part of signing in or like something visitors do (`signUp`, `verify`, `subscribe`, `accept`,
  `track`, `vote`), and names with `guest`, `anonymous`, `newsletter`, `waitlist`, `cart`, `cron` or `demo`;
- a Supabase client that acts as the signed-in user, because the database checks. A client made with the service role
  key, or named after one, counts as a write.

It does not see actions declared inside a component, a change by id that the action leaves to a helper, checks in
`proxy.ts` or `middleware.ts` (a check there covers pages, and an action can be called from any page that is open), or
an action that checks who is signed in but not whether the record is theirs. Like the other `structure` rules it reads
the configured source roots only.

## Props kept in state (`engine/src/typescript/stale_copy/`)

`nitpicker-engine stale-prop-copy --out <file> --project <folder> --files <list>` reads the `.tsx` and `.jsx` files and
reports a copy that does not follow its source where a pick hands over another record while the copy stays mounted.
The finding is at the element in the parent that gets the record, or at the call or element that copies when the pick is
in the same component. `data.subject` is `Child.prop`, or the copy and the state (`name.picked`), so other names and
lines can change without a new finding.

The copy (`child/`):

- `useState` or `useReducer` that starts with the prop or something built from it: a template, a method, a helper, a
  function with a body, a variable or `useMemo` in between, and a hook of the project that does so (`handed.rs`);
- react-hook-form `defaultValues`, Formik and Mantine `initialValues`, Ant Design `initialValues` and `initialValue`,
  `defaultValue` and `defaultChecked` of an `input`, `select`, `textarea` or a package component with a `name`
  (`forms.rs`);
- the same in a component further down that gets the value handed on;
- not a copy: a flag worked out from the record, a ref, a draft kept per id, a hook that cannot be read,
  react-final-form and TanStack Form, and a prop named as a starting value that holds no record.

It follows when the value is set from the prop in an effect (not one with `[]`), while rendering, in a handler or by
`dispatch`; or when the library's `reset`, `setValue`, `setValues` or `setFieldsValue` gets the prop, `values` or
`enableReinitialize` is set, or Ant Design's `resetFields` is called.

The pick (`parent/`, and `own.rs` for one component): a row of a list or a table, a column's `row.original` or `render`,
a callback that a project hook runs with a row, the next or previous entry, or what a component hands to
`onSelect={setPicked}`. A record from the address, a store, a context or a query is not judged.

The copy stays mounted (`mount.rs`, `parent/shown.rs`) unless a `key` changes with the record. A literal key renews
nothing, and neither does `editing ? 'edit' : 'new'` for two records. The same component on both sides of a choice or in
two returns is one element. When another state shows the child, it stays when the pick leaves that state on. A dialog
drops its content on closing, so it must be closed before the next pick, except Ant Design's `Modal` and `Drawer`
without `destroyOnHidden` or `destroyOnClose`, `keepMounted`, `forceMount` (on Radix also on the portal) and `<dialog>`.

It stays silent for state about how a component looks (`isOpen`, `tab`, `step`), inputs that take both a value and a
starting value, inputs that report what is typed to the state they start from, children in a list, controls that are
disabled or hidden by the state, and handlers that return while it is set. A dialog of the project itself is trusted to
drop its content. It does not see records loaded late by a request, and class components.

## Spreads that replace each other (`engine/src/typescript/overwritten/halves/`)

`nitpicker-engine overwritten-optional-spread --out <file> --project <folder> --files <list>` reads the TypeScript and
JavaScript files and reports, at the key that is lost, two optional spreads of one object literal that set the same key.
An optional spread is `...(c && {..})`, `...(c ? {..} : {})` and its mirror, or a constant with such a value. All of
these hold:

- The two values are halves of one condition: objects with one operator each, on different sides (lower `gt gte min`,
  `from after start since`, upper `lt lte max to before end until`, `in`, and `not notIn ne nin`, also with `$` or as
  `[Op.gte]`), or two lists under `AND`, `OR`, `$and`, `$or` or `$nor`.
- Each condition asks for an input of its own, such as `from`, `from != null`, `typeof from === 'number'` or
  `ids?.length`, and its value reads that input. A term that both conditions share is ignored.
- Nothing shows that both cannot be given or that the case is handled.

It stays silent when:

- one condition asks for what the other rules out, or the two compare one input with values or ranges;
- one input is computed from the other, or a condition of one reads the other;
- an `if` that asks for both and nothing else, or that compares whether each is given, returns, throws, breaks or continues before;
  `invariant` or `assert` demands the same; or a branch around the object rules one out;
- a union type written in the file types one of the two inputs `never` in each of its members;
- a later spread asks for both, the key is set again after the two, or it is assigned later on the variable that holds
  the object;
- the file is a test.

For `orderBy`, `sort` and `order` the message advises one list and shows no code.

It does not see function values such as `MoreThan(from)`, spreads on a JSX element or assignments in two `if`
statements.

## Merged values that a spread replaces (`engine/src/typescript/overwritten/merges/`)

`nitpicker-engine overwritten-merge --out <file> --project <folder> --files <list>` reads the TypeScript and JavaScript
files and reports, at the key, a property or JSX attribute `k` that a later spread of `x` sets again. `x` is a variable
or a path such as `this.options`, also as `x ?? {}` or `x || {}`, and all of these hold:

- The value of `k` is made from `x.k`, directly, through a variable or through `const { k } = x`: spread into an object
  or list with something else, joined by `+`, a template or a function named for merging (`merge..`, `compose..`,
  `combine..`, `chain..`, `deepMerge..`, `deepmerge..`, `concat`, `join`, `extend`, `assign`, `cn`, `cx`, `clsx`, `classnames`, `twMerge`, `twJoin`);
  changed by a method of it, `new Date`, `String`, `Number`, `BigInt`, `parseInt` or `parseFloat`; meant to win, as in `denied || x.disabled`; or a function
  that calls `x.k` and does something else too, also one that is declared by name or kept by `useCallback`. What
  `useMemo` gives back is read the same way.
- Neither `x` nor `x.k` is written or deleted between reading the value and the spread, also by `Object.assign`,
  `Reflect.set` or `Reflect.deleteProperty`.
- `k` is not set again after the spread.
- No still later spread is of something the value falls back from, which would set `k` as it was meant to be.

A fallback such as `x.k ?? d` (also inside `String` or `Number`), a copy with nothing added (also `slice()` and
`concat()`), `Boolean`, a function that only passes the call on and any other
function that gets `x.k` are left alone, as are test files. A value that takes more than 10,000 expressions or 64
variables in a row to follow is left alone too. It does not see `Object.assign({ headers: .. }, options)`.

## Types that JSON cannot hold (`engine/src/typescript/lossy_json/`)

`nitpicker-engine lossy-json-type --out <file> --project <folder> --files <list>` reads the TypeScript files and reports a
value read from JSON that is given a type with a member JSON cannot hold, when something uses that member or the value
goes where it cannot be followed. Each finding has the function it stands in as `data.subject`.

Where the type is given (`reads/`): `as` and `<T>value`; a declared variable, a later assignment and a field of the
class; a return type; a typed parameter of the next `.then` step or of a function of the project; a `useState<T>` and its
setter; the props of a page or component that gets `JSON.parse(JSON.stringify(x))`; and the type argument of a function
of the project that returns what it read, of axios, ky, got, ofetch, SWR and TanStack Query.

Which members (`types/`): `Date`, `Map`, `Set`, `ReadonlyMap`, `ReadonlySet`, `bigint`, `URL`, `RegExp`, `Uint8Array`, `Buffer` and Prisma's
`Decimal`, and the methods of a class, followed through aliases, interfaces, generics, `Pick`, `Omit`, `Record`,
`Partial`, indexed access, tuples, index signatures, classes, namespace and default imports, `z.infer`, Drizzle's
`$inferSelect` and `InferSelectModel`, and the models of `schema.prisma`.

What the value does next (`flow/`): each member is followed on its own through bindings, destructuring, spreads, list
methods and callbacks, returns to the callers of private functions, and parameters of the project's functions. A method
of a class counts only when it is called.

It stays silent for:

- a member that is written again, also in a loop over `Object.values`, or goes to `new Date`, `new Map`, `new Set`, a
  schema, a date library or a function named after reviving, converting or parsing;
- either side of a condition that asks the member with `typeof` or `instanceof`;
- a method, when the value is put into an instance with `Object.assign(new User(), value)`;
- a member nobody needs: the value is only logged, stored as JSON again, sent on, or other members are read, and a date
  is only shown as text, checked for being there or compared with another one of the value;
- a member whose type also allows something JSON holds, such as `string | Date`;
- a reviver that makes the kind, or one whose code the project does not show, and a function handed to a reader of the
  project that makes the kind;
- a client made or called with `transformResponse`, `parseJson`, `parseResponse`, `responseType`, `onResponse` or an
  adapter, and one that any file of the project gives a response interceptor that does more than handle errors, or
  assigns `defaults.transformResponse` or `defaults.adapter`;
- a database client that takes a date as text: Prisma, a Mongoose model, a TypeORM `Repository` and Supabase;
- `.json()` of an own client, and the `queryFn` of a query hook that has a `select`.

It does not read mapped and conditional types, types of installed packages or types declared inside a function. Angular's
`HttpClient`, Nuxt's `useFetch`, `postMessage`, merged interfaces, overloads and generators are not followed.

An exported function is reported although the callers in sight convert: the next caller trusts the type.

## Failed reads that look like nothing found (`engine/src/typescript/failures/`)

`nitpicker-engine failed-read-as-empty --out <file> --project <folder> --files <list>` starts at each read whose failure
becomes an empty value: `.catch(() => [])`, the second argument of `.then`, or a `catch` clause that returns, sets or
leaves an empty value and does nothing else except log. For each one it goes through the function as it runs when that
read has failed (`reads/follow/`): it keeps what each name is worth, takes the branch that the empty value decides,
follows both ways where nothing decides, and stops where a member of `null` is read, because the failure shows there
after all. What it meets on the way is an event: a change that ran, a change of each item that did not run, a claim of
success, a second read, or the empty value going to the caller. With several reads in one `try`, each one is taken as
the one that fails, the last one first. `reads/harms/` judges the events:

- a change of each item is skipped, and later code claims success after a removal, removes something else, marks
  something as done, or makes the thing that was to be replaced;
- something is made only because nothing was found, and the names say that it is what was looked for;
- a stored value is replaced with one that was built on the empty value, or with a new random one.

A function that hands the empty value on is a helper. The next round reads the files that name it and does the same at
its calls, through imports, methods, `new X()` and typed fields (`reads/links/`), for up to two helpers in a row. There
is one finding for each empty value, for the first use that goes wrong, with the function itself before its callers.

`calls/` tells from the names what a call does and to which thing, and `signs/` knows log lines, empty values, claims
of success and marks for done.

It stays silent for:

- a failure that is thrown on, answered as a failure, or told apart by a flag, a typed result or a `Map` that is asked
  whether it is null;
- caches, files, browser storage, bodies of requests, and what is `expired`, `stale` or left over from before;
- a second one that the store refuses (`calls/given.rs`, `calls/nature/`): made under the `id`, `path`, `ref`, `tag` or
  own name it was looked up by, in Kubernetes, with a revision (`_rev`), with a caught duplicate, with `onConflict` or
  another word for it (`HARMLESS`), or a thing that exists once by its name, such as a bucket or a fork. The `name` in a
  `where` or in a call of a repository is no such key, because a database refuses nothing unless it is told to;
- a call that never returns (`links/stopping.rs`): `redirect()`, `process.exit()`, `error()` of SvelteKit, a failed
  `assert`, a function of the project that only throws, or one that throws when its first parameter is empty;
- closing down what the program holds (`calls/nature/closing.rs`, `HANDLES`). Only the thing that is closed counts:
  `closePool(pool)` is left alone, `closeAccount(account)` and `client.tickets.close(ticket)` are not;
- removing what is there for a while only (`SHORT_LIVED`, `ON_SCREEN`);
- rows saved one by one (`repository.save(list)`), and `{ merge: true }`;
- skipped work that later code makes up for with a second look, or with a removal by a condition of its own
  (`deleteMany({ where })`, but not `revokeSession(currentId)`);
- a message that goes out because something was not found, unless the read asked whether it was sent;
- an answer that carries a warning beside the success;
- a message that is sent again where the failure is logged.

With `--accept log`, a read whose failure is logged or reported before the empty value is left out from the start, and
with `--accept report` only one that is reported to an error service (`signs/logs.rs`, `Told`): a sending method called on the service itself, or inside
a function given to it (`Sentry.withScope`). Breadcrumbs and `Sentry.logger` are logs. The values come from
`rules` in the config (`shared/project-rules/families/rule-choices.mts`).

It does not follow helpers of installed packages, functions that are given as values, and `if (!response.ok)`.

## Messages read again for every chunk (`engine/src/typescript/rescanned_stream/`)

`nitpicker-engine rescanned-stream-text --out <file> --project <folder> --files <list>` reads one TypeScript or JavaScript
file at a time, without types. It reports the assignment that adds a chunk to text or bytes which live longer than the
chunk (`+=`, `a + b`, a template, `Buffer.concat`, `concat`, a copy into a new array of both sizes), where all of it is
then read again for every chunk and the message can be long:

- its length comes from the data: a field of 32 bits or more, or `Content-Length`, compared with what has arrived;
- whole lines of it go to `JSON.parse`, and the stream is visibly a child process, standard input, a `node:net` or
  `node:tls` socket or a file stream, or a `stdout` or `stderr` that a type in the file declares as a stream; a line
  whose parsed value the code types as numbers and booleans only is short;
- all of it goes to `JSON.parse` for every chunk, for the body of a Node request or response, or for a local stream
  where it is emptied afterwards.

Names are resolved by symbol: a variable that holds a length, or a function of the file that returns or is handed
one, says nothing about another of the same name. A member of another object than `this` is
matched by the name of the object and its own, so `header.size` says nothing about `options.size`. A
number read with `Number`, `parseInt` or unary plus is a length only where the code that reads it names
`Content-Length` or runs only for it. A mask, a shift of 8 bits or more or `Math.min` with a small number leaves it
short. For text, functions of the file that the handler calls are read too, two calls deep.

It stays silent:

- where the chunk is tested first: `includes`, `indexOf`, `lastIndexOf`, `endsWith`, a pattern's `test`, its last
  element, or a count of bytes;
- where the length is remembered: the search stands behind a test of it, or in a branch or `case` that stores it and
  moves the state that chose the branch;
- where a limit of at most 1 MiB, or one the file does not show, stops, leaves or cuts: an `if` in either direction, a
  conditional, an assertion, a count that runs down, keeping the last part, or a function of the file that checks the
  text it is handed or answers whether it is too long;
- where one answer is waited for: a listener added with `once`, one that takes itself off, or one that leaves on a flag
  it sets or clears after reading, and a handler that reads one line and then empties the rest or closes the source.
  A listener taken off only where something fails does not count;
- where bytes are only collected: nothing cuts them, resets them or takes a part;
- in test files.

A stream handed on through another file is not followed.

## Work that goes on after its timeout (`engine/src/typescript/outlived_timeout/`)

`nitpicker-engine work-outlives-timeout --out <file> --project <folder> --files <list>` finds the places that stop
waiting for work after a time limit, and reports the work when the code shows the harm it then does. It resolves names
through imports, path aliases and the packages of the workspace, without types.

A wait is a `Promise.race` with an arm that a timer settles, a `new Promise` written by hand that a timer and the work
settle, `p-timeout` or `promise-timeout`, or a call of a function of the project that does one of these with the
promise or function it is handed. The finding sits where the work starts, not in the helper. From the wait the rule
follows what the timeout turns into, an exception or a value, through `try`, `finally`, `.catch`, tests on the value and
up to five callers. A timer that starts the work itself is a delay, not a limit. `data.harm` says what goes wrong and
`data.subject` which work does it:

| `harm`             | What the code shows                                                                                                                                              |
| ------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `taken-away`       | The connection, transaction or lock under the work is given back in the code that runs on the timeout.                                                           |
| `never-given-back` | The work is taking a connection of a pool, a lock or a new client, and nobody is there to close it when it arrives.                                              |
| `done-twice`       | A loop, a function that calls itself, or a retry package starts work again that sends, charges, queues or inserts, without a key or with a new key for each try. |
| `goes-on-paying`   | A loop of model calls, or one call that runs several steps with tools, goes on without a signal.                                                                 |

What a call does comes from a table of packages (`known/`): database clients and query builders, mail, payment, queue,
lock and model clients. A call of any other package, and a plain HTTP request, does nothing as far as the rule knows.
`require-http-timeout` reports `fetch` and `axios` requests without any limit; a request whose own limit is longer than
the wait is reported by no rule (#6552).

It stays silent where the work may be stopped or is waited for:

- a signal it is handed or reads that may come before the limit ends, or a flag that the timer sets;
- a call that closes, kills, destroys, discards or cancels something on the timeout, also through a function of the
  project that has such a name or that closes or releases what it is handed, a query of another connection that kills
  it (`KILL QUERY`, `pg_cancel_backend`), and a limit that ends the query first: `statement_timeout` or
  `query_timeout` of the pool, its `options` text or the query, or a `set statement_timeout` before it, in the helper
  that lends the client or in `pool.on('connect')`;
- a client that other code can still close, such as one that its module keeps in a variable, an answer that is used
  although it comes late, a second use of the promise, and a process that ends or shuts down.

It also stays silent where going on does no harm:

- reads, pings and health checks, and rows of audit and other log tables;
- a write that only comes after the caller was told that it failed: whether that is wrong depends on what the row means;
- writes that end the same however often they run, and a row that is looked up before it is made (`if (!existing)`)
  when the next try waits a while;
- an insert that the database refuses the second time: the row brings its own id, or sets every column of a unique
  index or key of its Drizzle table or of its model in the project's Prisma schema, or is an account with an email
  address;
- a chain of answers that only goes on when the model was cut off (`pause_turn`), or that the work stores itself, also
  through a write (`insert`, `save`, ..) on an object that the rule knows nothing about;
- a query that a `rollback` on the same connection waits for, also when that comes before the next try;
- work that nobody waits for in the first place, single model calls, and loops over models or providers that stop at the
  first good answer;
- Prisma transactions whose own limit ends before the wait does or is not shown, and other limits that matter and are
  not shown;
- retries that a test on the error decides, and an answer that says the work goes on.

It misses harm in two known forms: a `rollback` before the next try is believed without a `begin` before it, also when
both run on the pool instead of one client; and a loop over models or candidates that pays for each of them is taken for
a search when it has an early exit.

Test files, stories, configuration and generated files are not reported, and files over 400,000 bytes are not read.

What is found out about a value, function or export is remembered while a file is checked. A file that takes more than
four million steps is given up on without a finding, and no more than 200 other files are read for it. Files next to
each other share what was parsed.

A place that `nitpicker/timeout-abandons-operation` or `nitpicker/no-retry-without-idempotency` reports is left to that
rule (`shared/findings/overlaps/pairs.mts`).

## Graph searches that a loop repeats (`engine/src/typescript/unchanged_search/`)

`nitpicker-engine unchanged-search-in-loop --out <file> --project <folder> --files <list>` reads one TypeScript or
JavaScript file at a time, together with the modules of the project it imports, and reports a call in a loop where all
of these hold:

1. The function it calls, or one that hands on what it was given, searches a graph or tree: a recursion over the links
   of a node, a list of work that grows while it is read, or a climb from parent to parent. One
   pass over a list is not a search, and neither is following a single link.
2. The search gives the same answer on every turn. What the call is given and what the functions behind it read are
   traced to the objects they come from, and nothing the loop does may write one of these. A call whose code cannot be
   read may write everything, unless it is a built-in that is known not to. An `await` or a `yield` lets
   other code run, so it silences the loop too. A generator that the loop goes through runs between the
   turns, so what it does counts as part of the loop. So does a getter or setter of a class, when the type of its object
   is known.
3. The loop can take many turns and the graph can grow: lists and graphs written out in the code are small.
4. Many turns reach the call: no `return`, `break` or test in front of it lets only one or a few through.
5. The turns can share one answer: nobody changes it, keeps it as an object of its own, or compares it by identity.

A call is reported once, for the outermost loop for which this holds, and a call that contains it stands for both. The
`subject` of a finding is the text of the called function, so an exception stays valid when the arguments change.

The parts are the program in a small form of its own (`code/`), names, imports and types across files (`world/`), what
each value may be and what each function writes (`flow/`), which functions search (`search/`), and the conditions on the
loop (`judge/`). Tables that depend on each other only ever grow, so filling them ends, and answers are kept, so a chain
of functions that call the next one twice is read once.

Known limits:

- A library function whose code is not read, such as lodash `isEqual`, silences every loop that calls it.
- Loops that wait for something on each turn are not reported.
- A search written in the loop itself, not in a function, is not reported. Neither are passes over a list that repeat
  until nothing changes.
- A method that a class of another file overrides, or a function of an exported object that another file replaces, is
  read as it is written where it is declared.
- `get`, `find`, `push` and the like are taken for the built-in ones on an object whose type is not written down. Only
  `get`, `has`, `set`, `add`, `delete` and `clear` of what a function of a package gives are not.
- A getter or setter of an object whose type is not known is taken for a plain field.
- Test files, stories, mocks, declaration files and minified files are not looked at.

## Changes to what another module exports (`engine/src/typescript/imported_state/`)

`nitpicker-engine no-imported-state-change --out <file> --project <folder> --files <list>` reports, once per object in a
file, the first write inside a function to a value another module exports. A write is an assignment, `++`, `--`,
`delete`, `Object.assign` and its kind, or a method that changes an array, `Map` or `Set`. The object is found through
named, default, renamed and namespace imports, re-exports, path aliases and a local `const`.

The written value decides:

- an object or array literal, followed into the parts that it writes out itself;
- an instance of a class of the project: a declared field, not an accessor or method, not a Svelte `$state` field, and
  with no decorator other than one from `class-validator`, `class-transformer` or a module of the project that
  imports one of them;
- a class of the project: a declared static field.

It stays silent for a literal whose only property is `current` or `value` (a holder made for others to write), a call's result, a library class or one that extends it, a class that is made observable
(`makeAutoObservable(this)`, `@observable`), a `Map` or `Set` that is the export itself, another package of the workspace, a
computed step on the way, elements reached through a loop, writes while the module loads (also in a function called on the spot there), test helpers (`test-utils`, `test-helpers`, `*TestUtils`, `spec/`), start-up files (by the
default names of `no-module-level-mutable-state`), stories, tests, mocks and test set-up.

## Prices that become cents without rounding (`engine/src/typescript/unrounded_cents/`)

`nitpicker-engine unrounded-cents --out <file> --project <folder> --files <list>` starts at each product with a factor
of 100 and follows its value through variables, object fields, functions of the same file and the callbacks of `map`
and `reduce`, until it is rounded or reaches a cut, `BigInt`, an amount field of a payment service, a name that says
cents or an equality test. It needs no types. From each module that a file imports it reads which names are clients of a
payment service, functions that round, the constant 100 and fields that a schema, decorator or Drizzle table declares as
whole. It reads `Int` columns from `prisma/schema.prisma`.

Names decide what the value is. A money word makes it a price. A general word such as `total` counts only beside an owner
such as `order`, a target in cents or a payment. It stays silent for percentages, counts, values that are in cents
already, prices of small units, and a function inside the product that it cannot read and that does not say price.

It does not see a factor that depends on the currency, a helper in another file whose name says nothing about cents, or a
client that a file hands on through another module. A whole-number field declared by a schema counts for every value of
that name in the files that see the schema.

## Months added to a day the next month does not have (`engine/src/typescript/skipped_month/`)

`nitpicker-engine skipped-month --out <file> --project <folder> --files <list>` starts at each step by months:
`setMonth(getMonth() + n)`, also `UTC`, and `new Date(year, month + n, day)` or `Date.UTC` with the day of the same
date. It needs no types. `start/` answers which day the date can be: today, any day, 1 to 28, or not shown. It follows
variables, state, signals, fields and functions of the file. `after/` follows the result: whether the month or the whole
date is shown, the day is compared or set, the date filters a query, or it is saved. `judge/` names the use.

A due date, an expiry date and a helper that adds months are known by their names only, so these are the weakest uses.
A parameter that every caller of the project hands a day from 1 to 28 is silent. A year added to 29 February, a chosen
month set on today's date, and a step through a date library are not reported.

## Given values that are ignored as missing (`engine/src/typescript/ignored_falsy/`)

`nitpicker-engine ignored-falsy-value --out <file> --project <folder> --files <list>` finds a truthiness test or `||` on
a value from a caller: a request body, a procedure or resolver argument, a server action or a parameter of a function
that writes to the database. It reports where the value reaches a stored record, a search or a refusal and where `0`,
`false` or empty text can be meant. It needs no types. It reads zod and Mongoose schemas, class-validator classes,
TypeScript types and enums from the file and the modules it imports.

A declared limit decides first, then the declared type, then the name. A price, discount, stock, quantity or position
can be `0` by its name. Any other number needs a sign that `0` is a value: a limit that allows it, a default of `0`, an
enum with a member `0`, a schema comment that says what `0` means, or code in the file that compares the same name with
`0`, falls back to it or passes it to a call. A local counter or object of the file is no such sign. The declared type
`number` alone is no sign. Numbers and flags from an address, a form or a multipart body arrive as text and are left
alone. Ids, pages, limits, durations and a number called a type are never meant as `0` unless a limit allows it. Text
counts only in a change to a stored record.

It does not see a middleware for forms that the file does not import or name, a value handed through another module
before it is written, or a field whose meaning neither a declaration nor its name shows. A finding of
`strict-boolean-expressions` or `no-falsy-default` at the same place is kept.

## Request rules that never run (`engine/src/typescript/request_rules/`)

`nitpicker-engine skipped-request-validation --out <file> --project <folder> --files <list>` starts at the handlers of
the listed NestJS controllers, resolvers and websocket gateways. It takes each class that `@Body`, `@Query`, `@Param`,
`@Args`, `@Payload` or `@MessageBody` binds, and, in a `@MessagePattern` or `@EventPattern` handler without parameter
decorators, the first parameter, or in such a `@SubscribeMessage` handler the second. It follows fields into other
classes, through imports, files that pass names on, `extends`, and `PartialType`, `PickType`, `OmitType` and
`IntersectionType`. Where `ValidationPipe` stands before the handler (on it, on its controller or a class that one
extends, on the parameter, or for all handlers), it reports class-validator rules that the pipe never gets to:

- at a field whose class has rules and which lacks `@ValidateNested`;
- at a field with `@ValidateNested` but no `@Type`: the value stays a plain object, on which no rules are found. A
  GraphQL `@Field(() => Item)` does not build the class either. One object is fine with `enableImplicitConversion`, and
  both forms are refused with `forbidUnknownValues`;
- at a parameter that holds a list of a class with rules, because the type of the items is lost in the compiled code;
- at a parameter whose written type is gone in the compiled code: a type-only import, `Partial`, `Pick`, `Omit`,
  `Required`, `Readonly`, `A & B`, a union of classes, and `A | undefined` or `A | null` where the nearest
  `tsconfig.json`, with what it extends, turns `strictNullChecks` on, and no `tsconfig.app.json` or
  `tsconfig.build.json` on the way there says otherwise.

It reports where no pipe stands at all: a websocket handler without `@UsePipes`, a handler without a pipe in an
application that puts `ValidationPipe` on single handlers, the `NestFactory.create` or
`NestFactory.createMicroservice` call of an application that names no pipe and imports nothing that may bring one, and
each `connectMicroservice` call whose messages take over no pipe, or only one registered after it. A list is reported
for `ParseArrayPipe` also where no pipe stands.

A websocket handler is reported only when the `@nestjs/websockets` installed for its file is below 12, from which the
pipes of the application reach gateways (`nestjs/global-pipes-skip-gateways` in the table of library behaviours). No
missing pipe is reported where a file of the application calls class-validator, which may be for whatever class a
handler takes, nor anywhere when a file that may create an application cannot be parsed. A pipe registered after
`connectMicroservice` is reported only when `useGlobalPipes` is written once. Each finding carries `data.subject`, the place it is recognised by:
`Order.lines`, `OrdersController.create.0`, `application` or `messages`.

### Which application a handler belongs to (`engine/src/typescript/nest/`)

The module graph is a fact of its own, so that other rules can use it. `applications` reads the calls that create an
application or connect a microservice, and `modules::members` follows the root module through `imports` (also
`forwardRef`, `X.forRoot()` and `{ module: X }`, by the class `X`) to the classes named as `controllers` and `providers` and those they
extend. It does not read what a call adds while the application runs.

An application serves when the file that creates it calls `listen` or `startAllMicroservices`, or exports `handler`.
The only application, or the only one that serves, has the settings and pipes of every listed file. Each of several
serving applications has those of the listed files it imports. An application takes the handlers that its modules name,
because NestJS serves no other. If the only serving application's modules cannot be read, it takes every handler that no
other creating call names. They cannot be read when the root module or a module of the project on the way is not found,
the settings of `@Module` or one of its lists hold something computed, or a call or an object builds a module of a
class of the project. A module from a
package, such as `ConfigModule.forRoot()`, says nothing about the project's handlers. A handler that no application
names is judged by the settings of all pipes together and is never reported as without a pipe.

It stays silent for:

- a field with a decorator it does not know, such as one of the project's own, or with `@Transform`, `@IsString` or
  another rule for a single value;
- a field without any rule when a pipe has `whitelist`, or settings from a package or read at start-up, because the
  pipe may drop that field, and a field without `@Expose` under `excludeExtraneousValues`. It does not look inside such
  a field;
- a parameter, handler or controller with another pipe, a parameter with a second decorator or with an argument that is
  no text, object or function, and, on a handler whose decorators (or the files that declare them) name a pipe or whose
  controller extends a class it cannot read, every finding about the parameter itself;
- a class that takes fields from something it cannot read (a mixin, a package, a list of keys in a constant) or that has
  a class decorator other than those of NestJS, class-validator and class-transformer;
- a nested class that is stored (`@Entity`, `@Schema`, `@ObjectType` and similar), that is handed to a call or named in
  a file calling class-validator itself, or whose required fields include `id`, `_id` or `uuid` and another one with a
  rule, because it may stand for a stored object sent by its key;
- rules on a GraphQL input that only repeat the type in the schema, such as `@IsString`;
- a `connectMicroservice` call whose settings are not written out, or with a pipe set on its result.

A project's own pipe that calls class-validator counts as `forbidUnknownValues`. Tests, `e2e` folders and declaration
files are not read; `example` folders and JavaScript files count only for what they say about pipes. It does not see
`@GrpcMethod` handlers, generic base controllers, type aliases, `export type` in an index file, `Record`, `Map` and
`Set` fields, fields that hold a union, and classes of installed packages.

## Table of equal forms (`engine/src/equal_forms/`)

`engine/src/equal_forms/<language>.json` lists pairs of forms that give the same answer, the second one cheaper;
`engine/src/equal_forms/mod.rs` reads and checks the table for any language. A pair is data: `id`; `rule`, the rule
that reports it; `forms`, one or more `{ "slow", "fast" }` written as patterns of the language with `$NAME` holes,
as in custom rules; `where`, for every hole of the slower form the conditions that must hold (`[]` for none);
`place`, `repeated` to report only in a loop body or a callback that runs per element (default `anywhere`); `cost`,
for both forms the `lists` built and the `reads` (`one`, `until-answer`, `all` or `every-comparison`), where the
second form must be no worse in both and better in one; and `message`, which may use the holes. The language's
rules bring the enum of condition names they can check (`Condition` in
`engine/src/typescript/rules/equal_forms/conditions/` for TypeScript), so an unknown name, a hole without
conditions or a form that is not cheaper is an error when the table is read. A condition answers no when the file
and the compiler do not show the answer. The methods the faster form calls on a hole or a global must exist in the
project's library, which is read from the form itself. A new pair whose conditions exist needs a row and its test
cases, and no new code. `equal-forms.test.mts` runs both forms of every row on 4,000 generated inputs (order,
duplicates, `NaN`, `-0`, holes, missing lists, recorded effects, throwing callbacks), then drops each condition in
turn and expects a difference; the conditions that are about cost or types only (`not-short`, `reads-once`,
`no-narrowing`) are listed there. The two TypeScript rules on the table have no second implementation in the ESLint
plugin: their plugin rules replay the engine's findings and report nothing without it. Rust has one row in
`rust.json`, read by `engine/src/rust/rules/sort_keys/`, whose unit test sorts 2,000 generated lists with both
forms.

## Payment amounts from the request (`engine/src/typescript/payment_amounts/`)

`nitpicker-engine payment-amount-from-request --out <file> --project <folder> --files <list>` reads the listed files that
are not tests, and of those only the ones that name a payment call or import, also indirectly, a file that does. A
handler runs only when the names in it lead to a payment call or provider package. It
starts at each server handler (any function that takes `(req, res)` or a `Request`, Next.js route handlers, pages API routes and server actions, Express, Fastify, Hono,
SvelteKit and Nitro handlers, NestJS methods with `@Body`, `@Query` or `@Param`, tRPC procedures, and Netlify or AWS
Lambda handlers exported as `handler` on `exports`, `module.exports` or an ES export — including wrapped handlers such
as Middy — whose first parameter is `event`, destructures an HTTP event field, or carries an HTTP Lambda/Netlify
event or handler type, with `event.body`, `event.queryStringParameters`, `event.multiValueQueryStringParameters`,
`event.pathParameters`, `event.rawQuery`, `event.rawQueryString` and `event.rawUrl` as request data and
`event.requestContext` as platform data; handlers typed with non-HTTP events such as `SQSRecord` or generic
`aws-lambda` `Handler<T>` are left alone), follows what the
handler takes from the request through the project, and records each amount that reaches a payment of Stripe, PayPal,
Razorpay or Mercado Pago.

An amount is reported when the request shows that something is bought: the value is named like a price in the request
(`price`, `total`, `subtotal`, `cost`, `fare`, `fee`, `unit_amount`; the name of a local variable does not count), it
is computed together with a price the server stores, is an entry of a list, or the handler reads a property of the
request whose name holds one of these words: product, item, cart, order, booking, reservation, course, ticket, plan,
package, room, service, SKU or variant.

It stays silent when:

- the buyer may choose the amount (donation, tip, gift card, wallet, top-up, deposit, contribution, pledge, sponsor,
  gratuity, fundraiser, charity, tithe, zakat, bid, coffee, recharge, added funds, investment, a card reader), said by a route, a name, a text or a key of the payment call. The
  single word `bid`, a `...walletAddress` and a party's wallet such as `buyerWallet` are ids and addresses, not choices;
- the value is compared with something the server knows: a stored record, a literal it must equal, a list, a schema of
  literals, a zod `refine`, `superRefine` or `transform` that does so, a price used in a query's `where`;
- a price the server knows replaces it (a stored or constant price times the requested quantity or the length of a list
  is fine), also written into the request's own objects, or the amount is held between two bounds of the server;
- a value of the request is multiplied or divided by a whole number that is not a power of ten, which makes it a count,
  unless its name says it is a price or an amount;
- the route writes an invoice for someone else, told by its path (`invoices/create`, `invoices/new`);
- only staff or a signed caller can reach the handler (a role check, a secret, a signature), also where the route is
  registered;
- the value passes through code the rule cannot read, such as an unknown function, schema or middleware. Functions that
  only store or log it, and middleware that is not named after a price, an amount or an order, do not count;
- a limit of the interpreter is reached (24 nested calls, 60,000 steps for a handler), or a value grows past 64 places
  in the request or 2,000 parts.

It does not see Mollie, Square, Braintree or Paystack, amounts in cookies or headers, or the page that calls the route.
Java and Kotlin are not covered: the rule runs on the TypeScript engine.

Known limits:

- Remix `action` and `loader` functions are not read.
- A price that another service is asked about with `fetch`, answering yes or no, is still reported.
- A seller who charges on their own account (`stripeAccount`), or who is let in by a comparison of the user's type, is
  still reported.
- A donation that only an id such as `causeId` or a list of funds tells apart, and a top-up sold under a plan, are still
  reported. So are "pay what you want" and a prepaid card reload when nothing else says the buyer chooses.
- zod `.check(...)` and a checked schema handed to `.and(...)` or `.pipe(...)`, a comparison inside a tagged SQL text
  and a server total from an async generator are not read, so the value is still reported.

A finding sits on the amount property of the payment, or on the argument in the route when the route hands the value to
a function of the project that pays.

### Following values (`engine/src/typescript/value_flow/`)

This is an interpreter over the syntax tree that other rules can use. It loads modules with their imports and exports,
runs a function with values of the rule's choosing, follows calls between files of the project up to a fixed depth and
number of steps, and keeps for each value where in the request it came from and whether the server stored it. A rule
implements `Rules` to see calls, comparisons, unreadable calls and the names that are read.
Through default hooks a rule can also see branches and their arms, handlers of failures, writes, constructions and
return values. An `if` that compares a parameter or a `const` text with a text written out runs only the arm that holds,
and the function given to `new Promise` is run.

## Tokens that are trusted without a check (`engine/src/typescript/unverified_tokens/`)

`nitpicker-engine unverified-token-trusted --out <file> --project <folder> --files <list>` reads nothing further unless a
listed file that is not a test may decode a token. It finds every way into the project (`entries/`) with what runs
before the handler, and runs each through the value flow that payment amounts use (`run.rs`): the gates first, then the
handler. A decoding call hands out claims that are marked with its number, and a verifying call, a lookup of the token
or a hand-over to unreadable code marks the token as checked (`judge/`). Claims that reach a refusal, a choice, a
record query, a new token or the user of the request are a finding unless the token was checked on that way. A function
that only hands back what it decoded of its argument is reported where it is called.

Ways in: Express, Fastify and Hono routes with what is registered before them, mounted routers, socket servers, NestJS
handlers with global, class and method guards and interceptors, Next.js route handlers, pages, server actions and
middleware, SvelteKit, workers, and functions given as `context`, `createContext`, `authorize` or `fetch`. A guard that
lets open or unmarked handlers pass is left out for those. tRPC procedures are not entries: their context is.

Not followed: pages that rely only on a middleware that picks the page, CQRS handlers, Remix and React Router loaders
and actions, a `verify` that runs after the answer was sent, and whether a `verify` accepts `none` or ignores the
expiry.

## Rules that ask about types (`engine/src/typescript/rules/typed/`)

A rule asks the compiler through `Types`, which is in one of three states:

- **With the compiler.** Files of the TypeScript project, in the typed pass.
- **Deferring.** The untyped pass reads every file first, in parallel. When a rule of that pass asks a question that
  types would decide, its findings for the file are dropped and the file goes to the typed pass with a
  `deferred-rules=` setting that names the rule. A file whose findings no type can change costs no question.
- **Blind.** A file outside the project, or a run without a compiler. Each question has a fixed answer for "unknown",
  and the rule answers from names and imports: a call is a database, remote or message call by its receiver's name
  and the module that is imported from (`effects/callees/written.rs`), a list is a list by how it is written. When a
  typed rule is selected or the run has a compiler, the file also gets a `!types` row that says why it had no types.

A rule calls `asks_types()` where its answer depends on types; the call also marks the rule as one to defer. `is_blind`
and `is_deferred` are for the code that runs the passes. `Scopes::ask` gives `Default::default()` where nothing is
known, so a question has to be worded so that the default is the answer for "unknown", also when it is negated.

A rule that has nothing to say without types, such as `strict-boolean-expressions`, stays silent on such a file.

What an imported file exports is unknown to a rule when that file does not parse. The importing file is still checked;
the broken file has a `!parse` row of its own. When a rule has to resolve an import and the nearest
`tsconfig.json` does not parse, the file gets a `!parse` row that names the config, because no import can be resolved
without it.

## What our own rules take for granted (`engine/src/typescript/rules/`)

What a rule reports is described for users in [the strict preset](../../typescript-strict-preset.md). These are the
decisions behind it that the names in the code do not tell.

### Database, remote and message calls (`effects/`)

One notion of such a call serves every rule that reads effects: a call is `database`, `remote` or `message`, and may
also be a `write`, `unsafe` (repeating it can write twice) or `cache` (a Redis command).

- **With types** the package decides: the one that declares the receiver's type, then the callee, then the callee's
  type alias (for a declaration of the project the alias comes first, so Sequelize's
  `declare getCustomer: BelongsToGetAssociationMixin<C>` is a query). A Prisma client generated into the project's own
  source is known by the `output` folder of a schema above it or by the first 20 lines of the file. An import of
  `@prisma/client/runtime` is no such sign, since application code takes types from there.
- A database or remote call counts only when its result has a callable `then` or its last argument is a function. The
  exceptions are Node's network modules, the synchronous SQLite drivers and the publish methods of the brokers.
- A query builder also has to run the query there: awaited, returned, collected or ended by a method such as `execute`.
- **Without types** the import decides, then the receiver's name. Such a guess counts only where it is written: only
  effects that a type or an import proves travel through helper functions.
- **Helpers** are followed at most four calls deep. The summary at each depth starts from the one a level shallower, so
  a tag keeps its shortest path, recursion never repeats a helper, and the result does not depend on the order of the
  files. A callback counts only when it runs during the call it is passed to.
- A member of an interface or abstract class has the effects that every implementation has. Test files are no
  implementations.
- `unsafe` needs proof: an argument that is not written out counts as having the key that makes a repeat harmless.

### Loops and collections

- A call is not reported in a loop that it always leaves, for a part of the list (a chunk, a `slice` that moves along),
  for a numbered page or a cursor, in a worker loop that ends on a stop signal, or as another attempt at the same call.
- Whole-collection limits: a constant that no limiter reads is not a bound (`fan_out/`).
- `unbounded-fan-out` leaves `Promise.any` and `Promise.race` alone, because bounding them changes what they return.
- `no-lazy-relation-in-loop` reports proven cases only: a fetch plan that is not a literal counts as one that loads the
  relation. It follows one helper.

### Transactions, locks and retries

- A range from `begin` to `commit` ends at an end marker in a branch only for the calls in that branch, so a guard
  clause that rolls back and returns does not end it for the calls after it (`held_scopes/`).
- A transaction has to show a database call of its own. A lock needs no such proof.
- `no-dual-write` judges a function as a whole, not per branch, and leaves out a relay that publishes stored rows and
  marks them as sent.
- `client_retries/` asks for each kind of failure whether the outer retry repeats it. A test that does not read the
  failure (`attempt < 3`) leaves both branches open. One that reads it in a way the file does not show ends the reading,
  and the failure then does not count as repeated. A retry that repeats only overload answers is left alone.
- The rules for related writes (`orm_sites/`, `transactions/`) know the table behind a builder chain and try only the
  ORMs that the project depends on. The effect tags above can't give a table, which is why both exist.

### Names and declarations

- `no-service-locator` decides by where the called method is declared, never by its name, so a method that is only
  called `get` does not match. Its finding names the file of the lookup and no line, so that edits above keep the
  finding's identity.
- `exhaustive-union-predicate` tells a union of the project from one of a library by where the alias, or an annotated
  declaration of the subject, is written.
- `no-unmapped-exception` follows the functions a handler calls four levels deep, at most 200 of them.
- `no-unhandled-void-promise` judges a method by the declaration that the compiler resolves, so a subclass override
  that can reject is not seen.
- `require-error-listener` counts an argument of a project function as handled when that function listens for `'error'`,
  up to three helpers deep. Without types, a value handed to a function of the file, a relative import or a `this`
  method counts as handed over.
- `timeout-abandons-operation` skips the calls that `require-http-timeout` recognizes as HTTP clients, since that rule
  reports them or accepts their deadline.
- `no-sync-node-api-in-async` has no exemption for work that is moved off the main thread: the allowed forms
  (`fs/promises`, `promisify`, a worker file) leave no synchronous call in an async function.
- `no-unguarded-deleted-items` follows a flag from five uses on, when 80% of them check it.
- `no-task-outliving-resource` does not see the forms listed in the strict preset; they need a data-flow pass.

## Fixes and suggestions of our own rules

A rule writes the change it offers beside its finding, as edits of byte ranges (`support/fixes/`). The code that builds
them is in a `fixes/` folder next to the rule. `--fix` and `suggest` apply what the engine wrote.

- A change that needs types asks for them last, after every check that syntax can decide. In a blind file, or where the
  compiler has no answer, the finding stays and nothing is offered.
- A finding is never held back because its change cannot be written.
- `--fix` runs the engine with the project's compiler. Without one (no native compiler for the
  platform) the rules still report, but the changes that need types are left out.
- `reusable-object-per-call` moves a formatter to the module only when its constructor cannot throw. The engine knows
  that from tables (`value_caches/reuse/hoist/`), not by running the constructor, so it offers nothing for a few rare
  forms the constructor takes: `-x-` and `-t-` parts of a locale, options of another type than documented
  (`minimumFractionDigits: '2'`), a `roundingIncrement` other than 1, and an option written twice.
- `no-mutating-method-in-domain` offers no change: the only call it could rewrite was one through a quoted name on a
  new array, such as `[...xs]['sort']()` (#3495).

## Tables built again for every item (`engine/src/typescript/rules/value_collections/costly_forms/tables/`)

`no-costly-collection-form` reports a `Map`, a `Set` or a grouped object that is made again for every item from a list
that stays the same.

- What counts as a table: `new Map`, `new Set`, `Map.groupBy`, `Object.groupBy` and `Object.fromEntries`, made from one
  list, with steps such as `map` or `filter` in between. It must only be searched (`get`, `has`, a read by key). One
  that grows or is handed on is state of its own.
- When it repeats: in a loop or an iterating callback, or in a function of the file that is called there, also through
  up to 20 functions in between. The callers are remembered, so a function is judged once however many ways lead to it.
- What must stay the same: every parameter and every name of the code around that the table is made from, and what the
  functions of the file read that filter or map its items. A list that any of its names replaces, hands to a function
  that changes it, or calls a method of that is not known to only read (`READING`), is a new list for the next item.
  So is one whose owner has such a method called (`store.load()`), is written by `Object.assign`, or is given to a
  function of another file for its effect alone. A member of `this` or of a global object, `Math.random()` and a
  member that a `while` loop waits for are never known to stay the same.
- Lists that are short for certain are left alone, and so are loops with a fixed number of turns.

`Effect.map`, `Option.flatMap` and the like (`SINGLE_VALUES`) run their function once, so they are no loop for any rule
that asks for the role of a callback. A loop around such a step still repeats what is in it.

It does not follow a function that another file calls in a loop.

## Lists that a name, a member or a result holds (`engine/src/typescript/rules/support/declared/arrays/`)

`no-partial-output-assertion` accepts `toContain` on a list. Without type information it follows the subject to the
place that says so: a stated type, a literal, or a function's stated or returned value, in this file or in one it
imports. The way from the subject to the list is kept as steps (a member or an item), so `report.rows[0].ids` is looked
up in the type of `report`. It reads interfaces with what they extend, joined types, `Record`, index signatures, and the
built-in types whose members stay the same (`Partial`, `Pick`, `Readonly` and so on). A type assertion counts for what
it states, else for the value under it. Both sides of `??` and `||` must be lists.

`Omit` and `Pick` hide the members that their written keys leave out. When there are several places to look (the types
an interface extends, an assertion and its value), one that fails leaves no trace for the next (`tried`).

A `let` keeps the type of its first value in TypeScript, so it counts as the list it starts as. In a JavaScript file a
variable that is set again may hold anything and is reported.

Lines of a text are not a list here: a function that splits text for the member that is asked for, also through other
names, is still reported, whatever its stated type is. An `export * as name` is not followed.

## Lost updates (`engine/src/typescript/lost_updates/`)

`nitpicker-engine lost-update --out <file> --project <folder> --files <list>` walks each function, method and module body
that no other code of the project calls, forwards, with a small interpreter over its own tree (`ir/`, `eval/`). Calls of
project functions are followed; a value remembers which row and column it was read from and whether a sum changed it
(`value/`). `libraries/` turns the calls of each database package into reads, writes, transactions and locks. At every
write `judge/` asks whether the stored number was computed from the same row (`rows.rs`) and whether something stops a
second request (`protection.rs`): a condition on the old number or a version, a claim or lock, or a transaction level
that fails on the database in use. It needs no types and no installed packages.

The database comes from `schema.prisma`, `dialect` and `type` options, driver imports and compose files
(`project/databases.rs`). Three facts hold only for some library versions and are entries of
`shared/library-behaviours/behaviours.json`: the version is read from the lockfile or the declared range.

It stays silent where the code does not show what decides: a database, a level from a variable, a row or a client from
a caller that is not there, or a function of a package that gets the transaction. Names decide which numbers are left
alone (`names.rs`): versions, dates, prices, sort orders, positions, steps, levels, streaks, retries, turns, best results,
attempts that are not against a person, and the rows of jobs, queues and imports.

Two limits are known. A lock that was already released before the read still counts as held, and a queue processor that
runs one job at a time is still reported.

## Stored secrets in answers (`engine/src/typescript/stored_secrets/`)

`nitpicker-engine stored-secret-in-response --out <file> --project <folder> --files <list>` runs every function, method
and module of a project with a small interpreter over the owned tree of `engine/src/typescript/syntax/`, which the lost
update check reads too. Objects live in a heap, so that `delete`, an assignment and a spread act as they do when the
code runs (`value.rs`, `eval/`). A query of a database library gives a row that holds the secret columns of its model:
`models/` reads `*.prisma` files, Drizzle tables, TypeORM entities and Mongoose and Sequelize definitions, and
`libraries/` applies what each query selects, omits or joins. Where no model is declared, a column counts once the code
writes it into the row, reads it off it or names it in a query.

`answers/` finds what is sent: route handlers, procedures, controllers, server actions, loaders, props of client
components, the NextAuth session, signed tokens, cookies and sockets. Which names are secrets is in `names.rs`; a plain
`password` counts only for a record that signs somebody in. A finding is placed on the part of the written expression
that holds the row, and where a helper sends what it is given, on the argument of the caller.

The rule is silent where the code does not show what is sent: options of a query from elsewhere, a function, middleware
or interceptor that cannot be read and gets the row, keys that are worked out, a schema from a package, a branch that
only runs outside production, a folder named `internal`, and tests. Some things silence more than one answer: code that
replaces `res.json`, `res.send` or the `json replacer` silences every answer of the project, though not its tokens; a
global hook, setting or middleware of a library that may strip columns silences that library; and a sign-in of the app
that writes `req.user` itself hides what Passport loaded.

## Changes to stored rows that have no effect (`engine/src/typescript/row_changes/`)

`nitpicker-engine row-change-without-effect --out <file> --project <folder> --files <list>` reads the listed files that
are not tests, all of them when one names `mongoose`, `sequelize` or `typegoose`, and none otherwise. A Mongoose
document and a Sequelize instance keep their data inside, so `delete` of a stored field and a value under a name the
model does not have change nothing that is sent or saved.

It works in three steps:

- `models/` builds every model first (schemas, NestJS and Typegoose classes, `define`, `init`,
  `sequelize-typescript`), then applies what else the files do to them (`add`, `virtual`, plugins, hooks,
  associations, `toJSON`).
- `flow/` says what an expression stands for: a row, a list of rows, a plain object or unknown. It follows variables,
  imports, returns and the arguments of every caller. A place that may hold a row or something else is unknown.
- `judge/` reports a `delete`, `Reflect.deleteProperty`, assignment, `Object.assign` or `set`. A value under an unknown
  name is reported only when nothing reads it and the whole row is then sent, turned into JSON, copied or saved.

The library behaviours `delete-keeps-field` and `unknown-field-dropped` of `mongoose`, `sequelize` and
`sequelize-core` (see library behaviours in `docs/internals.md`) say for which installed versions a finding holds.

It stays silent when a query or the model leaves the field out, when the field is emptied as well, inside a `Mixed` or
JSON field, for a model or schema with any plugin, for lean and raw rows, plain copies and other libraries, and whenever
a query option, a helper or a caller cannot be read. Where it cannot tell what a model does, it also stays silent: a
`toJSON` that does more than delete and empty fields, a hook or method it cannot find, a column getter, and, for names
ending in `id`, an association it cannot follow.

## Queries that leave their transaction (`engine/src/typescript/outside_transaction/`)

`nitpicker-engine query-outside-transaction --out <file> --project <folder> --files <list>` reads the listed files that
are not tests or generated and name a transaction. It reads imports through the same module reader as payment amounts.
Test and generated files neither carry findings nor set project-wide settings.

- `openers.rs` finds each transaction: a callback given to `$transaction`, `transaction`, `execute` after
  `transaction()` or `transactional`, or one opened by hand, which lasts until a commit or rollback.
- `things/` says what a name stands for: a client, repository, model, class instance or function, also through injected
  constructor parameters, base classes, barrels and path aliases.
- `walk/` runs through the code of the transaction. A query counts when it is awaited or returned, does not mention the
  transaction, and runs on a client of the same pool. A called function is read once for each set of clients it is
  given, at most 8 calls deep. A nested call that takes the outer handle, and a nested MikroORM `transactional`, count
  as part of the outer transaction.

Not seen: a named function handed to an array method, a client behind a lazy getter, a handle kept in an object, a
commit made in a helper or passed to `then`, and which of two injected clients of one class belongs to which database.

A new ORM needs its client in `things/packages.rs` and its query methods in `query/`.

## Queue consumers that hide their failure (`engine/src/typescript/hidden_failure/`)

`nitpicker-engine hidden-job-failure --out <file> --project <folder> --files <list>` finds the queue consumers that
hide the failure of their own work and then settle the message. It resolves names through imports, path aliases and
the packages of the workspace, with the same files and names as `work-outlives-timeout`, without types. A finding sits
on the word `catch`, or on the call of a function of the project that hides its failure (up to three calls deep).
`data.subject` is `Class.method` for methods, otherwise the queue, subscription or consumer group, or the handler.

A consumer (`consumers/`) is the function a queue library calls for a message. It is found through the package that a
receiver comes from, also through a written type such as `private channel: Channel`, and through decorators,
`aws-lambda` types and the `queue` method of a Cloudflare Worker's default export. Lambda, Cloudflare and NestJS
`@EventPattern` consumers are found through written types, so JavaScript files have none of them.

| Library                                                        | The message is settled when the consumer                    |
| -------------------------------------------------------------- | ----------------------------------------------------------- |
| Bull, BullMQ, pg-boss, Bee-Queue, Agenda, `@RabbitSubscribe`   | returns (Bull with `done`: calls `done()` without an error) |
| KafkaJS                                                        | returns; with `autoCommit: false` or `eachBatchAutoResolve` |
|                                                                | off, calls `commitOffsets` or `resolveOffset`               |
| Lambda with SQS, Cloudflare Queues                             | returns                                                     |
| amqplib, Pub/Sub, NestJS `@EventPattern` with a broker context | calls `ack` or `commitOffsets` after the failure            |
| sqs-consumer                                                   | returns the message, or `alwaysAcknowledge` is set          |

A `catch` or `.catch` hides the failure when every statement in it only logs, formats, notes something on the job,
settles the message, or keeps a value that ends only in a log or in the result, also a list that the `catch` fills.
A project function that only does that counts as a log. One with the name of a log that stores, sends or publishes
something records the failure elsewhere. The `try` must hold all the work of its path: awaited calls and calls whose result is unused, except
logs, the queue's own calls and reads.

It stays silent where the loss is acceptable or the code does not show enough (`losses/`): a `throw` after the `try`,
one item of many within a job, a queue that is filled on a schedule, an acknowledgement before the work, a result that
is read (`waitUntilFinished`, `returnvalue`, a `completed` listener), names such as analytics, metrics or cache, and
`noAck`. Polling with `ReceiveMessageCommand`, `finally` without a `catch`, processors given as a file path, handlers
that a base class calls, `Promise.allSettled` and Inngest, Trigger.dev, Temporal or Graphile Worker are not followed.

## Partial cloud batch failures (`engine/src/typescript/rules/cloud_batches/`)

`no-ignored-cloud-batch-failure` uses the operation table in `sdk.rs`: package, client export, command export
and failure fields. The AWS SDK v3 services return item failures in a successful response. This service-level
contract does not need a client-version range; the SDK operations and their output shapes are fixed by the named
exports. The TypeScript and JavaScript production presets share the same engine rule.

`imported` resolves ESM named and namespace bindings through scopes and constant aliases, so a shadowed name or
an unrelated `send` is not an SDK operation. Receivers are local constructions, imported SDK parameter types, or
`DynamoDBDocumentClient.from` with a known DynamoDB client. `stable.rs` traces at most 64 bindings and rejects
writes, custom middleware, unknown escapes and constructor/prototype customizations. These can turn partial
failures into thrown errors; inspecting only the original constructor would reject correct wrappers. A client
passed to SDK deletion waiters also escapes, so independent postcondition checks stay silent.

`responses.rs` follows discarded values, local aliases, awaits and request-error-only `catch` results. At most
32 aliases and 128 steps are followed; exceeding either budget leaves the call unknown. Only no reads or HTTP
`$metadata` reads prove the failure output was ignored. Every other property read is unknown: a caller might
compare successful-item counts against the input. Returned values, calls that receive the response, rest patterns,
callbacks, and `then` or `finally` handlers also stay silent. A `finally` handler can verify the postcondition
independently even though it receives no response. No fix is offered because retry policy and failure reporting
belong to the application.

The proof pins two real discarded DynamoDB responses, a real forwarding wrapper whose response is dropped by a
seeded patch, and an S3 example that waits for deletion. No project code is executed. SDK-specific Java and Rust
ports need separate identity and exception evidence (#7139), particularly Java S3 aggregate exceptions.
