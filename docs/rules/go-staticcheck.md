# Go: staticcheck

The staticcheck checks of the Go preset (`staticcheck/*`). This page lists 149 rules. [All pages](README.md).

The guide for these rules: [docs/go-preset.md](../go-preset.md).

The summaries are the check titles of staticcheck, under the MIT License.

Unless an entry says otherwise:

- **Presets:** Go
- **Analyzers:** `go`
- **Why it is on:** staticcheck finds bugs, needless constructs and style slips that the compiler accepts.
- **Fix:** None: fix it by hand.

<a id="staticcheck-qf1001"></a>

### `staticcheck/QF1001`

Apply De Morgan's law.

- **Labels:** simplification
- **Allowed form:** Negate each operand instead of the group: `!a && !b`.
- **Exception:** If this is intended, add `{"rule":"staticcheck/QF1001","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1001)

<a id="staticcheck-qf1002"></a>

### `staticcheck/QF1002`

Convert untagged switch to tagged switch.

- **Labels:** simplification
- **Allowed form:** Write a tagged switch, `switch value { case 1: ... }`.
- **Exception:** If this is intended, add `{"rule":"staticcheck/QF1002","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1002)

<a id="staticcheck-qf1003"></a>

### `staticcheck/QF1003`

Convert if/else-if chain to tagged switch.

- **Labels:** simplification
- **Allowed form:** Write a tagged switch, `switch value { case 1: ... }`.
- **Exception:** If this is intended, add `{"rule":"staticcheck/QF1003","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1003)

<a id="staticcheck-qf1004"></a>

### `staticcheck/QF1004`

Use strings.ReplaceAll instead of strings.Replace with n == -1.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1004).
- **Exception:** If this is intended, add `{"rule":"staticcheck/QF1004","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1004)

<a id="staticcheck-qf1005"></a>

### `staticcheck/QF1005`

Expand call to math.Pow.

- **Labels:** simplification
- **Allowed form:** Multiply the value by itself: `x * x`.
- **Exception:** If this is intended, add `{"rule":"staticcheck/QF1005","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1005)

<a id="staticcheck-qf1006"></a>

### `staticcheck/QF1006`

Lift if+break into loop condition.

- **Labels:** simplification
- **Allowed form:** Move the condition into the loop header: `for index < limit { ... }`.
- **Exception:** If this is intended, add `{"rule":"staticcheck/QF1006","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1006)

<a id="staticcheck-qf1007"></a>

### `staticcheck/QF1007`

Merge conditional assignment into variable declaration.

- **Labels:** simplification
- **Allowed form:** Declare the variable from the condition: `large := count > 10`.
- **Exception:** If this is intended, add `{"rule":"staticcheck/QF1007","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1007)

<a id="staticcheck-qf1008"></a>

### `staticcheck/QF1008`

Omit embedded fields from selector expression.

- **Labels:** simplification
- **Allowed form:** Select the promoted field directly: `item.ID`.
- **Exception:** If this is intended, add `{"rule":"staticcheck/QF1008","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1008)

<a id="staticcheck-qf1009"></a>

### `staticcheck/QF1009`

Use time.Time.Equal instead of == operator.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1009).
- **Exception:** If this is intended, add `{"rule":"staticcheck/QF1009","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1009)

<a id="staticcheck-qf1010"></a>

### `staticcheck/QF1010`

Convert slice of bytes to string when printing it.

- **Labels:** simplification
- **Allowed form:** Convert the bytes with `string(data)` before printing them.
- **Exception:** If this is intended, add `{"rule":"staticcheck/QF1010","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1010)

<a id="staticcheck-qf1011"></a>

### `staticcheck/QF1011`

Omit redundant type from variable declaration.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1011).
- **Exception:** If this is intended, add `{"rule":"staticcheck/QF1011","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1011)

<a id="staticcheck-qf1012"></a>

### `staticcheck/QF1012`

Use fmt.Fprintf(x, ...) instead of x.Write(fmt.Sprintf(...)).

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1012).
- **Exception:** If this is intended, add `{"rule":"staticcheck/QF1012","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#QF1012)

<a id="staticcheck-s1000"></a>

### `staticcheck/S1000`

Use plain channel send or receive instead of single-case select.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1000).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1000","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1000)

<a id="staticcheck-s1001"></a>

### `staticcheck/S1001`

Replace for loop with call to copy.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1001).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1001","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1001)

<a id="staticcheck-s1002"></a>

### `staticcheck/S1002`

Omit comparison with boolean constant.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1002).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1002","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1002)

<a id="staticcheck-s1003"></a>

### `staticcheck/S1003`

Replace call to strings.Index with strings.Contains.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1003).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1003","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1003)

<a id="staticcheck-s1004"></a>

### `staticcheck/S1004`

Replace call to bytes.Compare with bytes.Equal.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1004).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1004","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1004)

<a id="staticcheck-s1005"></a>

### `staticcheck/S1005`

Drop unnecessary use of the blank identifier.

- **Labels:** simplification
- **Allowed form:** Drop the blank identifier: `for key := range values`.
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1005","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1005)

<a id="staticcheck-s1006"></a>

### `staticcheck/S1006`

An infinite loop written in another form than `for {}`.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1006).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1006","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1006)

<a id="staticcheck-s1007"></a>

### `staticcheck/S1007`

Simplify regular expression by using raw string literal.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1007).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1007","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1007)

<a id="staticcheck-s1008"></a>

### `staticcheck/S1008`

Simplify returning boolean expression.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1008).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1008","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1008)

<a id="staticcheck-s1009"></a>

### `staticcheck/S1009`

Omit redundant nil check on slices, maps, and channels.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1009).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1009","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1009)

<a id="staticcheck-s1010"></a>

### `staticcheck/S1010`

Omit default slice index.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1010).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1010","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1010)

<a id="staticcheck-s1011"></a>

### `staticcheck/S1011`

Use a single append to concatenate two slices.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1011).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1011","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1011)

<a id="staticcheck-s1012"></a>

### `staticcheck/S1012`

Replace time.Now().Sub(x) with time.Since(x).

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1012).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1012","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1012)

<a id="staticcheck-s1016"></a>

### `staticcheck/S1016`

Use a type conversion instead of manually copying struct fields.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1016).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1016","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1016)

<a id="staticcheck-s1017"></a>

### `staticcheck/S1017`

Replace manual trimming with strings.TrimPrefix.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1017).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1017","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1017)

<a id="staticcheck-s1018"></a>

### `staticcheck/S1018`

Use 'copy' for sliding elements.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1018).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1018","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1018)

<a id="staticcheck-s1019"></a>

### `staticcheck/S1019`

Simplify 'make' call by omitting redundant arguments.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1019).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1019","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1019)

<a id="staticcheck-s1020"></a>

### `staticcheck/S1020`

Omit redundant nil check in type assertion.

- **Labels:** simplification
- **Allowed form:** Drop the nil check.
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1020","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1020)

<a id="staticcheck-s1021"></a>

### `staticcheck/S1021`

Merge variable declaration and assignment.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1021).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1021","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1021)

<a id="staticcheck-s1023"></a>

### `staticcheck/S1023`

Omit redundant control flow.

- **Labels:** simplification
- **Allowed form:** Remove the statement.
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1023","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1023)

<a id="staticcheck-s1024"></a>

### `staticcheck/S1024`

Replace x.Sub(time.Now()) with time.Until(x).

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1024).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1024","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1024)

<a id="staticcheck-s1025"></a>

### `staticcheck/S1025`

Don't use fmt.Sprintf("%s", x) unnecessarily.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1025).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1025","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1025)

<a id="staticcheck-s1028"></a>

### `staticcheck/S1028`

Simplify error construction with fmt.Errorf.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1028).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1028","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1028)

<a id="staticcheck-s1030"></a>

### `staticcheck/S1030`

Use bytes.Buffer.String or bytes.Buffer.Bytes.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1030).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1030","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1030)

<a id="staticcheck-s1031"></a>

### `staticcheck/S1031`

Omit redundant nil check around loop.

- **Labels:** simplification
- **Allowed form:** Range over the value directly; ranging over a nil slice or map does nothing.
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1031","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1031)

<a id="staticcheck-s1032"></a>

### `staticcheck/S1032`

Use sort.Ints(x), sort.Float64s(x), and sort.Strings(x).

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1032).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1032","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1032)

<a id="staticcheck-s1033"></a>

### `staticcheck/S1033`

Unnecessary guard around call to 'delete'.

- **Labels:** simplification
- **Allowed form:** Call delete directly; it does nothing for a missing key.
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1033","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1033)

<a id="staticcheck-s1034"></a>

### `staticcheck/S1034`

Use result of type assertion to simplify cases.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1034).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1034","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1034)

<a id="staticcheck-s1035"></a>

### `staticcheck/S1035`

Redundant call to net/http.CanonicalHeaderKey in method call on net/http.Header.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1035).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1035","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1035)

<a id="staticcheck-s1036"></a>

### `staticcheck/S1036`

Unnecessary guard around map access.

- **Labels:** simplification
- **Allowed form:** Index the map directly; a missing key reads as the zero value.
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1036","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1036)

<a id="staticcheck-s1037"></a>

### `staticcheck/S1037`

Elaborate way of sleeping.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1037).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1037","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1037)

<a id="staticcheck-s1038"></a>

### `staticcheck/S1038`

Unnecessarily complex way of printing formatted string.

- **Labels:** simplification
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1038).
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1038","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1038)

<a id="staticcheck-s1039"></a>

### `staticcheck/S1039`

Unnecessary use of fmt.Sprint.

- **Labels:** simplification
- **Allowed form:** Use the string itself.
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1039","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1039)

<a id="staticcheck-s1040"></a>

### `staticcheck/S1040`

Type assertion to current type.

- **Labels:** simplification
- **Allowed form:** Drop the type assertion.
- **Exception:** If this is intended, add `{"rule":"staticcheck/S1040","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#S1040)

<a id="staticcheck-sa1000"></a>

### `staticcheck/SA1000`

Invalid regular expression.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1000).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1000","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1000)

<a id="staticcheck-sa1001"></a>

### `staticcheck/SA1001`

Invalid template.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1001).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1001","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1001)

<a id="staticcheck-sa1002"></a>

### `staticcheck/SA1002`

Invalid format in time.Parse.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1002).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1002","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1002)

<a id="staticcheck-sa1003"></a>

### `staticcheck/SA1003`

Unsupported argument to functions in encoding/binary.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1003).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1003","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1003)

<a id="staticcheck-sa1004"></a>

### `staticcheck/SA1004`

Suspiciously small untyped constant in time.Sleep.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1004).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1004","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1004)

<a id="staticcheck-sa1005"></a>

### `staticcheck/SA1005`

Invalid first argument to exec.Command.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1005).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1005","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1005)

<a id="staticcheck-sa1006"></a>

### `staticcheck/SA1006`

Printf with dynamic first argument and no further arguments.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1006).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1006","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1006)

<a id="staticcheck-sa1007"></a>

### `staticcheck/SA1007`

Invalid URL in net/url.Parse.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1007).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1007","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1007)

<a id="staticcheck-sa1008"></a>

### `staticcheck/SA1008`

Non-canonical key in http.Header map.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1008).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1008","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1008)

<a id="staticcheck-sa1010"></a>

### `staticcheck/SA1010`

(\*regexp.Regexp).FindAll called with n == 0, which will always return zero results.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1010).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1010","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1010)

<a id="staticcheck-sa1011"></a>

### `staticcheck/SA1011`

Various methods in the 'strings' package expect valid UTF-8, but invalid input is provided.

- **Labels:** bug
- **Allowed form:** Pass valid UTF-8, or use the bytes package for raw bytes.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1011","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1011)

<a id="staticcheck-sa1012"></a>

### `staticcheck/SA1012`

A nil context.Context is being passed to a function, consider using context.TODO instead.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1012).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1012","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1012)

<a id="staticcheck-sa1013"></a>

### `staticcheck/SA1013`

Io.Seeker.Seek is being called with the whence constant as the first argument, but it should be the second.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1013).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1013","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1013)

<a id="staticcheck-sa1015"></a>

### `staticcheck/SA1015`

Using time.Tick in a way that will leak. Consider using time.NewTicker, and only use time.Tick in tests, commands and endless functions.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1015).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1015","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1015)

<a id="staticcheck-sa1016"></a>

### `staticcheck/SA1016`

Trapping a signal that cannot be trapped.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1016).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1016","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1016)

<a id="staticcheck-sa1018"></a>

### `staticcheck/SA1018`

Strings.Replace called with n == 0, which does nothing.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1018).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1018","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1018)

<a id="staticcheck-sa1019"></a>

### `staticcheck/SA1019`

Using a deprecated function, variable, constant or field.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1019).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1019","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1019)

<a id="staticcheck-sa1020"></a>

### `staticcheck/SA1020`

Using an invalid host:port pair with a net.Listen-related function.

- **Labels:** bug
- **Allowed form:** Pass a `host:port` pair, such as `localhost:8080`.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1020","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1020)

<a id="staticcheck-sa1021"></a>

### `staticcheck/SA1021`

Using bytes.Equal to compare two net.IP.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1021).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1021","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1021)

<a id="staticcheck-sa1023"></a>

### `staticcheck/SA1023`

Modifying the buffer in an io.Writer implementation.

- **Labels:** bug
- **Allowed form:** Copy the buffer before changing it.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1023","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1023)

<a id="staticcheck-sa1024"></a>

### `staticcheck/SA1024`

A string cutset contains duplicate characters.

- **Labels:** bug
- **Allowed form:** List each character once, or use strings.TrimPrefix or TrimSuffix to remove a whole string.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1024","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1024)

<a id="staticcheck-sa1025"></a>

### `staticcheck/SA1025`

It is not possible to use (\*time.Timer).Reset's return value correctly.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1025).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1025","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1025)

<a id="staticcheck-sa1026"></a>

### `staticcheck/SA1026`

Cannot marshal channels or functions.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1026).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1026","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1026)

<a id="staticcheck-sa1027"></a>

### `staticcheck/SA1027`

Atomic access to 64-bit variable must be 64-bit aligned.

- **Labels:** bug
- **Allowed form:** Use `atomic.Int64`, which is always aligned, or put the field first in the struct.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1027","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1027)

<a id="staticcheck-sa1028"></a>

### `staticcheck/SA1028`

Sort.Slice can only be used on slices.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1028).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1028","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1028)

<a id="staticcheck-sa1029"></a>

### `staticcheck/SA1029`

Inappropriate key in call to context.WithValue.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1029).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1029","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1029)

<a id="staticcheck-sa1030"></a>

### `staticcheck/SA1030`

Invalid argument in call to a strconv function.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1030).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1030","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1030)

<a id="staticcheck-sa1031"></a>

### `staticcheck/SA1031`

Overlapping byte slices passed to an encoder.

- **Labels:** bug
- **Allowed form:** Encode into a separate buffer.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1031","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1031)

<a id="staticcheck-sa1032"></a>

### `staticcheck/SA1032`

Wrong order of arguments to errors.Is.

- **Labels:** bug
- **Allowed form:** Write `errors.Is(err, target)`.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA1032","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA1032)

<a id="staticcheck-sa2001"></a>

### `staticcheck/SA2001`

Empty critical section, did you mean to defer the unlock?

- **Labels:** bug
- **Allowed form:** Defer the unlock: `mu.Lock(); defer mu.Unlock()`.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA2001","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA2001)

<a id="staticcheck-sa2003"></a>

### `staticcheck/SA2003`

Deferred Lock right after locking, likely meant to defer Unlock instead.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA2003).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA2003","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA2003)

<a id="staticcheck-sa3000"></a>

### `staticcheck/SA3000`

TestMain doesn't call os.Exit, hiding test failures.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA3000).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA3000","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA3000)

<a id="staticcheck-sa3001"></a>

### `staticcheck/SA3001`

Assigning to b.N in benchmarks distorts the results.

- **Labels:** bug
- **Allowed form:** Loop with `for b.Loop()` and leave b.N to the testing package.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA3001","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA3001)

<a id="staticcheck-sa4000"></a>

### `staticcheck/SA4000`

Binary operator has identical expressions on both sides.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4000).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4000","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4000)

<a id="staticcheck-sa4001"></a>

### `staticcheck/SA4001`

&\*x gets simplified to x, it does not copy x.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4001).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4001","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4001)

<a id="staticcheck-sa4003"></a>

### `staticcheck/SA4003`

Comparing unsigned values against negative values is pointless.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4003).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4003","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4003)

<a id="staticcheck-sa4004"></a>

### `staticcheck/SA4004`

The loop exits unconditionally after one iteration.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4004).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4004","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4004)

<a id="staticcheck-sa4005"></a>

### `staticcheck/SA4005`

Field assignment that will never be observed. Did you mean to use a pointer receiver?

- **Labels:** bug
- **Allowed form:** Use a pointer receiver, or return the changed value.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4005","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4005)

<a id="staticcheck-sa4006"></a>

### `staticcheck/SA4006`

A value assigned to a variable is never read before being overwritten. Forgotten error check or dead code?

- **Labels:** bug
- **Allowed form:** Use the value or remove the assignment.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4006","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4006)

<a id="staticcheck-sa4008"></a>

### `staticcheck/SA4008`

The variable in the loop condition never changes, are you incrementing the wrong variable?

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4008).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4008","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4008)

<a id="staticcheck-sa4009"></a>

### `staticcheck/SA4009`

A function argument is overwritten before its first use.

- **Labels:** bug
- **Allowed form:** Use the value or remove the assignment.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4009","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4009)

<a id="staticcheck-sa4010"></a>

### `staticcheck/SA4010`

The result of append will never be observed anywhere.

- **Labels:** bug
- **Allowed form:** Use the value or remove the assignment.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4010","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4010)

<a id="staticcheck-sa4011"></a>

### `staticcheck/SA4011`

Break statement with no effect. Did you mean to break out of an outer loop?

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4011).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4011","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4011)

<a id="staticcheck-sa4012"></a>

### `staticcheck/SA4012`

Comparing a value against NaN even though no value is equal to NaN.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4012).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4012","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4012)

<a id="staticcheck-sa4013"></a>

### `staticcheck/SA4013`

Negating a boolean twice (!!b) is the same as writing b. This is either redundant, or a typo.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4013).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4013","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4013)

<a id="staticcheck-sa4014"></a>

### `staticcheck/SA4014`

An if/else if chain has repeated conditions and no side-effects; if the condition didn't match the first time, it won't match the second time, either.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4014).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4014","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4014)

<a id="staticcheck-sa4015"></a>

### `staticcheck/SA4015`

Calling functions like math.Ceil on floats converted from integers doesn't do anything useful.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4015).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4015","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4015)

<a id="staticcheck-sa4016"></a>

### `staticcheck/SA4016`

Certain bitwise operations, such as x ^ 0, do not do anything useful.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4016).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4016","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4016)

<a id="staticcheck-sa4017"></a>

### `staticcheck/SA4017`

Discarding the return values of a function without side effects, making the call pointless.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4017).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4017","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4017)

<a id="staticcheck-sa4019"></a>

### `staticcheck/SA4019`

Multiple, identical build constraints in the same file.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4019).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4019","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4019)

<a id="staticcheck-sa4020"></a>

### `staticcheck/SA4020`

Unreachable case clause in a type switch.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4020).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4020","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4020)

<a id="staticcheck-sa4022"></a>

### `staticcheck/SA4022`

Comparing the address of a variable against nil.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4022).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4022","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4022)

<a id="staticcheck-sa4023"></a>

### `staticcheck/SA4023`

Impossible comparison of interface value with untyped nil.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4023).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4023","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4023)

<a id="staticcheck-sa4024"></a>

### `staticcheck/SA4024`

Checking for impossible return value from a builtin function.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4024).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4024","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4024)

<a id="staticcheck-sa4025"></a>

### `staticcheck/SA4025`

Integer division of literals that results in zero.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4025).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4025","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4025)

<a id="staticcheck-sa4026"></a>

### `staticcheck/SA4026`

Go constants cannot express negative zero.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4026).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4026","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4026)

<a id="staticcheck-sa4027"></a>

### `staticcheck/SA4027`

(\*net/url.URL).Query returns a copy, modifying it doesn't change the URL.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4027).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4027","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4027)

<a id="staticcheck-sa4028"></a>

### `staticcheck/SA4028`

X % 1 is always zero.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4028).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4028","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4028)

<a id="staticcheck-sa4029"></a>

### `staticcheck/SA4029`

Ineffective attempt at sorting slice.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4029).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4029","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4029)

<a id="staticcheck-sa4030"></a>

### `staticcheck/SA4030`

Ineffective attempt at generating random number.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4030).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4030","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4030)

<a id="staticcheck-sa4031"></a>

### `staticcheck/SA4031`

Checking never-nil value against nil.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4031).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4031","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4031)

<a id="staticcheck-sa4032"></a>

### `staticcheck/SA4032`

Comparing runtime.GOOS or runtime.GOARCH against impossible value.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4032).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA4032","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA4032)

<a id="staticcheck-sa5000"></a>

### `staticcheck/SA5000`

Assignment to nil map.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA5000).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA5000","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA5000)

<a id="staticcheck-sa5001"></a>

### `staticcheck/SA5001`

Deferring Close before checking for a possible error.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA5001).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA5001","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA5001)

<a id="staticcheck-sa5002"></a>

### `staticcheck/SA5002`

The empty for loop ('for {}') spins and can block the scheduler.

- **Labels:** bug
- **Allowed form:** Block on a channel, a sync primitive or a select without a default case instead.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA5002","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA5002)

<a id="staticcheck-sa5003"></a>

### `staticcheck/SA5003`

Defers in infinite loops will never execute.

- **Labels:** bug
- **Allowed form:** Move the loop body into a function, so each defer runs when that function returns.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA5003","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA5003)

<a id="staticcheck-sa5004"></a>

### `staticcheck/SA5004`

'for { select { ...' with an empty default branch spins.

- **Labels:** bug
- **Allowed form:** Block on a channel, a sync primitive or a select without a default case instead.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA5004","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA5004)

<a id="staticcheck-sa5007"></a>

### `staticcheck/SA5007`

Infinite recursive call.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA5007).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA5007","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA5007)

<a id="staticcheck-sa5008"></a>

### `staticcheck/SA5008`

Invalid struct tag.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA5008).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA5008","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA5008)

<a id="staticcheck-sa5012"></a>

### `staticcheck/SA5012`

Passing odd-sized slice to function expecting even size.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA5012).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA5012","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA5012)

<a id="staticcheck-sa6000"></a>

### `staticcheck/SA6000`

Using regexp.Match or related in a loop, should use regexp.Compile.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA6000).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA6000","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA6000)

<a id="staticcheck-sa6001"></a>

### `staticcheck/SA6001`

Missing an optimization opportunity when indexing maps by byte slices.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA6001).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA6001","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA6001)

<a id="staticcheck-sa6002"></a>

### `staticcheck/SA6002`

Storing non-pointer values in sync.Pool allocates memory.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA6002).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA6002","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA6002)

<a id="staticcheck-sa6003"></a>

### `staticcheck/SA6003`

Converting a string to a slice of runes before ranging over it.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA6003).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA6003","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA6003)

<a id="staticcheck-sa6005"></a>

### `staticcheck/SA6005`

Inefficient string comparison with strings.ToLower or strings.ToUpper.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA6005).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA6005","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA6005)

<a id="staticcheck-sa6006"></a>

### `staticcheck/SA6006`

Using io.WriteString to write []byte.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA6006).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA6006","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA6006)

<a id="staticcheck-sa9001"></a>

### `staticcheck/SA9001`

Defers in range loops may not run when you expect them to.

- **Labels:** bug
- **Allowed form:** Move the loop body into a function, so each defer runs when that function returns.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA9001","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA9001)

<a id="staticcheck-sa9002"></a>

### `staticcheck/SA9002`

Using a non-octal os.FileMode that looks like it was meant to be in octal.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA9002).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA9002","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA9002)

<a id="staticcheck-sa9003"></a>

### `staticcheck/SA9003`

Empty body in an if or else branch.

- **Labels:** bug
- **Allowed form:** Remove the empty branch, or put the code it was meant to run in it.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA9003","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA9003)

<a id="staticcheck-sa9004"></a>

### `staticcheck/SA9004`

Only the first constant has an explicit type.

- **Labels:** bug
- **Allowed form:** Give every constant its type, or start an iota group with a typed first constant.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA9004","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA9004)

<a id="staticcheck-sa9005"></a>

### `staticcheck/SA9005`

Trying to marshal a struct with no public fields nor custom marshaling.

- **Labels:** bug
- **Allowed form:** Export the fields to marshal, or implement MarshalJSON.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA9005","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA9005)

<a id="staticcheck-sa9007"></a>

### `staticcheck/SA9007`

Deleting a directory that shouldn't be deleted.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA9007).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA9007","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA9007)

<a id="staticcheck-sa9008"></a>

### `staticcheck/SA9008`

Else branch of a type assertion is probably not reading the right value.

- **Labels:** bug
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA9008).
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA9008","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA9008)

<a id="staticcheck-sa9009"></a>

### `staticcheck/SA9009`

Ineffectual Go compiler directive.

- **Labels:** bug
- **Allowed form:** Write the directive without the space: `//go:name`.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA9009","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA9009)

<a id="staticcheck-sa9010"></a>

### `staticcheck/SA9010`

Returned function should be called in defer.

- **Labels:** bug
- **Allowed form:** Keep the returned function and defer that: `stop := cleanup(); defer stop()`.
- **Exception:** If this is intended, add `{"rule":"staticcheck/SA9010","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#SA9010)

<a id="staticcheck-st1000"></a>

### `staticcheck/ST1000`

Incorrect or missing package comment.

- **Labels:** style
- **Allowed form:** Add a package comment, `// Package name ...`, to one file of the package (usually doc.go).
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1000","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1000)

<a id="staticcheck-st1001"></a>

### `staticcheck/ST1001`

Dot imports are discouraged.

- **Labels:** style
- **Allowed form:** Import the package by name and qualify what you use from it.
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1001","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1001)

<a id="staticcheck-st1003"></a>

### `staticcheck/ST1003`

Poorly chosen identifier.

- **Labels:** style
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1003).
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1003","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1003)

<a id="staticcheck-st1005"></a>

### `staticcheck/ST1005`

Incorrectly formatted error string.

- **Labels:** style
- **Allowed form:** Start error strings in lower case and end them without punctuation; they get wrapped into other messages.
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1005","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1005)

<a id="staticcheck-st1006"></a>

### `staticcheck/ST1006`

Poorly chosen receiver name.

- **Labels:** style
- **Allowed form:** Name the receiver after its type, such as `account` or `a`.
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1006","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1006)

<a id="staticcheck-st1008"></a>

### `staticcheck/ST1008`

A function's error value should be its last return value.

- **Labels:** style
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1008).
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1008","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1008)

<a id="staticcheck-st1011"></a>

### `staticcheck/ST1011`

Poorly chosen name for variable of type time.Duration.

- **Labels:** style
- **Allowed form:** Name the variable for what it measures, such as `Timeout`; the type carries the unit.
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1011","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1011)

<a id="staticcheck-st1012"></a>

### `staticcheck/ST1012`

Poorly chosen name for error variable.

- **Labels:** style
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1012).
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1012","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1012)

<a id="staticcheck-st1013"></a>

### `staticcheck/ST1013`

Should use constants for HTTP error codes, not magic numbers.

- **Labels:** style
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1013).
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1013","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1013)

<a id="staticcheck-st1015"></a>

### `staticcheck/ST1015`

A switch's default case should be the first or last case.

- **Labels:** style
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1015).
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1015","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1015)

<a id="staticcheck-st1016"></a>

### `staticcheck/ST1016`

Use consistent method receiver names.

- **Labels:** style
- **Allowed form:** Use one receiver name for every method of the type.
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1016","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1016)

<a id="staticcheck-st1017"></a>

### `staticcheck/ST1017`

Don't use Yoda conditions.

- **Labels:** style
- **Allowed form:** Put the variable first: `count == 0`.
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1017","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1017)

<a id="staticcheck-st1018"></a>

### `staticcheck/ST1018`

Avoid zero-width and control characters in string literals.

- **Labels:** style
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1018).
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1018","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1018)

<a id="staticcheck-st1019"></a>

### `staticcheck/ST1019`

Importing the same package multiple times.

- **Labels:** style
- **Allowed form:** Import the package once.
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1019","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1019)

<a id="staticcheck-st1020"></a>

### `staticcheck/ST1020`

The documentation of an exported function should start with the function's name.

- **Labels:** style
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1020).
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1020","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1020)

<a id="staticcheck-st1021"></a>

### `staticcheck/ST1021`

The documentation of an exported type should start with type's name.

- **Labels:** style
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1021).
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1021","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1021)

<a id="staticcheck-st1022"></a>

### `staticcheck/ST1022`

The documentation of an exported variable or constant should start with variable's name.

- **Labels:** style
- **Allowed form:** See the tool's documentation: [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1022).
- **Exception:** If this is intended, add `{"rule":"staticcheck/ST1022","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#ST1022)

<a id="staticcheck-u1000"></a>

### `staticcheck/U1000`

Unused code.

- **Labels:** bug
- **Allowed form:** Delete it, or use it.
- **Exception:** If this is intended, add `{"rule":"staticcheck/U1000","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [staticcheck documentation](https://staticcheck.dev/docs/checks/#U1000)
