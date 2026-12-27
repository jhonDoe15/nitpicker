# Go: go vet

The analyzers of `go vet` and the extra `golang.org/x/tools` passes of the Go preset (`vet/*`). This page lists 43 rules. [All pages](README.md).

The guide for these rules: [docs/go-preset.md](../go-preset.md).

The summaries are the documentation of the `golang.org/x/tools` analyzers, under the BSD-3-Clause licence.

Unless an entry says otherwise:

- **Presets:** Go
- **Analyzers:** `go`
- **Why it is on:** `go vet` and the extra `golang.org/x/tools` passes find code that compiles and does something else than it reads.
- **Fix:** None: fix it by hand.

<a id="vet-appends"></a>

### `vet/appends`

Check for missing values after append.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/appends","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-asmdecl"></a>

### `vet/asmdecl`

Report mismatches between assembly files and Go declarations.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/asmdecl","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-assign"></a>

### `vet/assign`

Check for useless assignments.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/assign","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-atomic"></a>

### `vet/atomic`

Check for common mistakes using the sync/atomic package.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/atomic","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-bools"></a>

### `vet/bools`

Check for common mistakes involving boolean operators.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/bools","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-buildtag"></a>

### `vet/buildtag`

Check //go:build and // +build directives.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/buildtag","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-cgocall"></a>

### `vet/cgocall`

Detect some violations of the cgo pointer passing rules.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/cgocall","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-composites"></a>

### `vet/composites`

Check for unkeyed composite literals.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/composites","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-copylocks"></a>

### `vet/copylocks`

Check for locks erroneously passed by value.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/copylocks","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-deepequalerrors"></a>

### `vet/deepequalerrors`

Check for calls of reflect.DeepEqual on error values.

- **Labels:** bug
- **Allowed form:** Compare errors with `errors.Is`.
- **Exception:** If this is intended, add `{"rule":"vet/deepequalerrors","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-defers"></a>

### `vet/defers`

Report common mistakes in defer statements.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/defers","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-directive"></a>

### `vet/directive`

Check Go toolchain directives such as //go:debug.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/directive","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-errorsas"></a>

### `vet/errorsas`

Report passing non-pointer or non-error values to errors.As.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/errorsas","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-framepointer"></a>

### `vet/framepointer`

Report assembly that clobbers the frame pointer before saving it.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/framepointer","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-gofixdirective"></a>

### `vet/gofixdirective`

Validate uses of gofix comment directives.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/gofixdirective","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-hostport"></a>

### `vet/hostport`

Check format of addresses passed to net.Dial.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/hostport","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-httpmux"></a>

### `vet/httpmux`

Report using Go 1.22 enhanced ServeMux patterns in older Go versions.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/httpmux","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-httpresponse"></a>

### `vet/httpresponse`

Check for mistakes using HTTP responses.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/httpresponse","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-ifaceassert"></a>

### `vet/ifaceassert`

Detect impossible interface-to-interface type assertions.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/ifaceassert","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-inline"></a>

### `vet/inline`

Apply fixes based on 'go:fix inline' comment directives.

- **Labels:** bug
- **Allowed form:** Replace the call with the function's body, as its `//go:fix inline` directive asks. `go fix ./...` applies this rewrite.
- **Exception:** If this is intended, add `{"rule":"vet/inline","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-loopclosure"></a>

### `vet/loopclosure`

Check references to loop variables from within nested functions.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/loopclosure","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-lostcancel"></a>

### `vet/lostcancel`

Check cancel func returned by context.WithCancel is called.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/lostcancel","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-nilfunc"></a>

### `vet/nilfunc`

Check for useless comparisons between functions and nil.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/nilfunc","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-nilness"></a>

### `vet/nilness`

Check for redundant or impossible nil comparisons.

- **Labels:** bug
- **Allowed form:** Check the value before using it, or remove the branch that cannot run.
- **Exception:** If this is intended, add `{"rule":"vet/nilness","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-printf"></a>

### `vet/printf`

Check consistency of Printf format strings and arguments.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/printf","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-reflectvaluecompare"></a>

### `vet/reflectvaluecompare`

Check for comparing reflect.Value values with == or reflect.DeepEqual.

- **Labels:** bug
- **Allowed form:** Use `left.Equal(right)`, or compare the `Interface()` values.
- **Exception:** If this is intended, add `{"rule":"vet/reflectvaluecompare","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-scannererr"></a>

### `vet/scannererr`

Scannererr: report failure to check bufio.Scanner.Err.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/scannererr","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-shift"></a>

### `vet/shift`

Check for shifts that equal or exceed the width of the integer.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/shift","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-sigchanyzer"></a>

### `vet/sigchanyzer`

Check for unbuffered channel of os.Signal.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/sigchanyzer","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-slog"></a>

### `vet/slog`

Check for invalid structured logging calls.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/slog","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-stdmethods"></a>

### `vet/stdmethods`

Check signature of methods of well-known interfaces.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/stdmethods","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-stdversion"></a>

### `vet/stdversion`

Report uses of too-new standard library symbols.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/stdversion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-stringintconv"></a>

### `vet/stringintconv`

Check for string(int) conversions.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/stringintconv","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-structtag"></a>

### `vet/structtag`

Check that struct field tags conform to reflect.StructTag.Get.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/structtag","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-testinggoroutine"></a>

### `vet/testinggoroutine`

Report calls to (\*testing.T).Fatal from goroutines started by a test.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/testinggoroutine","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-tests"></a>

### `vet/tests`

Check for common mistaken usages of tests and examples.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-timeformat"></a>

### `vet/timeformat`

Check for calls of (time.Time).Format or time.Parse with 2006-02-01.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/timeformat","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-unmarshal"></a>

### `vet/unmarshal`

Report passing non-pointer or non-interface values to unmarshal.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/unmarshal","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-unreachable"></a>

### `vet/unreachable`

Check for unreachable code.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/unreachable","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-unsafeptr"></a>

### `vet/unsafeptr`

Check for invalid conversions of uintptr to unsafe.Pointer.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/unsafeptr","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-unusedresult"></a>

### `vet/unusedresult`

Check for unused results of calls to some functions.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/unusedresult","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-unusedwrite"></a>

### `vet/unusedwrite`

Checks for unused writes.

- **Labels:** bug
- **Allowed form:** Return the changed value, or use a pointer.
- **Exception:** If this is intended, add `{"rule":"vet/unusedwrite","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="vet-waitgroup"></a>

### `vet/waitgroup`

Check for misuses of sync.WaitGroup.

- **Labels:** bug
- **Allowed form:** See the guide: [Go preset guide](../go-preset.md).
- **Exception:** If this is intended, add `{"rule":"vet/waitgroup","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
