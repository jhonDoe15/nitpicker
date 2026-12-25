# Engine, Rust

## Query per item, Rust (`engine/src/rust/rules/per_item/`)

`no-io-in-loop` (`io.rs`, `batch/`) reports a sqlx, diesel, tokio-postgres or postgres query run once per item of a
`for` loop or iterator closure, only when one statement could do the same for all items. The query is in the loop or
in a project function whose only work is that query and that gets the item.

- **Statements** (`batch/sql.rs`, `batch/table.rs`): a lookup or a delete whose condition compares a column with `=`,
  an insert of one row, and an update by key that writes constants. Not a condition with a range, `LIKE`, `!=`, `NOT`,
  a list or a text search, an update with a value per item or that adds to a column, any diesel update or
  `do_update`, `clock_timestamp()` inserts, `LIMIT`, row and advisory locks, system tables, migration tables, a table named after a cursor,
  checkpoint, watermark, offset or progress, an insert into a roles table, and SQL that differs per item, such as its
  table.
- **The list** (`batch/around/data.rs`) must be data: a parameter or a field of one, an awaited or queried value, or a
  list of `self` in a method that takes `self` or inserts a field of `self`. A constant, a fixed or capped list, a
  number range, chunks, split text, a call of unknown size, a parameter every caller writes out, `while` and `loop` are left.
- **The pass** (`batch/around/`): left when it awaits work that is not a query, hands the same connection to a project
  function that does more than query, sleeps, prints, opens a transaction or runs a script; when the query runs only
  after a lookup missed, in a branch that then leaves the pass, or beside a branch that does something else; when a
  pass uses what the previous one fetched, reads a table the loop writes, or changes or inserts into one twice; when a
  new id is used further; when it picks one item or stops early; when a failed write is handled per item; and when a
  write records what was sent. A write under another condition is reported. So is a lookup that asks elsewhere on a miss.
- **Names.** A path, function or list named after set-up work (`migrate`, `seed`, `config`, `schema`, `table`, `args`,
  `lock` and others in `ONE_OFF`), a function named as a per-row fallback, and lists of owners, admins or roles are
  left. So is every file that mentions SQLite, where a query is no round trip, and a function declared twice.

HTTP requests are not reported: a batch endpoint does not show in the code.

## Engine leftover work, Rust (`engine/src/rust/starts/`)

What a Rust call leaves running when it returns, read from the sources and the crate model. A rule asks
`starts::model(files)` and gets, for each call that starts something: `via` (`task`, `blocking`, `thread`, `pool`),
`waited` (the handle is stored in or pushed into a field, or aborted), the `task` that runs apart, the `site` of the spawn and the
call `path`. A handle that is awaited, joined, returned or passed on is not a start. An `async fn` passes on what it
starts only where it is awaited.

`rust-starts --files <list> [--out <file>]` writes every start in the findings report format; no run includes it.
Only `.rs` files are read; a file that cannot be parsed is a hand-back.

The spawns known are those of `tokio`, `std::thread`, `async_std`, `actix_web::rt`, `actix_rt`, `rayon` and
`wasm_bindgen_futures`, by the path the crate model gives the call. A glob import the engine cannot read hides that
path, so a spawn written from its crate is taken as written.

Known limits:

- Only calls named by a path, `self.` or `Self::` are followed: not a method on another value, a trait object or a
  call through a macro. A spawn method on a value is read only when `Builder::new`, `Handle::current` or
  `Runtime::new` makes the value in the same chain or `let`.
- Macro bodies are not read, so a spawn inside one is missed and a handle used inside one counts as handed on.
- Of several functions with one path (`cfg` variants, two trait impls on a type) only the kinds of start every one
  of them makes are passed on. A trait's default method is not followed from a call on the implementing type, nor is
  `<Self>::`.
- `block_on` and `timeout` are not read as awaiting the future they are given.
- A handle assigned through a reference or placed in a struct literal counts as handed on, even if it is only kept.
- Closures are read as part of the caller only for `for_each`, `any`, `all`, `retain`, `and_then`, `map_err`,
  `scope` and awaited `async` blocks; lazy adapters such as `map` are not.
  What a spawned block itself leaves running is not added to the caller.
- A path longer than 8 calls keeps its first 7 and its last.
