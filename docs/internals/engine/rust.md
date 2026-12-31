# Engine, Rust

## Query per item, Rust (`engine/src/rust/rules/per_item/`)

`no-io-in-loop` (`io/`, `batch/`) reports a sqlx, diesel, tokio-postgres, postgres, sea-orm or Redis query run once
per item, only when one statement could do the same for all items. Items are walked by a `for` loop, an iterator
closure, a stream (`stream::iter(ids).then(..)`, `.buffered(8)`), or a `while let` that takes the next value of an
iterator or the next row of a query. The query is in the loop, or in a project function or method whose only work is
that query and that gets the item.

- **Functions that only pass the call on** (`io/relay.rs`), such as a service method that calls a repository, are
  followed up to four calls deep.
- **A tree read one node at a time** (`io/tree.rs`): a function that reads the children of a node and calls itself for
  each child is reported at its query, since one query per level would do.

- **Statements** (`batch/statements/`): a lookup or a delete whose condition compares a column with `=`,
  an insert of one row, and an update by key that writes constants. Not a condition with a range, `LIKE`, `!=`, `NOT`,
  a list or a text search, an update with a value per item or that adds to a column, any diesel update or
  `do_update`, `clock_timestamp()` inserts, `LIMIT`, row and advisory locks, system tables, migration tables, a table named after a cursor,
  checkpoint, watermark, offset or progress, an insert into a roles table, and SQL that differs per item, such as its
  table. For sea-orm a `find_by_id` and a `find` with one `eq` on a column (`is_in`), for Redis a `get` (`mget`).
- **The list** (`batch/around/data.rs`) must be data: a parameter or a field of one, an awaited or queried value, or a
  list of `self` in a method that takes `self` or inserts a field of `self`. A constant, a fixed or capped list, a
  number range, chunks, split text, a call of unknown size, a parameter every caller writes out, `while` and `loop` are left.
- **The pass** (`batch/around/`): left when it awaits work that is not a query, hands the same connection to a project
  function that does more than query, sleeps, prints, opens a transaction or runs a script; when the query runs only
  after a lookup missed, in a branch that then leaves the pass, or beside a branch that does something else; when a
  pass uses what the previous one fetched, reads a table the loop writes, or changes or inserts into one twice; when a
  new id is used further; when it picks one item or stops early; when a failed write is handled per item; and when a
  write records what was sent. A write under another condition is reported. So is a lookup that asks elsewhere on a miss.
- **A skipped item.** A write is left when an earlier call for the same item can fail and then skips it
  (`if let Err(e) = store.delete(id).await { continue; }`), and so is a sea-orm insert whose `last_insert_id` is read.
- **The item's own store.** A method on a value that is taken from the item (`let store = stores.of(&item.shard)`) is
  left: each item may ask another database.
- **Names.** A path, function or list named after set-up work (`migrate`, `seed`, `config`, `schema`, `table`, `args`,
  `lock` and others in `ONE_OFF`), a function named as a per-row fallback, and lists of owners, admins or roles are
  left. So is every file that mentions SQLite, where a query is no round trip, and a function declared twice.

HTTP requests are not reported: a batch endpoint does not show in the code.

## Methods on another value, Rust (`engine/src/rust/rules/methods/`)

`users.by_id(id)` names no function, so the rules ask this folder which project method it runs. `no-io-in-loop`,
`no-regex-compiled-per-call`, `no-repeated-keyed-scan`, `no-unbuffered-file-io` and `no-http-client-per-call` use it.

- `called` (`chain.rs`) writes down, while one file is read, what is known about the receiver as text: a type or the
  result of a function, then fields, methods and an opened `Option` or `Result`. A call that names its function gives
  the same path as before.
- `Facts` (`facts.rs`) are the fields, return types, methods, traits and implementations of one file, without tests.
- `Index` (`index.rs`) resolves the text once every file is read. References, `Arc`, `Rc`, `Box`, actix `Data` and
  axum `State` and `Extension` are looked through. A trait object or a generic with a trait bound gives the method
  only when the project has exactly one implementation.
- There is no answer when a step is unknown, when two methods have the same name on the type, or when the method is
  not declared on the type itself, which covers a project `Deref`.

`engine/src/rust/typed/` also works out types, for the repeated-code and design checks. It reads every file of the
project first and answers from syntax nodes. The rules read one file at a time and may only keep text between files, so
they can't use it as it is.

`no-repeated-keyed-scan` uses it for a function or method that searches a list by a key it is given
(`loops/keyed_scan/searched/`): reported at the search when a loop calls it with a key from each item while the list
stays the same. The key must be required for a match (`a == key && ..`), not one of several ways to match; with several
keys, any of them may come from the item. Left alone:

- an array of fixed size or an `ArrayVec`, and a caller that walks one value or a few written-out items;
- a list that the loop changes or replaces, also through a method it calls, and a change to one field of an element
  (`nodes[k].alive = false`) when the search reads that field (`changes.rs`); a list of the type itself may grow, because
  a map beside it can grow with it;
- a list reached through a value that the loop replaces, such as `node = node.child(part)` (`during.rs`);
- a list that the search itself reorders or shortens, and a `&mut` list parameter;
- a search that only runs when a map lookup with the same key found nothing (`if let`, `match`, `let .. else`, `or_else`) (`few.rs`);
- a test that also compares the start or end of a text, and `all(|one| one.id == id)`, which no lookup answers.

`no-http-client-per-call` still leaves a method that takes `self` by value, also when it is followed this way.

## Network calls without a time limit, Rust (`engine/src/rust/rules/timeouts/`)

`no-http-client-without-timeout` starts at each call that makes a client, a request or an endpoint (`site.rs`) and
asks whether something limits the wait.

- **What limits it** (`limits/`): a `timeout` method on the client, its builder, its request or its endpoint; a
  function such as `tokio::time::timeout` or `with_deadline` around the future; a `select!` or `race` with a sleep, also
  a pinned one made before it; a `Timeout` layer around a channel. Not a pool, lock, channel, socket or idle limit, nor `None`.
- **Which value it is on** (`flow.rs`): the value is followed through `let` and assignments in its function, until it
  is awaited, a `ureq` request is sent or `connect_lazy` is called: what comes after is the answer or the channel. A
  block gives only its last expression, so a request sent in an inner block does not reach the variable that takes the
  block's value. A limit around an awaited value covers what comes after it, so it does not count for the request
  before. Backwards, what a limit covers is collected once for the file (`Covered`), through variables and through the
  `spawn`, `push` and `extend` calls that fill a collection. A limit that is a method, as in `request.timeout(L)`,
  covers the value it is called on and what that is made from, not what is given to it: a client inside
  `Market::of(client).with_timeout(L)` has no limit. Of a `select!` only the futures of the branches are covered, not
  the code they run after.
- **A client that is sent from in its function** needs its limit there. One that leaves the function, or an endpoint
  that connects, is accepted when the file limits any request, unless that limit is on another client built in the
  file, or in test code.
- **A function that runs under a limit** (`callers/`). Findings wait until every file is read. One is dropped when
  every call of its function outside tests is under a time limit, or in a function for which that holds. That does not
  help a client that the function returns or stores, since its requests run later. A function given by name
  (`urls.iter().map(load)`) counts as called there. A call goes to every function it may run: a method call to
  methods, `Type::name(..)` to that type, and with the same number of arguments; the same file or the named module
  first. Calls are only read in packages that use one of the libraries or depend on another package by its path.
- **A value given to a function** may get its limit there, so the request, builder or endpoint is accepted, unless that
  function is in the same file, names no limit and does not hand the value on.
- A file with no time limit at all reports each client where it is built, without these questions.
- `Endpoint::connect_with_connector` and HTTP/2 keep-alive pings are accepted, as is code for a browser
  (`cfg(target_arch = "wasm32")`, or a module named `wasm`).

Known limits:

- The generated `Client::connect(url)` of a `tonic` service is not seen: its code is written at build time.
- A limit that a request gets in another file, such as `set_timeout` on each request, is not seen.
- `connect_timeout` alone is accepted, although it does not limit the answer.

## Failed reads that look like nothing found, Rust (`engine/src/rust/rules/failures/as_empty/`)

`failed-read-as-empty` is the Rust half of the [TypeScript rule](typescript.md) of the same name, and both take their
verbs and things from `engine/src/wording/`. It starts at each awaited call that reads by its name, or query, whose
failure is dropped, and goes through the function as it runs when that read has failed (`walk/`). Each value is worth
something there: `Failed` (the `Result` itself), `Reason` (its error), `Empty`, `Full`, `Built` on an empty one, or
nothing known. A branch that such a value decides is taken, any other one is followed both ways, and the walk ends as
handled where the failure is passed on, asked for its kind, given to a call that is no log, or put into an answer.
`harms/` then judges what ran on each path:

- **Skipped** (`skipped.rs`, `claims.rs`): a removal did not run, and later code removes something else, marks
  something as done, makes the thing anew, or answers with success.
- **Again** (`again.rs`): something is made only because nothing was found, and names or tables say that it is what
  was looked for.
- **Replaced**: the stored value is written with one built on the empty value, or with a new random one.

A function that hands the empty value on is a helper. `facts/join.rs` finds its calls in every file of the run, for up
to two helpers in a row, and only when the name and number of parameters fit one function. Each file is reduced to
`Facts` before that, so no syntax tree is kept.

It stays silent for:

- a failure that is told apart: an arm or `if let` that names one kind of error and answers differently, a flag
  such as `failed = true` that later code reads, or a `bool` from a function named after work (`process_page`);
- a read that can't fail: the function it names is in the run and holds no `?`, `.await` or query;
- a second row that the store refuses: `ON CONFLICT`, an upsert, a caught duplicate, a lookup by primary key or
  through the project's own `find_by_id` before a model with that id, an insert whose failure is answered by looking
  again, a write in the PostgreSQL transaction that the failed read cancelled (`refused.rs`), or a unique key over the
  columns that were asked for (`facts/unique.rs`);
- things that exist once by name (buckets, tables, Kubernetes objects, key-value stores), limits and quotas, caches,
  what is `expired` or `old`, files, locks, bodies of requests and schema versions;
- skipped work that later code makes up for with a second look or a removal by condition.

`facts/sources.rs` collects the unique keys, only when there is something to report. They come from `CREATE TABLE`,
`CREATE UNIQUE INDEX` and `ALTER TABLE` in the `.sql` files and the strings of the `.rs` files, and from the tables and
indexes that SeaORM migrations build in Rust (`facts/migrations.rs`). It reads below the outermost folder with a
`Cargo.toml`, and for a table not found there below the folder with `.git`, or without one in folders beside the
Cargo folder such as `database` and `migrations`. A SeaORM model stands for the table in its `table_name`, or for the
table of the same name, singular or plural. Partial indexes don't count. A key also refuses
the row of a saving helper such as `store_user`, but only when `facts/declared/saving.rs` finds that the helper does
nothing but insert. An `ON CONFLICT (id)` still counts as an insert, because the id is new. An update, a removal, an
upsert or a call into another helper that is given the store makes it a change, which stays reported.

A walk stops after 40,000 steps and a file after 400,000, where copying what is known also costs steps, and both then
report nothing more. A function of more than 50,000 syntax nodes (about 5,000 lines) is not read.

Known limits:

- An insert whose table name is put into the SQL from a constant (`INSERT INTO {USERS}`) names no table, so its unique
  key is not seen and the place is reported.
- Unique keys that are only written as attributes of a SeaORM model or in a Diesel `table!` are not read.
- A saving helper that only inserts, but logs a text that starts with a word such as `update`, counts as one that changes
  the row, so a refused insert through it is reported.

## Results with no failure to answer

`rust/rules/certain/` reports marks, not findings: `_CertainResult`, and `_CertainResult-in-tests` for test code. The
preset asks for them beside its rules, takes the places out of what clippy reports
(`languages/rust/adapters/rules/certain-results/`) and never shows them. A mark must have the line and column clippy
gives: the start of the whole call chain, or of the `let`. Two unwraps in one chain share that place, so such a chain
gets no mark. The patterns are compiled with the engine's own `regex` and `fancy-regex` crates once every file is read,
because a constant may be in another file. `dialect.rs` holds what the package's own copy may not read: patterns that
need Unicode tables it is built without, and syntax newer than its version. A constant is known by the file and the name
it has there, so the constants of a program and of its library stay apart; a name two constants of a file share, or that
a `cfg` chooses, has no known text. The items of `lazy_static!` and `thread_local!` are read from a copy of the file with
the macro's own words blanked, so each item keeps its place. A `write!` into a `String` still fails when a `Display` of
the project returns an error by itself; `to_string()` and `format!` panic there too, so the mark stays.

## One parse for several commands (`engine/src/rust/crates/listed.rs`)

The Rust checks ask `rust-structure`, `rust-reuse`, `stated-values` and `rust` in one `project-checks` run. While such a
run has a step whose name starts with `rust`, `keeping()` holds every parse, found again by the file's listed path, so
the commands of that run parse each file once. The project outlines of the `rust` command come from the same parses.
The search for test modules (`rust-structure --test-files`) is a run of its own before it. A command that stops fails
only its own check; when the process dies or runs out of time, every check of the run reports a failure. The run gets
the analyzer's deadline, or else the ceiling of a tool run.

With a file of the run unread (a syntax error or too deep), the `rust` command drops the findings rules made in
`finish`, from all files together: the unread file may hold the fact that keeps such a rule quiet. The findings made
while checking one file stay. So do the marks (`_CertainResult`, `_QuietErrorDrop`), which only hide another tool's
findings, and `no-unused-public-item`, which looks for uses in the text of every file. The preset also drops the
findings located in the unread files and reports a tool error that names them. Java runs do not withhold anything.
