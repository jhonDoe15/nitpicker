import { counterpartsOf } from '../../../shared/reference/counterparts.mts';
import { ruleEntry } from '../../../shared/reference/entry.mts';
import { RUST_ANALYZER_NAME, RUST_RULES_TOOL } from '../catalog/rust-config.mts';
import type { RuleEntry } from '../../../shared/reference/typed/entry-types.mts';

type RuleText = {
  readonly rule: string;
  readonly summary: string;
  readonly why: string;
  readonly allowed: string;
  readonly heldBack?: string;
  readonly reportOnly?: true;
};

const RULES: readonly RuleText[] = [
  {
    rule: 'no-unchecked-byte-slice',
    summary:
      'A string sliced at a byte offset that is not known to be a char boundary: an offset passed in, stored in a field, taken from a different string, or moved by arithmetic.',
    why: 'Slicing a `str` panics when an end falls inside a multi-byte character. Offsets found in the same string (`find`, `char_indices`, `len`) are boundaries; offsets from elsewhere work on ASCII and panic on the first multi-byte text.',
    allowed: '`text.get(a..b)`, `char_indices`, or `floor_char_boundary`.',
  },
  {
    rule: 'no-skipped-pool-settings',
    summary:
      'Parallel work (`par_iter`, `rayon::join`) that runs outside the worker pool configured with `stack_size` or `num_threads`, or before `build_global()` sets up the global pool.',
    why: 'Work outside `pool.install(..)` runs on the global pool, and work before `build_global()` starts the global pool with default settings, so the larger stack or the thread count silently does not apply.',
    allowed:
      'Run the work inside `pool.install(..)`, and build the global pool before any parallel work.',
  },
  {
    rule: 'no-ignored-global-init',
    summary:
      'The result of a one-shot process-wide initialiser (`build_global`, `set_logger`, `set_global_default`, `try_init`) thrown away by `let _ =`, `.ok()`, a default or `drop`.',
    why: 'These calls fail when the process-wide instance was already set, and then the settings they carry never apply. Dropping the error hides that.',
    allowed: 'Handle or report the error.',
  },
  {
    rule: 'no-work-before-early-exit',
    summary:
      'In a loop body or a per-element callback, an expensive call (file read, parse, lookup, collect) stored right before a cheap test that leaves the element without reading it.',
    why: 'The expensive call is paid for every element the cheap test throws away.',
    allowed: 'Make the cheap test first, then do the work.',
  },
  {
    rule: 'no-repeated-keyed-scan',
    summary:
      'Inside a loop over one collection, a scan of another (`find`, `position`, `any`, `filter`) for the entry whose key equals a key of the element.',
    why: 'The scan runs once per element, so the loop is quadratic where one map lookup would do.',
    allowed: 'Build a `HashMap` from the key once before the loop and look it up.',
  },
  {
    rule: 'no-filtered-positional-pairing',
    summary:
      'A list that was filtered (`filter(..).collect()`, `retain`) paired by position with one that was not: zipped, read with one index, or read at a position found in the other.',
    why: 'Filtering drops elements, so the positions of the two lists no longer line up and each item is paired with the wrong partner.',
    allowed: 'Pair the lists before filtering, or filter the pairs.',
  },
  {
    rule: 'no-replacing-collection-merge',
    summary:
      'A map whose values are collections (`HashMap<K, Vec<V>>`) merged with `extend`, or by an unguarded `insert` of the values of another map.',
    why: 'A key both maps hold keeps only the collection of the other map, so the values it had are lost.',
    allowed: '`into.entry(key).or_default().extend(values)`.',
  },
  {
    rule: 'no-shrinking-worklist-join',
    summary:
      "A work-list loop that queues a successor when its stored state changed, where the stored state is replaced by one predecessor's output, or joined while the transfer removes facts from a copy of the state depending on what it holds.",
    why: 'The loop stops on "nothing changed", so a later, smaller contribution overwrites a larger one from another predecessor, and the loop can stop early or never.',
    allowed:
      'Join each contribution with the stored state, or keep the last output per edge and recompute the input of a node from all of them.',
  },
  {
    rule: 'no-vec-front-shift-in-loop',
    summary:
      '`v.remove(0)` or `v.insert(0, x)` inside a loop on a vector declared outside it: a work list drained from the front, or leading items stripped or prepended one at a time.',
    why: 'Each call shifts every element of the vector, so a loop of n passes costs O(n^2). clippy only covers `pop()` from the back.',
    allowed:
      'A `VecDeque` with `pop_front` or `push_front`, `drain(..k)` once after the loop, or push and `reverse()` once.',
  },
  {
    rule: 'no-hash-order-output',
    summary:
      'Items of a default-hasher `HashMap` or `HashSet`, in the order the hasher gave them, returned as a `String`, joined, written or compared in an assertion.',
    why: 'The hasher is seeded per process, so two runs of the same program give different text, and a test that compares it fails now and then.',
    allowed: 'Sort the items before they are seen, or keep them in a `BTreeMap` or `BTreeSet`.',
  },
  {
    rule: 'no-shared-temp-path-in-tests',
    summary:
      'Two tests of one file remove a temp path that both build under the same name, from literals, the process id and the same arguments.',
    why: 'Tests of one binary run at the same time in one process, so one test removes the file the other is about to read.',
    allowed: 'Add a per-call counter to the name, or make a new folder for each call.',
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
    rule: 'no-inherited-git-environment-in-tests',
    summary:
      'Test code that runs a writing or unreadable `git` command in another folder with the parent environment.',
    why: 'Under a git hook `GIT_DIR` wins over the folder, so the write lands in the repository the hook runs in.',
    allowed:
      'Call `env_remove` for every `GIT_` variable before the command runs. A file that names those variables or clears the environment is left alone.',
  },
  {
    rule: 'no-http-client-without-timeout',
    summary:
      'A `reqwest` async client or a `ureq` agent built in a file that sets no time limit anywhere.',
    why: 'A server that stops answering keeps the request, and the task that waits for it, forever. `reqwest::blocking` clients stop after 30 seconds on their own and are not reported.',
    allowed:
      '`.timeout(..)`, or `.connect_timeout(..)` with `.read_timeout(..)` for long downloads. Any time limit in the same file silences the rule; a limit set only in another file is not seen.',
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
    rule: 'no-test-without-assertion',
    summary:
      'A test with no assertion, `?`, `unwrap`, index, `#[should_panic]`, `Result` return, checking helper, unknown macro or awaited handle.',
    why: 'It passes whatever the code under test returns. A checking helper is one of the same file, one named for a check (`assert`, `check`, `verify`, `expect`) or one of a helper module (`common`, `support`, a `mod` of the file); an asserting function elsewhere under another name is not seen.',
    allowed: 'Assert on the result or on the effect.',
  },
  {
    rule: 'no-sleep-before-assertion-in-tests',
    summary:
      '`std::thread::sleep` or an awaited `tokio::time::sleep` in the body of a test, followed by an assertion. Left alone: tests that read `elapsed()` or pause tokio time.',
    why: 'The fixed time is too short on a slow machine and wasted on a fast one.',
    allowed:
      'Join the task, read from a channel, poll with a deadline, or pause tokio time (`start_paused = true`).',
  },
  {
    rule: 'no-shadowed-untagged-variant',
    summary:
      'A variant of a `#[serde(untagged)]` enum that an earlier variant always wins: every object it reads also reads as the earlier one, or the earlier one wraps a catch-all (`serde_json::Value`, `toml::Value`, `IgnoredAny`).',
    why: 'Serde tries the variants of an untagged enum in order and keeps the first that reads the input, so the later variant is never produced and its extra fields are silently lost.',
    allowed: 'Put the more specific variant first, and a catch-all last.',
  },
  {
    rule: 'no-unreadable-skipped-field',
    summary:
      'A field of a type that derives both `Serialize` and `Deserialize`, left out by `skip_serializing_if` with no `default`, that is not an `Option`.',
    why: 'When the field is skipped the output omits it, and reading that output back fails with "missing field".',
    allowed: '`#[serde(default, skip_serializing_if = "..")]`, or a type-wide `default`.',
  },
  {
    rule: 'no-bypassed-collaborator',
    summary:
      'A struct that is given a clock or a `reqwest::Client` and still reads the system clock or uses its own client in a method.',
    why: 'What the caller passes in, a test fake included, does not apply to that call.',
    allowed: 'Use the field: `self.time.now()`, `self.client.get(..)`.',
  },
  {
    rule: 'no-boolean-flag-parameter',
    summary:
      'A `bool` parameter of a `pub` or `pub(crate)` function that only picks what the function does, where every call writes `true` or `false` and both occur.',
    why: '`render(&report, true)` does not say what it switches, and the function holds two behaviours.',
    allowed: 'One function for each behaviour, or an enum that names them.',
    heldBack:
      'Not run by the preset: its findings are judged correct, but no real fix yet shows the gain (#5061).',
  },
  {
    rule: 'no-handwritten-derive',
    summary:
      'A hand-written `Clone`, `Copy`, `PartialEq` or `Hash` impl of a struct without generics that does, field by field, what `#[derive]` does.',
    why: 'The impl is code to read and keep in step, and a hand-written `eq` or `hash` silently skips a field added later.',
    allowed: '`#[derive(Clone, PartialEq, Hash)]` on the struct.',
  },
  {
    rule: 'no-io-in-loop',
    summary:
      'A database query (sqlx, diesel, tokio-postgres) run once per item of a `for` loop or iterator closure, directly or through a project function, that one statement for all items could replace.',
    why: 'Each item costs a round trip, so the time grows with the data.',
    allowed:
      'One statement for all items: `= any($1)`, `eq_any`, `unnest` or several `VALUES` rows.',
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
    rule: 'no-unbounded-input-allocation',
    summary:
      'An allocation sized by a number of 32 bits or more decoded from input (`read_u32`, `get_u64`, `u32::from_be_bytes`, `u32::decode`) with no bound before it.',
    why: 'A peer that sends `0xFFFFFFFF` makes the process allocate gigabytes, or abort, before any payload arrives.',
    allowed: 'Reject a size over a limit first, or take the `min` of it and a limit.',
  },
  {
    rule: 'no-unused-public-item',
    summary:
      'A `pub` function, method, type, trait, constant or static in the library of a package that is not published (`publish = false`), named nowhere else in the repository.',
    why: 'rustc reports dead code only when no other crate could use it, so an unused `pub` item of a workspace library stays unseen. It is read, compiled and kept working for nobody.',
    allowed:
      'Delete it. Any mention of the name in another place of the repository silences the rule, and so do an attribute that may use the item (`#[no_mangle]`, `#[tauri::command]`), `#[allow(dead_code)]` and three or more constants of one type in a module.',
    reportOnly: true,
  },
  {
    rule: 'no-dangling-raw-pointer',
    summary:
      'A raw pointer into a `Vec`, `String`, `VecDeque` or `BytesMut` read or written after the owner grew, was replaced or was dropped.',
    why: 'The buffer may have moved or been freed, and the borrow checker does not follow raw pointers, so this is undefined behaviour.',
    allowed: 'Take the pointer after the last change, or keep an index.',
    heldBack:
      'Not run by the preset: no real bug fix that it reports has been found yet, only a seeded one (#3992).',
  },
  {
    rule: 'no-lock-taken-twice',
    summary:
      'A method that locks a `Mutex` or `RwLock` field of `self` (std, parking_lot, tokio) while it, or a method that reaches it through calls on `self`, still holds the guard.',
    why: 'These locks cannot be taken twice by one thread or task: the second call waits for the first guard, which is never dropped, so the method never returns.',
    allowed:
      'Drop the guard first (a block or `drop`), or pass the locked value to the method instead of locking again.',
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
    rule: 'no-cancel-unsafe-select-in-loop',
    summary:
      'A `tokio::select!` in a loop with a branch that reads or writes in several steps, such as `read_exact` or `read_line`, on a value that outlives the turn.',
    why: 'When another branch finishes first the future is dropped with the bytes it already took, so the next turn reads from the middle of a message. A `write_all` dropped this way has sent only a part.',
    allowed:
      'Keep the future across turns (`pin!` it outside the loop), read in its own task and select on a channel, or use a cancellation safe call such as `read_buf`. Not reported when every other branch leaves the loop or gives the `select!` a constant such as `None`.',
  },
];

export const RUST_PRESET_RULE_IDS: readonly string[] = RULES.filter(
  ({ heldBack }) => heldBack === undefined,
).map(({ rule }) => rule);

/** The rules whose findings are listed and never fail the run. */
export const RUST_REPORT_ONLY_RULE_IDS: readonly string[] = RULES.filter(
  ({ reportOnly }) => reportOnly === true,
).map(({ rule }) => rule);

/** The rules that judge test code, which every other rule leaves out. */
export const RUST_TEST_RULE_IDS: readonly string[] = [
  'no-moving-image-in-tests',
  'no-shared-temp-path-in-tests',
  'no-test-without-assertion',
  'no-sleep-before-assertion-in-tests',
  'no-inherited-git-environment-in-tests',
];

export function rustRuleEntries(): RuleEntry[] {
  return RULES.map(({ rule, summary, why, allowed, heldBack, reportOnly }) => {
    const run = heldBack === undefined;
    const listed = reportOnly === true ? `Report-only. ${summary}` : summary;
    return ruleEntry({
      tool: RUST_RULES_TOOL,
      rule,
      page: 'rust-nitpicker',
      analyzers: { rust: [RUST_ANALYZER_NAME] },
      summary: run ? listed : `Not run by the preset yet. ${summary}`,
      why: heldBack ?? why,
      allowed,
      exception: run
        ? { key: 'exceptions', rule: `${RUST_RULES_TOOL}/${rule}` }
        : { note: 'The preset does not run this rule, so there is nothing to except.' },
      docs: [
        { label: 'Rust preset guide', path: 'docs/rust-preset.md', anchor: 'rules-of-its-own' },
        ...counterpartsOf(`${RUST_RULES_TOOL}/${rule}`),
      ],
    });
  });
}
