import type { RuleText } from './rule-text.mts';

export const LIBRARY_RULES: readonly RuleText[] = [
  {
    rule: 'no-skipped-pool-settings',
    summary:
      'Parallel work (`par_iter`, `rayon::join`) that runs outside the worker pool configured with `stack_size` or `num_threads`, or before `build_global()` sets up the global pool.',
    why: 'Work outside `pool.install(..)` runs on the global pool, and work before `build_global()` starts the global pool with default settings, so the larger stack or the thread count silently does not apply.',
    allowed:
      'Run the work inside `pool.install(..)`, and build the global pool before any parallel work.',
  },
  {
    rule: 'no-moving-image-in-tests',
    summary:
      'A test starts a testcontainers image that a registry publishes, such as `redis` or `postgres`, at the tag `latest`.',
    why: 'The registry decides which version runs, so the same commit starts passing or failing when a new image is published.',
    allowed:
      'Name the version you test against, such as `with_tag("17.2")`, or keep the one the module image pins.',
  },
  {
    rule: 'no-http-client-without-timeout',
    summary:
      'A `reqwest` async client, a `ureq` agent, `reqwest::get`, a `ureq` request function or a `tonic` endpoint that connects, with no time limit.',
    why: 'A server that stops answering keeps the request, and the task that waits for it, forever. `reqwest::blocking` and `reqwest` 0.8 and 0.9 stop after 30 seconds on their own and are not reported.',
    allowed:
      '`.timeout(..)`, or `.connect_timeout(..)` with `.read_timeout(..)` for long downloads, on the client, the endpoint or the request, or `tokio::time::timeout(..)` around the request. When a client or a channel leaves the function, a limit on requests in the same file is accepted; a limit set only in another file is seen only when it is around every call of the function that sends.',
  },
  {
    rule: 'no-unchecked-response-json',
    summary:
      'A `reqwest` answer decoded with `.json()` before its HTTP status is checked, as a type that has no field for an error.',
    why: '`send()` succeeds on a 4xx or 5xx answer. The error answer then fails as a decode error, or reads as empty fields, and the status is lost.',
    allowed:
      '`.error_for_status()?` before `.json()`, or a check of `.status()`. A type with a field such as `error`, `code` or `status`, an enum, a decode error that is dropped (`.ok()`, `if let Ok`) and a `reqwest-middleware` client, which may check the status itself, are not reported.',
  },
  {
    rule: 'no-io-in-loop',
    summary:
      'A database query (sqlx, diesel, tokio-postgres, sea-orm) or Redis read run once per item of a loop, iterator closure or stream, directly or through a project function or method, that one statement for all items could replace.',
    why: 'Each item costs a round trip, so the time grows with the data.',
    allowed:
      'One statement for all items: `= any($1)`, `eq_any`, `is_in`, `unnest`, several `VALUES` rows, or `mget` for Redis.',
    heldBack:
      'Not run by the preset: new projects still bring up a few debatable or wrong findings (#5142).',
  },
  {
    rule: 'no-regex-compiled-per-call',
    summary:
      'A constant `Regex`, `RegexSet` or `Selector` compiled again for every item of a loop or iterator.',
    why: 'Compiling costs far more than matching, and no loop is visible where the compile is.',
    allowed: 'Compile it once in a `static` `LazyLock`.',
  },
  {
    rule: 'no-uncommitted-transaction',
    summary:
      'A transaction (sqlx, tokio-postgres, postgres, rusqlite) that writes and reaches a success exit without `commit()`.',
    why: 'Dropping a transaction rolls it back, so the function returns success and the writes are gone.',
    allowed: 'Commit before the success exit, or call `rollback()` where undoing is meant.',
  },
  {
    rule: 'no-ignored-failure-in-transaction',
    summary:
      'A statement in a PostgreSQL transaction (sqlx, tokio-postgres, postgres, SeaORM, Diesel) whose failure is dropped or only logged before the transaction commits other writes.',
    why: 'After a failed statement PostgreSQL refuses the rest of the transaction, and `commit()` still answers `Ok` while it keeps nothing. The function reports success and every write is gone.',
    allowed:
      'Pass the failure on with `?`, roll back and tell the caller, or run a statement that may fail in a savepoint (`tx.begin()`) or outside the transaction. `ON CONFLICT DO NOTHING` keeps an expected duplicate from failing.',
    reportOnly: true,
  },
  {
    rule: 'failed-read-as-empty',
    summary:
      'A read whose failure is turned into an empty answer (`unwrap_or_default`, `.ok()`, `if let Ok`, an `Err` arm that gives `None`), after which a removal is skipped although the function reports success, something is made a second time, or the stored value is overwritten.',
    why: 'A database that does not answer then looks the same as "nothing found": the clean-up is reported as done, a second account is made, or settings are replaced with an empty list.',
    allowed:
      'Pass the failure on with `?`, tell the caller, stop the work, or return a result that tells "none" from "could not load". A log line alone is not enough. An insert that a unique key or `ON CONFLICT` refuses is fine.',
    reportOnly: true,
  },
  {
    rule: 'not-found-never-returned',
    summary:
      'An error of `execute` (sqlx) that is checked for `RowNotFound`, inline or by a function handed the error and its answer.',
    why: 'An update or delete that matches no row succeeds with no changed rows, so the "not found" answer is never given and the caller is told that it worked.',
    allowed:
      'Check `rows_affected()`, or use `fetch_one` (with `RETURNING` for a write, where the database has it), which does fail with `RowNotFound`.',
    reportOnly: true,
  },
  {
    rule: 'no-formatted-sql-query',
    summary:
      'Text put between the quotes of an SQL string with `format!`, `+` or `push_str` (sqlx, tokio-postgres, postgres, deadpool-postgres, rusqlite, diesel).',
    why: 'A value with a quote in it ends the string, so the statement breaks or runs what the value says.',
    allowed:
      'Bind the value as a parameter, or double its quotes where the statement takes none (`CREATE ROLE ... PASSWORD`).',
  },
  {
    rule: 'no-axum-path-syntax-mismatch',
    summary:
      'A route whose parameters are written for another axum version: `/:id` with axum 0.8, `/{id}` with axum 0.7.',
    why: 'Axum 0.8 panics on the old form when the router is built. Axum 0.7 takes `/{id}` as plain text, so the route never matches, and panics on `/{*rest}`.',
    allowed: '`/{id}` and `/{*rest}` from axum 0.8 on, `/:id` and `/*rest` before.',
  },
  {
    rule: 'no-blocking-call-in-async',
    summary:
      '`std::thread::sleep`, or a `std::process::Command` run to its end, directly inside async code that runs on Tokio.',
    why: 'Tokio runs many tasks on a few threads. A thread that sleeps or waits for a program runs none of them until it is done.',
    allowed:
      '`tokio::time::sleep(..).await`, `tokio::process::Command`, or `spawn_blocking`. The body of `#[tokio::main]` or of a `block_on`, tests, folders of command line tools and functions that print to the terminal are left alone. A blocking call inside a sync helper or closure is not seen.',
  },
  {
    rule: 'no-unflushed-async-writer',
    summary:
      'A `tokio::fs::File`, or a Tokio `BufWriter` or `BufStream`, that is written and then dropped without `flush`.',
    why: 'The last write to a Tokio file still runs in the background when `write_all` returns, and a buffered writer keeps its bytes until it is flushed. Dropping either loses the error or the bytes, and a reader may see a short file.',
    allowed:
      '`flush`, `shutdown`, `sync_all`, `sync_data` or `into_std` after the last write, `tokio::io::copy` into the writer, or handing the writer on. A `flush` on only some of the paths is accepted.',
  },
  {
    rule: 'no-unbuffered-file-io',
    summary:
      'A `std::fs::File` or `tokio::fs::File` written or read in small pieces, or given to `serde_json`, `bincode`, `ciborium` or `rmp_serde`, with no buffer in between.',
    why: 'A file has no buffer of its own, so every small write or read is a system call. A serializer makes thousands of them.',
    allowed:
      'Wrap the file in `BufWriter` and call `flush()` after the last write, or in `BufReader`. Left alone: blocks of unknown size, a few fixed items, loops that wait, a flush or sync after every record, seeks, reads from a `&mut File` parameter and tests.',
    reportOnly: true,
  },
  {
    rule: 'no-http-client-per-call',
    summary:
      'A `reqwest` or `ureq` client built and used on every pass of a loop, in an iterator or stream closure, in an axum or actix handler, in a method, or in a function one of these calls.',
    why: 'Each client has its own connection pool, so every request opens a new connection and repeats the TLS handshake.',
    allowed:
      'Build the client once and keep it in a field, the application state or a `LazyLock`. Left alone: constructors, `main`, command types, settings that come from a parameter or the item, cookie stores, a few fixed items and tests.',
    reportOnly: true,
  },
  {
    rule: 'no-cancel-unsafe-select-in-loop',
    summary:
      'A `tokio::select!` in a loop with a branch that reads or writes in several steps, such as `read_exact` or `read_line`, on a value that outlives the turn.',
    why: 'When another branch finishes first the future is dropped with the bytes it already took, so the next turn reads from the middle of a message. A `write_all` dropped this way has sent only a part.',
    allowed:
      'Keep the future across turns (`pin!` it outside the loop), read in its own task and select on a channel, or use a cancellation safe call such as `read_buf`. Not reported when every other branch leaves the loop or gives the `select!` a constant such as `None`.',
  },
];
