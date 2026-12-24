import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { GOSEC_HINTS } from './gosec-hints.mts';
import { lintMessage, lintRule } from './lint-rules.mts';

const LINT_FIXTURES = path.join(import.meta.dirname, '../../lint/fixtures');

function gosecFixtureRules() {
  const files = readdirSync(LINT_FIXTURES, { recursive: true, encoding: 'utf8' }).filter((file) =>
    file.endsWith('.go'),
  );
  return new Set(
    files.flatMap((file) =>
      [
        ...readFileSync(path.join(LINT_FIXTURES, file), 'utf8').matchAll(/\/\/ want\S* .*/gu),
      ].flatMap(([marker]) => marker.match(/\bG\d{3}\b/gu) ?? []),
    ),
  );
}

describe('Go lint messages', () => {
  it.each([
    [
      {
        tool: 'staticcheck',
        rule: 'S1003',
        message: 'should use strings.Contains(s, "a") instead',
      },
      'should use strings.Contains(s, "a") instead.',
    ],
    [
      { tool: 'staticcheck', rule: 'ST1017', message: "don't use Yoda conditions" },
      "don't use Yoda conditions. Put the variable first: `count == 0`.",
    ],
    [
      {
        tool: 'modernize',
        rule: 'rangeint',
        message: 'for loop can be modernized using range over int',
      },
      'for loop can be modernized using range over int. `go fix ./...` applies this rewrite.',
    ],
    [
      { tool: 'modernize', rule: 'forvar', message: 'copying variable is unneeded' },
      'copying variable is unneeded. Remove the copy; since Go 1.22 every loop iteration has its own variable. `go fix ./...` applies this rewrite.',
    ],
    [
      {
        tool: 'staticcheck',
        rule: 'SA4013',
        message: 'negating a boolean twice has no effect; is this a typo?',
      },
      'negating a boolean twice has no effect; is this a typo?',
    ],
    [
      { tool: 'staticcheck', rule: 'SA4000', message: 'impossible assertion:\n\twrong type\n' },
      'impossible assertion: wrong type.',
    ],
    [
      { tool: 'gosec', rule: 'G404', message: 'Use of weak random number generator' },
      'Use of weak random number generator. Use crypto/rand (`rand.Text()`, `rand.Read`) for anything an attacker must not guess. For simulations, jitter or sampling, add an exception for this rule with the reason.',
    ],
    [
      {
        tool: 'gosec',
        rule: 'G303',
        message: 'File creation in shared tmp directory without using ioutil.Tempfile',
      },
      'File created at a fixed path in a shared temporary folder. Create the file with `os.CreateTemp("", "name-*")`, or in a folder from `os.MkdirTemp`.',
    ],
    [
      {
        tool: 'staticcheck',
        rule: 'ST1016',
        message:
          'methods on the same type should have the same receiver name (seen 2x "a", 1x "b")',
      },
      'methods on the same type should have the same receiver name. Use one receiver name for every method of the type.',
    ],
    [
      {
        tool: 'nilerr',
        rule: 'nilerr',
        message: 'error is not nil (lines [6 9]) but it returns nil',
      },
      'error is not nil but it returns nil. Return the error the branch checks: the error when it is set, nil when it is not.',
    ],
    [
      { tool: 'bodyclose', rule: 'bodyclose', message: 'response body must be closed' },
      'response body must be closed. Close it in a deferred call: `defer func() { err = errors.Join(err, response.Body.Close()) }()`.',
    ],
    [
      {
        tool: 'contextcheck',
        rule: 'contextcheck',
        message: 'Function `refresh->load` should pass the context parameter',
      },
      "Function `refresh` should pass the context parameter. Take a `ctx context.Context` parameter and pass the caller's context down, or derive one from it; a goroutine uses a context made before the `go` statement.",
    ],
    [
      {
        tool: 'exhaustive',
        rule: 'exhaustive',
        message: 'missing cases in expression switch: Paused, Closed',
      },
      'missing cases in expression switch. Add a case for each missing constant, or a `default` case that handles the rest.',
    ],
    [
      {
        tool: 'usetesting',
        rule: 'usetesting',
        message: 'os.MkdirTemp() could be replaced by t.TempDir() in TestFolder',
      },
      'os.MkdirTemp() could be replaced by t.TempDir().',
    ],
    [
      {
        tool: 'testifylint',
        rule: 'formatter',
        message: 'assert.Equalf format %s reads arg #2, but call has 1 arg',
      },
      'assert.Equalf format %s reads arg N, but call has N arg.',
    ],
    [
      {
        tool: 'spancheck',
        rule: 'spancheck',
        message: 'span.End is not called on all paths, possible memory leak',
      },
      'span.End is not called on all paths, possible memory leak. Assign the span and end it in a deferred call right after `tracer.Start`: `defer span.End()`.',
    ],
    [
      { tool: 'sloglint', rule: 'sloglint', message: 'key-value pairs should not be used' },
      'key-value pairs should not be used. Pass typed attributes: `slog.String("name", name)`, `slog.Any("order", order)`.',
    ],
    [
      { tool: 'sloglint', rule: 'sloglint', message: 'use slog.DiscardHandler instead' },
      'use slog.DiscardHandler instead.',
    ],
    [
      {
        tool: 'perfsprint',
        rule: 'integer-format',
        message: 'fmt.Sprintf can be replaced with faster strconv.Itoa',
      },
      'fmt.Sprintf can be replaced with faster strconv.Itoa.',
    ],
    [
      {
        tool: 'revive',
        rule: 'identical-switch-branches',
        message: '"switch" with identical branches (lines 22 and 24)',
      },
      '"switch" with identical branches. Merge the branches into one: `case a, b:` or `if a || b`.',
    ],
    [
      {
        tool: 'revive',
        rule: 'identical-switch-conditions',
        message: 'case clause at line 32 has the same condition',
      },
      'case clause has the same condition. Remove the repeated case; only the first one can run.',
    ],
    [
      { tool: 'revive', rule: 'defer', message: 'prefer not to defer chains of function calls' },
      'prefer not to defer chains of function calls. Keep the returned function and defer that: `stop := start(); defer stop()`.',
    ],
    [
      {
        tool: 'revive',
        rule: 'package-directory-mismatch',
        message:
          'package name "api" does not match directory name "v2" or parent directory name "head"',
      },
      'package name "api" does not match directory name "v2". Name the package after its folder, or after the parent folder for a version folder such as `v2`.',
    ],
    [
      { tool: 'revive', rule: 'defer', message: 'return in a defer function has no effect' },
      'return in a defer function has no effect. Remove the return; a deferred function result is discarded.',
    ],
    [
      {
        tool: 'revive',
        rule: 'unused-parameter',
        message: "parameter 'text' seems to be unused, consider removing or renaming it as _",
      },
      "parameter 'text' seems to be unused, consider removing or renaming it as _.",
    ],
    [
      {
        tool: 'gocritic',
        rule: 'sortSlice',
        message: 'unusual order of {i,j} params in comparison',
      },
      'unusual order of {i,j} params in comparison. Keep `i` on the left and flip the operator: `names[i] > names[j]` sorts in descending order.',
    ],
    [
      { tool: 'gocritic', rule: 'unlabelStmt', message: 'change `continue outer` to `break`' },
      'change `continue outer` to `break`.',
    ],
    [
      {
        tool: 'gocritic',
        rule: 'appendAssign',
        message: 'append result not assigned to the same slice',
      },
      'append result not assigned to the same slice. Append to the slice you assign: `items = append(items, item)`.',
    ],
  ])('names the allowed form for %j', (entry, message) => {
    expect(lintMessage(entry)).toBe(message);
  });

  it('words a copied constant with the shared message and the Go pinning form', () => {
    const message = (names: readonly string[], kind: string, value: string): unknown =>
      lintMessage({
        tool: 'go-rules',
        rule: 'copied-constant-in-test',
        message: JSON.stringify({ names, owner: 'example.com/shop', kind, value }),
      });

    expect(message(['Limit', 'Cap'], 'number', '50')).toBe(
      'This literal copies Limit (and Cap, which hold the same value) from package example.com/shop: when Limit changes, the test keeps checking the old value or stops testing the case it was written for. Use Limit (or an expression on it, such as Limit + 1). If the value is a contract the test pins on purpose, assert it next to the constant: `if Limit != 50 { t.Fatalf(...) }`, or `assert.Equal(t, 50, Limit)`.',
    );
    expect(message(['paging.Label'], 'string', 'next page')).toBe(
      'This literal copies paging.Label from package example.com/shop: when paging.Label changes, the test keeps checking the old value or stops testing the case it was written for. Use paging.Label (or build the text from it). If the value is a contract the test pins on purpose, assert it next to the constant: `if paging.Label != "next page" { t.Fatalf(...) }`, or `assert.Equal(t, "next page", paging.Label)`.',
    );
  });

  it('prints errcheck findings as unchecked and keeps other rule names', () => {
    expect(['errcheck', 'SA1000', 'nilness'].map(lintRule)).toEqual([
      'unchecked',
      'SA1000',
      'nilness',
    ]);
  });

  it('names an allowed form for every gosec rule with a fixture', () => {
    const hinted = new Set(GOSEC_HINTS.map(([rule]) => rule));
    expect([...gosecFixtureRules()].filter((rule) => !hinted.has(rule))).toEqual([]);
    expect(hinted.size).toBe(GOSEC_HINTS.length);
  });
});

describe('a copied string constant', () => {
  it('is quoted as text', () => {
    const message = JSON.stringify({
      names: ['Mode'],
      owner: 'shop',
      kind: 'string',
      value: 'fast',
    });
    expect(lintMessage({ tool: 'go-rules', rule: 'copied-constant-in-test', message })).toBe(
      'This literal copies Mode from package shop: when Mode changes, the test keeps checking the old value or stops testing the case it was written for. Use Mode (or build the text from it). If the value is a contract the test pins on purpose, assert it next to the constant: `if Mode != "fast" { t.Fatalf(...) }`, or `assert.Equal(t, "fast", Mode)`.',
    );
  });
});

describe('a copied number constant sent as a number', () => {
  it('is quoted as the number it is', () => {
    const message = JSON.stringify({ names: ['Limit'], owner: 'shop', kind: 'number', value: 50 });
    expect(lintMessage({ tool: 'go-rules', rule: 'copied-constant-in-test', message })).toBe(
      'This literal copies Limit from package shop: when Limit changes, the test keeps checking the old value or stops testing the case it was written for. Use Limit (or an expression on it, such as Limit + 1). If the value is a contract the test pins on purpose, assert it next to the constant: `if Limit != 50 { t.Fatalf(...) }`, or `assert.Equal(t, 50, Limit)`.',
    );
  });
});
