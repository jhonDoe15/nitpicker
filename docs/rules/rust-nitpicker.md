# Rust: nitpicker rules

The Rust rules nitpicker's own engine checks (`rust-rules/*`): forms of the shared design rules and rules from bugs fixed in the engine. This page lists 11 rules. [All pages](README.md).

The guide for these rules: [docs/rust-preset.md](../rust-preset.md).

Unless an entry says otherwise:

- **Presets:** Rust
- **Analyzers:** `rust`
- **Fix:** None: fix it by hand.

<a id="rust-rules-no-filtered-positional-pairing"></a>

### `rust-rules/no-filtered-positional-pairing`

A list that was filtered (`filter(..).collect()`, `retain`) paired by position with one that was not: zipped, read with one index, or read at a position found in the other.

- **Labels:** bug
- **Why it is on:** Filtering drops elements, so the positions of the two lists no longer line up and each item is paired with the wrong partner.
- **Allowed form:** Pair the lists before filtering, or filter the pairs.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-filtered-positional-pairing","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `FilteredPositionalPairing`](java-pmd-nitpicker.md#pmd-filteredpositionalpairing), [TypeScript and JavaScript counterpart `nitpicker/no-filtered-positional-pairing`](typescript-nitpicker.md#eslint-nitpicker-no-filtered-positional-pairing)

<a id="rust-rules-no-ignored-global-init"></a>

### `rust-rules/no-ignored-global-init`

The result of a one-shot process-wide initialiser (`build_global`, `set_logger`, `set_global_default`, `try_init`) thrown away by `let _ =`, `.ok()`, a default or `drop`.

- **Labels:** reliability
- **Why it is on:** These calls fail when the process-wide instance was already set, and then the settings they carry never apply. Dropping the error hides that.
- **Allowed form:** Handle or report the error.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-ignored-global-init","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-repeated-keyed-scan"></a>

### `rust-rules/no-repeated-keyed-scan`

Inside a loop over one collection, a scan of another (`find`, `position`, `any`, `filter`) for the entry whose key equals a key of the element.

- **Labels:** performance
- **Why it is on:** The scan runs once per element, so the loop is quadratic where one map lookup would do.
- **Allowed form:** Build a `HashMap` from the key once before the loop and look it up.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-repeated-keyed-scan","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `RepeatedKeyedScan`](java-pmd-nitpicker.md#pmd-repeatedkeyedscan), [TypeScript and JavaScript counterpart `nitpicker/no-repeated-keyed-scan`](typescript-nitpicker.md#eslint-nitpicker-no-repeated-keyed-scan)

<a id="rust-rules-no-replacing-collection-merge"></a>

### `rust-rules/no-replacing-collection-merge`

A map whose values are collections (`HashMap<K, Vec<V>>`) merged with `extend`, or by an unguarded `insert` of the values of another map.

- **Labels:** bug
- **Why it is on:** A key both maps hold keeps only the collection of the other map, so the values it had are lost.
- **Allowed form:** `into.entry(key).or_default().extend(values)`.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-replacing-collection-merge","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `ReplacingCollectionMerge`](java-pmd-nitpicker.md#pmd-replacingcollectionmerge), [TypeScript and JavaScript counterpart `nitpicker/no-replacing-collection-merge`](typescript-nitpicker.md#eslint-nitpicker-no-replacing-collection-merge)

<a id="rust-rules-no-shadowed-untagged-variant"></a>

### `rust-rules/no-shadowed-untagged-variant`

A variant of a `#[serde(untagged)]` enum that an earlier variant always wins: every object it reads also reads as the earlier one, or the earlier one wraps a catch-all (`serde_json::Value`, `toml::Value`, `IgnoredAny`).

- **Labels:** bug
- **Why it is on:** Serde tries the variants of an untagged enum in order and keeps the first that reads the input, so the later variant is never produced and its extra fields are silently lost.
- **Allowed form:** Put the more specific variant first, and a catch-all last.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-shadowed-untagged-variant","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-shrinking-worklist-join"></a>

### `rust-rules/no-shrinking-worklist-join`

A work-list loop that queues a successor when its stored state changed, where the stored state is replaced by one predecessor's output, or joined while the transfer removes facts from a copy of the state depending on what it holds.

- **Labels:** bug
- **Why it is on:** The loop stops on "nothing changed", so a later, smaller contribution overwrites a larger one from another predecessor, and the loop can stop early or never.
- **Allowed form:** Join each contribution with the stored state, or keep the last output per edge and recompute the input of a node from all of them.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-shrinking-worklist-join","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `ShrinkingWorklistJoin`](java-pmd-nitpicker.md#pmd-shrinkingworklistjoin), [TypeScript and JavaScript counterpart `nitpicker/no-shrinking-worklist-join`](typescript-nitpicker.md#eslint-nitpicker-no-shrinking-worklist-join)

<a id="rust-rules-no-skipped-pool-settings"></a>

### `rust-rules/no-skipped-pool-settings`

Parallel work (`par_iter`, `rayon::join`) that runs outside the worker pool configured with `stack_size` or `num_threads`, or before `build_global()` sets up the global pool.

- **Labels:** reliability
- **Why it is on:** Work outside `pool.install(..)` runs on the global pool, and work before `build_global()` starts the global pool with default settings, so the larger stack or the thread count silently does not apply.
- **Allowed form:** Run the work inside `pool.install(..)`, and build the global pool before any parallel work.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-skipped-pool-settings","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-unchecked-byte-slice"></a>

### `rust-rules/no-unchecked-byte-slice`

A string sliced at a byte offset that is not known to be a char boundary: an offset passed in, stored in a field, taken from a different string, or moved by arithmetic.

- **Labels:** bug
- **Why it is on:** Slicing a `str` panics when an end falls inside a multi-byte character. Offsets found in the same string (`find`, `char_indices`, `len`) are boundaries; offsets from elsewhere work on ASCII and panic on the first multi-byte text.
- **Allowed form:** `text.get(a..b)`, `char_indices`, or `floor_char_boundary`.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-unchecked-byte-slice","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-unreadable-skipped-field"></a>

### `rust-rules/no-unreadable-skipped-field`

A field of a type that derives both `Serialize` and `Deserialize`, left out by `skip_serializing_if` with no `default`, that is not an `Option`.

- **Labels:** bug
- **Why it is on:** When the field is skipped the output omits it, and reading that output back fails with "missing field".
- **Allowed form:** `#[serde(default, skip_serializing_if = "..")]`, or a type-wide `default`.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-unreadable-skipped-field","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-vec-front-shift-in-loop"></a>

### `rust-rules/no-vec-front-shift-in-loop`

`v.remove(0)` or `v.insert(0, x)` inside a loop on a vector declared outside it: a work list drained from the front, or leading items stripped or prepended one at a time.

- **Labels:** performance
- **Why it is on:** Each call shifts every element of the vector, so a loop of n passes costs O(n^2). clippy only covers `pop()` from the back.
- **Allowed form:** A `VecDeque` with `pop_front` or `push_front`, `drain(..k)` once after the loop, or push and `reverse()` once.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-vec-front-shift-in-loop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own)

<a id="rust-rules-no-work-before-early-exit"></a>

### `rust-rules/no-work-before-early-exit`

In a loop body or a per-element callback, an expensive call (file read, parse, lookup, collect) stored right before a cheap test that leaves the element without reading it.

- **Labels:** performance
- **Why it is on:** The expensive call is paid for every element the cheap test throws away.
- **Allowed form:** Make the cheap test first, then do the work.
- **Exception:** If this is intended, add `{"rule":"rust-rules/no-work-before-early-exit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Rust preset guide](../rust-preset.md#rules-of-its-own), [Java and Kotlin counterpart `WorkBeforeEarlyExit`](java-pmd-nitpicker.md#pmd-workbeforeearlyexit), [TypeScript and JavaScript counterpart `nitpicker/no-work-before-early-exit`](typescript-nitpicker.md#eslint-nitpicker-no-work-before-early-exit), [Python counterpart `work-before-early-exit`](python-nitpicker.md#python-rules-work-before-early-exit)
