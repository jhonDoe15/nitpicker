import type { RuleText } from './rule-text.mts';

export const CODE_RULES: readonly RuleText[] = [
  {
    rule: 'no-unchecked-byte-slice',
    summary:
      'A string sliced at a byte offset that is not known to be a char boundary: an offset passed in, stored in a field, taken from a different string, or moved by arithmetic.',
    why: 'Slicing a `str` panics when an end falls inside a multi-byte character. Offsets found in the same string (`find`, `char_indices`, `len`) are boundaries; offsets from elsewhere work on ASCII and panic on the first multi-byte text.',
    allowed: '`text.get(a..b)`, `char_indices`, or `floor_char_boundary`.',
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
      'Inside a loop over one collection, a scan of another (`find`, `position`, `any`, `filter`) for the entry whose key equals a key of the element, also in a function or method the loop calls.',
    why: 'The scan runs once per element, so the loop is quadratic where one map lookup would do.',
    allowed:
      'Build a `HashMap` from the key once before the loop, or keep one beside the list, and look it up.',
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
    rule: 'no-allocating-sort-key',
    summary:
      'A `sort_by_key` or `sort_unstable_by_key` whose closure builds a new string, path or list, such as `|path| path.to_lowercase()` or `|row| row.name.clone()`.',
    why: 'The sort calls the closure for both sides of every comparison, so a list of n items builds about 2 n log n keys. clippy has no lint for it.',
    allowed:
      '`sort_by_cached_key`, which builds one key per item, or `sort_by` on borrowed fields: `a.name.cmp(&b.name)`. Left alone: a clone whose type is not declared in the file, a closure with a call that is not known to be free of effects, and tests.',
    reportOnly: true,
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
    rule: 'no-inherited-git-environment-in-tests',
    summary:
      'Test code that runs a writing or unreadable `git` command in another folder with the parent environment.',
    why: 'Under a git hook `GIT_DIR` wins over the folder, so the write lands in the repository the hook runs in.',
    allowed:
      'Call `env_remove` for every `GIT_` variable before the command runs. A file that names those variables or clears the environment is left alone.',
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
    rule: 'no-opposite-lock-order',
    summary:
      'Two methods of one type, or two runs of one method, that take the same two `Mutex` or `RwLock` fields of `self` (std, parking_lot, tokio) in opposite orders, the second while the first is held.',
    why: 'When two threads or tasks run the two methods at the same moment, each holds the lock the other waits for, and neither goes on. Tests that run the methods one after the other pass.',
    allowed:
      'Take the two locks in one order in every method, or drop the first guard before the second lock. Methods with `&mut self` and private helpers that only those call, locks that both sides only read, methods that a common third lock keeps apart, and `init` methods are not reported.',
  },
  {
    rule: 'no-silent-error-drop',
    summary:
      'The error of a call made for what it changes thrown away: a file write, rename or copy, writing to a `File`, a `Command`, or a function of the project that returns a `Result`, behind `let _ =`, `.ok();`, a default, `drop`, an empty failure branch or a task nobody keeps.',
    why: 'The change may not have happened, and nobody knows.',
    allowed:
      'Return it with `?`, or log it. An `Err` arm that names the expected error is left alone, and so are removing a file, creating a folder, a send on a channel, the terminal and `Drop`.',
    reportOnly: true,
  },
];
