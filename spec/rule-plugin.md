# Rule plugin interface 1.1

A rule plugin is a WebAssembly module that holds the logic of one custom rule: counting, loops over siblings or
members, arithmetic, anything the declarative rule format leaves out on purpose. The rule file still decides which
nodes the plugin is offered (its `match`); the plugin decides which of them to report. This page is the contract
between the engine and a plugin. The interface itself, with a line on each function, is
[`engine/wit/rule.wit`](../engine/wit/rule.wit); the choices and measurements behind it are recorded in
[#3366](https://github.com/jhonDoe15/nitpicker/issues/3366).

## What a plugin is

- A **core WebAssembly module** in the form `wit-bindgen` produces for `rule.wit`'s `plugin` world before any
  component wrapping: host calls and the export use the component model's canonical ABI, lowered to core
  functions. This is tested with Rust (`wit_bindgen::generate!`, `cargo build --target wasm32-unknown-unknown`)
  and with Go through TinyGo's `wasm-unknown` target and `wit-bindgen-go`; see
  [the plugin guide](../docs/custom-rules/plugins.md) and `engine/tests/fixtures/plugins/`. Components
  (`wasm-tools component new` output) and toolchains that only emit components or WASI programs are not accepted
  in 1.x.
- It **imports** only functions of the interface, from modules named `nitpicker:rule/<interface>@<version>`
  (`tree`, `source`, `typescript`, `java`). Any other import, WASI included, is refused at load, so a plugin has
  no files, network, clock, randomness or environment.
- It **exports** `memory`, `cabi_realloc` and `nitpicker:rule/rule@<version>#check`; `cabi_post_` followed by that
  name, if present, is called after the engine has read the result. `cabi_realloc` may not call the host.
- If it exports `_initialize` (how reactor modules such as TinyGo's run their initialisers), the engine calls it
  once after instantiating, after the start function and before the first `check`. It may call `name-of` and
  `name-text`; functions that read the file stop it, since no file is offered yet.

## Versions

The version is in every import module and in the export name, as `wit-bindgen` writes them. The engine refuses a
plugin built for another major version, naming both versions. A plugin built for a newer minor version loads as
long as it only calls functions this engine has; otherwise the load error names the first missing function. Within
a major version functions are only added, never changed or removed.

| Version | Added |
| --- | --- |
| 1.0 | The interface. |
| 1.1 | `tree.descendants`: a subtree in one call. |

## Calls

For each node the rule's `match` accepts, the engine calls `check(node)`. The plugin walks the file through the
host functions and returns either a list of reports, each a node (where the finding goes) and named captures that
fill `$NAME` in the rule's message, or an error text, which stops the plugin on that file.

- A **node** is a handle naming one node of the file being checked. The same node has the same handle during one
  call, so handles compare with `==`. A handle kept from an earlier call means nothing. A handle that names no node
  of the file, in a host call or in a report, stops the plugin on that file.
- A **name** is a number for a kind, field or attribute name (`name-of`). The same text gives the same number for
  the life of an instance, so a plugin may look names up once and keep them.
- Kinds, fields and attributes are those a YAML rule uses and `nitpicker-engine tree <file>` prints;
  `tree --plugin-view <file>` prints each node's handle and the answers these functions give for it: the
  typescript-eslint ESTree shape for TypeScript and JavaScript (`child` and `field` read node fields, `attribute`
  reads scalar fields such as `operator` or `computed`), and PMD 7's Java tree for Java (no fields; `attribute`
  reads PMD attributes such as `Name` or `Static`, and the engine's own lowercase ones, such as `prefix`, which was
  `Prefix` before). `children` and the sibling functions go in source order.
- `descendants(n, kinds, stop-at)` (1.1) finds the nodes under `n` of the `kinds` asked for (every kind when the
  list is empty), each with its kind, in one call, in source order with each node before the nodes under it. It
  does not enter nodes of the `stop-at` kinds (they are listed when their kind is asked for), so "the `return`
  statements of this function, not of functions nested in it" is one host call instead of a `children` and a
  `kind` call per node, and the plugin does not loop over the nodes it does not want. It costs 32 units of fuel
  per node it looks at, besides the bytes it reads and writes and the length of
  the names it is given.
- `place` gives byte offsets, and lines and columns from 1 with columns in UTF-16 units, as custom rule findings
  give them.
- `typescript.imported-as` and `typescript.declaration` give the answers the `imports:` matcher uses: the module
  and exported name a node stands for, and the first declaration an identifier refers to.
- `java.type-is`, `java.subtype-of` and `java.annotated` give the answers of `type:`, `subtypeOf:` and
  `annotated:`, with `unknown` where the engine does not know the node's type or an annotation's type. On a
  TypeScript or JavaScript file they answer `unknown`.
- `source.capture` gives the nodes a `$NAME` metavariable of the rule's `match` captured on the node being checked.

## What a plugin cannot do

It cannot change the file, report on another file, or see another file. The engine may reuse an instance for
many calls on one file, so a plugin must not let one call's result depend on an earlier call; caching name numbers
is fine. One call returns at most 10,000 reports and 1 MiB of capture text (each capture counting 16 bytes more),
and a string or list passed to the host is at most 64 KiB. Fixes, cross-file facts and plugin registries are
outside 1.x.

## Rule files and limits

A plugin rule is a rule file with a `plugin:` key, a path relative to the rule file. Its `match` stays declarative
and must name the kinds of node it accepts (`kind`, a pattern, or `any`/`all` of those), so the plugin is offered
only nodes of those kinds, and only those the whole `match` and `where` accept. The plugin's reports become
`custom/<id>` findings at the nodes they name, with the rule's message; a `$NAME` the report captures fills the
message first, then one the `match` captured. A plugin rule has no `report:` key. `check-rules` reads and compiles
every plugin a rule names and gives a problem at the `plugin:` key when the file is missing, larger than 32 MiB,
not a module, or built for another major version.

Each plugin is compiled once per run, and each rule gets a fresh instance of it for each file it runs on, so nothing
a plugin keeps from one file reaches another. (Resetting a kept instance instead was measured in
[#3483](https://github.com/jhonDoe15/nitpicker/issues/3483) and was slower: allocators grow memory on each file, and
copying a whole memory back costs more than a new one.) Every call gets at most 100,000,000 units of fuel (about one
per WebAssembly instruction; a host call costs 64 units plus one per byte or node it reads, scans or writes), and
all calls of one rule on one file together get 1,000,000,000, of which the start function and `_initialize` together
may burn one call's fuel. An instance may grow its memory to 64 MiB and its tables to 100,000 entries, and modules
past wasmi's strict limits (such as more than 10,000 functions) do not load. A plugin that traps, runs out of fuel
or memory, or does not start stops on that file: its findings there are taken back and the file gets one
`!custom/<id>` row that says why. The other files still run; once a plugin has stopped on 5 files of a run it is not
started again, and each later file gets a row that says so. The `plugin:` path is relative to the rule file; an
absolute path is a problem.

## Engine side

The engine runs plugins on [wasmi](https://github.com/wasmi-labs/wasmi) (MIT or Apache-2.0), an interpreter with
no per-platform code generator, so a plugin runs the same on every target the engine ships for. In the measurements
recorded in #3366, it compiled the 19 KB example plugin in about half a millisecond and added about 1.3 MB to a
stripped release binary; Cranelift-based wasmtime ran host calls about twice as fast but took 20 to 30 ms to
compile the same plugin and added about 10 MB.
