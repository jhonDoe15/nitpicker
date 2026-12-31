# Writing custom rules

A project can add its own checks without writing an analyzer or any Rust: one rule per YAML or JSON
file, read at run time, run in the same file pass as the built-in rules, and reported as findings
with the usual labels, exceptions and base/head comparison. This page is for rule authors. The
[usage guide](usage.md#custom-rules) says where nitpicker looks for the files, and the
[schema](../spec/custom-rule.schema.json) lets an editor check them as you type.

The [cookbook](custom-rules/cookbook/) holds twelve rules to copy from; their examples run in this
repository's tests, so they stay correct.

## A rule file

```yaml
id: axios-without-timeout # custom/axios-without-timeout in findings
language: typescript # typescript, javascript, java, rust or python
message: 'axios create() has no timeout, so a request can hang forever.'
severity: error # error (the default) fails the gate; warning reports only
labels: [reliability] # names from the labels list in the usage guide
files:
  include: ['src/**'] # globs on the path from the project root
  exclude: ['**/*.test.ts']
match:
  kind: CallExpression
  imports: { module: axios, name: create }
  not:
    has:
      field: arguments
      has: { kind: Property, has: { field: key, regex: ^timeout$ } }
examples:
  invalid:
    - "import { create } from 'axios';\nconst client = /*^*/create({ baseURL: '/api' });"
  valid:
    - "import { create } from 'axios';\nconst client = create({ timeout: 5_000 });"
```

`typescript` rules run on `.ts`, `.tsx`, `.mts` and `.cts` files, `javascript` rules on the other
JavaScript files, `rust` rules on `.rs` files. `python` rules take the node names of Ruff's syntax tree (no fields) and
run only through `nitpicker-engine python <folder> --custom-rules <file>`: the Python preset does not run them yet. Plain YAML numbers, `true`, `false` and `null` are not text: quote them.

A rule that needs counting, loops or other logic stays a rule file and adds `plugin: ./checks/x.wasm`, a
WebAssembly plugin offered each node its `match` accepts (the `match` must name kinds). The plugin decides and
reports; it runs sandboxed, with no files, network or clock and with capped memory and time.
[Plugin rules](custom-rules/plugins.md) shows how to write, build and test one, with examples in Rust and Go; the
interface and limits are in [the rule plugin spec](../spec/rule-plugin.md).

## Matchers

Every matcher looks at one node. A map with several keys matches a node that all of them match;
the rule reports each node its `match` accepts.

| Key                              | Matches a node that                                                                          |
| -------------------------------- | -------------------------------------------------------------------------------------------- |
| `kind: CallExpression`           | has this type (see [Kinds and fields](#kinds-and-fields))                                    |
| `regex: ^timeout$`               | has source text with a match of the regular expression (Rust syntax)                         |
| `pattern: axios.create($$$ARGS)` | has the shape of the snippet, compared node by node                                          |
| `inside`, `has`                  | has an ancestor, or a descendant, that the nested matcher matches                            |
| `precedes`, `follows`            | has a later, or an earlier, sibling that the nested matcher matches                          |
| `all`, `any`, `not`              | matches every one, at least one, or none of the nested matchers                              |
| `ref: name`                      | matches the matcher written once under `define: { name: ... }`                               |
| `imports: { module, name }`      | TypeScript and JavaScript: resolves to an import (below)                                     |
| `type`, `subtypeOf`, `annotated` | Java: has that static type, a type that extends or implements it, or that annotation (below) |
| `xpath: //FinallyClause[...]`    | Java: is selected by a PMD-dialect XPath query, for moving a rule out of a PMD ruleset       |

In a pattern, `$NAME` takes one node, `$$$NAME` any number of list items (arguments, statements),
and `$_` any node without keeping it. A name used twice must take the same code both times.
Parentheses, comments and spacing do not count. A pattern must be one whole node: one expression,
statement, declaration, class member or type (in Rust: an expression, statement, item, `impl`
member, type or match arm).

`inside` and `has` look any distance away; `stopBy: neighbor` looks only at the parent or the
children, and `stopBy: <matcher>` stops at the first node that matcher matches. In TypeScript, JavaScript
and Rust, `field: callee` (`field: function` in Rust) inside `has` looks only at the child in that field,
and inside `inside` at the field of the ancestor the node sits in.

`where: { $ARG: <matcher> }` constrains what a metavariable took. `report: $ARG` places the
finding on that node instead of the whole match. `$ARG` in `message` is replaced by its code, cut
to one line.

### Semantic matchers

`imports: { module: axios, name: create }` matches a name, a member such as `ns.create`, or a call
or `new` of one, when the file's scopes resolve it to that import: renamed imports, namespace
imports, `require()` calls and aliases are followed, and a parameter or local with the same name
does not match. A member of a namespace or default import stands for the export of that name, so
`axios.create()` after `import axios from 'axios'` matches `name: create`, and so does `create()`
after `const { create } = axios`. `name: default` is the default export, `name: '*'` the namespace,
and no `name` takes any export of the module. `require('axios')` stands for the default export, as
an ES import of a CommonJS module sees it. An alias is a `const`, or a `let` or `var` that is never
assigned again. The module is compared as the import writes it. A name, its member and its call all
match, so give the rule a `kind`, such as `CallExpression`, to report each use once.

`type: java.util.Date` matches a Java node whose static type is exactly that class,
`subtypeOf: java.util.Collection` one whose type is that class or extends or implements it, and
`annotated: org.springframework.transaction.annotation.Transactional` a declaration with that
annotation. All three take fully qualified names (`Date` alone is refused) and use the engine's type resolver, so a local
class called `Date` or another `Transactional` does not match. With the `java` preset, the Java
analyzer runs Java rules in each module's lint step, on the module's hand-written sources and with
its compile classpath, so `subtypeOf` sees what a library class extends or implements. Their
findings then go through the same filters as the other Java analyzers': the policy's `exclude`
globs and the skipping of generated sources. A project that disables the `java` analyzer gets a
note that its Java rules did not run.

A `typescript` rule takes `type: Promise` and `subtypeOf: Error` too, by the type's own name: a
class, an interface, or a primitive such as `string`. These ask the TypeScript 7 compiler, so the
rule runs in the typed pass on the files of the project's `tsconfig.json`, and needs the compiler
installed (`@typescript/native`); without it, each file the rule targets gets a note that the rules
that ask for types did not run. `null` and `undefined` are left out of the node's type unless the
rule names them, a union matches when each of its members does, and `subtypeOf: string` also takes
string literal types. Types are matched by name only, so two types of the same name in different
modules both match, an alias of an object type does not, and a class used as a value (`const k =
AppError`) is not an `AppError`. Rules without these matchers stay in the untyped pass, so they cost
what they did. A `javascript` rule has no types.

## Kinds and fields

TypeScript and JavaScript rules match the ESTree tree as typescript-eslint builds it, the tree any
AST explorer shows for the `typescript-eslint` parser. Java rules match PMD 7's tree, the one PMD's
rule designer shows; Java nodes have no named fields, so use `has` with `kind`. Rust rules match
tree-sitter-rust's tree (kinds such as `call_expression`, fields such as `function`), without
comments. The arguments of a macro called with `(..)` or `[..]`, such as `format!` or `vec!`,
are read as expressions when they parse as a list of them, so patterns and `has` see the calls
inside. Some macros get a shape of their own: `tokio::select!` holds a `select_branch` per
branch (fields `pattern`, `future`, `condition`, `value`; an `else` branch is marked `else`, and
the token tree is marked `biased` after `biased;`); `join!(biased; ..)` and `try_join!(biased; ..)`
hold their futures as expressions in a token tree marked `biased`; the
arguments of format and `log`/`tracing` macros, and the options of `#[instrument(..)]`, hold a
`macro_field` for each `name = value`, `?value`, `%value` or `target: value` (its `name` is a
`field_identifier`, its `value` an expression); and a format string's `{name}` holds an
`identifier` in the field `capture`. Other macro arguments stay tokens, and rules do not look
inside `macro_rules!`. A macro gets its shape by the last segment of its path, so a macro of
your own named `select` gets it too when its arguments fit. A Rust
pattern may leave out visibility, `async`/`unsafe`, generic parameters, a `where` clause, a return
type and a `let` type. Rust rules have no `type`, `imports` or `xpath`.

To see the tree of one of your files, with each node's kind, field, line and column:

```sh
node_modules/nitpicker/engine/bin/<platform>-<arch>/nitpicker-engine tree src/client.ts
node_modules/nitpicker/engine/bin/<platform>-<arch>/nitpicker-engine tree --language java src/main/java/app/Orders.java
node_modules/nitpicker/engine/bin/<platform>-<arch>/nitpicker-engine tree src/orders.rs
```

```text
init: CallExpression 3:23 optional=false
  callee: Identifier 3:23 name="create" optional=false "create"
  arguments[0]: ObjectExpression 3:30
```

A kind, a field or a pattern that the tree does not have is an error when the rule is read, with
the kinds whose names are close.

A Java `xpath` query can read only the attributes PMD has. An attribute PMD does not give a named
node is the same kind of error, and so is one the engine does not record on any node the query names.
A query that reaches an unrecorded attribute through a wildcard, a union, a parent step or a variable
does not run on that file, and the report says why.

## Testing a rule

The `examples` are the rule's tests. Each `invalid` snippet must give a finding of the rule and each
`valid` one none. Write `/*^*/` just before the code the finding should start at, and the finding
must be there. A Java snippet can be a whole file, class members, or statements.

```sh
nitpicker-engine check-rules .nitpicker/rules   # the files load: kinds, fields, patterns, ids
nitpicker-engine test-rules .nitpicker/rules    # the examples hold
```

`test-rules` prints one line per failing example (`<file>: <id>: invalid example 2: gives no
finding`) and exits 1. nitpicker runs both every time it loads the rules, so a rule that stopped
matching its own example stops the run with that line rather than going quiet.
The examples of a rule that asks for types run only with `--compiler <path to TypeScript 7's tsc>`,
which nitpicker gives when the compiler is installed.

## Living with findings

A finding of a custom rule is a finding like any other: rule `custom/<id>`, tool `custom-rules`.
Its identity is the code it reports, whatever the whitespace, so a comment added after the code keeps
the finding the same. A Java finding counts its code only up to the end of the first line, so an
edit inside a class or method that a Java rule reports keeps the finding the same too.
Lift it for some paths with an `exceptions` entry in `nitpicker.config.json`, such as
`{ "rule": "custom/axios-without-timeout", "paths": ["src/legacy/**"], "reason": "..." }`; there
is no inline suppression comment. The rule files are part of the policy, and nitpicker reads them
from the head commit, so commit a new rule before running the gate on it.

## Cost

Rules are compiled once per run, indexed by the node kinds their outer matcher can match, and each
file's nodes are walked once for all of them. On 3,000 TypeScript files, the shared tree the custom
rules read costs about 1.1 CPU seconds once, and each rule adds about 18 ms of CPU time; fifty rules
took 0.7 s of wall time. On Guava's 3,254 Java files, a `kind` rule costs 1 to 25 ms and a rule
moved from a PMD ruleset as `xpath` costs what the built-in rule costs. `--debug custom-stats=<file>` on
an engine run writes the time and findings of each rule.
