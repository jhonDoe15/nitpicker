# Go: nitpicker rules

nitpicker's own Go rules (`go-rules/*`), the format checks, compile errors and data races. This page lists 71 rules. [All pages](README.md).

The guide for these rules: [docs/go-preset.md](../go-preset.md).

Unless an entry says otherwise:

- **Presets:** Go
- **Analyzers:** `go`
- **Why it is on:** nitpicker's own rule, for a form no bundled linter settles.
- **Fix:** None: fix it by hand.

<a id="build-compile-error"></a>

### `build/compile-error`

Code that does not compile.

- **Labels:** bug
- **Why it is on:** Code that does not compile cannot be run, tested or analysed.
- **Allowed form:** Fix the compile error; nothing else is checked until it builds.
- **Exception:** It has no exception.

<a id="go-rules-any-in-exported-signature"></a>

### `go-rules/any-in-exported-signature`

Reports any in an exported signature where a type or a type parameter fits.

- **Labels:** maintainability
- **Scope:** In a non-test file, an exported function, or an exported method of an exported type, that returns `any` (generic functions too), or whose `any` parameter it asserts or type-switches to a concrete type; variadic `...any`, parameters passed on untouched or only checked for an interface, and methods whose type implements an interface (declared in the package's imports) that has the method are not reported.
- **Allowed form:** The concrete type, or a type parameter with a constraint.
- **Exception:** If this is intended, add `{"rule":"go-rules/any-in-exported-signature","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-backoff-shift-overflow"></a>

### `go-rules/backoff-shift-overflow`

Reports an exponential backoff delay computed by a shift that overflows for large attempt counts.

- **Labels:** bug, reliability
- **Scope:** In a non-test file, `x * (1 << n)` (either order) where `n` is a plain name that nothing in the function bounds (a comparison with a limit, or `min(n, k)` with `k` at most 30) and either `n` or the function is named like a retry (`attempt`, `retry`, `tries`, `backoff`, `delay`, `wait`, `sleep`, `failure`): the shift wraps and the product overflows for a large attempt count, so the delay turns negative. Not reported: a shift of a constant, a bounded exponent and names that do not look like a retry.
- **Allowed form:** Cap the exponent (`min(attempt, 20)`), compare it with a limit first, or stop growing at a maximum delay.
- **Exception:** If this is intended, add `{"rule":"go-rules/backoff-shift-overflow","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `BackoffShiftOverflow`](java-nitpicker.md#pmd-backoffshiftoverflow), [TypeScript and JavaScript counterpart `nitpicker/no-overflowing-backoff`](typescript-nitpicker.md#eslint-nitpicker-no-overflowing-backoff)

<a id="go-rules-byte-cut-splits-rune"></a>

### `go-rules/byte-cut-splits-rune`

Reports a string cut at a byte length under a length guard, which can split a multi-byte character.

- **Labels:** bug
- **Scope:** In a non-test file, a string cut `text[:n]` or `text[0:n]` (not a `[]byte`, not a cut of 0 or 1 bytes) under a guard on the same text, only when the cut is joined to a `...` or `…` literal or the text is named like prose (`title`, `description`, `message`, `text`, `summary`, `label`, `body`, `content`), an enclosing `if len(text) > n` (also `>=`, `&&`, flipped) or an earlier `if len(text) <= n { return }`, when the cut end contains the compared bound (`max-3` counts): the cut counts bytes and can land inside a multi-byte character, so the result is invalid UTF-8. A function that converts to `[]rune`, or uses `unicode/utf8` or a grapheme package, is not reported, and neither are names such as hash, hex, base64, uuid, digest, slug, token and id, a cut that is compared with a literal, or a cut inside `fmt.Errorf` or `errors.New`.
- **Allowed form:** Cut on runes (`string([]rune(text)[:n])`), step back with `utf8.RuneStart`, or use a grapheme package.
- **Exception:** If this is intended, add `{"rule":"go-rules/byte-cut-splits-rune","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `SurrogateSplittingCut`](java-pmd-nitpicker.md#pmd-surrogatesplittingcut), [TypeScript and JavaScript counterpart `nitpicker/no-surrogate-splitting-cut`](typescript-nitpicker.md#eslint-nitpicker-no-surrogate-splitting-cut)

<a id="go-rules-case-mismatched-lookup"></a>

### `go-rules/case-mismatched-lookup`

Reports a case-normalized key looked up in a collection that is not normalized the same way.

- **Labels:** bug
- **Scope:** In a non-test file, a map index or `slices.Contains`/`slices.Index` whose key is `strings.ToLower(x)` or `strings.ToUpper(x)` in a collection built from literals of another case or filled from a range over a parameter without normalizing, and a collection filled with the normalized key but read with the key as written. A collection of literals in the key's case and one filled with the normalized key are not reported.
- **Allowed form:** Normalize both sides where the collection is built, or compare with `strings.EqualFold`.
- **Exception:** If this is intended, add `{"rule":"go-rules/case-mismatched-lookup","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `CaseMismatchedLookup`](java-nitpicker.md#pmd-casemismatchedlookup), [TypeScript and JavaScript counterpart `nitpicker/no-case-mismatched-lookup`](typescript-nitpicker.md#eslint-nitpicker-no-case-mismatched-lookup), [Python counterpart `case-mismatched-lookup`](python-nitpicker.md#python-rules-case-mismatched-lookup)

<a id="go-rules-cleanup-skipped"></a>

### `go-rules/cleanup-skipped`

Reports a cleanup function that returns on the first failed release and skips the rest.

- **Labels:** reliability
- **Scope:** In a non-test function named `Close`, `Shutdown`, `Stop`, `Dispose`, `Disconnect`, `Teardown`, `Cleanup`, `Destroy` or `Release`, an `if err := x.Close(); err != nil { return ... }` (or `err := x.Close()` followed by that `if`) whose block is followed by another release call (`Close`, `Shutdown`, `Stop`, `Disconnect`, `Terminate`, `Unsubscribe`, `Dispose`, `Destroy`, `Release`, `Quit` on a method that returns `error`) or a `x = nil` reset, so the first failure skips them.
- **Allowed form:** Run every release and join the errors with `errors.Join`, or `defer` one close per resource. An exception fits only when a failed release should abort the remaining ones.
- **Exception:** If this is intended, add `{"rule":"go-rules/cleanup-skipped","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-conditional-assertion-in-test"></a>

### `go-rules/conditional-assertion-in-test`

Reports an assertion that runs only on some paths of a test.

- **Labels:** tests
- **Scope:** In a test, a subtest or a function of the same test file that a test calls: the first assertion inside an `if` whose body does not call `t.Error`, `t.Fatal` or `t.Fail` directly (`if resp != nil { if resp.Code != 200 { t.Error(...) } }`, `if resp != nil { assert.Equal(...) }`), when neither its condition (`if assert.NotNil(t, resp)`), its `else` nor a later statement asserts; the same for a `switch` or `select` clause, when a clause or a missing `default` leaves a path without an assertion; and the first assertion in a loop (also in a subtest or closure in the loop). `if got != want { t.Errorf(...) }` and a `switch` of such checks are assertions, not conditions. Loops that cannot run zero times are fine: a `for` with no condition or whose constant start passes its constant bound (`i := 0; i < 3`, `i := 3; i > 0`), a `range` over a positive constant or an array type with a length, and a `range` over a non-empty literal table (a composite literal, or a variable of the package set to one that is never assigned again, sliced into itself, pointed at, cleared or deleted from, and no map handed to a function), with or without `t.Run` subtests.
- **Allowed form:** Check the condition itself first, then assert, or write one test per case; loop over a literal table.
- **Exception:** If this is intended, add `{"rule":"go-rules/conditional-assertion-in-test","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-context-outside-entry"></a>

### `go-rules/context-outside-entry`

Reports context.Background and context.TODO outside package main.

- **Labels:** maintainability, async
- **Scope:** `context.Background()` or `context.TODO()` in a non-test file of a package other than `main`.
- **Allowed form:** Take `ctx context.Context` first and pass it on.
- **Exception:** If this is intended, add `{"rule":"go-rules/context-outside-entry","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-copied-constant-in-test"></a>

### `go-rules/copied-constant-in-test`

Reports a test literal that copies the value of a production constant the test can see.

- **Labels:** tests
- **Scope:** In a test file, a string or number literal whose value equals a constant of a non-test file the test can see: a package-level constant of the package under test, or an exported constant of a package of the same module that the file imports. Not reported: constants of a group that uses `iota`, integers from -10 to 10, strings under 3 characters, the test file's own constant declarations, struct tags, import paths, `t.Run` names, format strings, and a literal whose comparison, call or table row also uses the constant (the pinning form).
- **Allowed form:** The constant, or an expression on it; to pin a contract value, `if Limit != 50 { t.Fatalf(...) }` or `assert.Equal(t, 50, Limit)`.
- **Exception:** If this is intended, add `{"rule":"go-rules/copied-constant-in-test","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `CopiedConstantInTest`](java-nitpicker.md#pmd-copiedconstantintest), [TypeScript and JavaScript counterpart `nitpicker/no-copied-constant`](typescript-nitpicker.md#eslint-nitpicker-no-copied-constant), [Python counterpart `copied-constant-in-test`](python-nitpicker.md#python-rules-copied-constant-in-test)

<a id="go-rules-copy-pasted-tests"></a>

### `go-rules/copy-pasted-tests`

Reports a test that repeats the body of others and differs only in its literals.

- **Labels:** tests
- **Scope:** In a test file, the third and later top-level `TestX` functions (and the third and later `t.Run("name", func(t *testing.T) {...})` statements of one block) whose bodies are the same once string, number, rune, `true`, `false` and `nil` literals (and a minus sign before a number) are ignored; the same receiver type counts for suite methods. A table-driven test (one `t.Run` per row in a loop) is the allowed form, and tests that differ in a call are not copies. Counterpart of `nitpicker/no-copy-pasted-tests`.
- **Allowed form:** One table with a `t.Run` subtest per row.
- **Exception:** If this is intended, add `{"rule":"go-rules/copy-pasted-tests","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `CopyPastedTest`](java-nitpicker.md#pmd-copypastedtest), [TypeScript and JavaScript counterpart `nitpicker/no-copy-pasted-tests`](typescript-nitpicker.md#eslint-nitpicker-no-copy-pasted-tests), [Python counterpart `copy-pasted-tests`](python-nitpicker.md#python-rules-copy-pasted-tests)

<a id="go-rules-credential-shape"></a>

### `go-rules/credential-shape`

Reports a string literal shaped like a real credential.

- **Labels:** security
- **Scope:** A string literal in a non-test file shaped like a real credential: an AWS access key, a GitHub, Slack, Stripe or OpenAI token, a private-key block, or a password inside a URL or an `Authorization` value.
- **Allowed form:** Remove and rotate it, and read it from the environment or a secret store.
- **Exception:** If this is intended, add `{"rule":"go-rules/credential-shape","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-delimited-lookup-key"></a>

### `go-rules/delimited-lookup-key`

Reports a map key built by joining strings with a delimiter.

- **Labels:** bug
- **Scope:** In a non-test file, a map index (read, write, `m[k]++`) or `delete` on a `map[string]...` whose key is built from two or more non-constant `string` operands and a punctuation delimiter: `a + ":" + b`, `fmt.Sprintf("%s:%s", a, b)` (`%s` and `%v` verbs; `%q` is not reported) or `strings.Join([]string{a, b}, ":")`, directly or through a local assigned once. Not reported: struct and array keys, numbers (`strconv.Itoa`) and parts from `net/url`, `encoding/hex`, `encoding/base64`, `crypto/sha256` and `hash/fnv`, id-like names (ending in `id`, `uuid`, `hash`, `index`, `count`, `len`, `size`), one text part, name-like parts (`pkgPath`, `symName`) joined with `.`, `@` or `#`, and composite literal keys.
- **Allowed form:** A struct key (`type key struct{ a, b string }`), `[2]string{a, b}`, or escape the parts first.
- **Exception:** If this is intended, add `{"rule":"go-rules/delimited-lookup-key","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `DelimitedLookupKey`](java-pmd-nitpicker.md#pmd-delimitedlookupkey), [TypeScript and JavaScript counterpart `nitpicker/no-ambiguous-lookup-key`](typescript-nitpicker.md#eslint-nitpicker-no-ambiguous-lookup-key), [Python counterpart `delimited-lookup-key`](python-nitpicker.md#python-rules-delimited-lookup-key)

<a id="go-rules-expanding-replacement"></a>

### `go-rules/expanding-replacement`

Reports a regexp replacement that is not constant, because $1 and ${name} in it are expanded.

- **Labels:** bug
- **Scope:** In a non-test file, `ReplaceAllString` or `ReplaceAll` on a `*regexp.Regexp` whose replacement is not a constant (not a string constant and not a literal of constant bytes) and is not `strings.ReplaceAll(value, "$", "$$")` or a package-level variable initialised with a constant: `$1`, `${name}` and `$$` in the value are expanded. `ReplaceAllLiteralString` and `ReplaceAllStringFunc` are not reported.
- **Allowed form:** `ReplaceAllLiteralString` or `ReplaceAllLiteral`, or escape the dollars with `strings.ReplaceAll(value, "$", "$$")`.
- **Exception:** If this is intended, add `{"rule":"go-rules/expanding-replacement","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `ExpandingReplacement`](java-nitpicker.md#pmd-expandingreplacement), [TypeScript and JavaScript counterpart `nitpicker/no-expanding-replacement-string`](typescript-nitpicker.md#eslint-nitpicker-no-expanding-replacement-string), [Python counterpart `expanding-replacement`](python-nitpicker.md#python-rules-expanding-replacement)

<a id="go-rules-failing-item-stops-job"></a>

### `go-rules/failing-item-stops-job`

Reports a scheduled or queue job whose loop stops at the first item that fails.

- **Labels:** bug, reliability
- **Scope:** In a non-test file, in a scheduled or queue job (a function passed to robfig/cron `AddFunc`, gocron `NewTask` or `Do`, machinery `RegisterTask` or `RegisterTasks`, or any function or literal with a `*asynq.Task` parameter), a `range` over a slice or map whose body assigns the error of a database or HTTP call (the same calls as `io-in-loop`) and then returns, breaks (unlabeled, not out of a `switch`), `panic`s or calls `log.Fatal*` or `os.Exit` in `if err != nil`, so the first failing item ends the run. Not reported: a failure branch that `continue`s or only records the error (`errors.Join`, a slice of failures), a loop over a composite literal or a package-level variable, calls the rule cannot classify (an enqueue through a project helper), a function that no scheduler registers, robfig `AddJob`, `Schedule` and `FuncJob` registrations, and a loop held in a helper the job calls. The loop is reported once, at the `range`. A loop fixed per item still reports `io-in-loop` unless its calls are batched, enqueued or excepted.
- **Allowed form:** Record the failure per item and `continue` (collect with `errors.Join` and return after the loop), enqueue one task per item, or batch the calls (see `io-in-loop`).
- **Exception:** If this is intended, add `{"rule":"go-rules/failing-item-stops-job","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-forwarding-method-alias"></a>

### `go-rules/forwarding-method-alias`

Reports a method that only forwards its parameters to another method of the same type.

- **Labels:** simplification
- **Scope:** A method in a non-test file whose only statement calls another method of the same type, on the same receiver, with all of its parameters in order, and returns the result unchanged, with the same signature; methods without parameters and methods an interface of the package or its imports asks for (`Write` forwarding to `write` for `io.Writer`) are not reported.
- **Allowed form:** Call the forwarded method directly.
- **Exception:** If this is intended, add `{"rule":"go-rules/forwarding-method-alias","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-generic-name"></a>

### `go-rules/generic-name`

Reports a type or file named util, helper, manager or another role that says nothing.

- **Labels:** style
- **Scope:** A type or a file (its name without `.go` and a `GOOS` or `GOARCH` suffix) in a non-test file whose last word is `util`, `utils`, `utility`, `utilities`, `helper`, `helpers`, `manager`, `managers`, `common`, `commons`, `misc` or `miscellaneous` (a trailing `Funcs`, `Methods`, `Base` and the like is dropped first, and version words are ignored). `ContextManager`, a manager of an `Authentication`, `Transaction`, `Cache`, `Entity`, `Session`, `Connection`, `Lock` or `Resource`, a type that embeds or is defined from a type with the same last word, and a file named like its package are not reported.
- **Allowed form:** Name it for the job it does, such as `PriceRounding` or `order_repository.go`.
- **Exception:** If this is intended, add `{"rule":"go-rules/generic-name","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-generic-package-name"></a>

### `go-rules/generic-package-name`

Reports a package named util, common, misc or another name that says nothing.

- **Labels:** style
- **Scope:** A package named `helper`, `helpers`, `utility`, `commons`, `manager` or `managers`, reported on its folder (from the first hand-written non-test file); a package of only test or generated files is not reported. revive `package-naming` reports `util`, `utils`, `common`, `misc`, `interfaces` and `types`.
- **Allowed form:** A package named for what it provides.
- **Exception:** If this is intended, add `{"rule":"go-rules/generic-package-name","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-get-prefixed-getter"></a>

### `go-rules/get-prefixed-getter`

Reports an exported getter named GetX.

- **Labels:** style
- **Scope:** An exported method `GetX()` (not `GetOrX`) of an exported type, with no parameters and one result, whose type implements no interface (declared in the package's imports) that has the method.
- **Allowed form:** `X()`.
- **Exception:** If this is intended, add `{"rule":"go-rules/get-prefixed-getter","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-hand-split-http-header"></a>

### `go-rules/hand-split-http-header`

Reports a structured header value split by hand instead of parsed.

- **Labels:** bug
- **Scope:** In a non-test file, a structured header (`Accept*`, `Content-Type`, `Cache-Control`, `If-None-Match`, `If-Match`, `Cookie`, `Forwarded`, `Content-Disposition`) read with `Header.Get` and split by `strings.Split`, `SplitN` or `Cut` on `,` or `;`, directly or through a local that is never assigned again. A library that is itself the parser takes an exceptions entry.
- **Allowed form:** `mime.ParseMediaType(value)`, `http.ParseCookie(value)`, or a negotiation package for `Accept`.
- **Exception:** If this is intended, add `{"rule":"go-rules/hand-split-http-header","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `HandSplitHttpHeader`](java-pmd-nitpicker.md#pmd-handsplithttpheader), [TypeScript and JavaScript counterpart `nitpicker/no-raw-http-value`](typescript-nitpicker.md#eslint-nitpicker-no-raw-http-value), [Python counterpart `hand-split-http-header`](python-nitpicker.md#python-rules-hand-split-http-header)

<a id="go-rules-hardcoded-secret"></a>

### `go-rules/hardcoded-secret`

Reports a secret-named value set to a string written in the source.

- **Labels:** security
- **Scope:** In a non-test file, a string literal (also concatenated, converted to `[]byte` or a `cmp.Or` fallback) assigned to a secret name (`password`, `token`, `apiKey`, `signingKey`... the shared definition in `shared/naming/secret-words.mts`, mirrored in `rules/secrets/spec.go`) in a declaration, an assignment, a struct or map literal, `os.Setenv`, `flag.String`, a `SetDefault` call or a function that only returns it, when the text looks like a secret (letters and digits, or three kinds of characters) and is not a placeholder, a URL or a name. gosec `G101` is off in favour of it.
- **Allowed form:** Read it from the environment or a secret store where the program starts, and pass it in.
- **Exception:** If this is intended, add `{"rule":"go-rules/hardcoded-secret","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-host-port-colon-split"></a>

### `go-rules/host-port-colon-split`

Reports a host value split on a colon, which breaks IPv6 literals.

- **Labels:** bug
- **Scope:** In a non-test file, `strings.Split`, `SplitN`, `Cut` or `Index` with `":"` on a string named `host`, `hostname`, `authority`, `origin` or `*Host`, a `.Host` field (`r.Host`, `u.Host`) or a read of the `Host` or `X-Forwarded-Host` header (`r.Header.Get`). A function that calls `net.SplitHostPort`, `net.JoinHostPort`, `net.ParseIP`, `netip.ParseAddr` or `ParseAddrPort`, or has a string with `[` or `]`, is not reported, and neither are `LastIndex`, `address` and `addr` names.
- **Allowed form:** `net.SplitHostPort(host)` (a missing port is an error to handle), `url.Hostname()` and `url.Port()`, or `netip.ParseAddrPort`.
- **Exception:** If this is intended, add `{"rule":"go-rules/host-port-colon-split","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `HostPortColonSplit`](java-pmd-nitpicker.md#pmd-hostportcolonsplit), [TypeScript and JavaScript counterpart `nitpicker/no-host-port-colon-split`](typescript-nitpicker.md#eslint-nitpicker-no-host-port-colon-split), [Python counterpart `host-port-colon-split`](python-nitpicker.md#python-rules-host-port-colon-split)

<a id="go-rules-http-value-case"></a>

### `go-rules/http-value-case`

Reports a header value, host, cookie prefix or file extension compared by exact case.

- **Labels:** bug
- **Scope:** In a non-test file, a value read by `Header.Get(name)` (`net/http` `Header` or `textproto.MIMEHeader`) of a header whose value is case-insensitive (`Content-Type`, `Accept*`, `Content-Encoding`, `Transfer-Encoding`, `Connection`, `Upgrade`, `Cache-Control`, `Authorization`, `Host`, `Origin`, `Forwarded`, `X-Forwarded-Proto` and the like), or the `Host` of a `url.URL` or `http.Request`, directly or through a local that is never assigned again (also behind `strings.TrimSpace`), compared with a string literal by `==`, `!=`, `strings.HasPrefix`, `HasSuffix`, `Contains`, `Index`, `slices.Contains` or a `switch`, or used as the key of a map; also `strings.HasPrefix(name, "__Host-")` or `"__Secure-"` without `strings.ToLower`, a `filepath.Ext` or `path.Ext` used as the key of a map named `mime` or `contentType` without `strings.ToLower`, and an index of a `Header` with a key that is not in canonical form (`r.Header["content-type"]` finds nothing). `strings.EqualFold`, `strings.ToLower` and `mime.ParseMediaType` on the way clear it. `Header.Get` canonicalises the name and is never reported, an HTTP method is case-sensitive and not part of the rule, and `url.Parse` lowercases `Scheme`, so a `Scheme` is reported only when the literal has capitals (`u.Scheme == "HTTPS"` never matches); `Hostname()` counts like `Host`.
- **Allowed form:** `strings.EqualFold(r.Header.Get("Content-Type"), "application/json")`, or `mime.ParseMediaType`.
- **Exception:** If this is intended, add `{"rule":"go-rules/http-value-case","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `HttpValueCase`](java-pmd-nitpicker.md#pmd-httpvaluecase), [TypeScript and JavaScript counterpart `nitpicker/no-raw-http-value`](typescript-nitpicker.md#eslint-nitpicker-no-raw-http-value), [Python counterpart `http-value-case`](python-nitpicker.md#python-rules-http-value-case)

<a id="go-rules-http-without-timeout"></a>

### `go-rules/http-without-timeout`

Reports an outbound HTTP call or client without a timeout.

- **Labels:** reliability
- **Scope:** In a non-test file, `http.Get`, `http.Post`, `http.Head`, `http.PostForm`, a use of `http.DefaultClient` (comparing it or assigning it or its `Timeout` is not a use), and an `http.Client` built as a literal, with `new` or as a zero `var` without a non-zero `Timeout`, unless the same function sets `Timeout` on the variable or field it was assigned to. A `Transport` with its own timeouts still leaves reading the body unbounded, so it does not count. Go's top-level `http.Get` cannot take a context, so there is no per-call form as in the TypeScript preset.
- **Allowed form:** `&http.Client{Timeout: 10 * time.Second}`, built once and passed in.
- **Exception:** If this is intended, add `{"rule":"go-rules/http-without-timeout","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `HttpWithoutTimeout`](java-pmd-nitpicker.md#pmd-httpwithouttimeout), [Python counterpart `http-without-timeout`](python-nitpicker.md#python-rules-http-without-timeout), [Rust counterpart `no-http-client-without-timeout`](rust-nitpicker.md#rust-rules-no-http-client-without-timeout)

<a id="go-rules-index-bound-off-by-one"></a>

### `go-rules/index-bound-off-by-one`

Reports a bounds check that lets the index equal to the length through before an index read.

- **Labels:** bug
- **Scope:** In a non-test file, `i > len(x)` (or `len(x) < i`) as an `.
- **Allowed form:** Reject an index equal to the length (`i >= len(items)`) before reading.
- **Exception:** If this is intended, add `{"rule":"go-rules/index-bound-off-by-one","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `IndexBoundOffByOne`](java-nitpicker.md#pmd-indexboundoffbyone), [TypeScript and JavaScript counterpart `nitpicker/no-index-bound-off-by-one`](typescript-nitpicker.md#eslint-nitpicker-no-index-bound-off-by-one), [Python counterpart `index-bound-off-by-one`](python-nitpicker.md#python-rules-index-bound-off-by-one)

<a id="go-rules-init-side-effect"></a>

### `go-rules/init-side-effect`

Reports an init function that runs calls for their effect.

- **Labels:** maintainability
- **Scope:** Each statement of a `func init()` in a non-test file that calls something for its effect, starts a goroutine (which `unowned-goroutine` may report too), defers or sends, inside branches and loops too; a call to a `Register...` or `MustRegister...` function (a driver or format registry) and assignments are not reported.
- **Allowed form:** A setup function that `main` or a constructor calls; initialize variables in their declaration.
- **Exception:** If this is intended, add `{"rule":"go-rules/init-side-effect","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-io-in-loop"></a>

### `go-rules/io-in-loop`

Reports a database or HTTP call once per item of a loop.

- **Labels:** performance
- **Scope:** In a non-test file, a `database/sql` (`DB`, `Tx`, `Conn`), pgx (`Conn`, `Tx`, `Pool`, also pgxpool), sqlx (`DB`, `Tx`, `Conn`), gorm (`DB`) or `net/http` client call in a `range` over a slice or map, a `range len(x)`, or a `for` whose condition compares with `len(x)`, also inside a function literal run in the loop. Not reported: a call in a goroutine or a `Go(...)` task (errgroup, WaitGroup), a prepared `sql.Stmt` (the database/sql bulk form), ranges over an array, a composite literal or a package-level variable (fixed lists such as migrations), over a count or a channel, and a call the loop leaves after (`return` or `break` right after it, or `if err == nil { return ... }`: first success, failover). A local slice literal is still reported.
- **Allowed form:** One batch call (`WHERE id = ANY($1)`, `IN (...)`, `COPY`, `pgx.Batch`, a bulk endpoint), or the calls run concurrently under an errgroup with `SetLimit`.
- **Exception:** If this is intended, add `{"rule":"go-rules/io-in-loop","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-logged-and-returned"></a>

### `go-rules/logged-and-returned`

Reports an error that is logged and then returned.

- **Labels:** reliability
- **Scope:** In a non-test file, a logger call that takes a local error variable, followed in the same block by a `return` of that error (as is or wrapped) with no assignment to it, `return` or `break` in between.
- **Allowed form:** Return it wrapped with `%w` and log it where it is handled, or log it and handle it.
- **Exception:** If this is intended, add `{"rule":"go-rules/logged-and-returned","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-lone-interface"></a>

### `go-rules/lone-interface`

Reports an interface declared beside its only implementation.

- **Labels:** maintainability
- **Scope:** An interface declared in a non-test file that a function of the package returns as its named type, with exactly one implementation among the package's non-test types (a generic type counts when it has the methods); implementations in other packages are not visible, and interfaces that are sealed (an unexported method, or a method on an unexported type of the package, as functional options are), constraints and interfaces with no methods are not reported.
- **Allowed form:** Return the concrete type and declare the interface where it is consumed.
- **Exception:** If this is intended, add `{"rule":"go-rules/lone-interface","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-malformed-query-text"></a>

### `go-rules/malformed-query-text`

Reports query text that is malformed once its literal parts are joined.

- **Labels:** bug, persistence
- **Scope:** In a non-test file, SQL text built from literal parts (`+`, `+=`) where a comparison operator or `LIKE`/`IN`/`BETWEEN` ends the text or is followed by `AND`, `OR`, `ORDER`, `GROUP` or `LIMIT` with no operand, an `INSERT` whose literal column and value lists differ in length, or two literal parts that join into one word (`ORDER` + `BY`). A fragment that a later statement extends is not reported.
- **Allowed form:** A bind placeholder after each operator, one value per column, and a leading space on each appended fragment.
- **Exception:** If this is intended, add `{"rule":"go-rules/malformed-query-text","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `MalformedQueryText`](java-nitpicker.md#pmd-malformedquerytext), [TypeScript and JavaScript counterpart `nitpicker/no-malformed-query-text`](typescript-nitpicker.md#eslint-nitpicker-no-malformed-query-text), [Python counterpart `malformed-query-text`](python-nitpicker.md#python-rules-malformed-query-text)

<a id="go-rules-map-only-grows"></a>

### `go-rules/map-only-grows`

Reports a map field of a shared struct that is written to and never deleted from.

- **Labels:** performance, reliability
- **Scope:** A map field of a struct that holds a `sync.Mutex` or `sync.RWMutex`, written with `m[key] = value` (a non-constant key) in a non-test method outside `New*`, `init*`, `register*`, `setup*` and `load*` functions, when no function of the package passes the field to a call (`delete`, `len`, `clear` or a helper) or assigns it. Not reported: a write in the function that creates the struct (outside a closure, a loop that counts nothing and a `range` over a channel), and a struct of a `main` package whose program ends by itself: neither `main` nor a package of the module that it imports uses `net`, `net/http`, `net/rpc` or `os/signal`, a package of another module that offers a `Listen...`, `Serve...`, `Start...`, `Consume...`, `Subscribe...` or `Watch...`, or `time.Sleep`, `time.After`, `time.AfterFunc`, a timer or a ticker, or has an empty `select` or a loop without an end, and no package-level variable can hold the struct.
- **Allowed form:** `delete` the entry when its request, session or run ends, bound the map (check `len` before the write) or use a cache with eviction. An exception fits only for a registry filled at startup `m[k]++` is a write; `len`, `json.Marshal` and `maps.Clone` are reads and only a `len` check in an `if` bounds the map; `load*` writers are startup only when called from constructors; aliases are followed.
- **Exception:** If this is intended, add `{"rule":"go-rules/map-only-grows","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-max-value-overflow"></a>

### `go-rules/max-value-overflow`

Reports an integer sum or product with an operand that holds the type's maximum value.

- **Labels:** bug
- **Scope:** In a non-test file, a `+`, `*`, `+=` or `*=` on integers where an operand is `math.MaxInt`, `MaxInt32`, `MaxInt64` or another constant equal to its type's maximum, or a variable, field or parameter of the package that is set to one (an assignment, a keyed literal field, or an argument a call in the same package passes to a parameter), and the result is an index, slice bound, `make`, `min` or `max` argument or comparison operand, directly or through a local that is used that way; a conversion to a wider type, an earlier comparison of the operand against the maximum or a bound such as `len(text)-start` (a sign check does not count), and an earlier `min` clamp are not reported. Callers in other packages are not followed, and Go has no default parameter values.
- **Allowed form:** Compare without adding (`width >= len(text)-start`), check the sentinel before the arithmetic, or clamp with `min`.
- **Exception:** If this is intended, add `{"rule":"go-rules/max-value-overflow","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `MaxValueOverflow`](java-nitpicker.md#pmd-maxvalueoverflow)

<a id="go-rules-mutable-package-state"></a>

### `go-rules/mutable-package-state`

Reports a package-level variable that a function changes.

- **Labels:** maintainability
- **Scope:** A package-level variable declared in a non-test file that non-test code outside `init` changes: assigns (also as a `range` target), increments, writes through (`cache[key] = value`, `config.Mode = ...`), `delete`s, `clear`s or `copy`s into, takes the address of, or calls a method on when it is a `sync.Once` or `sync.WaitGroup`; reported once, at the declaration. A swap in a test, `init` assignments, atomic values, `sync.Map`, `sync.Pool` and a mutex do not count (the state a mutex guards is reported itself).
- **Allowed form:** Keep the state in a value the caller creates and passes in; `sync.OnceValue` for a lazy value.
- **Exception:** If this is intended, add `{"rule":"go-rules/mutable-package-state","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-mutating-method-in-domain"></a>

### `go-rules/mutating-method-in-domain`

Reports domain code that changes a slice or map it was given.

- **Labels:** maintainability
- **Scope:** In a non-test file of a package whose import path has a `domain` segment (and no `adapter`, `adapters`, `infrastructure` or `infra` segment, the scope of the `domain-imports-*` rules), a function that changes a slice or map parameter: `append(p, ...)`, `sort.Ints`, `sort.Strings`, `sort.Float64s`, `sort.Slice`, `sort.SliceStable`, `sort.Sort`, `sort.Stable`, `slices.Sort`, `slices.SortFunc`, `slices.SortStableFunc` or `slices.Reverse` on `p` (also through a conversion such as `sort.IntSlice(p)`), `p[k] = v` or `p[k]++` on a map, `delete(p, k)` and `clear(p)`. The first change of each parameter is reported. Not reported: a parameter assigned (other than by `p = append(p, ...)`) before the change, so `p = slices.Clone(p)` first is the allowed form, a slice or map made and filled in the same function, receivers, and slice element writes `p[i] = v`.
- **Allowed form:** Build a new value: `append(slices.Clone(p), x)`, `slices.Concat(p, more)`, `slices.Sorted(slices.Values(p))`, `maps.Clone(p)` changed before it is returned.
- **Exception:** If this is intended, add `{"rule":"go-rules/mutating-method-in-domain","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `MutatingMethodInDomain`](java-nitpicker.md#pmd-mutatingmethodindomain), [TypeScript and JavaScript counterpart `nitpicker/no-mutating-method-in-domain`](typescript-nitpicker.md#eslint-nitpicker-no-mutating-method-in-domain), [Python counterpart `mutating-method-in-domain`](python-nitpicker.md#python-rules-mutating-method-in-domain)

<a id="go-rules-nan-only-guard"></a>

### `go-rules/nan-only-guard`

Reports math.IsNaN as the only check on a parsed or computed float.

- **Labels:** bug
- **Scope:** In a non-test file, `math.IsNaN(x)` on a local defined from `strconv.ParseFloat`, a float division by a non-constant, or a float product of two non-constants, when the function never calls `math.IsInf` or `math.Inf` and never compares `x` with `<`, `>`, `<=` or `>=`: `+Inf` and `-Inf` pass `IsNaN`. Reported on the `math.IsNaN` call.
- **Allowed form:** `math.IsInf(x, 0)` next to `math.IsNaN(x)`, or a range check.
- **Exception:** If this is intended, add `{"rule":"go-rules/nan-only-guard","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `NanOnlyGuard`](java-nitpicker.md#pmd-nanonlyguard), [TypeScript and JavaScript counterpart `nitpicker/no-nan-only-check`](typescript-nitpicker.md#eslint-nitpicker-no-nan-only-check), [Python counterpart `nan-only-guard`](python-nitpicker.md#python-rules-nan-only-guard)

<a id="go-rules-negative-count"></a>

### `go-rules/negative-count`

Reports a subtraction passed as a count to Repeat, make or Grow without a non-negative guard.

- **Labels:** bug
- **Scope:** In a non-test file, `strings.Repeat`, `bytes.Repeat`, `slices.Grow` or `make` of a slice (length or capacity) whose count is a signed subtraction of two non-constants, a sum that contains one, or a local assigned once from one, with no dominating guard: not reported inside either branch of an `if` (or after an `if` that returns) whose condition mentions both sides or the local, a `make` whose left side is `len(...)`, and `max(0, ...)` is not a subtraction. A right side that is a constant is not reported.
- **Allowed form:** `max(0, a-b)`, or `if pad := a - b; pad > 0 { ... }`.
- **Exception:** If this is intended, add `{"rule":"go-rules/negative-count","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `NegativeCountArgument`](java-nitpicker.md#pmd-negativecountargument), [TypeScript and JavaScript counterpart `nitpicker/no-negative-count`](typescript-nitpicker.md#eslint-nitpicker-no-negative-count)

<a id="go-rules-newline-only-line-split"></a>

### `go-rules/newline-only-line-split`

Reports text read from a file and split on a newline only.

- **Labels:** bug
- **Scope:** In a non-test file, `strings.Split`, `SplitN`, `Cut`, `Index` or `LastIndex` (and the `bytes` versions) with `"\n"` on text read from a file: the result of `os.ReadFile`, `ioutil.ReadFile` or `io.ReadAll` of an `*os.File`, converted with `string(...)`, trimmed or lower-cased, directly or through a local assigned once. A function with a `\r` in a string or a `bufio.NewScanner` is not reported, and neither is text the program built or received as an argument.
- **Allowed form:** `bufio.Scanner` (it drops `\r\n`), `strings.ReplaceAll(text, "\r\n", "\n")` first, or `strings.TrimSuffix(line, "\r")` per line.
- **Exception:** If this is intended, add `{"rule":"go-rules/newline-only-line-split","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `NewlineOnlyLineSplit`](java-pmd-nitpicker.md#pmd-newlineonlylinesplit), [TypeScript and JavaScript counterpart `nitpicker/no-newline-only-line-split`](typescript-nitpicker.md#eslint-nitpicker-no-newline-only-line-split)

<a id="go-rules-nil-branch-fall-through"></a>

### `go-rules/nil-branch-fall-through`

Reports a nil branch that does not leave and is followed by a use of the same value.

- **Labels:** bug
- **Scope:** In a non-test file, an `if x == nil` (also `nil == x`, a field `s.f == nil`) with no `else` and no init, in a block, whose body does something (a call, an assignment to another variable, `++`, a send) and does not leave (no `return`, `break`, `continue`, `goto`, `panic`, `os.Exit`, `log.Fatal*`/`log.Panic*`, `runtime.Goexit`, and no assignment to the value), when a later statement of the same block reads a field of the value, calls a method on it or dereferences it (`*x`) before it is compared with `nil` or assigned again. A package-level variable or a receiver field whose branch calls a function other than a print, log or write call is not reported, since the call may set it. Uses in function literals and in later blocks, and nil-safe pointer methods, are not told apart.
- **Allowed form:** `return` (or `else`) in the nil branch, or assign a replacement.
- **Exception:** If this is intended, add `{"rule":"go-rules/nil-branch-fall-through","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `NullBranchFallThrough`](java-nitpicker.md#pmd-nullbranchfallthrough), [TypeScript and JavaScript counterpart `nitpicker/no-null-branch-fall-through`](typescript-nitpicker.md#eslint-nitpicker-no-null-branch-fall-through), [Python counterpart `null-branch-fall-through`](python-nitpicker.md#python-rules-null-branch-fall-through)

<a id="go-rules-once-keeps-error"></a>

### `go-rules/once-keeps-error`

Reports a sync.Once initialiser whose failure is kept for every later caller.

- **Labels:** reliability, async
- **Scope:** A `sync.Once.Do` in a non-test file whose function literal assigns an `error` to a struct field or a variable declared outside it, and a `sync.OnceValues` whose function returns an `error`: the first failure (a dial that times out) is kept for every later caller until the process restarts.
- **Allowed form:** Guard the initialiser with a mutex and reset on failure, or retry through `singleflight`. An exception fits only when a startup failure should stay failed. The identity form of the reset is not checked.
- **Exception:** If this is intended, add `{"rule":"go-rules/once-keeps-error","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-pair-split-drops-rest"></a>

### `go-rules/pair-split-drops-rest`

Reports a key:value or key=value text split on its separator and read as two parts.

- **Labels:** bug
- **Scope:** In a non-test file, `strings.Split(text, ":")[1]` or `strings.Split(text, "=")[1]`, directly or through a local that is indexed with `[1]` and is not compared with a length of 2 (`len(parts) != 2`, `== 2`, `> 2`) or with 3 or more (`len(parts) < 3`) or sliced from the second element on: the second part is cut at the next separator, so a URL, a message with several colons or base64 padding loses its tail. Not reported: `strings.Cut`, `SplitN(text, sep, 2)`, other separators, constant receivers and receivers named like a clock (`time`, `clock`, `duration`, `hhmm`, `ratio`, `aspect`).
- **Allowed form:** `strings.Cut(text, ":")`, `SplitN(text, ":", 2)`, or reject other part counts. One part of coordinates split on `:` (a `gav`) is not reported.
- **Exception:** If this is intended, add `{"rule":"go-rules/pair-split-drops-rest","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `PairSplitDropsRest`](java-pmd-nitpicker.md#pmd-pairsplitdropsrest), [TypeScript and JavaScript counterpart `nitpicker/no-truncating-pair-split`](typescript-nitpicker.md#eslint-nitpicker-no-truncating-pair-split), [Python counterpart `pair-split-drops-rest`](python-nitpicker.md#python-rules-pair-split-drops-rest)

<a id="go-rules-panic-for-failure"></a>

### `go-rules/panic-for-failure`

Reports panic outside main, init and Must functions.

- **Labels:** reliability
- **Scope:** `panic` in a non-test file outside `main` (in package main), `init`, a `default` clause and functions named `Must` or `MustX` (also `must`, `mustX`); re-panicking a `recover()` value, wrapped or not, is allowed.
- **Allowed form:** Return an error.
- **Exception:** If this is intended, add `{"rule":"go-rules/panic-for-failure","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-pattern-translation"></a>

### `go-rules/pattern-translation`

Reports a glob, regex or LIKE pattern translated by replace calls without escaping the target.

- **Labels:** bug, security
- **Scope:** In a non-test file, a chain of two or more `strings.ReplaceAll`, `strings.Replace` or `strings.NewReplacer(...).Replace` steps on one value whose replacements are regex wildcards (`.*`, `[^/]*`, `.`) that reaches `regexp.Compile`, `MustCompile`, `MatchString` or `Match` (directly, through `+`, `fmt.Sprintf` or a variable used that way), or whose replacements are `%` and `_` (a SQL `LIKE` pattern), when no step escapes first: a root that is a call with `escape` or `quote` in its name (`regexp.QuoteMeta(glob)`), or a replacement such as `\%` or `\_`. Constant text, a single replace and a chain that never reaches a regexp are not reported.
- **Allowed form:** `regexp.QuoteMeta(value)` first, then restore the wildcards from their quoted form (`\*` to `.*`); for `LIKE`, escape `%`, `_` and the escape character first and add an `ESCAPE` clause; or tokenise the pattern.
- **Exception:** If this is intended, add `{"rule":"go-rules/pattern-translation","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `PatternTranslation`](java-nitpicker.md#pmd-patterntranslation), [TypeScript and JavaScript counterpart `nitpicker/no-unescaped-pattern-translation`](typescript-nitpicker.md#eslint-nitpicker-no-unescaped-pattern-translation), [Python counterpart `pattern-translation`](python-nitpicker.md#python-rules-pattern-translation)

<a id="go-rules-pending-not-closed"></a>

### `go-rules/pending-not-closed`

Reports a map of reply channels that the Close method never closes.

- **Labels:** reliability, async
- **Scope:** A map whose values are channels, as a field of a struct declared in a non-test file that has a `Close`, `Shutdown`, `Stop`, `Dispose`, `Disconnect`, `Teardown`, `Cleanup`, `Destroy` or `Release` method, when no such method ranges over the field and closes or sends to each channel, or passes the field to a call (a helper; `clear`, `delete`, `len` and `cap` do not count).
- **Allowed form:** Close or send an error to every channel in `Close`, then clear the map. An exception fits only when the channels are closed elsewhere before the owner closes. The map must be named like `pending`, `inflight`, `waiters` or `replies`; helper methods that Close calls and local aliases are followed.
- **Exception:** If this is intended, add `{"rule":"go-rules/pending-not-closed","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-precondition-message-names-other-value"></a>

### `go-rules/precondition-message-names-other-value`

Reports a precondition whose message names a different variable than the one it checks.

- **Labels:** bug
- **Scope:** In a non-test file, an `if x == nil`, `x == ""`, `len(x) == 0` or `x == 0` with no `else` whose body returns or panics with an `errors.New` or `fmt.Errorf` message that starts with the name of another variable in scope (`name must not be nil`). Not reported: a message that also names the checked value, a name that ends in the same word as the checked one, a checked variable assigned from the named one, and a first word that is not a variable in scope.
- **Allowed form:** Check the value the message names, or change the message to name the value that is checked.
- **Exception:** If this is intended, add `{"rule":"go-rules/precondition-message-names-other-value","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `PreconditionMessageNamesOtherValue`](java-nitpicker.md#pmd-preconditionmessagenamesothervalue), [TypeScript and JavaScript counterpart `nitpicker/no-mismatched-precondition-message`](typescript-nitpicker.md#eslint-nitpicker-no-mismatched-precondition-message), [Python counterpart `precondition-message-names-other-value`](python-nitpicker.md#python-rules-precondition-message-names-other-value)

<a id="go-rules-prefix-without-boundary"></a>

### `go-rules/prefix-without-boundary`

Reports a path, route, package or host matched by a text prefix, suffix or substring with no boundary.

- **Labels:** bug, security
- **Scope:** In a non-test file, `strings.HasPrefix(x, base)` where the argument is named like a directory (`dir`, `root`, `base`, `home`, `tmpdir`) or is built from a path-shaped text and does not end in a separator, a bare origin literal such as `"http://localhost"`, `strings.HasSuffix(host, domain)` where the argument is a host name with no leading dot. An equality test of the same two values in the condition, a character check after the prefix (`x[len(base)] == '/'`), an argument that ends in a separator or is assigned one in the function, a `strings.HasPrefix(domain, ".")` check in the function, a check inside a `filepath.WalkDir` callback on the walked root, and `strings.Contains(path, "node_modules")` are not reported.
- **Allowed form:** `x == base.
- **Exception:** If this is intended, add `{"rule":"go-rules/prefix-without-boundary","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `AffixWithoutBoundary`](java-nitpicker.md#pmd-affixwithoutboundary), [TypeScript and JavaScript counterpart `nitpicker/no-prefix-without-boundary`](typescript-nitpicker.md#eslint-nitpicker-no-prefix-without-boundary), [Python counterpart `prefix-without-boundary`](python-nitpicker.md#python-rules-prefix-without-boundary)

<a id="go-rules-query-per-parent-resolver"></a>

### `go-rules/query-per-parent-resolver`

Reports a gqlgen field resolver of a list parent that queries once per parent without a dataloader.

- **Labels:** performance
- **Scope:** In a package that uses gqlgen, a method of a generated field-resolver type (a receiver type whose name ends in `Resolver`, other than the query, mutation and subscription resolvers) with a `context.Context` and a pointer to the parent as its first parameters, that makes a database or HTTP call (the same calls as `io-in-loop`) whose arguments come from the parent, when the parent type is returned as a slice somewhere (a field of a struct, a method result of the package or of the model package). Not reported: a parent that is never part of a list (a `currentUser` root field), a resolver that calls a dataloader (`Load`, `LoadMany`, `LoadAll`, `LoadThunk`) and a query that does not use the parent (a context or error variable built from the parent does not count; the arguments of earlier calls in the chain, as in gorm `Where(..., obj.ID).Find(&x)`, do). A `Load` call silences the rule only on a receiver typed or named like a loader. Not recognised: Relay connection types (`Edges` and `Node`, where the parent is never in a slice) and a parent that is not a pointer.
- **Allowed form:** A dataloader batched per request (`dataloaden`, `graph-gophers/dataloader`) or the data the parent already carries.
- **Exception:** If this is intended, add `{"rule":"go-rules/query-per-parent-resolver","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-repeated-string-literal"></a>

### `go-rules/repeated-string-literal`

Reports a string literal used more than twice in a file.

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Scope:** The third and later uses in a non-test file of a string literal of 5 or more characters with a letter or digit. Not counted: constant declarations, imports, struct tags, `case` values, map and struct keys, index keys (`m["key"]`), the value of a `type`, `kind`, `tag` or `variant` key, a comparison with a field of that name (`node.Kind == "refund"`), log attribute keys, the first argument of a translation call (`T`, `Translate`, `Localize`...), format templates (a `%` verb), MIME types, HTTP methods, encodings and time layouts.
- **Allowed form:** Declare the string once as a constant and use the name.
- **Exception:** If this is intended, add `{"rule":"go-rules/repeated-string-literal","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-secret-in-log"></a>

### `go-rules/secret-in-log`

Reports a secret written to a log, the standard streams or an error message.

- **Labels:** security
- **Scope:** In a non-test file, a logger call, `fmt.Print`, `fmt.Fprint` to `os.Stdout` or `os.Stderr`, `fmt.Errorf`, `errors.New` or `panic` that is given a secret-named string, byte slice, struct or map (a variable, a field, `os.Getenv("API_TOKEN")` or a log attribute such as `slog.String("token", value)`), also inside `fmt.Sprintf`, concatenation and composite literals. Constants and status names (`hasToken`, `isSecret`) are not reported.
- **Allowed form:** Log an identifier of the account or request, never the secret.
- **Exception:** If this is intended, add `{"rule":"go-rules/secret-in-log","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-self-recursion"></a>

### `go-rules/self-recursion`

Reports a function that calls itself, directly or through another function of the package.

- **Labels:** reliability, maintainability
- **Scope:** In a non-test file, a function or method that calls itself, or two or more functions or methods of one package that call each other (`IsEven` and `IsOdd`); a function passed to a `slices`, `sort` or `maps` helper counts as called. Not reported: a call inside a function literal handed to `time.AfterFunc`, a call through an interface or a function value, test files, and a recursion that stops at a fixed depth: every call of the cycle passes on one parameter that counts the calls (`depth+1`), and no way around the cycle misses a comparison of it with a constant of at most 500 (`if depth > maxDepth { return }`). A cycle is reported once, on the call of the function declared first.
- **Allowed form:** Loop over attempt numbers for a retry or poll, loop over a worklist (`for i := 0; i < len(pending); i++ { pending = append(pending, children...) }`) for a tree walk, a loop that appends or `slices` and `maps` helpers for flat data. An exception fits only when the recursion is bounded and deliberate.
- **Exception:** If this is intended, add `{"rule":"go-rules/self-recursion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `SelfRecursion`](java-nitpicker.md#pmd-selfrecursion), [TypeScript and JavaScript counterpart `nitpicker/no-self-recursion`](typescript-nitpicker.md#eslint-nitpicker-no-self-recursion), [Python counterpart `self-recursion`](python-nitpicker.md#python-rules-self-recursion)

<a id="go-rules-skipped-test-without-reason"></a>

### `go-rules/skipped-test-without-reason`

Reports a test skip that gives no reason.

- **Labels:** tests
- **Scope:** In a test file, `t.Skip()`, `t.SkipNow()` or a skip with an empty string, on a `*testing.T`, `B`, `F` or `testing.TB`.
- **Allowed form:** Give the skip a reason that says when the test may run again.
- **Exception:** If this is intended, add `{"rule":"go-rules/skipped-test-without-reason","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-sleep-in-test"></a>

### `go-rules/sleep-in-test`

Reports a test that sleeps.

- **Labels:** tests, async
- **Scope:** `time.Sleep` or a bare `<-time.After(d)` statement with a non-zero delay, directly in a test, a subtest or a function of the same test file that a test calls and hands a `*testing.T`; a sleep in a goroutine, a fake's method, a handler or another function literal, and anything inside a `testing/synctest` bubble, where time is virtual, is not reported. A `<-time.After` that is a `select` case is a timeout, not a sleep.
- **Allowed form:** Wait for the event itself (a channel, `sync.WaitGroup`, a callback), or use `testing/synctest`.
- **Exception:** If this is intended, add `{"rule":"go-rules/sleep-in-test","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `FixedSleepInTest`](java-pmd-nitpicker.md#pmd-fixedsleepintest), [TypeScript and JavaScript counterpart `nitpicker/no-fixed-sleep-synchronization`](typescript-nitpicker.md#eslint-nitpicker-no-fixed-sleep-synchronization), [Python counterpart `sleep-in-test`](python-nitpicker.md#python-rules-sleep-in-test), [Rust counterpart `no-sleep-before-assertion-in-tests`](rust-nitpicker.md#rust-rules-no-sleep-before-assertion-in-tests)

<a id="go-rules-sleep-to-wait"></a>

### `go-rules/sleep-to-wait`

Reports time.Sleep after the function started a goroutine.

- **Labels:** tests, async
- **Scope:** `time.Sleep` in a non-test function that started a goroutine (`go`, `wg.Go`, an errgroup's `Go`) on a path that reaches it.
- **Allowed form:** Wait on the WaitGroup, errgroup, channel or context.
- **Exception:** If this is intended, add `{"rule":"go-rules/sleep-to-wait","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-swallowed-error"></a>

### `go-rules/swallowed-error`

Reports an error check whose body only logs, continues or returns constants.

- **Labels:** reliability
- **Scope:** In a non-test function that does not return an `error`, an `if err != nil` (any error, not an `errors.Is` or `errors.As` check) whose body only logs (a logger call that does not exit, `fmt.Print`, or `fmt.Fprint` to `os.Stdout` or `os.Stderr`), `continue`s, assigns literals or returns nothing or literals (`return false`, `return 0`, `return ""`, `return nil`). A named constant (`return defaultPort`), any other call and a `return` in a function that returns an `error` (nilerr's case) are handling.
- **Allowed form:** Return it wrapped with `%w`, handle it, or check for the one expected error with `errors.Is`.
- **Exception:** If this is intended, add `{"rule":"go-rules/swallowed-error","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-switched-off-test"></a>

### `go-rules/switched-off-test`

Reports a test that always skips.

- **Labels:** tests
- **Scope:** A skip at the top level of a test or subtest (also inside `if true` or `if` on a boolean constant of the project), so the test always skips; a skip under a real condition (`if testing.Short()`) is fine. It replaces `skipped-test-without-reason` on the same line.
- **Allowed form:** Run the test, delete it, or skip only on a real condition.
- **Exception:** If this is intended, add `{"rule":"go-rules/switched-off-test","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-test-without-assertion"></a>

### `go-rules/test-without-assertion`

Reports a test that never fails on its own.

- **Labels:** tests
- **Scope:** A `Test` function, or a testify suite method `TestX`, that never fails on its own: no `t.Error*`, `t.Fatal*`, `t.Fail*` or `t.Skip*` call, no testify `assert`/`require` call (or one of another `assert` or `require` package whose functions take a `TestingT`), no gomega `Expect` or `Eventually`, no call that is handed a `*testing.T` (a helper, `suite.Run`, a subtest function passed by name to `t.Run`) and, in a suite, no call to a method of the suite's own type. Subtests count toward their test.
- **Allowed form:** Check the result, or hand `t` to a helper that does.
- **Exception:** If this is intended, add `{"rule":"go-rules/test-without-assertion","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Python counterpart `test-without-assertion`](python-nitpicker.md#python-rules-test-without-assertion), [Rust counterpart `no-test-without-assertion`](rust-nitpicker.md#rust-rules-no-test-without-assertion)

<a id="go-rules-ticker-not-stopped"></a>

### `go-rules/ticker-not-stopped`

Reports a time.NewTicker whose Stop is never called.

- **Labels:** reliability, async
- **Scope:** A `time.NewTicker` in a non-test file, not returned or passed to a call, whose variable, struct field or composite-literal field never has `Stop` called on it anywhere in the package (also an unassigned `time.NewTicker(...).C`).
- **Allowed form:** Keep the ticker in a variable and `defer ticker.Stop()`, or call `Stop` on the field in `Close`. An exception fits only when the ticker lives as long as the process. A ticker passed to a function that stops it, a `Stop` method value and an alias count as stopped.
- **Exception:** If this is intended, add `{"rule":"go-rules/ticker-not-stopped","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-todo-without-issue"></a>

### `go-rules/todo-without-issue`

Reports a TODO, FIXME, XXX or HACK comment without an issue reference.

- **Labels:** style
- **Scope:** A `TODO`, `FIXME`, `XXX` or `HACK` at the start of a comment line, or followed by `:` or `(`, with no issue reference right after it (`TODO(#123)`, `TODO: PROJ-123`, a URL); test files too. go-critic `todoCommentWithoutDetail` gives way to it on the same line.
- **Allowed form:** `TODO(#123): ...`, or do the work now.
- **Exception:** If this is intended, add `{"rule":"go-rules/todo-without-issue","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-unanchored-affix-replace"></a>

### `go-rules/unanchored-affix-replace`

Reports a string replace that removes a suffix or prefix instead of an anchored check.

- **Labels:** bug
- **Scope:** In a non-test file, `strings.Replace(x, old, new, 1)` where `old` is a file suffix literal (`.git`, `.json`) and `new` is `""`, or `old` is a directory-named value or a part of a parsed `*url.URL` (`u.Port()`, `u.Host`). Not reported: `ReplaceAll`, a replace in a function that also calls `HasPrefix`, `HasSuffix`, `CutPrefix`, `CutSuffix`, `TrimPrefix`, `TrimSuffix`, `Contains` or `Index` with the same pattern.
- **Allowed form:** `strings.TrimSuffix(name, ".git")`, `strings.TrimPrefix(path, root)`, or set the field on the parsed URL.
- **Exception:** If this is intended, add `{"rule":"go-rules/unanchored-affix-replace","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `AffixRemovedByReplace`](java-nitpicker.md#pmd-affixremovedbyreplace), [TypeScript and JavaScript counterpart `nitpicker/no-unanchored-affix-replace`](typescript-nitpicker.md#eslint-nitpicker-no-unanchored-affix-replace), [Python counterpart `unanchored-affix-replace`](python-nitpicker.md#python-rules-unanchored-affix-replace)

<a id="go-rules-unchecked-response-json"></a>

### `go-rules/unchecked-response-json`

Reports an HTTP response body decoded as JSON before the response status is read.

- **Labels:** bug
- **Scope:** In a non-test file, `json.NewDecoder(resp.Body).Decode(...)` where `resp` is a `*http.Response` a function of the same body assigned (`http.Get`, `client.Do`), and nothing has used `resp` before it other than `resp.Body` (no `resp.StatusCode`, `resp.Status`, `resp.Header`, no function handed `resp`). A response parameter, a decoder over another reader and `io.ReadAll` then `json.Unmarshal` are not reported.
- **Allowed form:** Check `resp.StatusCode` (or `resp.Status`) first and return an error with it.
- **Exception:** If this is intended, add `{"rule":"go-rules/unchecked-response-json","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `UncheckedResponseBody`](java-nitpicker.md#pmd-uncheckedresponsebody), [TypeScript and JavaScript counterpart `nitpicker/no-unchecked-response-json`](typescript-nitpicker.md#eslint-nitpicker-no-unchecked-response-json), [Python counterpart `unchecked-response-json`](python-nitpicker.md#python-rules-unchecked-response-json), [Rust counterpart `no-unchecked-response-json`](rust-nitpicker.md#rust-rules-no-unchecked-response-json)

<a id="go-rules-unescaped-html-value"></a>

### `go-rules/unescaped-html-value`

Reports a value formatted into an HTML string without escaping.

- **Labels:** bug, security
- **Scope:** In a non-test file, a string that holds an HTML tag and is built with `+` or `fmt.Sprintf`/`Fprintf` (`%s` or `%v`) from a value that is not a constant, a number or the result of a call with `escape`, `encode`, `sanitize`, `html` or `quote` in its name (or ending in `Text`, `ID` or `LineNumber`, or `url.URL.String()`). Not reported: `Fprintf` straight to an `http.ResponseWriter` (gosec G705 owns it) and an argument of a `Replace` call (`expanding-replacement` owns it).
- **Allowed form:** `html.EscapeString(value)`, or `html/template`, which escapes by default. A `<word>` after a `--flag` in usage text is not markup.
- **Exception:** If this is intended, add `{"rule":"go-rules/unescaped-html-value","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `UnescapedHtmlValue`](java-nitpicker.md#pmd-unescapedhtmlvalue), [TypeScript and JavaScript counterpart `nitpicker/no-unescaped-html-interpolation`](typescript-nitpicker.md#eslint-nitpicker-no-unescaped-html-interpolation), [Python counterpart `unescaped-html-value`](python-nitpicker.md#python-rules-unescaped-html-value)

<a id="go-rules-unindexed-foreign-key"></a>

### `go-rules/unindexed-foreign-key`

Reports a GORM or ent foreign key that no index starts with.

- **Labels:** performance, persistence
- **Scope:** In a non-test file, a GORM model's (a struct with a `gorm` tag or an embedded `gorm.Model`, or with an `ID` or `primaryKey` field in a package that imports GORM) foreign-key field (a belongs-to key, or the key a has-one or has-many relation reads, found as GORM finds it: `foreignKey`, then `<Field>ID` or `<Model>ID`) that is not the first field of a `primaryKey`, has no `unique` and leads no `index` or `uniqueIndex` (lowest `priority` first; one with `where` or `expression` does not count); and an ent edge that holds a foreign key (a `Unique` edge whose other side is not, or a unique `edge.To` with no inverse) that no `index.Edges`, `index.Fields` on its `Field`, unique field first `field.ID` column, or first column of the unique index ent adds to a `Through` edge schema leads, or an `edge.To` without an inverse, whose key sits on a schema with no edge to index it by. Not reported: many-to-many, polymorphic and `constraint:-` relations, ent one-to-one edges, ent schemas whose edges, indexes or mixins cannot be read (a non-constant name, a mixin with its own edges or indexes, or one returned by a function), schemas `entsql` skips, modules whose migrations or sqlc schema files (under the module's folder) declare foreign keys (`foreign-key-index` checks those), MySQL-only modules, and modules whose non-test code (outside `testdata`) sets `DisableForeignKeyConstraintWhenMigrating` or `IgnoreRelationshipsWhenMigrating` to `true` or migrates with `WithForeignKeys(false)`.
- **Allowed form:** `gorm:"index"` on the key field; `index.Edges("owner")` in the ent schema's `Indexes()`.
- **Exception:** If this is intended, add `{"rule":"go-rules/unindexed-foreign-key","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `JpaUnindexedForeignKey`](java-pmd-nitpicker.md#pmd-jpaunindexedforeignkey), [TypeScript and JavaScript counterpart `nitpicker/no-unindexed-foreign-key`](typescript-nitpicker.md#eslint-nitpicker-no-unindexed-foreign-key), [Python counterpart `unindexed-foreign-key`](python-nitpicker.md#python-rules-unindexed-foreign-key)

<a id="go-rules-uninjectable-delay"></a>

### `go-rules/uninjectable-delay`

Reports an exported function that waits a package constant it cannot override.

- **Labels:** tests, maintainability
- **Scope:** In a non-test file, `time.Sleep(d)` or `time.After(d)` where `d` is built from a package constant of 500 ms or more, inside an exported function, or a method of an exported type, that takes no parameter that can carry the delay (a `time.Duration`, an options struct, or a name such as `delay`, `interval`, `opts`, `ctx`) and whose receiver has no such field; a test of it waits the delay out. Accept the delay as a parameter, or a field or option that defaults to the constant.
- **Allowed form:** Accept the delay as a parameter, or a field or option, with the constant as its default.
- **Exception:** If this is intended, add `{"rule":"go-rules/uninjectable-delay","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `UninjectableDelay`](java-nitpicker.md#pmd-uninjectabledelay), [TypeScript and JavaScript counterpart `nitpicker/no-uninjectable-delay`](typescript-nitpicker.md#eslint-nitpicker-no-uninjectable-delay), [Python counterpart `uninjectable-delay`](python-nitpicker.md#python-rules-uninjectable-delay)

<a id="go-rules-unowned-goroutine"></a>

### `go-rules/unowned-goroutine`

Reports a goroutine that nothing waits for or stops.

- **Labels:** reliability, async
- **Scope:** A `go` statement (in test files too, where it is a goroutine the test leaves behind) whose function neither takes nor uses a `sync.WaitGroup`, errgroup, channel or `context.Context`, directly, through its receiver's fields or in the body of the function it calls.
- **Allowed form:** `wg.Go(...)`, an errgroup's `Go`, or a context the caller cancels or a channel the caller reads.
- **Exception:** If this is intended, add `{"rule":"go-rules/unowned-goroutine","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-unpaged-listing"></a>

### `go-rules/unpaged-listing`

Reports an object-store or search listing read once without following its page marker.

- **Labels:** bug
- **Scope:** In a non-test file, an AWS SDK `ListObjects`, `ListObjectsV2` or `ListObjectVersions` call, or a go-redis `FTSearch` or `FTSearchWithArgs` call without `Limit`, when the function never reads a page marker (`NextContinuationToken`, `IsTruncated`, `Marker`, a paginator, a `LimitOffset`) and the input sets no `MaxKeys`.
- **Allowed form:** `s3.NewListObjectsV2Paginator`, a loop on `NextContinuationToken`, or `FTSearchOptions{LimitOffset: n, Limit: m}` in a loop; an existence check passes `MaxKeys: 1`.
- **Exception:** If this is intended, add `{"rule":"go-rules/unpaged-listing","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `UnpagedListing`](java-nitpicker.md#pmd-unpagedlisting), [TypeScript and JavaScript counterpart `nitpicker/no-unpaged-listing`](typescript-nitpicker.md#eslint-nitpicker-no-unpaged-listing), [Python counterpart `unpaged-listing`](python-nitpicker.md#python-rules-unpaged-listing)

<a id="go-rules-untrimmed-request-text"></a>

### `go-rules/untrimmed-request-text`

Reports request text that reaches a lookup without strings.TrimSpace.

- **Labels:** bug
- **Scope:** A non-test function that reads request text (`r.URL.Query().Get`, `r.FormValue`, `r.PostFormValue`, gin `Query` and `PostForm`, echo `QueryParam`, fiber `Query`) into a variable assigned once, or directly, and passes it to a lookup: a `Find...By...`, `Search...`, `Lookup...` or `Get...By...` function, an ent `...Contains`, `...HasPrefix` or `...EQ` predicate, or the arguments after the SQL of a `database/sql`, sqlx, pgx or gorm call; reported once per variable. A key or finder field named like an identifier (`id`, `uuid`, `token`, `code`, `slug`, `status`, `type`) is skipped. Quiet when the read is wrapped in `strings.TrimSpace`, which is also how one handler helper that reads every query value cleans the text for the whole application.
- **Allowed form:** Trim the text once where it is read (`strings.TrimSpace`).
- **Exception:** If this is intended, add `{"rule":"go-rules/untrimmed-request-text","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-untrimmed-request-text`](typescript-nitpicker.md#eslint-nitpicker-no-untrimmed-request-text), [Spring counterpart `untrimmed-request-text`](java-nitpicker.md#spring-untrimmed-request-text), [Python counterpart `untrimmed-request-text`](python-nitpicker.md#python-rules-untrimmed-request-text)

<a id="go-rules-wall-clock-elapsed"></a>

### `go-rules/wall-clock-elapsed`

Reports elapsed time measured as a difference of wall-clock Unix timestamps.

- **Labels:** bug
- **Scope:** In a non-test file, a local defined with `time.Now().Unix()` (also `UnixNano`, `UnixMilli`, `UnixMicro`) whose every use is subtracted from another `time.Now().Unix()` read (or from a local defined that way), when the difference is compared, recorded (`Observe`, `Record`, `Timing`) or passed on as a duration. Not reported: a timestamp that is stored, sent or compared with a stored value, and `time.Time` values (`time.Since` reads the monotonic clock).
- **Allowed form:** Keep the `time.Time` and use `time.Since(start)`.
- **Exception:** If this is intended, add `{"rule":"go-rules/wall-clock-elapsed","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `WallClockElapsed`](java-nitpicker.md#pmd-wallclockelapsed), [TypeScript and JavaScript counterpart `nitpicker/no-wall-clock-elapsed`](typescript-nitpicker.md#eslint-nitpicker-no-wall-clock-elapsed), [Python counterpart `wall-clock-elapsed`](python-nitpicker.md#python-rules-wall-clock-elapsed)

<a id="go-rules-write-outside-transaction"></a>

### `go-rules/write-outside-transaction`

Reports a database write through the outer handle inside a function that has an open transaction.

- **Labels:** bug, persistence
- **Scope:** In a non-test file, the same writes through the outer `*sql.DB`, `*sql.Conn`, sqlx or pgx pool handle inside a function that has an open `*sql.Tx`, sqlx `Tx` or `pgx.Tx` (a parameter, or a variable declared before the write in a scope that still contains it, so a callback's `tx` does not count after the callback), and a gorm write through a handle declared outside the callback of `Transaction` (`s.db.Create` instead of the callback's `tx`). A write after the top-level `tx.Commit()` or `tx.Rollback()` of the function and a write through a prepared statement are not reported; a `*gorm.DB` from `Begin()` is not tracked.
- **Allowed form:** The open transaction for the write; a write that must survive a rollback (an audit row) is the exception.
- **Exception:** If this is intended, add `{"rule":"go-rules/write-outside-transaction","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="go-rules-writes-without-transaction"></a>

### `go-rules/writes-without-transaction`

Reports two database writes on different tables in one function with no transaction.

- **Labels:** bug, persistence
- **Scope:** In a non-test file, two writes on different tables in one function that opens no transaction (`Begin`, `BeginTx`, `BeginTxx`, `Beginx`, gorm `Transaction`) and takes no `Tx` as a parameter: `Exec`/`ExecContext` on `database/sql`, sqlx (also `NamedExec*`, `MustExec*`) and pgx (`Exec`, `CopyFrom`) handles, and gorm `Create`, `Save`, `Update*`, `Delete` and `Exec` on a `*gorm.DB` field of a struct or a package variable. The table comes from the statement text (`INSERT INTO`, `UPDATE`, `DELETE FROM`, a constant) or from the gorm model (`Model(&X{})`, `Table("x")`, the argument of `Create`). Reported once, at the second write. Not reported: writes to the same table, a table that cannot be read (a built query, a statement that starts with a comment or `WITH`), a schema prefix (`public.orders` is `orders`), writes in different branches of an `if` or `switch` or where the first one is followed by a `return` in its own block, and a gorm `*DB` that is a parameter or local variable (it may already be the transaction).
- **Allowed form:** One transaction for both writes (`db.BeginTx` and `tx.ExecContext`, gorm `db.Transaction`) or the caller's transaction passed in; one statement when it can do both.
- **Exception:** If this is intended, add `{"rule":"go-rules/writes-without-transaction","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="gofmt-format"></a>

### `gofmt/format`

A file that gofmt would change.

- **Labels:** style
- **Why it is on:** One layout for every file, so that reviews are about the code and not its formatting.
- **Allowed form:** Run `npx nitpicker --fix`.
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** It has no exception.

<a id="gofumpt-format"></a>

### `gofumpt/format`

A file that gofumpt would change.

- **Labels:** style
- **Why it is on:** One layout for every file, so that reviews are about the code and not its formatting.
- **Allowed form:** Run `npx nitpicker --fix`.
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** It has no exception.

<a id="goimports-format"></a>

### `goimports/format`

A file that goimports would change.

- **Labels:** style
- **Why it is on:** One layout for every file, so that reviews are about the code and not its formatting.
- **Allowed form:** Run `npx nitpicker --fix`.
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** It has no exception.

<a id="race-data-race"></a>

### `race/data-race`

A data race that the race detector saw while the tests ran.

- **Labels:** bug, async
- **Why it is on:** A data race gives results that depend on timing, and the race detector saw this one happen.
- **Allowed form:** Synchronise the access with a mutex, a channel or an atomic value.
- **Exception:** It has no exception.
