# Go: other linters

The rules of errcheck, modernize, gosec, revive, go-critic, the catalog linters and deadcode in the Go preset. This page lists 279 rules. [All pages](README.md).

The guide for these rules: [docs/go-preset.md](../go-preset.md).

The summaries of the revive, go-critic, modernize and gosec rules are from the documentation of those tools, under the MIT, MIT, BSD-3-Clause and Apache 2.0 licences. The other summaries are written for this reference.

Unless an entry says otherwise:

- **Presets:** Go
- **Analyzers:** `go`
- **Fix:** None: fix it by hand.

<a id="asciicheck-asciicheck"></a>

### `asciicheck/asciicheck`

An identifier with a character outside ASCII.

- **Labels:** style
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Rename it with ASCII letters only.
- **Exception:** If this is intended, add `{"rule":"asciicheck/asciicheck","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="bidichk-bidichk"></a>

### `bidichk/bidichk`

A Unicode bidirectional control character in source code.

- **Labels:** security
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Remove the character; in a string, write it as an escape such as `\u2066` so it stays visible.
- **Exception:** If this is intended, add `{"rule":"bidichk/bidichk","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="bodyclose-bodyclose"></a>

### `bodyclose/bodyclose`

An HTTP response body that is not closed.

- **Labels:** reliability
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Close it in a deferred call: `defer func() { err = errors.Join(err, response.Body.Close()) }()`.
- **Exception:** If this is intended, add `{"rule":"bodyclose/bodyclose","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="bodyclose-handled"></a>

### `bodyclose/handled`

A `//bodyclose:handled` directive, which stops bodyclose checking the callers.

- **Labels:** reliability
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Remove the directive and close the body where the response is read, or return the response to a caller that closes it.
- **Exception:** If this is intended, add `{"rule":"bodyclose/handled","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="canonicalheader-canonicalheader"></a>

### `canonicalheader/canonicalheader`

An HTTP header name that is not in its canonical form.

- **Labels:** style
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"canonicalheader/canonicalheader","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="containedctx-containedctx"></a>

### `containedctx/containedctx`

A `context.Context` stored in a struct field.

- **Labels:** maintainability
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Pass the context as the first parameter of each method that needs it.
- **Exception:** If this is intended, add `{"rule":"containedctx/containedctx","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="contextcheck-contextcheck"></a>

### `contextcheck/contextcheck`

A call chain that stops passing on the context of the caller.

- **Labels:** bug, async
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Take a `ctx context.Context` parameter and pass the caller's context down, or derive one from it; a goroutine uses a context made before the `go` statement.
- **Exception:** If this is intended, add `{"rule":"contextcheck/contextcheck","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="deadcode-unreachable-func"></a>

### `deadcode/unreachable-func`

A function that no `main` package of the module can reach.

- **Labels:** simplification
- **Why it is on:** A function that nothing reaches is code to read and maintain for no effect.
- **Allowed form:** Delete it, or call it.
- **Exception:** If this is intended, add `{"rule":"deadcode/unreachable-func","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="durationcheck-durationcheck"></a>

### `durationcheck/durationcheck`

Two `time.Duration` values multiplied with each other.

- **Labels:** bug
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Multiply a duration by a number: `time.Duration(seconds) * time.Second`.
- **Exception:** If this is intended, add `{"rule":"durationcheck/durationcheck","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="errcheck-unchecked"></a>

### `errcheck/unchecked`

An unchecked error or type assertion, also one assigned to the blank identifier.

- **Labels:** reliability
- **Why it is on:** An error that is dropped hides a failure.
- **Allowed form:** Handle the error: return it (wrapped with `%w`), or join it into a named error result in a deferred call, `defer func() { err = errors.Join(err, file.Close()) }()`. Assign a type assertion to two values, `value, ok := x.(T)`.
- **Exception:** If this is intended, add `{"rule":"errcheck/unchecked","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="errname-errname"></a>

### `errname/errname`

An error type or sentinel error that does not follow the `XxxError` or `ErrXxx` naming.

- **Labels:** style
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"errname/errname","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="errorlint-errorlint"></a>

### `errorlint/errorlint`

An error compared, asserted or formatted in a way that fails on a wrapped error.

- **Labels:** bug
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"errorlint/errorlint","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="exhaustive-exhaustive"></a>

### `exhaustive/exhaustive`

A switch over an enum-like type that leaves out some of its constants.

- **Labels:** bug
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Add a case for each missing constant, or a `default` case that handles the rest.
- **Exception:** If this is intended, add `{"rule":"exhaustive/exhaustive","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="fatcontext-fatcontext"></a>

### `fatcontext/fatcontext`

A context derived from itself again on every pass of a loop.

- **Labels:** performance
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Assign the derived context to a new variable inside the loop.
- **Exception:** If this is intended, add `{"rule":"fatcontext/fatcontext","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="gocheckcompilerdirectives-gocheckcompilerdirectives"></a>

### `gocheckcompilerdirectives/gocheckcompilerdirectives`

A `//go:` directive that the compiler does not know.

- **Labels:** bug
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Use a directive the compiler knows, such as `//go:noinline`; an ordinary comment starts with `// `.
- **Exception:** If this is intended, add `{"rule":"gocheckcompilerdirectives/gocheckcompilerdirectives","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="gocritic-appendassign"></a>

### `gocritic/appendAssign`

Detects suspicious append result assignments.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Append to the slice you assign: `items = append(items, item)`.
- **Exception:** If this is intended, add `{"rule":"gocritic/appendAssign","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#appendassign)

<a id="gocritic-appendcombine"></a>

### `gocritic/appendCombine`

Detects `append` chains to the same slice that can be done in a single `append` call.

- **Labels:** performance
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Pass every value to one call: `items = append(items, first, second)`.
- **Exception:** If this is intended, add `{"rule":"gocritic/appendCombine","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#appendcombine)

<a id="gocritic-argorder"></a>

### `gocritic/argOrder`

Detects suspicious arguments order.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Pass the string you search in first: `strings.HasPrefix(name, "#")`.
- **Exception:** If this is intended, add `{"rule":"gocritic/argOrder","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#argorder)

<a id="gocritic-assignop"></a>

### `gocritic/assignOp`

Detects assignments that can be simplified by using assignment operators.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#assignop).
- **Exception:** If this is intended, add `{"rule":"gocritic/assignOp","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#assignop)

<a id="gocritic-badcall"></a>

### `gocritic/badCall`

Detects suspicious function calls.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Pass -1 for no limit, or call the function with the arguments it needs.
- **Exception:** If this is intended, add `{"rule":"gocritic/badCall","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#badcall)

<a id="gocritic-badcond"></a>

### `gocritic/badCond`

Detects suspicious condition expressions.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#badcond).
- **Exception:** If this is intended, add `{"rule":"gocritic/badCond","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#badcond)

<a id="gocritic-badlock"></a>

### `gocritic/badLock`

Detects suspicious mutex lock/unlock operations.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Defer the matching unlock: `mu.Lock(); defer mu.Unlock()`.
- **Exception:** If this is intended, add `{"rule":"gocritic/badLock","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#badlock)

<a id="gocritic-badregexp"></a>

### `gocritic/badRegexp`

Detects suspicious regexp patterns.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Escape the character, or list each character of the class once.
- **Exception:** If this is intended, add `{"rule":"gocritic/badRegexp","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#badregexp)

<a id="gocritic-badsynconcefunc"></a>

### `gocritic/badSyncOnceFunc`

Detects bad usage of sync.OnceFunc.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Keep the result and call it: `setup := sync.OnceFunc(load)`, then `setup()`.
- **Exception:** If this is intended, add `{"rule":"gocritic/badSyncOnceFunc","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#badsynconcefunc)

<a id="gocritic-boolexprsimplify"></a>

### `gocritic/boolExprSimplify`

Detects bool expressions that can be simplified.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#boolexprsimplify).
- **Exception:** If this is intended, add `{"rule":"gocritic/boolExprSimplify","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#boolexprsimplify)

<a id="gocritic-captlocal"></a>

### `gocritic/captLocal`

Detects capitalized names for local variables.

- **Labels:** style
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Start local names with a lower-case letter.
- **Exception:** If this is intended, add `{"rule":"gocritic/captLocal","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#captlocal)

<a id="gocritic-codegencomment"></a>

### `gocritic/codegenComment`

Detects malformed 'code generated' file comments.

- **Labels:** style
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#codegencomment).
- **Exception:** If this is intended, add `{"rule":"gocritic/codegenComment","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#codegencomment)

<a id="gocritic-commentedoutcode"></a>

### `gocritic/commentedOutCode`

Detects commented-out code inside function bodies.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Delete the commented-out code; version control keeps it.
- **Exception:** If this is intended, add `{"rule":"gocritic/commentedOutCode","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#commentedoutcode)

<a id="gocritic-commentedoutimport"></a>

### `gocritic/commentedOutImport`

Detects commented-out imports.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#commentedoutimport).
- **Exception:** If this is intended, add `{"rule":"gocritic/commentedOutImport","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#commentedoutimport)

<a id="gocritic-deferunlambda"></a>

### `gocritic/deferUnlambda`

Detects deferred function literals that can be simplified.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#deferunlambda).
- **Exception:** If this is intended, add `{"rule":"gocritic/deferUnlambda","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#deferunlambda)

<a id="gocritic-deprecatedcomment"></a>

### `gocritic/deprecatedComment`

Detects malformed 'deprecated' doc-comments.

- **Labels:** style
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#deprecatedcomment).
- **Exception:** If this is intended, add `{"rule":"gocritic/deprecatedComment","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#deprecatedcomment)

<a id="gocritic-docstub"></a>

### `gocritic/docStub`

Detects comments that silence go lint complaints about doc-comment.

- **Labels:** style
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Say what it does, or remove the comment.
- **Exception:** If this is intended, add `{"rule":"gocritic/docStub","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#docstub)

<a id="gocritic-duparg"></a>

### `gocritic/dupArg`

Detects suspicious duplicated arguments.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Pass the other value the call needs, such as `copy(target, source)`.
- **Exception:** If this is intended, add `{"rule":"gocritic/dupArg","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#duparg)

<a id="gocritic-dupcase"></a>

### `gocritic/dupCase`

Detects duplicated case clauses inside switch or select statements.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Remove the repeated value, or fix the one that was meant.
- **Exception:** If this is intended, add `{"rule":"gocritic/dupCase","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#dupcase)

<a id="gocritic-dupoption"></a>

### `gocritic/dupOption`

Detects duplicated option function arguments in variadic function calls.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Pass each option once.
- **Exception:** If this is intended, add `{"rule":"gocritic/dupOption","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#dupoption)

<a id="gocritic-elseif"></a>

### `gocritic/elseif`

Detects else with nested if statement that can be replaced with else-if.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#elseif).
- **Exception:** If this is intended, add `{"rule":"gocritic/elseif","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#elseif)

<a id="gocritic-emptydecl"></a>

### `gocritic/emptyDecl`

Detects suspicious empty declarations blocks.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Remove the empty block.
- **Exception:** If this is intended, add `{"rule":"gocritic/emptyDecl","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#emptydecl)

<a id="gocritic-emptyfallthrough"></a>

### `gocritic/emptyFallthrough`

Detects fallthrough that can be avoided by using multi case values.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** List the values in one case: `case a, b:`; drop a case that only falls into `default`.
- **Exception:** If this is intended, add `{"rule":"gocritic/emptyFallthrough","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#emptyfallthrough)

<a id="gocritic-emptystringtest"></a>

### `gocritic/emptyStringTest`

Detects empty string checks that can be written more idiomatically.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#emptystringtest).
- **Exception:** If this is intended, add `{"rule":"gocritic/emptyStringTest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#emptystringtest)

<a id="gocritic-equalfold"></a>

### `gocritic/equalFold`

Detects unoptimal strings/bytes case-insensitive comparison.

- **Labels:** performance
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#equalfold).
- **Exception:** If this is intended, add `{"rule":"gocritic/equalFold","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#equalfold)

<a id="gocritic-evalorder"></a>

### `gocritic/evalOrder`

Detects unwanted dependencies on the evaluation order.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Call the function in a statement before the return.
- **Exception:** If this is intended, add `{"rule":"gocritic/evalOrder","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#evalorder)

<a id="gocritic-exitafterdefer"></a>

### `gocritic/exitAfterDefer`

Detects calls to exit/fatal inside functions that use defer.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Move the deferred work into a function that returns an error, and let main only call `os.Exit`.
- **Exception:** If this is intended, add `{"rule":"gocritic/exitAfterDefer","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#exitafterdefer)

<a id="gocritic-exposedsyncmutex"></a>

### `gocritic/exposedSyncMutex`

Detects exposed methods from sync.Mutex and sync.RWMutex.

- **Labels:** maintainability
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Keep the mutex in an unexported field: `mu sync.Mutex`.
- **Exception:** If this is intended, add `{"rule":"gocritic/exposedSyncMutex","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#exposedsyncmutex)

<a id="gocritic-filepathjoin"></a>

### `gocritic/filepathJoin`

Detects problems in filepath.Join() function calls.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Pass each path element without separators: `filepath.Join(dir, "config.yaml")`.
- **Exception:** If this is intended, add `{"rule":"gocritic/filepathJoin","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#filepathjoin)

<a id="gocritic-flagderef"></a>

### `gocritic/flagDeref`

Detects immediate dereferencing of `flag` package pointers.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#flagderef).
- **Exception:** If this is intended, add `{"rule":"gocritic/flagDeref","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#flagderef)

<a id="gocritic-flagname"></a>

### `gocritic/flagName`

Detects suspicious flag names.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Name the flag without spaces or a leading dash.
- **Exception:** If this is intended, add `{"rule":"gocritic/flagName","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#flagname)

<a id="gocritic-hexliteral"></a>

### `gocritic/hexLiteral`

Detects hex literals that have mixed case letter digits.

- **Labels:** style
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Write the hex digits in one case: `0xff` or `0xFF`.
- **Exception:** If this is intended, add `{"rule":"gocritic/hexLiteral","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#hexliteral)

<a id="gocritic-httpnobody"></a>

### `gocritic/httpNoBody`

Detects nil usages in http.NewRequest calls, suggesting http.NoBody as an alternative.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#httpnobody).
- **Exception:** If this is intended, add `{"rule":"gocritic/httpNoBody","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#httpnobody)

<a id="gocritic-ifelsechain"></a>

### `gocritic/ifElseChain`

Detects repeated if-else statements and suggests to replace them with switch statement.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Write a switch: `switch { case a: ... case b: ... default: ... }`.
- **Exception:** If this is intended, add `{"rule":"gocritic/ifElseChain","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#ifelsechain)

<a id="gocritic-indexalloc"></a>

### `gocritic/indexAlloc`

Detects strings.Index calls that may cause unwanted allocs.

- **Labels:** performance
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#indexalloc).
- **Exception:** If this is intended, add `{"rule":"gocritic/indexAlloc","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#indexalloc)

<a id="gocritic-initclause"></a>

### `gocritic/initClause`

Detects non-assignment statements inside if/switch init clause.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Call it in a statement before the if; the init clause declares variables.
- **Exception:** If this is intended, add `{"rule":"gocritic/initClause","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#initclause)

<a id="gocritic-mapkey"></a>

### `gocritic/mapKey`

Detects suspicious map literal keys.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Remove the space from the key.
- **Exception:** If this is intended, add `{"rule":"gocritic/mapKey","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#mapkey)

<a id="gocritic-methodexprcall"></a>

### `gocritic/methodExprCall`

Detects method expression call that can be replaced with a method call.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#methodexprcall).
- **Exception:** If this is intended, add `{"rule":"gocritic/methodExprCall","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#methodexprcall)

<a id="gocritic-newderef"></a>

### `gocritic/newDeref`

Detects immediate dereferencing of `new` expressions.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#newderef).
- **Exception:** If this is intended, add `{"rule":"gocritic/newDeref","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#newderef)

<a id="gocritic-nilvalreturn"></a>

### `gocritic/nilValReturn`

Detects return statements those results evaluate to nil.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#nilvalreturn).
- **Exception:** If this is intended, add `{"rule":"gocritic/nilValReturn","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#nilvalreturn)

<a id="gocritic-octalliteral"></a>

### `gocritic/octalLiteral`

Detects old-style octal literals.

- **Labels:** style
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#octalliteral).
- **Exception:** If this is intended, add `{"rule":"gocritic/octalLiteral","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#octalliteral)

<a id="gocritic-offby1"></a>

### `gocritic/offBy1`

Detects various off-by-one kind of errors.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#offby1).
- **Exception:** If this is intended, add `{"rule":"gocritic/offBy1","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#offby1)

<a id="gocritic-preferdecoderune"></a>

### `gocritic/preferDecodeRune`

Detects expressions like []rune(s)[0] that may cause unwanted rune slice allocation.

- **Labels:** performance
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#preferdecoderune).
- **Exception:** If this is intended, add `{"rule":"gocritic/preferDecodeRune","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#preferdecoderune)

<a id="gocritic-preferfilepathjoin"></a>

### `gocritic/preferFilepathJoin`

Detects concatenation with os.PathSeparator which can be replaced with filepath.Join.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#preferfilepathjoin).
- **Exception:** If this is intended, add `{"rule":"gocritic/preferFilepathJoin","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#preferfilepathjoin)

<a id="gocritic-preferfprint"></a>

### `gocritic/preferFprint`

Detects fmt.Sprint(f/ln) calls which can be replaced with fmt.Fprint(f/ln).

- **Labels:** performance
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#preferfprint).
- **Exception:** If this is intended, add `{"rule":"gocritic/preferFprint","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#preferfprint)

<a id="gocritic-preferstringwriter"></a>

### `gocritic/preferStringWriter`

Detects w.Write or io.WriteString calls which can be replaced with w.WriteString.

- **Labels:** performance
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#preferstringwriter).
- **Exception:** If this is intended, add `{"rule":"gocritic/preferStringWriter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#preferstringwriter)

<a id="gocritic-preferwritebyte"></a>

### `gocritic/preferWriteByte`

Detects WriteRune calls with rune literal argument that is single byte and reports to use WriteByte instead.

- **Labels:** performance
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#preferwritebyte).
- **Exception:** If this is intended, add `{"rule":"gocritic/preferWriteByte","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#preferwritebyte)

<a id="gocritic-ptrtorefparam"></a>

### `gocritic/ptrToRefParam`

Detects input and output parameters that have a type of pointer to referential type.

- **Labels:** maintainability
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Pass the map, channel or interface itself; it already refers to shared data.
- **Exception:** If this is intended, add `{"rule":"gocritic/ptrToRefParam","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#ptrtorefparam)

<a id="gocritic-rangeappendall"></a>

### `gocritic/rangeAppendAll`

Detects append all its data while range it.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Append the element: `result = append(result, value)`.
- **Exception:** If this is intended, add `{"rule":"gocritic/rangeAppendAll","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#rangeappendall)

<a id="gocritic-redundantsprint"></a>

### `gocritic/redundantSprint`

Detects redundant fmt.Sprint calls.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#redundantsprint).
- **Exception:** If this is intended, add `{"rule":"gocritic/redundantSprint","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#redundantsprint)

<a id="gocritic-regexpmust"></a>

### `gocritic/regexpMust`

Detects `regexp.Compile*` that can be replaced with `regexp.MustCompile*`.

- **Labels:** style
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#regexpmust).
- **Exception:** If this is intended, add `{"rule":"gocritic/regexpMust","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#regexpmust)

<a id="gocritic-regexppattern"></a>

### `gocritic/regexpPattern`

Detects suspicious regexp patterns.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#regexppattern).
- **Exception:** If this is intended, add `{"rule":"gocritic/regexpPattern","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#regexppattern)

<a id="gocritic-regexpsimplify"></a>

### `gocritic/regexpSimplify`

Detects regexp patterns that can be simplified.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#regexpsimplify).
- **Exception:** If this is intended, add `{"rule":"gocritic/regexpSimplify","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#regexpsimplify)

<a id="gocritic-returnafterhttperror"></a>

### `gocritic/returnAfterHttpError`

Detects suspicious http.Error call without following return.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Return after `http.Error`.
- **Exception:** If this is intended, add `{"rule":"gocritic/returnAfterHttpError","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#returnafterhttperror)

<a id="gocritic-sloppylen"></a>

### `gocritic/sloppyLen`

Detects usage of `len` when result is obvious or doesn't make sense.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#sloppylen).
- **Exception:** If this is intended, add `{"rule":"gocritic/sloppyLen","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#sloppylen)

<a id="gocritic-sloppyreassign"></a>

### `gocritic/sloppyReassign`

Detects suspicious/confusing re-assignments.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#sloppyreassign).
- **Exception:** If this is intended, add `{"rule":"gocritic/sloppyReassign","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#sloppyreassign)

<a id="gocritic-sortslice"></a>

### `gocritic/sortSlice`

Detects suspicious sort.Slice calls.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#sortslice).
- **Exception:** If this is intended, add `{"rule":"gocritic/sortSlice","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#sortslice)

<a id="gocritic-sqlquery"></a>

### `gocritic/sqlQuery`

Detects issue in Query() and Exec() calls.

- **Labels:** bug, persistence
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Use `ExecContext` for a statement that returns no rows.
- **Exception:** If this is intended, add `{"rule":"gocritic/sqlQuery","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#sqlquery)

<a id="gocritic-stringconcatsimplify"></a>

### `gocritic/stringConcatSimplify`

Detects string concat operations that can be simplified.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Join the parts with `+`.
- **Exception:** If this is intended, add `{"rule":"gocritic/stringConcatSimplify","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#stringconcatsimplify)

<a id="gocritic-stringscompare"></a>

### `gocritic/stringsCompare`

Detects strings.Compare usage.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Compare the strings with `==`, `<` or `>`.
- **Exception:** If this is intended, add `{"rule":"gocritic/stringsCompare","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#stringscompare)

<a id="gocritic-stringxbytes"></a>

### `gocritic/stringXbytes`

Detects redundant conversions between string and []byte.

- **Labels:** performance
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#stringxbytes).
- **Exception:** If this is intended, add `{"rule":"gocritic/stringXbytes","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#stringxbytes)

<a id="gocritic-switchtrue"></a>

### `gocritic/switchTrue`

Detects switch-over-bool statements that use explicit `true` tag value.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#switchtrue).
- **Exception:** If this is intended, add `{"rule":"gocritic/switchTrue","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#switchtrue)

<a id="gocritic-syncmaploadanddelete"></a>

### `gocritic/syncMapLoadAndDelete`

Detects sync.Map load+delete operations that can be replaced with LoadAndDelete.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#syncmaploadanddelete).
- **Exception:** If this is intended, add `{"rule":"gocritic/syncMapLoadAndDelete","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#syncmaploadanddelete)

<a id="gocritic-truncatecmp"></a>

### `gocritic/truncateCmp`

Detects potential truncation issues when comparing ints of different sizes.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#truncatecmp).
- **Exception:** If this is intended, add `{"rule":"gocritic/truncateCmp","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#truncatecmp)

<a id="gocritic-typeassertchain"></a>

### `gocritic/typeAssertChain`

Detects repeated type assertions and suggests to replace them with type switch statement.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Write a type switch: `switch typed := value.(type) { case string: ... }`.
- **Exception:** If this is intended, add `{"rule":"gocritic/typeAssertChain","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#typeassertchain)

<a id="gocritic-typedeffirst"></a>

### `gocritic/typeDefFirst`

Detects method declarations preceding the type definition itself.

- **Labels:** style
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#typedeffirst).
- **Exception:** If this is intended, add `{"rule":"gocritic/typeDefFirst","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#typedeffirst)

<a id="gocritic-typeunparen"></a>

### `gocritic/typeUnparen`

Detects unneeded parenthesis inside type expressions and suggests to remove them.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#typeunparen).
- **Exception:** If this is intended, add `{"rule":"gocritic/typeUnparen","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#typeunparen)

<a id="gocritic-uncheckedinlineerr"></a>

### `gocritic/uncheckedInlineErr`

Detects unchecked errors in if statements.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Check the error the init clause declares: `if err := f(); err != nil`.
- **Exception:** If this is intended, add `{"rule":"gocritic/uncheckedInlineErr","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#uncheckedinlineerr)

<a id="gocritic-underef"></a>

### `gocritic/underef`

Detects dereference expressions that can be omitted.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#underef).
- **Exception:** If this is intended, add `{"rule":"gocritic/underef","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#underef)

<a id="gocritic-unlabelstmt"></a>

### `gocritic/unlabelStmt`

Detects redundant statement labels.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#unlabelstmt).
- **Exception:** If this is intended, add `{"rule":"gocritic/unlabelStmt","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#unlabelstmt)

<a id="gocritic-unlambda"></a>

### `gocritic/unlambda`

Detects function literals that can be simplified.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#unlambda).
- **Exception:** If this is intended, add `{"rule":"gocritic/unlambda","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#unlambda)

<a id="gocritic-unnecessaryblock"></a>

### `gocritic/unnecessaryBlock`

Detects unnecessary braced statement blocks.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Remove the braces.
- **Exception:** If this is intended, add `{"rule":"gocritic/unnecessaryBlock","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#unnecessaryblock)

<a id="gocritic-unnecessarydefer"></a>

### `gocritic/unnecessaryDefer`

Detects redundantly deferred calls.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Call it directly; the function returns right after.
- **Exception:** If this is intended, add `{"rule":"gocritic/unnecessaryDefer","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#unnecessarydefer)

<a id="gocritic-unslice"></a>

### `gocritic/unslice`

Detects slice expressions that can be simplified to sliced expression itself.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#unslice).
- **Exception:** If this is intended, add `{"rule":"gocritic/unslice","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#unslice)

<a id="gocritic-valswap"></a>

### `gocritic/valSwap`

Detects value swapping code that are not using parallel assignment.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#valswap).
- **Exception:** If this is intended, add `{"rule":"gocritic/valSwap","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#valswap)

<a id="gocritic-weakcond"></a>

### `gocritic/weakCond`

Detects conditions that are unsafe due to not being exhaustive.

- **Labels:** bug
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** Check the length: `len(values) > 0 && values[0] == 10`.
- **Exception:** If this is intended, add `{"rule":"gocritic/weakCond","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#weakcond)

<a id="gocritic-wrapperfunc"></a>

### `gocritic/wrapperFunc`

Detects function calls that can be replaced with convenience wrappers.

- **Labels:** simplification
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#wrapperfunc).
- **Exception:** If this is intended, add `{"rule":"gocritic/wrapperFunc","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#wrapperfunc)

<a id="gocritic-zerobyterepeat"></a>

### `gocritic/zeroByteRepeat`

Detects bytes.Repeat with 0 value.

- **Labels:** performance
- **Why it is on:** go-critic finds mistakes and needless forms the other linters do not look for.
- **Allowed form:** See the tool's documentation: [gocritic documentation](https://go-critic.com/overview#zerobyterepeat).
- **Exception:** If this is intended, add `{"rule":"gocritic/zeroByteRepeat","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gocritic documentation](https://go-critic.com/overview#zerobyterepeat)

<a id="gosec-g102"></a>

### `gosec/G102`

Bind to all interfaces.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Bind to a specific interface, such as `127.0.0.1:8080`, or take the address from configuration.
- **Exception:** If this is intended, add `{"rule":"gosec/G102","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g103"></a>

### `gosec/G103`

Audit the use of unsafe block.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Use a safe form instead of unsafe: `string(data)`, encoding/binary, or the slices package. Where unsafe is needed, add an exception that says why.
- **Exception:** If this is intended, add `{"rule":"gosec/G103","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g106"></a>

### `gosec/G106`

Audit the use of ssh.InsecureIgnoreHostKey function.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Verify the host key with `ssh.FixedHostKey(key)` or golang.org/x/crypto/ssh/knownhosts.
- **Exception:** If this is intended, add `{"rule":"gosec/G106","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g108"></a>

### `gosec/G108`

Profiling endpoint is automatically exposed.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Import net/http/pprof by name and register its handlers on an internal-only mux: `mux.HandleFunc("/debug/pprof/", pprof.Index)`.
- **Exception:** If this is intended, add `{"rule":"gosec/G108","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g109"></a>

### `gosec/G109`

Converting strconv.Atoi result to int32/int16.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Parse with the target size, `strconv.ParseInt(text, 10, 32)`, then convert.
- **Exception:** If this is intended, add `{"rule":"gosec/G109","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g110"></a>

### `gosec/G110`

Detect io.Copy instead of io.CopyN when decompression.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Copy through a limit: `io.Copy(target, io.LimitReader(reader, limit))`.
- **Exception:** If this is intended, add `{"rule":"gosec/G110","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g111"></a>

### `gosec/G111`

Detect http.Dir('/') as a potential risk.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Serve a dedicated folder, such as `http.Dir("./static")`, or an embed.FS.
- **Exception:** If this is intended, add `{"rule":"gosec/G111","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g112"></a>

### `gosec/G112`

Detect ReadHeaderTimeout not configured as a potential risk.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Set ReadHeaderTimeout on the server: `http.Server{ReadHeaderTimeout: 5 * time.Second, ...}`.
- **Exception:** If this is intended, add `{"rule":"gosec/G112","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g113"></a>

### `gosec/G113`

HTTP request smuggling via conflicting headers or bare LF in body parsing.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Set Content-Length or Transfer-Encoding, never both.
- **Exception:** If this is intended, add `{"rule":"gosec/G113","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g114"></a>

### `gosec/G114`

Use of net/http serve function that has no support for setting timeouts.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Build a server with timeouts and call its ListenAndServe: `http.Server{ReadHeaderTimeout: 5 * time.Second, ...}`.
- **Exception:** If this is intended, add `{"rule":"gosec/G114","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g115"></a>

### `gosec/G115`

Type conversion which leads to integer overflow.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Check the value against the target range (math.MaxInt32 and friends) before converting.
- **Exception:** If this is intended, add `{"rule":"gosec/G115","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g117"></a>

### `gosec/G117`

Potential exposure of secrets via JSON/YAML/XML/TOML marshaling.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Tag the field `json:"-"`, or marshal a separate type without the secret. A request body that must carry the secret takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G117","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g118"></a>

### `gosec/G118`

Context propagation failure leading to goroutine/resource leaks.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Derive goroutine contexts from the caller context, and call every cancel function.
- **Exception:** If this is intended, add `{"rule":"gosec/G118","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g119"></a>

### `gosec/G119`

Unsafe redirect policy may propagate sensitive headers.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Leave CheckRedirect unset, or copy only headers that are safe for the redirect target origin.
- **Exception:** If this is intended, add `{"rule":"gosec/G119","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g120"></a>

### `gosec/G120`

Unbounded form parsing in HTTP handlers can cause memory exhaustion.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Stream the parts with `request.MultipartReader()` and cap each one with `io.LimitReader`. The rule accepts no validation, so a value the code already checks takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G120","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g121"></a>

### `gosec/G121`

Unsafe CrossOriginProtection bypass patterns.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Bypass only the exact paths that need it, such as a webhook endpoint.
- **Exception:** If this is intended, add `{"rule":"gosec/G121","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g122"></a>

### `gosec/G122`

Filesystem TOCTOU race risk in filepath.Walk/WalkDir callbacks.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Open the folder with `os.OpenRoot` and walk and change files through the root.
- **Exception:** If this is intended, add `{"rule":"gosec/G122","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g123"></a>

### `gosec/G123`

TLS resumption may bypass VerifyPeerCertificate when VerifyConnection is unset.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Move the check to VerifyConnection, which also runs for resumed sessions.
- **Exception:** If this is intended, add `{"rule":"gosec/G123","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g124"></a>

### `gosec/G124`

Insecure HTTP cookie configuration missing Secure, HttpOnly, or SameSite attributes.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Set `Secure: true`, `HttpOnly: true` and `SameSite: http.SameSiteStrictMode` (or Lax). A cookie scripts must read, such as a CSRF token, takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G124","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g125"></a>

### `gosec/G125`

Detect unescaped elements in url.JoinPath calls.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Escape each segment with `url.PathEscape` and reject `.` and `..` segments before joining.
- **Exception:** If this is intended, add `{"rule":"gosec/G125","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g201"></a>

### `gosec/G201`

SQL query construction using format string.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Pass values as query parameters (`?` or `$1`, as the driver expects). An identifier such as a table name cannot be a parameter: pick it from a fixed list and add an exception.
- **Exception:** If this is intended, add `{"rule":"gosec/G201","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g202"></a>

### `gosec/G202`

SQL query construction using string concatenation.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Pass values as query parameters (`?` or `$1`, as the driver expects). An identifier such as a table name cannot be a parameter: pick it from a fixed list and add an exception.
- **Exception:** If this is intended, add `{"rule":"gosec/G202","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g203"></a>

### `gosec/G203`

Use of unescaped data in HTML templates.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Return a plain string and let html/template escape it. Converting to template.HTML (or CSS, JS, URL) needs an exception that says where the markup comes from.
- **Exception:** If this is intended, add `{"rule":"gosec/G203","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g301"></a>

### `gosec/G301`

Poor file permissions used when creating a directory.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Pass 0o750 or a mode with fewer bits, such as 0o700.
- **Exception:** If this is intended, add `{"rule":"gosec/G301","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g302"></a>

### `gosec/G302`

Poor file permissions used when creation file or using chmod.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Pass 0o600 or a mode with fewer bits, such as 0o400. A file other users must read takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G302","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g303"></a>

### `gosec/G303`

Creating tempfile using a predictable path.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Create the file with `os.CreateTemp("", "name-*")`, or in a folder from `os.MkdirTemp`.
- **Exception:** If this is intended, add `{"rule":"gosec/G303","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g305"></a>

### `gosec/G305`

File path traversal when extracting zip archive.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Extract through an `os.Root` for the target folder (`root.MkdirAll(file.Name, 0o750)`, `root.Create`), which keeps every entry inside it.
- **Exception:** If this is intended, add `{"rule":"gosec/G305","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g306"></a>

### `gosec/G306`

Poor file permissions used when writing to a file.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Pass 0o600 or a mode with fewer bits, such as 0o400. A file other users must read takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G306","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g307"></a>

### `gosec/G307`

Poor file permissions used when creating a file with os.Create.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Open the file with explicit permissions: `os.OpenFile(path, os.O_RDWR|os.O_CREATE|os.O_TRUNC, 0o600)`. Pass 0o600 or a mode with fewer bits, such as 0o400. A file other users must read takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G307","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g401"></a>

### `gosec/G401`

Detect the usage of MD5 or SHA1.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Use crypto/sha256 or crypto/sha512 (golang.org/x/crypto/bcrypt or argon2 for passwords). A checksum that protects nothing, or a protocol that requires the algorithm, takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G401","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g402"></a>

### `gosec/G402`

Look for bad TLS connection settings.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Keep certificate verification on and set `MinVersion: tls.VersionTLS12` or later; a test server uses its own certificate (`httptest.NewTLSServer` and `server.Client()`).
- **Exception:** If this is intended, add `{"rule":"gosec/G402","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g403"></a>

### `gosec/G403`

Ensure minimum RSA key length of 2048 bits.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Generate RSA keys of at least 2048 bits (3072 recommended).
- **Exception:** If this is intended, add `{"rule":"gosec/G403","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g404"></a>

### `gosec/G404`

Insecure random number source (rand).

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Use crypto/rand (`rand.Text()`, `rand.Read`) for anything an attacker must not guess. For simulations, jitter or sampling, add an exception for this rule with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G404","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g405"></a>

### `gosec/G405`

Detect the usage of DES or RC4.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Use crypto/aes with cipher.NewGCM, or golang.org/x/crypto/chacha20poly1305.
- **Exception:** If this is intended, add `{"rule":"gosec/G405","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g406"></a>

### `gosec/G406`

Detect the usage of deprecated MD4 or RIPEMD160.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Use crypto/sha256 or crypto/sha512 (golang.org/x/crypto/bcrypt or argon2 for passwords). A checksum that protects nothing, or a protocol that requires the algorithm, takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G406","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g407"></a>

### `gosec/G407`

Use of hardcoded IV/nonce for encryption.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Generate a fresh nonce per message with crypto/rand and send it with the ciphertext.
- **Exception:** If this is intended, add `{"rule":"gosec/G407","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g408"></a>

### `gosec/G408`

Stateful misuse of ssh.PublicKeyCallback leading to auth bypass.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Do not keep state from PublicKeyCallback; return the key in `Permissions.Extensions`.
- **Exception:** If this is intended, add `{"rule":"gosec/G408","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g501"></a>

### `gosec/G501`

Import blocklist: crypto/md5.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Use crypto/sha256 or crypto/sha512 (golang.org/x/crypto/bcrypt or argon2 for passwords). A checksum that protects nothing, or a protocol that requires the algorithm, takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G501","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g502"></a>

### `gosec/G502`

Import blocklist: crypto/des.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Use crypto/aes with cipher.NewGCM, or golang.org/x/crypto/chacha20poly1305.
- **Exception:** If this is intended, add `{"rule":"gosec/G502","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g503"></a>

### `gosec/G503`

Import blocklist: crypto/rc4.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Use crypto/aes with cipher.NewGCM, or golang.org/x/crypto/chacha20poly1305.
- **Exception:** If this is intended, add `{"rule":"gosec/G503","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g505"></a>

### `gosec/G505`

Import blocklist: crypto/sha1.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Use crypto/sha256 or crypto/sha512 (golang.org/x/crypto/bcrypt or argon2 for passwords). A checksum that protects nothing, or a protocol that requires the algorithm, takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G505","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g506"></a>

### `gosec/G506`

Import blocklist: golang.org/x/crypto/md4.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Use crypto/sha256 or crypto/sha512 (golang.org/x/crypto/bcrypt or argon2 for passwords). A checksum that protects nothing, or a protocol that requires the algorithm, takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G506","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g507"></a>

### `gosec/G507`

Import blocklist: golang.org/x/crypto/ripemd160.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Use crypto/sha256 or crypto/sha512 (golang.org/x/crypto/bcrypt or argon2 for passwords). A checksum that protects nothing, or a protocol that requires the algorithm, takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G507","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g601"></a>

### `gosec/G601`

Implicit memory aliasing in RangeStmt.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Take the address of the element, `&values[index]`, or raise the `go` line in go.mod to 1.22 or later.
- **Exception:** If this is intended, add `{"rule":"gosec/G601","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g602"></a>

### `gosec/G602`

Possible slice bounds out of range.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Check the length before slicing, or bound the index with `min(n, len(values))`.
- **Exception:** If this is intended, add `{"rule":"gosec/G602","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g701"></a>

### `gosec/G701`

SQL injection via taint analysis.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Pass request values as query parameters, never as part of the SQL text.
- **Exception:** If this is intended, add `{"rule":"gosec/G701","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g702"></a>

### `gosec/G702`

Command injection via taint analysis.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Look the command up in a fixed map, `commands[key]`, instead of running a name from the input. The rule accepts no validation, so a value the code already checks takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G702","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g703"></a>

### `gosec/G703`

Path traversal via taint analysis.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Open request paths through an `os.Root` for the allowed folder. The rule accepts no validation, so a value the code already checks takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G703","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g704"></a>

### `gosec/G704`

SSRF via taint analysis.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Build the URL with `url.URL{Scheme: "https", Host: fixedHost, Path: ...}` and pass `String()` to `http.NewRequestWithContext`. The rule accepts no validation, so a value the code already checks takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G704","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g705"></a>

### `gosec/G705`

XSS via taint analysis.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Render HTML with html/template, or escape the value with `html.EscapeString`.
- **Exception:** If this is intended, add `{"rule":"gosec/G705","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g706"></a>

### `gosec/G706`

Log injection via taint analysis.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Log request values as structured attributes: `slog.InfoContext(ctx, "msg", slog.String("user", value))`.
- **Exception:** If this is intended, add `{"rule":"gosec/G706","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g707"></a>

### `gosec/G707`

SMTP command/header injection via taint analysis.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Parse sender and recipient addresses with `mail.ParseAddress` and pass `address.Address`.
- **Exception:** If this is intended, add `{"rule":"gosec/G707","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g708"></a>

### `gosec/G708`

Server-side template injection via taint analysis.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Parse only templates from the program, and pass request values as data.
- **Exception:** If this is intended, add `{"rule":"gosec/G708","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g709"></a>

### `gosec/G709`

Unsafe deserialization of untrusted data via taint analysis.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Decode request data with encoding/json into a fixed type.
- **Exception:** If this is intended, add `{"rule":"gosec/G709","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="gosec-g710"></a>

### `gosec/G710`

Open redirect via taint analysis.

- **Labels:** security
- **Why it is on:** gosec finds constructs that open a security hole.
- **Allowed form:** Redirect to a path or host picked from a fixed map. The rule accepts no validation, so a value the code already checks takes an exception with the reason.
- **Exception:** If this is intended, add `{"rule":"gosec/G710","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [gosec documentation](https://github.com/securego/gosec#available-rules)

<a id="makezero-makezero"></a>

### `makezero/makezero`

An `append` to a slice that was made with a length above zero.

- **Labels:** bug
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Make the slice with length 0 and a capacity, `make([]T, 0, n)`, or assign by index.
- **Exception:** If this is intended, add `{"rule":"makezero/makezero","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="modernize-any"></a>

### `modernize/any`

Replace interface{} with any.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/any","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-atomictypes"></a>

### `modernize/atomictypes`

Replace basic types in sync/atomic calls with atomic types.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/atomictypes","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-embedlit"></a>

### `modernize/embedlit`

Simplify references to embedded fields in composite literals.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** Set the promoted fields directly in the literal. `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/embedlit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-errorsastype"></a>

### `modernize/errorsastype`

Replace errors.As with errors.AsType[T].

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/errorsastype","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-forvar"></a>

### `modernize/forvar`

Remove redundant re-declaration of loop variables.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** Remove the copy; since Go 1.22 every loop iteration has its own variable. `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/forvar","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-importcomment"></a>

### `modernize/importcomment`

Remove obsolete comments specifying canonical import path.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** Remove the comment. `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/importcomment","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-mapsloop"></a>

### `modernize/mapsloop`

Replace explicit loops over maps with calls to maps package.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/mapsloop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-minmax"></a>

### `modernize/minmax`

Replace if/else statements with calls to min or max.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/minmax","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-newexpr"></a>

### `modernize/newexpr`

Simplify code by using go1.26's new(expr).

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** Use `new(value)`. `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/newexpr","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-omitzero"></a>

### `modernize/omitzero`

Suggest replacing omitempty with omitzero for struct fields.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** Use `omitzero` instead of `omitempty`. `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/omitzero","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-plusbuild"></a>

### `modernize/plusbuild`

Remove obsolete //+build comments.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** Remove the line; the `//go:build` line is enough. `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/plusbuild","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-rangeint"></a>

### `modernize/rangeint`

Replace 3-clause for loops with for-range over integers.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/rangeint","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-reflecttypeassert"></a>

### `modernize/reflecttypeassert`

Replace v.Interface().(T) with reflect.TypeAssert[T](../../v).

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/reflecttypeassert","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-reflecttypefor"></a>

### `modernize/reflecttypefor`

Replace reflect.TypeOf(x) with TypeFor[T]().

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/reflecttypefor","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-slicesbackward"></a>

### `modernize/slicesbackward`

Replace backward loops over slices with slices.Backward.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/slicesbackward","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-slicesclip"></a>

### `modernize/slicesclip`

Replace three-index slice expressions with slices.Clip.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/slicesclip","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-slicescontains"></a>

### `modernize/slicescontains`

Replace loops with slices.Contains or slices.ContainsFunc.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/slicescontains","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-slicessort"></a>

### `modernize/slicessort`

Replace sort.Slice with slices.Sort for basic types.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/slicessort","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-stditerators"></a>

### `modernize/stditerators`

Use iterators instead of Len/At-style APIs.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/stditerators","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-stringsbuilder"></a>

### `modernize/stringsbuilder`

Replace += with strings.Builder.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** Build the string with a `strings.Builder`. `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/stringsbuilder","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-stringscut"></a>

### `modernize/stringscut`

Replace strings.Index etc. with strings.Cut.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/stringscut","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-stringscutprefix"></a>

### `modernize/stringscutprefix`

Replace HasPrefix/TrimPrefix with CutPrefix.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/stringscutprefix","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-stringsseq"></a>

### `modernize/stringsseq`

Replace ranging over Split/Fields with SplitSeq/FieldsSeq.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** Range over `strings.SplitSeq` or `strings.FieldsSeq`. `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/stringsseq","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-testingcontext"></a>

### `modernize/testingcontext`

Replace context.WithCancel with t.Context in tests.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/testingcontext","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-unsafefuncs"></a>

### `modernize/unsafefuncs`

Replace unsafe pointer arithmetic with function calls.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/unsafefuncs","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="modernize-waitgroupgo"></a>

### `modernize/waitgroupgo`

Replace wg.Add(1)/go/wg.Done() with wg.Go.

- **Labels:** simplification
- **Why it is on:** Newer Go has one shorter form for this; the older form is not kept beside it.
- **Allowed form:** `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"modernize/waitgroupgo","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [modernize documentation](https://pkg.go.dev/golang.org/x/tools/go/analysis/passes/modernize)

<a id="musttag-musttag"></a>

### `musttag/musttag`

A struct that is encoded or decoded while a field has no tag.

- **Labels:** bug
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Give each exported field the tag the message names, such as `json:"id"`, so renaming a field leaves the encoded form as it is.
- **Exception:** If this is intended, add `{"rule":"musttag/musttag","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="nilerr-nilerr"></a>

### `nilerr/nilerr`

A branch that returns nil where an error was found, or an error where none was.

- **Labels:** bug
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Return the error the branch checks: the error when it is set, nil when it is not.
- **Exception:** If this is intended, add `{"rule":"nilerr/nilerr","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="nilnil-nilnil"></a>

### `nilnil/nilnil`

A function that returns a nil value together with a nil error.

- **Labels:** bug
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"nilnil/nilnil","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="noctx-noctx"></a>

### `noctx/noctx`

A call that does I/O without a context, so it cannot be cancelled.

- **Labels:** reliability
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"noctx/noctx","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="perfsprint-bool-format"></a>

### `perfsprint/bool-format`

A `fmt` call that formats a boolean, which `strconv` does more cheaply.

- **Labels:** performance
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"perfsprint/bool-format","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="perfsprint-hex-format"></a>

### `perfsprint/hex-format`

A `fmt` call that formats hexadecimal, which `hex` or `strconv` does more cheaply.

- **Labels:** performance
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"perfsprint/hex-format","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="perfsprint-integer-format"></a>

### `perfsprint/integer-format`

A `fmt` call that formats an integer, which `strconv` does more cheaply.

- **Labels:** performance
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"perfsprint/integer-format","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="perfsprint-string-format"></a>

### `perfsprint/string-format`

A `fmt` call whose result is its string argument or a plain concatenation.

- **Labels:** performance
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"perfsprint/string-format","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="reassign-reassign"></a>

### `reassign/reassign`

An assignment to a variable of another package.

- **Labels:** bug
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Leave the other package's variable as it is; declare a variable of your own.
- **Exception:** If this is intended, add `{"rule":"reassign/reassign","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="recvcheck-recvcheck"></a>

### `recvcheck/recvcheck`

A type whose methods mix pointer and value receivers.

- **Labels:** style
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Give every method of the type a pointer receiver, or every method a value receiver.
- **Exception:** If this is intended, add `{"rule":"recvcheck/recvcheck","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="revive-bare-return"></a>

### `revive/bare-return`

Warns on bare (a.k.a. naked) returns.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Name every value in the return statement: `return size, nil`.
- **Exception:** If this is intended, add `{"rule":"revive/bare-return","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#bare-return)

<a id="revive-blank-imports"></a>

### `revive/blank-imports`

Blank import should be only in a main or test package, or have a comment justifying it.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Import the package for its side effect in the main package or a test that needs it, or say on the import line what the side effect is.
- **Exception:** If this is intended, add `{"rule":"revive/blank-imports","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#blank-imports)

<a id="revive-bool-literal-in-expr"></a>

### `revive/bool-literal-in-expr`

Using Boolean literals (`true`, `false`) in logic expressions may make the code less readable.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#bool-literal-in-expr).
- **Exception:** If this is intended, add `{"rule":"revive/bool-literal-in-expr","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#bool-literal-in-expr)

<a id="revive-call-to-gc"></a>

### `revive/call-to-gc`

Explicitly invoking the garbage collector is, except for specific uses in benchmarking, very dubious.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Remove the call; the runtime schedules garbage collection itself.
- **Exception:** If this is intended, add `{"rule":"revive/call-to-gc","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#call-to-gc)

<a id="revive-comment-spacings"></a>

### `revive/comment-spacings`

Warns on malformed comments.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Put a space after `//`: `// text`.
- **Exception:** If this is intended, add `{"rule":"revive/comment-spacings","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#comment-spacings)

<a id="revive-confusing-results"></a>

### `revive/confusing-results`

Function or methods that return multiple, no named, values of the same type could induce error.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#confusing-results).
- **Exception:** If this is intended, add `{"rule":"revive/confusing-results","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#confusing-results)

<a id="revive-context-as-argument"></a>

### `revive/context-as-argument`

By [convention](https://go.dev/wiki/CodeReviewComments#contexts), `context.Context` should be the first parameter of a function.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#context-as-argument).
- **Exception:** If this is intended, add `{"rule":"revive/context-as-argument","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#context-as-argument)

<a id="revive-datarace"></a>

### `revive/datarace`

This rule spots potential dataraces caused by goroutines capturing (by-reference) particular identifiers of the function from which goroutines are created.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#datarace).
- **Exception:** If this is intended, add `{"rule":"revive/datarace","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#datarace)

<a id="revive-deep-exit"></a>

### `revive/deep-exit`

Packages exposing functions that can stop program execution by exiting are hard to reuse.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Return an error and let main decide how the program exits.
- **Exception:** If this is intended, add `{"rule":"revive/deep-exit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#deep-exit)

<a id="revive-defer"></a>

### `revive/defer`

This rule warns on some common mistakes when using `defer` statement.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#defer).
- **Exception:** If this is intended, add `{"rule":"revive/defer","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#defer)

<a id="revive-early-return"></a>

### `revive/early-return`

In Go it is idiomatic to minimize nesting statements, a typical example is to avoid if-then-else constructions.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#early-return).
- **Exception:** If this is intended, add `{"rule":"revive/early-return","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#early-return)

<a id="revive-empty-block"></a>

### `revive/empty-block`

Empty blocks make code less readable and could be a symptom of a bug or unfinished refactoring.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Remove the block, or put the code it was meant to run in it.
- **Exception:** If this is intended, add `{"rule":"revive/empty-block","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#empty-block)

<a id="revive-empty-lines"></a>

### `revive/empty-lines`

Sometimes `gofmt` is not enough to enforce a common formatting of a code-base; this rule warns when there are heading or trailing newlines in code blocks.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#empty-lines).
- **Exception:** If this is intended, add `{"rule":"revive/empty-lines","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#empty-lines)

<a id="revive-enforce-map-style"></a>

### `revive/enforce-map-style`

This rule enforces consistent usage of `make(map[type]type)` or `map[type]type{}` for map initialization.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Write `map[K]V{}`; keep `make` only with a size: `make(map[K]V, n)`.
- **Exception:** If this is intended, add `{"rule":"revive/enforce-map-style","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#enforce-map-style)

<a id="revive-enforce-repeated-arg-type-style"></a>

### `revive/enforce-repeated-arg-type-style`

This rule is designed to maintain consistency in the declaration of repeated argument and return value types in Go functions.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Group the names: `first, second string`.
- **Exception:** If this is intended, add `{"rule":"revive/enforce-repeated-arg-type-style","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#enforce-repeated-arg-type-style)

<a id="revive-enforce-slice-style"></a>

### `revive/enforce-slice-style`

This rule enforces consistent usage of `make([]type, 0)`, `[]type{}`, `var args []type`, or nil slices for slice initialization.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Write `[]T{}`, or `var items []T` for a nil slice.
- **Exception:** If this is intended, add `{"rule":"revive/enforce-slice-style","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#enforce-slice-style)

<a id="revive-enforce-switch-style"></a>

### `revive/enforce-switch-style`

This rule enforces consistent usage of `default` on `switch` statements.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Move `default` to the end of the switch.
- **Exception:** If this is intended, add `{"rule":"revive/enforce-switch-style","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#enforce-switch-style)

<a id="revive-epoch-naming"></a>

### `revive/epoch-naming`

Variables initialized with epoch time methods (`time.Now().Unix()`, `time.Now().UnixMilli()`, `time.Now().UnixMicro()`, `time.Now().UnixNano()`) should have names that clearly indicate their time unit to prevent confusion and potential bugs when working with different time scales.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#epoch-naming).
- **Exception:** If this is intended, add `{"rule":"revive/epoch-naming","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#epoch-naming)

<a id="revive-exported"></a>

### `revive/exported`

Exported function and methods should have comments.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#exported).
- **Exception:** If this is intended, add `{"rule":"revive/exported","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#exported)

<a id="revive-filename-format"></a>

### `revive/filename-format`

Enforces conventions on source file names.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Name the file in lower case with underscores between words: `order_items.go`.
- **Exception:** If this is intended, add `{"rule":"revive/filename-format","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#filename-format)

<a id="revive-flag-parameter"></a>

### `revive/flag-parameter`

If a function controls the flow of another by passing it information on what to do, both functions are said to be [control-coupled](https://en.wikipedia.org/wiki/Coupling_(computer_programming)#Procedural_programming).

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Split the function in two, one for each value of the flag.
- **Exception:** If this is intended, add `{"rule":"revive/flag-parameter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#flag-parameter)

<a id="revive-forbidden-call-in-wg-go"></a>

### `revive/forbidden-call-in-wg-go`

Since Go 1.25, it is possible to create goroutines with the method `WaitGroup.Go`.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#forbidden-call-in-wg-go).
- **Exception:** If this is intended, add `{"rule":"revive/forbidden-call-in-wg-go","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#forbidden-call-in-wg-go)

<a id="revive-get-return"></a>

### `revive/get-return`

Warns on getters that do not yield any result.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Return the value, or name the function for what it does, such as `IncrementCount`.
- **Exception:** If this is intended, add `{"rule":"revive/get-return","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#get-return)

<a id="revive-identical-branches"></a>

### `revive/identical-branches`

An `if-then-else` conditional with identical implementations in both branches is an error.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Drop the condition and keep one copy of the code.
- **Exception:** If this is intended, add `{"rule":"revive/identical-branches","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#identical-branches)

<a id="revive-identical-ifelseif-branches"></a>

### `revive/identical-ifelseif-branches`

Two branches of an `if` and `else if` chain that are identical.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Merge the branches into one: `case a, b:` or `if a || b`.
- **Exception:** If this is intended, add `{"rule":"revive/identical-ifelseif-branches","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#identical-ifelseif-branches)

<a id="revive-identical-switch-branches"></a>

### `revive/identical-switch-branches`

A `switch` with identical branches makes maintenance harder and might be a source of bugs.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Merge the branches into one: `case a, b:` or `if a || b`.
- **Exception:** If this is intended, add `{"rule":"revive/identical-switch-branches","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#identical-switch-branches)

<a id="revive-identical-switch-conditions"></a>

### `revive/identical-switch-conditions`

A `switch` statement with cases with the same condition can lead to unreachable code and is a potential source of bugs while making the code harder to read and maintain.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Remove the repeated case; only the first one can run.
- **Exception:** If this is intended, add `{"rule":"revive/identical-switch-conditions","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#identical-switch-conditions)

<a id="revive-if-return"></a>

### `revive/if-return`

Checking if an error is \_nil\_ to just after return the error or nil is redundant.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#if-return).
- **Exception:** If this is intended, add `{"rule":"revive/if-return","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#if-return)

<a id="revive-import-alias-naming"></a>

### `revive/import-alias-naming`

Aligns with Go's naming conventions, as outlined in the official [blog post](https://go.dev/blog/package-names).

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Use a lower-case alias of letters and digits: `runecount`.
- **Exception:** If this is intended, add `{"rule":"revive/import-alias-naming","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#import-alias-naming)

<a id="revive-import-shadowing"></a>

### `revive/import-shadowing`

In Go it is possible to declare identifiers (packages, structs, interfaces, parameters, receivers, variables, constants...) that conflict with the name of an imported package.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Rename the variable so the package stays reachable.
- **Exception:** If this is intended, add `{"rule":"revive/import-shadowing","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#import-shadowing)

<a id="revive-increment-decrement"></a>

### `revive/increment-decrement`

By convention, for better readability, incrementing an integer variable by 1 is recommended to be done using the `++` operator.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#increment-decrement).
- **Exception:** If this is intended, add `{"rule":"revive/increment-decrement","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#increment-decrement)

<a id="revive-indent-error-flow"></a>

### `revive/indent-error-flow`

To improve the readability of code, it is recommended to reduce the indentation as much as possible.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#indent-error-flow).
- **Exception:** If this is intended, add `{"rule":"revive/indent-error-flow","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#indent-error-flow)

<a id="revive-inefficient-map-lookup"></a>

### `revive/inefficient-map-lookup`

This rule identifies code that iteratively searches for a key in a map.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Index the map: `_, found := values[key]`.
- **Exception:** If this is intended, add `{"rule":"revive/inefficient-map-lookup","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#inefficient-map-lookup)

<a id="revive-marshal-receiver"></a>

### `revive/marshal-receiver`

Checks receiver type consistency for common marshal/unmarshal methods.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#marshal-receiver).
- **Exception:** If this is intended, add `{"rule":"revive/marshal-receiver","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#marshal-receiver)

<a id="revive-modifies-value-receiver"></a>

### `revive/modifies-value-receiver`

A method that modifies its receiver value can have undesired behavior.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Use a pointer receiver, or copy the value into a local variable and change that.
- **Exception:** If this is intended, add `{"rule":"revive/modifies-value-receiver","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#modifies-value-receiver)

<a id="revive-multiline-if-init"></a>

### `revive/multiline-if-init`

Flags `if` statements whose init clause spans multiple lines.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Assign before the `if` and test the result: `data, err := read(path)`, then `if err != nil`.
- **Exception:** If this is intended, add `{"rule":"revive/multiline-if-init","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#multiline-if-init)

<a id="revive-nested-structs"></a>

### `revive/nested-structs`

Packages declaring structs that contain other inline struct definitions can be hard to understand/read for other developers.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Declare the inner struct as a named type of its own.
- **Exception:** If this is intended, add `{"rule":"revive/nested-structs","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#nested-structs)

<a id="revive-package-directory-mismatch"></a>

### `revive/package-directory-mismatch`

It is considered a good practice to name a package after the directory containing it.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Name the package after its folder, or after the parent folder for a version folder such as `v2`.
- **Exception:** If this is intended, add `{"rule":"revive/package-directory-mismatch","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#package-directory-mismatch)

<a id="revive-package-naming"></a>

### `revive/package-naming`

This rule checks that package names follow [Go conventions](https://go.dev/blog/package-names) and best practices.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Name the package in lower case, one word, for what it provides, such as `orders`; not `util` or a standard package name.
- **Exception:** If this is intended, add `{"rule":"revive/package-naming","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#package-naming)

<a id="revive-range-val-address"></a>

### `revive/range-val-address`

Range variables in a loop are reused at each iteration.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Take the address of the element, `&values[index]`, or copy the value into a new variable first.
- **Exception:** If this is intended, add `{"rule":"revive/range-val-address","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#range-val-address)

<a id="revive-redefines-builtin-id"></a>

### `revive/redefines-builtin-id`

Constant names like `false`, `true`, `nil`, function names like `append`, `make`, and basic type names like `bool`, and `byte` are not reserved words of the language; therefore the can be redefined.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Rename it, such as `length` for `len`.
- **Exception:** If this is intended, add `{"rule":"revive/redefines-builtin-id","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#redefines-builtin-id)

<a id="revive-redundant-import-alias"></a>

### `revive/redundant-import-alias`

This rule warns on redundant import aliases.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Drop the alias.
- **Exception:** If this is intended, add `{"rule":"revive/redundant-import-alias","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#redundant-import-alias)

<a id="revive-redundant-test-main-exit"></a>

### `revive/redundant-test-main-exit`

This rule warns about redundant `os.Exit` and `syscall.Exit` calls in the `TestMain` function, as the Go test runner automatically handles program termination starting from Go 1.15.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#redundant-test-main-exit).
- **Exception:** If this is intended, add `{"rule":"revive/redundant-test-main-exit","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#redundant-test-main-exit)

<a id="revive-struct-tag"></a>

### `revive/struct-tag`

The rule spots errors in struct tags.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#struct-tag).
- **Exception:** If this is intended, add `{"rule":"revive/struct-tag","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#struct-tag)

<a id="revive-superfluous-else"></a>

### `revive/superfluous-else`

To improve the readability of code, it is recommended to reduce the indentation as much as possible.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#superfluous-else).
- **Exception:** If this is intended, add `{"rule":"revive/superfluous-else","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#superfluous-else)

<a id="revive-time-date"></a>

### `revive/time-date`

Reports bad usage of `time.Date`.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#time-date).
- **Exception:** If this is intended, add `{"rule":"revive/time-date","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#time-date)

<a id="revive-time-equal"></a>

### `revive/time-equal`

This rule warns when using `==` and `!=` for equality checks on `time.Time` and suggests using the `time.Time.Equal` method.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#time-equal).
- **Exception:** If this is intended, add `{"rule":"revive/time-equal","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#time-equal)

<a id="revive-unexported-naming"></a>

### `revive/unexported-naming`

This rule warns on wrongly named un-exported symbols, i.e. un-exported symbols whose name start with a capital letter.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#unexported-naming).
- **Exception:** If this is intended, add `{"rule":"revive/unexported-naming","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#unexported-naming)

<a id="revive-unexported-return"></a>

### `revive/unexported-return`

This rule warns when an exported function or method returns a value of an un-exported type.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Export the type, or return an exported interface it implements.
- **Exception:** If this is intended, add `{"rule":"revive/unexported-return","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#unexported-return)

<a id="revive-unnecessary-format"></a>

### `revive/unnecessary-format`

This rule identifies calls to formatting functions where the format string does not contain any formatting verbs and recommends switching to the non-formatting, more efficient alternative.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#unnecessary-format).
- **Exception:** If this is intended, add `{"rule":"revive/unnecessary-format","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#unnecessary-format)

<a id="revive-unnecessary-if"></a>

### `revive/unnecessary-if`

Detects unnecessary `if-else` statements that return or assign a boolean value based on a condition and suggests a simplified, direct return or assignment.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#unnecessary-if).
- **Exception:** If this is intended, add `{"rule":"revive/unnecessary-if","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#unnecessary-if)

<a id="revive-unnecessary-stmt"></a>

### `revive/unnecessary-stmt`

This rule suggests to remove redundant statements like a `break` at the end of a case block, for improving the code's readability.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#unnecessary-stmt).
- **Exception:** If this is intended, add `{"rule":"revive/unnecessary-stmt","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#unnecessary-stmt)

<a id="revive-unreachable-code"></a>

### `revive/unreachable-code`

This rule spots and proposes to remove [unreachable code](https://en.wikipedia.org/wiki/Unreachable_code).

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#unreachable-code).
- **Exception:** If this is intended, add `{"rule":"revive/unreachable-code","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#unreachable-code)

<a id="revive-unused-parameter"></a>

### `revive/unused-parameter`

This rule warns on unused parameters.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#unused-parameter).
- **Exception:** If this is intended, add `{"rule":"revive/unused-parameter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#unused-parameter)

<a id="revive-unused-receiver"></a>

### `revive/unused-receiver`

This rule warns on unused method receivers.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** Leave the receiver unnamed, `func (Box) Name()`; ST1006 rejects `_`.
- **Exception:** If this is intended, add `{"rule":"revive/unused-receiver","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#unused-receiver)

<a id="revive-use-fmt-print"></a>

### `revive/use-fmt-print`

This rule proposes to replace calls to built-in `print` and `println` with their equivalents from `fmt` standard package.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#use-fmt-print).
- **Exception:** If this is intended, add `{"rule":"revive/use-fmt-print","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#use-fmt-print)

<a id="revive-useless-break"></a>

### `revive/useless-break`

This rule warns on useless `break` statements in case clauses of switch and select statements.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#useless-break).
- **Exception:** If this is intended, add `{"rule":"revive/useless-break","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#useless-break)

<a id="revive-useless-fallthrough"></a>

### `revive/useless-fallthrough`

This rule warns on useless `fallthrough` statements in case clauses of switch statements.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#useless-fallthrough).
- **Exception:** If this is intended, add `{"rule":"revive/useless-fallthrough","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#useless-fallthrough)

<a id="revive-var-declaration"></a>

### `revive/var-declaration`

This rule proposes simplifications of variable declarations.

- **Labels:** style
- **Why it is on:** revive settles forms that Go leaves open, so a project writes them one way.
- **Allowed form:** See the tool's documentation: [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#var-declaration).
- **Exception:** If this is intended, add `{"rule":"revive/var-declaration","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [revive documentation](https://github.com/mgechev/revive/blob/HEAD/RULES_DESCRIPTIONS.md#var-declaration)

<a id="rowserrcheck-rowserrcheck"></a>

### `rowserrcheck/rowserrcheck`

Database rows whose `Err` is not checked after reading them.

- **Labels:** reliability, persistence
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Return `rows.Err()` after reading the rows, or join it into the error result.
- **Exception:** If this is intended, add `{"rule":"rowserrcheck/rowserrcheck","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="sloglint-sloglint"></a>

### `sloglint/sloglint`

A `log/slog` call that mixes or misuses the forms of its attributes.

- **Labels:** style
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"sloglint/sloglint","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="spancheck-spancheck"></a>

### `spancheck/spancheck`

A tracing span that is not ended.

- **Labels:** bug
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Assign the span and end it in a deferred call right after `tracer.Start`: `defer span.End()`.
- **Exception:** If this is intended, add `{"rule":"spancheck/spancheck","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="sqlclosecheck-sqlclosecheck"></a>

### `sqlclosecheck/sqlclosecheck`

Database rows or statements that are not closed.

- **Labels:** reliability, persistence
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Close it in a deferred call: `defer func() { err = errors.Join(err, rows.Close()) }()`.
- **Exception:** If this is intended, add `{"rule":"sqlclosecheck/sqlclosecheck","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-blank-import"></a>

### `testifylint/blank-import`

A testify assertion that testifylint's `blank-import` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/blank-import","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-bool-compare"></a>

### `testifylint/bool-compare`

A testify assertion that testifylint's `bool-compare` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/bool-compare","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-compares"></a>

### `testifylint/compares`

A testify assertion that testifylint's `compares` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/compares","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-contains"></a>

### `testifylint/contains`

A testify assertion that testifylint's `contains` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/contains","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-empty"></a>

### `testifylint/empty`

A testify assertion that testifylint's `empty` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/empty","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-encoded-compare"></a>

### `testifylint/encoded-compare`

A testify assertion that testifylint's `encoded-compare` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/encoded-compare","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-equal-values"></a>

### `testifylint/equal-values`

A testify assertion that testifylint's `equal-values` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/equal-values","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-error-is-as"></a>

### `testifylint/error-is-as`

A testify assertion that testifylint's `error-is-as` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/error-is-as","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-error-nil"></a>

### `testifylint/error-nil`

A testify assertion that testifylint's `error-nil` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/error-nil","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-expected-actual"></a>

### `testifylint/expected-actual`

A testify assertion that testifylint's `expected-actual` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/expected-actual","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-float-compare"></a>

### `testifylint/float-compare`

A testify assertion that testifylint's `float-compare` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/float-compare","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-formatter"></a>

### `testifylint/formatter`

A testify assertion that testifylint's `formatter` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/formatter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-go-require"></a>

### `testifylint/go-require`

A testify assertion that testifylint's `go-require` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Use assert in the goroutine, or send the error back and require it in the test goroutine.
- **Exception:** If this is intended, add `{"rule":"testifylint/go-require","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-len"></a>

### `testifylint/len`

A testify assertion that testifylint's `len` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/len","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-negative-positive"></a>

### `testifylint/negative-positive`

A testify assertion that testifylint's `negative-positive` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/negative-positive","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-nil-compare"></a>

### `testifylint/nil-compare`

A testify assertion that testifylint's `nil-compare` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/nil-compare","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-regexp"></a>

### `testifylint/regexp`

A testify assertion that testifylint's `regexp` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/regexp","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-require-error"></a>

### `testifylint/require-error`

A testify assertion that testifylint's `require-error` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/require-error","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-suite-broken-parallel"></a>

### `testifylint/suite-broken-parallel`

A testify assertion that testifylint's `suite-broken-parallel` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Remove the `t.Parallel()` call; suites run their tests in order.
- **Exception:** If this is intended, add `{"rule":"testifylint/suite-broken-parallel","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-suite-dont-use-pkg"></a>

### `testifylint/suite-dont-use-pkg`

A testify assertion that testifylint's `suite-dont-use-pkg` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/suite-dont-use-pkg","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-suite-extra-assert-call"></a>

### `testifylint/suite-extra-assert-call`

A testify assertion that testifylint's `suite-extra-assert-call` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/suite-extra-assert-call","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-suite-method-signature"></a>

### `testifylint/suite-method-signature`

A testify assertion that testifylint's `suite-method-signature` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/suite-method-signature","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-suite-subtest-run"></a>

### `testifylint/suite-subtest-run`

A testify assertion that testifylint's `suite-subtest-run` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/suite-subtest-run","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-suite-thelper"></a>

### `testifylint/suite-thelper`

A testify assertion that testifylint's `suite-thelper` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"testifylint/suite-thelper","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="testifylint-useless-assert"></a>

### `testifylint/useless-assert`

A testify assertion that testifylint's `useless-assert` check rejects.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Assert the value under test against the expected value.
- **Exception:** If this is intended, add `{"rule":"testifylint/useless-assert","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="thelper-thelper"></a>

### `thelper/thelper`

A test helper that does not start with `t.Helper()` or name its parameters as usual.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"thelper/thelper","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="tparallel-tparallel"></a>

### `tparallel/tparallel`

A test whose use of `t.Parallel()` differs between it and its subtests.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"tparallel/tparallel","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="unconvert-unconvert"></a>

### `unconvert/unconvert`

A conversion to the type the value already has.

- **Labels:** simplification
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Remove the conversion; the value already has that type.
- **Exception:** If this is intended, add `{"rule":"unconvert/unconvert","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="usestdlibvars-usestdlibvars"></a>

### `usestdlibvars/usestdlibvars`

A literal that the standard library already names as a constant.

- **Labels:** style
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"usestdlibvars/usestdlibvars","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="usetesting-usetesting"></a>

### `usetesting/usetesting`

A test that uses an `os` or `context` call that `testing.T` replaces.

- **Labels:** tests
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"usetesting/usetesting","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="wastedassign-wastedassign"></a>

### `wastedassign/wastedassign`

An assigned value that is never used.

- **Labels:** simplification
- **Why it is on:** The Go preset turns this linter on for a mistake `go vet` does not look for.
- **Allowed form:** Remove the assignment, or use the value before it is assigned again.
- **Exception:** If this is intended, add `{"rule":"wastedassign/wastedassign","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
