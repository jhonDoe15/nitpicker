# Plugin rules

Most custom rules are a [rule file](../custom-rules.md) and nothing else. A few need what the rule
format leaves out on purpose: counting, loops over members or statements, arithmetic. For those, the
rule file names a WebAssembly plugin that decides which of the nodes its `match` accepts to report.
This page shows how to write, build and test one. The interface itself is in
[the rule plugin spec](../../spec/rule-plugin.md).

Use a plugin only when the rule format cannot say it. A plugin is code to build, review and keep
building; a rule file is a few lines anyone on the team can read.

## The two examples

[`plugins/`](plugins/) holds two plugin rules with their source and the built `.wasm`:

| Folder                                           | Rule                                                                          | Written in      |
| ------------------------------------------------ | ----------------------------------------------------------------------------- | --------------- |
| [`max-early-returns`](plugins/max-early-returns) | a function returns early at most three times (nested functions count apart)   | Rust            |
| [`max-use-state`](plugins/max-use-state)         | a React component calls `useState` at most four times, by any import of React | Go (via TinyGo) |

To try one, copy its folder into `.nitpicker/rules/` and run nitpicker: the rule file is the
`.yaml`, and it names the `.wasm` next to it. The source can stay in the folder: in a rules folder,
nitpicker reads as rules only the YAML and JSON files with a rule key (such as `id`, `match` or
`plugin`), so a `package.json` or CI settings next to the source are left out (`check-rules` names
them; a file that is not valid YAML or JSON is still a problem), and it
does not enter dot folders, `node_modules` or cache folders marked by a `CACHEDIR.TAG` file, such as
Cargo's `target/`.

## The rule file

A plugin rule is a rule file with a `plugin:` key, a path relative to the rule file (the example's
file, with shorter examples):

```yaml
id: max-early-returns
language: typescript
message: '$NAME returns early $COUNT times; split it or let the paths share one exit.'
severity: warning
labels: [maintainability]
match:
  any:
    - kind: FunctionDeclaration
    - kind: FunctionExpression
    - kind: ArrowFunctionExpression
plugin: ./max-early-returns.wasm
examples:
  invalid:
    - '/*^*/function f(a) { if (a == 1) return 1; if (a == 2) return 2; if (a == 3) return 3; if (a == 4) return 4; return 0; }'
  valid:
    - 'function f(a) { if (a) return 1; return 0; }'
```

The `match` stays declarative and must name the kinds of node it accepts (`kind`, a pattern, or
`any`/`all` of those). The plugin is called once for each node the whole `match` and `where`
accept, and returns the nodes to report, each with captures such as `NAME` and `COUNT` that fill
`$NAME` and `$COUNT` in the message. A plugin rule has no `report:` key. Everything else (`files`,
`severity`, `labels`, `examples`, exceptions in `nitpicker.config.json`) works as in any rule file.

## What a plugin can ask

A plugin reads the file through node handles, the same tree a rule file matches against:

- the tree: a node's `kind`, `place` (lines and columns), `text`, `parent`, `children`, the nodes
  of some kinds under it in one call (`descendants`, which can leave out nested functions), siblings,
  the nodes in a field (`child`, `field`, `fields`, `field-of`) and scalar fields or Java attributes
  (`attribute`);
- the file: its `path`, `language` and lines, and the nodes the rule's `match` captured as `$NAME`;
- TypeScript and JavaScript: what a name stands for through imports (`imported-as`, the answer the
  `imports:` matcher uses) and where an identifier is declared;
- Java: whether a node's type is, or extends, a named type, and whether it carries an annotation (the
  answers of `type:`, `subtypeOf:` and `annotated:`).

`nitpicker-engine tree --plugin-view <file>` prints a file exactly as a plugin reads it: each node's
handle, kind, span, the field it sits in, its fields that hold nodes and every attribute. Kinds,
fields and attribute names are passed as numbers (`name-of`); look them up once and keep them.

## Writing one in Rust

[`max-early-returns`](plugins/max-early-returns) is a Rust library crate built for
`wasm32-unknown-unknown` with [wit-bindgen](https://crates.io/crates/wit-bindgen), against the copy
of the interface in its `wit/` folder:

```rust
wit_bindgen::generate!({ path: "wit", world: "plugin" });

use exports::nitpicker::rule::rule::{Guest, Report};
use nitpicker::rule::tree::{self, Node};

struct Plugin;

impl Guest for Plugin {
    fn check(function: Node) -> Result<Vec<Report>, String> {
        // walk the function with tree::descendants, tree::children, tree::kind, ...
        Ok(vec![Report { node: function, captures: vec![("COUNT".into(), "5".into())] }])
    }
}

export!(Plugin);
```

Build it with the Rust toolchain on Linux, macOS or Windows:

```sh
cargo build --release
```

The crate's `rust-toolchain.toml` pins the Rust version and adds the `wasm32-unknown-unknown` target,
and its `.cargo/config.toml` picks that target and puts the build in `.target/`; copy
`.target/wasm32-unknown-unknown/release/max_early_returns.wasm` to `max-early-returns.wasm`. The
release profile (`opt-level = "s"`, `lto`, `strip`, `panic = "abort"`) keeps the plugin near 20 KB.

## Writing one in Go

[`max-use-state`](plugins/max-use-state) is built with [TinyGo](https://tinygo.org) 0.45, which needs Go
1.26 or 1.27 (this repository's CI uses 1.27.5), for its `wasm-unknown` target. The bindings in `internal/` are generated from the
interface by `wit-bindgen-go`, and the plugin sets its `check` function when it starts:

```go
func init() {
	rule.Exports.Check = check
}
```

TinyGo's `wasm-unknown` target exports no allocator, so the plugin exports `cabi_realloc` itself
([`realloc.go`](plugins/max-use-state/realloc.go)); copy that file as it is. Its stack is small, so
walk the tree with a list rather than deep recursion. To build:

```sh
go run go.bytecodealliance.org/cmd/wit-bindgen-go@v0.7.0 generate --world plugin --out internal ./wit/rule.wit
tinygo build -target=wasm-unknown -opt=s -no-debug -o max-use-state.wasm .
```

The first line is only needed when the interface changes. Plugins built with Go's own compiler
(`GOOS=wasip1`) or as components (`wasm-tools component new`, TinyGo's `wasip2` target, JavaScript
through `componentize-js`) are refused: the engine takes core modules with no imports beyond the
interface.

`scripts/rule-plugins/rebuild.sh` rebuilds both examples (and the engine's test plugins) the way
CI checks them; it needs bash, so on Windows use the commands above.

## Limits and errors

A plugin runs sandboxed: it has no files, network, clock or environment, a fresh instance for each
file, and caps on fuel (time), memory and output, which [the spec](../../spec/rule-plugin.md#rule-files-and-limits)
lists. A plugin that traps, returns an error, runs out of fuel or memory, or names a node that is
not in the file stops on that file: its findings there are taken back and the file gets one
`!custom/<id>` row with the reason. After it stopped on five files of a run it is not started again.
A plugin that cannot load (a missing file, not a module, built for another interface version, no
`check` export) is a problem in the rule file, and nitpicker stops before running any rule.

## Testing

Plugin rules are tested like any other rule:

```sh
nitpicker-engine check-rules .nitpicker/rules   # the files and their plugins load
nitpicker-engine test-rules .nitpicker/rules    # the examples hold
```

`check-rules` prints, on stderr, each plugin rule's plugin and the interface version it was built
for (`--json` gives them as `plugin` and `interface`). `test-rules` runs the `examples` through the
plugin: an `invalid` example must give a finding at each `/*^*/` marker, a `valid` one none. An
example the plugin stops on fails with the plugin's message, for example
`invalid example 2: the rule cannot run on it (!custom/max-use-state): the plugin stopped: ...`.
nitpicker runs both every time it loads the rules.

## Cost

Loading a plugin takes well under a millisecond. Running it costs a fresh instance per file and
rule, plus the time in the plugin and its host calls. On 3,000 TypeScript files (release build, 4
cores), one rule that reports every `===` cost about 80 ms of CPU as a plugin against 7 ms as a
rule file; ten copies cost about 1.6 s against 50 ms. The early-returns example costs about 170
ms, against about 70 ms for the same rule written into the engine, because `descendants` finds a
function's `return` statements in one host call (walking the tree node by node took about 780
host calls per file and 1.1 s). The measurements are in
[#3370](https://github.com/jhonDoe15/nitpicker/issues/3370) and
[#3577](https://github.com/jhonDoe15/nitpicker/issues/3577). So:

- keep the `match` narrow, so the plugin is offered only the nodes it needs;
- let the host walk for you: `descendants` with the kinds you want instead of `children` and `kind`
  on every node;
- keep the plugin's memory small: each instance starts with fresh memory, so a Rust plugin sets a
  64 KiB stack (`-C link-arg=-zstack-size=65536`, as the Rust example's `.cargo/config.toml` does)
  instead of Rust's 1 MiB, which made it two to ten times cheaper per file there;
- prefer a rule file whenever it can say the rule.
