const CLOSE_BODY = 'An HTTP response body that is not closed.';

export const OWN_SUMMARIES: Readonly<Record<string, string>> = {
  'asciicheck/asciicheck': 'An identifier with a character outside ASCII.',
  'bidichk/bidichk': 'A Unicode bidirectional control character in source code.',
  'bodyclose/bodyclose': CLOSE_BODY,
  'bodyclose/handled':
    'A `//bodyclose:handled` directive, which stops bodyclose checking the callers.',
  'canonicalheader/canonicalheader': 'An HTTP header name that is not in its canonical form.',
  'containedctx/containedctx': 'A `context.Context` stored in a struct field.',
  'contextcheck/contextcheck': 'A call chain that stops passing on the context of the caller.',
  'durationcheck/durationcheck': 'Two `time.Duration` values multiplied with each other.',
  'errcheck/unchecked':
    'An unchecked error or type assertion, also one assigned to the blank identifier.',
  'errname/errname':
    'An error type or sentinel error that does not follow the `XxxError` or `ErrXxx` naming.',
  'errorlint/errorlint':
    'An error compared, asserted or formatted in a way that fails on a wrapped error.',
  'exhaustive/exhaustive': 'A switch over an enum-like type that leaves out some of its constants.',
  'fatcontext/fatcontext': 'A context derived from itself again on every pass of a loop.',
  'gocheckcompilerdirectives/gocheckcompilerdirectives':
    'A `//go:` directive that the compiler does not know.',
  'makezero/makezero': 'An `append` to a slice that was made with a length above zero.',
  'musttag/musttag': 'A struct that is encoded or decoded while a field has no tag.',
  'nilerr/nilerr':
    'A branch that returns nil where an error was found, or an error where none was.',
  'nilnil/nilnil': 'A function that returns a nil value together with a nil error.',
  'noctx/noctx': 'A call that does I/O without a context, so it cannot be cancelled.',
  'perfsprint/bool-format':
    'A `fmt` call that formats a boolean, which `strconv` does more cheaply.',
  'perfsprint/hex-format':
    'A `fmt` call that formats hexadecimal, which `hex` or `strconv` does more cheaply.',
  'perfsprint/integer-format':
    'A `fmt` call that formats an integer, which `strconv` does more cheaply.',
  'perfsprint/string-format':
    'A `fmt` call whose result is its string argument or a plain concatenation.',
  'revive/identical-ifelseif-branches':
    'Two branches of an `if` and `else if` chain that are identical.',
  'staticcheck/S1006': 'An infinite loop written in another form than `for {}`.',
  'reassign/reassign': 'An assignment to a variable of another package.',
  'recvcheck/recvcheck': 'A type whose methods mix pointer and value receivers.',
  'rowserrcheck/rowserrcheck': 'Database rows whose `Err` is not checked after reading them.',
  'sloglint/sloglint': 'A `log/slog` call that mixes or misuses the forms of its attributes.',
  'spancheck/spancheck': 'A tracing span that is not ended.',
  'sqlclosecheck/sqlclosecheck': 'Database rows or statements that are not closed.',
  'thelper/thelper':
    'A test helper that does not start with `t.Helper()` or name its parameters as usual.',
  'tparallel/tparallel': 'A test whose use of `t.Parallel()` differs between it and its subtests.',
  'unconvert/unconvert': 'A conversion to the type the value already has.',
  'usestdlibvars/usestdlibvars': 'A literal that the standard library already names as a constant.',
  'usetesting/usetesting': 'A test that uses an `os` or `context` call that `testing.T` replaces.',
  'wastedassign/wastedassign': 'An assigned value that is never used.',
  'deadcode/unreachable-func': 'A function that no `main` package of the module can reach.',
  'build/compile-error': 'Code that does not compile.',
  'race/data-race': 'A data race that the race detector saw while the tests ran.',
  'gofmt/format': 'A file that gofmt would change.',
  'gofumpt/format': 'A file that gofumpt would change.',
  'goimports/format': 'A file that goimports would change.',
};

export function testifylintSummary(rule: string): string {
  return `A testify assertion that testifylint's \`${rule}\` check rejects.`;
}
