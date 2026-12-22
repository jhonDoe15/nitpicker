import { GOSEC_HINTS, gosecMessage } from './gosec-hints.mts';
import { GOCRITIC_HINTS, GOCRITIC_MESSAGE_HINTS } from './gocritic-hints.mts';
import { reviveHint, reviveVaryingPart } from './revive-hints.mts';
import type { MessageHint } from './hint-types.mts';
import { fieldOf, parseJson, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { copiedConstantMessage } from '../../../../shared/rules/copied-constants/copied-constants.mts';

function deferredClose(value: string) {
  return `\`defer func() { err = errors.Join(err, ${value}.Close()) }()\``;
}

type LintEntry = { readonly tool: string; readonly rule: string; readonly message: string };

const GO_FIX = '`go fix ./...` applies this rewrite.';
const KEEP_OR_DROP = 'Use the value or remove the assignment.';
const TAGGED_SWITCH = 'Write a tagged switch, `switch value { case 1: ... }`.';
const SPIN = 'Block on a channel, a sync primitive or a select without a default case instead.';
const OWN_FUNCTION =
  'Move the loop body into a function, so each defer runs when that function returns.';

const HINTS = new Map<string, string>([
  ['QF1001', 'Negate each operand instead of the group: `!a && !b`.'],
  ['QF1002', TAGGED_SWITCH],
  ['QF1003', TAGGED_SWITCH],
  ['QF1005', 'Multiply the value by itself: `x * x`.'],
  ['QF1006', 'Move the condition into the loop header: `for index < limit { ... }`.'],
  ['QF1007', 'Declare the variable from the condition: `large := count > 10`.'],
  ['QF1008', 'Select the promoted field directly: `item.ID`.'],
  ['QF1010', 'Convert the bytes with `string(data)` before printing them.'],
  ['S1005', 'Drop the blank identifier: `for key := range values`.'],
  ['S1020', 'Drop the nil check.'],
  ['S1023', 'Remove the statement.'],
  ['S1031', 'Range over the value directly; ranging over a nil slice or map does nothing.'],
  ['S1033', 'Call delete directly; it does nothing for a missing key.'],
  ['S1036', 'Index the map directly; a missing key reads as the zero value.'],
  ['S1039', 'Use the string itself.'],
  ['S1040', 'Drop the type assertion.'],
  ['SA1011', 'Pass valid UTF-8, or use the bytes package for raw bytes.'],
  ['SA1020', 'Pass a `host:port` pair, such as `localhost:8080`.'],
  ['SA1023', 'Copy the buffer before changing it.'],
  [
    'SA1024',
    'List each character once, or use strings.TrimPrefix or TrimSuffix to remove a whole string.',
  ],
  ['SA1027', 'Use `atomic.Int64`, which is always aligned, or put the field first in the struct.'],
  ['SA1031', 'Encode into a separate buffer.'],
  ['SA1032', 'Write `errors.Is(err, target)`.'],
  ['SA2001', 'Defer the unlock: `mu.Lock(); defer mu.Unlock()`.'],
  ['SA3001', 'Loop with `for b.Loop()` and leave b.N to the testing package.'],
  ['SA4005', 'Use a pointer receiver, or return the changed value.'],
  ['SA4006', KEEP_OR_DROP],
  ['SA4009', KEEP_OR_DROP],
  ['SA4010', KEEP_OR_DROP],
  ['SA5002', SPIN],
  ['SA5003', OWN_FUNCTION],
  ['SA5004', SPIN],
  ['SA9001', OWN_FUNCTION],
  ['SA9003', 'Remove the empty branch, or put the code it was meant to run in it.'],
  ['SA9004', 'Give every constant its type, or start an iota group with a typed first constant.'],
  ['SA9005', 'Export the fields to marshal, or implement MarshalJSON.'],
  ['SA9009', 'Write the directive without the space: `//go:name`.'],
  ['SA9010', 'Keep the returned function and defer that: `stop := cleanup(); defer stop()`.'],
  [
    'ST1000',
    'Add a package comment, `// Package name ...`, to one file of the package (usually doc.go).',
  ],
  ['ST1001', 'Import the package by name and qualify what you use from it.'],
  [
    'ST1005',
    'Start error strings in lower case and end them without punctuation; they get wrapped into other messages.',
  ],
  ['ST1006', 'Name the receiver after its type, such as `account` or `a`.'],
  [
    'ST1011',
    'Name the variable for what it measures, such as `Timeout`; the type carries the unit.',
  ],
  ['ST1016', 'Use one receiver name for every method of the type.'],
  ['ST1017', 'Put the variable first: `count == 0`.'],
  ['ST1019', 'Import the package once.'],
  ['U1000', 'Delete it, or use it.'],
  [
    'errcheck',
    'Handle the error: return it (wrapped with `%w`), or join it into a named error result in a deferred call, ' +
      '`defer func() { err = errors.Join(err, file.Close()) }()`. ' +
      'Assign a type assertion to two values, `value, ok := x.(T)`.',
  ],
  ['deepequalerrors', 'Compare errors with `errors.Is`.'],
  ['reflectvaluecompare', 'Use `left.Equal(right)`, or compare the `Interface()` values.'],
  ['nilness', 'Check the value before using it, or remove the branch that cannot run.'],
  ['unusedwrite', 'Return the changed value, or use a pointer.'],
  [
    'inline',
    `Replace the call with the function's body, as its \`//go:fix inline\` directive asks. ${GO_FIX}`,
  ],
  ['forvar', 'Remove the copy; since Go 1.22 every loop iteration has its own variable.'],
  ['importcomment', 'Remove the comment.'],
  ['plusbuild', 'Remove the line; the `//go:build` line is enough.'],
  ['newexpr', 'Use `new(value)`.'],
  ['omitzero', 'Use `omitzero` instead of `omitempty`.'],
  ['embedlit', 'Set the promoted fields directly in the literal.'],
  ['stringsbuilder', 'Build the string with a `strings.Builder`.'],
  ['stringsseq', 'Range over `strings.SplitSeq` or `strings.FieldsSeq`.'],
  ['bodyclose', `Close it in a deferred call: ${deferredClose('response.Body')}.`],
  ['sqlclosecheck', `Close it in a deferred call: ${deferredClose('rows')}.`],
  ['rowserrcheck', 'Return `rows.Err()` after reading the rows, or join it into the error result.'],
  ['nilerr', 'Return the error the branch checks: the error when it is set, nil when it is not.'],
  [
    'contextcheck',
    "Take a `ctx context.Context` parameter and pass the caller's context down, or derive one from it; " +
      'a goroutine uses a context made before the `go` statement.',
  ],
  [
    'handled',
    'Remove the directive and close the body where the response is read, or return the response to a caller that closes it.',
  ],
  ['containedctx', 'Pass the context as the first parameter of each method that needs it.'],
  ['fatcontext', 'Assign the derived context to a new variable inside the loop.'],
  [
    'exhaustive',
    'Add a case for each missing constant, or a `default` case that handles the rest.',
  ],
  [
    'recvcheck',
    'Give every method of the type a pointer receiver, or every method a value receiver.',
  ],
  ['durationcheck', 'Multiply a duration by a number: `time.Duration(seconds) * time.Second`.'],
  [
    'makezero',
    'Make the slice with length 0 and a capacity, `make([]T, 0, n)`, or assign by index.',
  ],
  ['reassign', "Leave the other package's variable as it is; declare a variable of your own."],
  ['unconvert', 'Remove the conversion; the value already has that type.'],
  ['useless-assert', 'Assert the value under test against the expected value.'],
  [
    'go-require',
    'Use assert in the goroutine, or send the error back and require it in the test goroutine.',
  ],
  ['suite-broken-parallel', 'Remove the `t.Parallel()` call; suites run their tests in order.'],
  ['wastedassign', 'Remove the assignment, or use the value before it is assigned again.'],
  ...GOCRITIC_HINTS,
  ['asciicheck', 'Rename it with ASCII letters only.'],
  [
    'bidichk',
    'Remove the character; in a string, write it as an escape such as `\\u2066` so it stays visible.',
  ],
  [
    'gocheckcompilerdirectives',
    'Use a directive the compiler knows, such as `//go:noinline`; an ordinary comment starts with `// `.',
  ],
  [
    'musttag',
    'Give each exported field the tag the message names, such as `json:"id"`, so renaming a field ' +
      'leaves the encoded form as it is.',
  ],
  [
    'spancheck',
    'Assign the span and end it in a deferred call right after `tracer.Start`: `defer span.End()`.',
  ],
  ...GOSEC_HINTS,
]);
const MESSAGE_HINTS: readonly MessageHint[] = [
  [
    'sloglint',
    /^key-value pairs/u,
    'Pass typed attributes: `slog.String("name", name)`, `slog.Any("order", order)`.',
  ],
  ...GOCRITIC_MESSAGE_HINTS,
];

const RULE_NAMES = new Map<string, string>([['errcheck', 'unchecked']]);
const VARYING_PARTS = new Map<string, RegExp>([
  ['ST1016', / \(seen [^)]*\)$/u],
  ['nilerr', / \(lines? [^)]*\)/u],
  ['contextcheck', /->[^`]*/u],
  ['exhaustive', /: .*$/u],
  ['durationcheck', /: `.*`$/u],
  ['usetesting', / in \w+$/u],
]);
const COUNTED_RULES = new Set(['formatter']);

function stable(tool: string, rule: string, message: string) {
  const varying = tool === 'revive' ? reviveVaryingPart(rule) : VARYING_PARTS.get(rule);
  const text = varying === undefined ? message : message.replace(varying, '');
  return COUNTED_RULES.has(rule) ? text.replace(/#?\d+/gu, 'N') : text;
}

export function lintRule(rule: string): string {
  return RULE_NAMES.get(rule) ?? rule;
}

function sentence(message: string) {
  const text = message.trim().replace(/\s+/gu, ' ');
  return /[.?!]$/u.test(text) ? text : `${text}.`;
}

export function lintHint(tool: string, rule: string, message = ''): string | undefined {
  if (tool === 'revive') {
    return reviveHint(rule, message);
  }
  const hint =
    HINTS.get(rule) ??
    MESSAGE_HINTS.find(([name, pattern]) => name === rule && pattern.test(message))?.[2];
  if (tool !== 'modernize') {
    return hint;
  }
  return hint === undefined ? GO_FIX : `${hint} ${GO_FIX}`;
}

const COPIED_CONSTANT_PIN =
  '`if {name} != {value} { t.Fatalf(...) }`, or `assert.Equal(t, {value}, {name})`';

function constantLiteral(
  kind: unknown,
  value: unknown,
): { readonly kind: 'number' | 'string'; readonly value: string | number } {
  return {
    kind: kind === 'number' ? 'number' : 'string',
    value: typeof value === 'number' ? value : textOf(value),
  };
}

function copiedConstant(message: string): string {
  const parsed = parseJson(message);
  return textOf(
    copiedConstantMessage({
      names: textsOf(fieldOf(parsed, 'names')),
      owner: `package ${textOf(fieldOf(parsed, 'owner'))}`,
      literal: constantLiteral(fieldOf(parsed, 'kind'), fieldOf(parsed, 'value')),
      pin: COPIED_CONSTANT_PIN,
    }),
  );
}

export function lintMessage({ tool, rule, message }: LintEntry): string {
  if (tool === 'go-rules' && rule === 'copied-constant-in-test') {
    return copiedConstant(message);
  }
  const hint = lintHint(tool, rule, message);
  const own = tool === 'gosec' ? gosecMessage(rule, message) : message;
  const text = sentence(stable(tool, rule, own));
  return hint === undefined ? text : `${text} ${hint}`;
}
