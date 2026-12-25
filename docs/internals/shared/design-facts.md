# Design facts

## Design facts (`shared/rules/design/`)

The deep-module design signals are written once, over two more lists of the facts bundle: `types`
and `callables`. A language produces them from its own parser; `sharedFactFindings` runs the rules.
Every path follows the facts path rules, and every `types[].file` and `callables[].file` must be a
file of `modules`. Only production modules are judged; facts of `test` modules may be left out
(when present they count as test callers, which never make a finding). Generated files (the
generated-code policy of the language) are left out of `modules`, `types` and `callables`.

Ids are opaque strings, unique within their list. Use `<file>#<qualified name>` (for example
`src/orders/cart.ts#Cart`, `src/orders/cart.ts#Cart.add`, `app/orders/cart.py#total`); overloads
add the parameter count or types (`Money.java#Money.of(int)`), and a module's own entry is its file.
A reference to an id that is not in its list is an error, so only emit references the producer
resolved: an unresolved call is not listed in `calls`, it makes the uses it touches `opaque`.

```json
{
  "types": [
    {
      "id": "src/orders/cart.ts#Cart",
      "file": "src/orders/cart.ts",
      "name": "Cart",
      "line": 3,
      "kind": "class",
      "exported": true,
      "fields": [{ "name": "items", "mutable": true, "private": true }]
    }
  ],
  "callables": [
    {
      "id": "src/orders/cart.ts#Cart.lines",
      "file": "src/orders/cart.ts",
      "name": "lines",
      "line": 9,
      "kind": "method",
      "owner": "src/orders/cart.ts#Cart",
      "exported": true,
      "params": [],
      "returnsField": "items"
    },
    {
      "id": "src/checkout/pay.ts#pay",
      "file": "src/checkout/pay.ts",
      "name": "pay",
      "line": 4,
      "kind": "function",
      "owner": "src/checkout/pay.ts",
      "exported": true,
      "params": [{ "name": "cart", "type": "src/orders/cart.ts#Cart" }],
      "calls": [
        {
          "target": "src/orders/cart.ts#Cart.lines",
          "line": 5,
          "receiver": "cart",
          "mutation": "push"
        }
      ]
    }
  ]
}
```

- **`types`**: the project's own types and modules that own members. `kind` is one of:

  | `kind`      | What it is                                                                                                                                                                                                                                                     |
  | ----------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | `class`     | a class with behaviour: TypeScript/JavaScript, Java, Kotlin and Python classes that declare methods                                                                                                                                                            |
  | `data`      | a type that only carries values: a TypeScript interface or object type, a Java `record`, a Kotlin `data class`, a Python dataclass, `TypedDict` or pydantic model without methods, any class with no methods besides accessors, `equals`/`hashCode`/`toString` |
  | `interface` | a contract other types implement: a Java or Kotlin `interface`, a TypeScript interface that a class `implements`, a Python `Protocol` or ABC                                                                                                                   |
  | `module`    | a file seen as the owner of its top-level functions and state (TypeScript, JavaScript, Python modules, a Kotlin file's top-level functions)                                                                                                                    |
  | `enum`      | an enum, or a union of literals (TypeScript `'a' \| 'b'`, Python `Literal[...]`); `cases` lists its members                                                                                                                                                    |

  `name` is the declared name (a module's is its file name without extension). `exported` says
  whether other modules can use it (the definitions rule: TypeScript `export`, Python a public name,
  Java `public` (a nested type also needs an exported owner), Kotlin `public` or `internal`; a module is always exported). Optional fields:
  - `fields` (default `[]`): the state the type owns. `name`; `mutable` (default false) when the
    owner creates the value as a mutable collection or object and never replaces it with a copy
    (`[]`, `{}`, `new Map()`, `new ArrayList<>()`, `mutableListOf()`, `list()`, `dict()`, `set()`);
    `private` (default false) when no other module can reach the field itself (TypeScript
    `private`/`#field` or a module-level `const` that is not exported, Java `private` or
    `protected`, Kotlin `private`, Python a leading `_`). A `data` type lists every property; a `class` its instance fields; a
    `module` its top-level variables.
  - `cases` (enums only): the member names, in declaration order (string literals without quotes).
  - `supertypes` (default `[]`): the ids of the project types this type directly extends or
    implements; library supertypes are left out.
  - `adorned` (default false; `class` and `module` types, written by the Java and TypeScript
    producers): the type does more than hold what it calls and declare functions. A class has a
    supertype, an annotation or decorator (on itself, a member or a parameter; in Java any but
    `@Override`), a `synchronized` method, a `@deprecated` mark in its comments (TypeScript and
    JavaScript), a static field, a field built by `new` or a call, an overload signature, or a
    constructor that does more than assign its parameters; a module has a `@deprecated` statement
    or a top-level statement other than imports, functions, types and local export lists.
    `pass-through-module` leaves such a type alone.
  - `published` (default false): the type is on the public surface of a published package, so
    projects outside this one may call it. For npm, a declaration the package's entry points export
    (the public surface `test-only-export` uses, under `published` in `packages`); for a published
    Gradle or Maven module or Python distribution, every exported type of it. A member of a
    published type counts as published too.
  - `references` (`module` types only, default `[]`): the resolved project callables that
    module-level code calls or uses as values (a shape table, a registration at load time), so a
    module whose only uses of another module sit outside any function still counts as its consumer.

- **`callables`**: functions, methods and constructors with a body, in production modules and
  (optionally) test modules. `kind` is `function`, `method`, `constructor` or `accessor` (a getter
  or a Kotlin property getter). `owner` is the id of the `types` entry that declares it (a class, or
  the module for a top-level function); leave it out for a local function. `exported` says whether
  another module can call it: an exported top-level function, or a public member of an exported
  type (Java `public`, or any member of an interface that is not `private`; Kotlin `public` or
  `internal`; Python without a leading `_`). Optional fields:
  - `packaged` (default false, Java only): not `exported`, but code outside its class can call it: a protected or
    package-private member, or any member that is not `private` of a type that is not `exported`. False when a type around the member is `private`.
  - `entry` (default false): the framework or the language calls it, not the project: an override
    or an implementation of an interface member, a decorated or annotated function (`@Get`,
    `@Transactional`, `@app.route`, `@Bean`, `@Override` aside from `toString`/`equals`), a `main`,
    a callback the producer sees passed to a framework registration. Entries are never judged as
    forwarding hops, data clumps or context owners.
  - `published` (default false): as for `types`, for a top-level function on the public surface
    of a published package.
  - `references` (default `[]`): the resolved project callables this callable uses as values
    without calling them: passed as a callback, stored, returned, or held in a module-level
    constant (a dispatch table) that the callable reads, one level deep. `disjoint-consumer-groups`
    counts them as uses, like `calls`.
  - `params` (default `[]`): `{ name, type? }` in declaration order. `type` is the id of a `types`
    entry when the declared (or, for TypeScript, checked) type resolves to one, otherwise the
    type's normalized text with whitespace removed and without generic arguments of project types
    (`string`, `int`, `List`); leave `type` out when the parameter has no declared type. A
    variadic, a default value, or a destructuring pattern make `variadic: true`, `optional: true`
    or `pattern: true` (each default false).
  - `returns`: the return type, normalized like a parameter type; leave it out when not declared.
  - `generics` (Java and TypeScript): the written parameter and return types, joined by `;`,
    when one of them takes type arguments. Two signatures that differ here are not the same
    contract, although `type` and `returns` drop the arguments.
  - `forward`: set only when the whole body is one call of a resolved project callable that passes
    some parameters unchanged and returns its result unchanged (or the callable returns nothing and
    the call is the only statement): `{ target, arguments, returned }`. `arguments` holds, per
    argument of the call, the index of the parameter passed (`-1` for anything else: a literal, an
    expression, a field, `this`); `returned` says whether the call's result is the return value.
  - `calls` (default `[]`): every call of a resolved project callable, in source order, as
    `{ target, line, receiver?, cleanup?, branch?, mutation?, run? }`. `receiver` is a key for the value the call
    is made on, the same key for every call on the same value within this callable: the
    parameter or local name, `this.<field>` (Python `self.<field>`) for a field of the owner, or
    `this` (Python `self`) for the owner itself; leave it out for a static or top-level call.
    `cleanup` is true when the call runs on every exit: in a `finally` block, a TypeScript `using`
    declaration's disposal, Python `with`, Java try-with-resources, Kotlin `use { }`. `branch`
    lists the arms of the conditionals the call sits in, as `"<conditional>:<arm>"` (the
    conditional's ordinal in the callable, the arm `then`, `else` or the index of a `case` or
    `when` entry); two calls with the same conditional and different arms never run in one
    execution, so `protocol-contract` does not count a step on one arm as running before an open
    on the other. Producers that leave it out make every call count as possibly running before the
    next. `mutation`
    names the first change the caller makes to the value the call returned, directly
    (`cart.lines().push(x)`) or through a local that holds it and is never reassigned
    (`const lines = cart.lines(); lines.push(x)`): the mutating method as the language names it
    (`push`, `add`, `put`, `set`, `delete`, `remove`, `clear`, `sort`, `splice`, `append`,
    `extend`, `update`, `pop`, Java's `addAll`, `putAll`, `removeIf`...), or `assign` for an element
    or property assignment (`lines[0] = x`, `config.timeout = 3`). The list is open: the rules only
    check that `mutation` is present, so each producer names the mutators of its own language and
    the message quotes them. `run` (written for Rust) names the run of statements the call belongs to. `statement` (written
    for the other languages, on calls with a `receiver`) is `"<list>:<index>"` for a call that is a whole statement, so
    nothing uses its result: the statement list it runs in and its place there. An awaited call counts, and so do
    TypeScript's `void s.do()`, `_ = s.do()` in Go and Python, and Go's `if err := s.Do(); err != nil { ... }`. Go's
    `defer` takes no place, because it runs at the end. The body of a `try` and its `finally` (Python: also its `else` and the
    body of a `with`) are part of the list around them; a branch, a handler, a loop body and a closure are lists of
    their own. Kotlin's last call of a lambda or a value block counts too, although its result may be used. `caller-protocol` compares only
    calls of one `run`, or calls whose `statement`s directly follow each other; a call with neither is no step.
  - `paramUses` (default `[]`): how each parameter whose type is a project `class`, `data` or
    `interface` type is used: `{ param, fields, forwards, opaque }`. `param` is the parameter's
    index; `fields` the names of its members read or called (`ctx.clock`, `ctx.clock.now()` reads
    `clock`; a destructuring reads each name); `forwards` the calls that receive the whole value as
    `{ target, position }` (the argument position in that call); `opaque` (default false) is true
    when any other use exists: the value is returned, stored, spread, captured by a closure, read
    with a computed key, passed to an unresolved callable or to a resolved one at a position it
    does not declare. Opaque uses make the evidence incomplete, never "unused".
  - `ownFields` (default `[]`): the names of the owner's `fields` this callable reads or writes
    (`this.items`, `self._items`, a module-level variable).
  - `returnsField`: the name of a field of the owner that a `return` (or an expression body)
    returns itself, not a copy; leave it out when every return is a copy, a new value or another
    expression.
  - `refuses` (default false): the body is one `throw` that says the member is not supported. Java
    and TypeScript write it; the other producers leave it out.
  - `decisions` (default `[]`): every branch on one subject compared with constants: a `switch`,
    `when` or `match` over it, or an `if`/`else if` chain (or `&&`/`||` condition) of equality tests
    (`===`, `==`, `equals`, `is`, `in` with a literal tuple or set of constants) on it.
    `{ subject, groups, line, otherwise, selects }`: `subject` is the id of an `enum` entry when the tested
    value has that type, or `<type id>.<field>` when it is a field of a project type
    (`order.status` of `Order` gives `src/orders/order.ts#Order.status`); leave out decisions on
    other values. `groups` lists, per arm in source order, the constants that lead to it (enum
    member names or literal texts without quotes); `otherwise` (default false) says the decision
    has a `default`, `else` or wildcard arm. `selects` (default false) says an arm of a `switch`, `when`
    or `match` does more than answer `true` or `false`; an arm that does nothing, throws or panics
    does not count.
  - `reads` (default `[]`): per value of a project `class` or `data` type other than the owner
    itself (a parameter, a local or a field of the owner): `{ type, fields, decided, line }`, with
    `fields` the members read on it, `decided` (default `[]`) those of `fields` that hold state
    (a field or its getter, not a method that computes an answer) and are part of a
    branch condition (`if`, `while`, a ternary, a `switch`/`when`/`match` subject, a `&&`/`||`
    operand of a condition), and `line` the first read. Java, Kotlin and TypeScript leave a
    collaborator out of `decided`: a `final`, `val` or `readonly` field whose type is a project class
    or interface (in TypeScript an object type alias too), when the condition only calls a method on
    it, a getter included (`ctx.index.knows(name)`). It stays decided when the condition compares it,
    calls `equals` on it, reads a field of it or calls it with `?.`, when a Kotlin `val` has a getter
    or a delegate, and when its type is a value: an enum, a record, a data or value class, a library
    type, a class with an `equals` of its own (a Lombok one too) or, in Java and Kotlin, a class
    without behaviour. The other producers count every stored field.

### Design rules

All rules skip test modules and entries. The rules that judge the shape of an API
(`context-threading`, the discovery part of `caller-protocol`, the head of a `forwarding-chain`,
`disjoint-consumer-groups` and `data-clump`) also skip what is `published`, whose callers outside
the project are unknown; the other rules judge code whose callers the project holds, so a published
package does not change them. Each finding names the caller, the owner and the public
surface it is about, and says which smaller contract would remove it. Findings are report-only
(`descriptive`) unless the table says otherwise: these are review signals, not proofs of a design
defect, and their thresholds are explicit here.

| Rule                       | Lists it reads                  | Fires when                                                                                                                                                                                                                                                                                                                                                                                                     |
| -------------------------- | ------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `mutable-state-escape`     | `modules`, `types`, `callables` | enforceable: a caller in another module mutates the value an exported member returned, and that value is a private mutable field of the member's owner                                                                                                                                                                                                                                                         |
| `context-threading`        | `modules`, `types`, `callables` | a parameter of a type with 5 or more fields is passed whole through at least two callables, one in another module, and all of them together read one field of it                                                                                                                                                                                                                                               |
| `caller-protocol`          | `modules`, `types`, `callables` | the same steps (3 or more members, called one straight after another as statements of their own; plain setters are no steps) on one value of a project class are repeated by 3 or more callables in 2 or more modules outside the class's module                                                                                                                                                               |
| `protocol-contract`        | `modules`, `types`, `callables` | enforceable: a call breaks a `protocols` contract (an `open` member without a `close` member on every exit, or a listed step before `open`)                                                                                                                                                                                                                                                                    |
| `forwarding-chain`         | `modules`, `types`, `callables` | two or more forwarding hops in a row, each into another module, pass the same parameters in order with the same parameter and return types                                                                                                                                                                                                                                                                     |
| `disjoint-consumer-groups` | `modules`, `types`, `callables` | the exported members of one class used from other modules split into 2 or more groups of 2 or more members that no caller module uses together that share no field or helper inside the class, counting only groups that use a field and have 2 or more members calling other project code                                                                                                                     |
| `data-clump`               | `modules`, `types`, `callables` | 3 or more typed parameters (same names and types) appear together in 3 or more exported callables in 2 or more modules; numeric coordinates and the text, positions and delimiters of a text scan are left out                                                                                                                                                                                                 |
| `repeated-policy-decision` | `modules`, `types`, `callables` | two decisions in different modules over the same subject group its constants the same way, with at least one arm covering 2 or more constants, and at least two of the decisions ask a yes or no question                                                                                                                                                                                                      |
| `foreign-state-decision`   | `modules`, `types`, `callables` | 2 or more callables outside a `class` (one with behaviour) branch on the same 2 or more of its fields                                                                                                                                                                                                                                                                                                          |
| `refused-member`           | `modules`, `types`, `callables` | 2 or more production classes under a project interface answer the same declared member only by refusing it; overridden refusals, object literals, anonymous classes and function-typed members are not seen                                                                                                                                                                                                    |
| `pass-through-module`      | `modules`, `types`, `callables` | every one of 3 or more public functions of a class or module (in Java, `packaged` ones too; the function behind must be `exported`, or `packaged` when the wrapper's is not `exported`) forwards to one collaborator whose forwarded functions other production code also calls; `adorned` types, types with `supertypes` or subtypes and repositories a web controller reaches through the class are left out |
| `shallow-module`           | `modules`, `depth`              | Java, Rust, TypeScript and JavaScript: the engine's `depth` row of the package says `shallow` ([engine code model](../engine/context.md#engine-code-model-enginesrccontext))                                                                                                                                                                                                                                   |
| `unused-result`            | `modules`, `unused`             | TypeScript and JavaScript: the engine's `unusedResults` row of a production file ([engine call sites](../engine/context.md#engine-call-sites-enginesrccontextcalls))                                                                                                                                                                                                                                           |
| `needless-parameter`       | `modules`, `needless`           | enforceable; TypeScript and JavaScript: the engine's `needlessParameters` row of a production file ([engine call sites](../engine/context.md#engine-call-sites-enginesrccontextcalls))                                                                                                                                                                                                                         |
| `repeated-caller-step`     | `modules`, `steps`              | TypeScript and JavaScript: the engine's `repeatedSteps` row of a production file ([engine call sites](../engine/context.md#engine-call-sites-enginesrccontextcalls))                                                                                                                                                                                                                                           |
| `unread-result-field`      | `modules`, `unread`             | enforceable; TypeScript and JavaScript: the engine's `unreadFields` row of a production file ([engine call sites](../engine/context.md#engine-call-sites-enginesrccontextcalls))                                                                                                                                                                                                                               |

**Protocol contracts.** `protocols` in `nitpicker.config.json` lists the lifecycles a project wants enforced: `[{ "type": "Session", "open": ["begin"], "close": ["commit", "rollback"], "steps": ["write"] }]`. `type` is a `types[].name` (or id); `open` and `close` are required member names, `steps` optional. Calls are grouped by receiver alone, and a contract governs a receiver when its `type` is the owner of one of the receiver's call targets or a transitive `supertypes` entry of that owner, so a lifecycle split across a class hierarchy (an inherited `open`, an overriding `close`, a contract on an interface the class implements) is one lifecycle. A callable that calls an `open` member on a receiver must call a `close` member on the same receiver with `cleanup: true` (in `finally`, `with`, `use`, try-with-resources or a `using` disposal), and must not call a `steps` member on that receiver before its first `open`. Violations are enforceable `protocol-contract` findings at the `open` (or the early step); the sequences `caller-protocol` discovers stay report-only, so the catalog marks each rule with one flag. A contract is a reviewed decision, so the rule never infers a mandatory lifecycle from names. An open is not reported unclosed when the receiver is a field of the caller's owner (`this.<field>`, `self.<field>`: the object owns the lifecycle across its methods) or when the caller returns the contract type or a subtype of it (it hands the opened resource over), so `returns` must be the project type id like a parameter type. Each `type` appears once in `protocols` (config validation).

**Finding locations.** A finding that spans several modules is placed on its subject, so adding a caller in another file never moves an existing note: `caller-protocol` on the called class, `repeated-policy-decision` on the enum or the field's owner, `foreign-state-decision` on the class whose fields are read. `data-clump` has no subject and stays on the first site by path; its identity is the parameter set.
