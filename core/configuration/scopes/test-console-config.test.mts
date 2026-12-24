import { describe, expect, it } from 'vitest';
import { configuredAnalyzers } from '../../../languages/typescript/preset/diff/configured-analyzers.mts';
import { resolveHeadPolicy } from '../../../languages/typescript/preset/head-policy.mts';
import { applyDisable, describeConfigOverrides, describeDisableCascade } from '../config.mts';
import { validateConfig } from '../validate.mts';
import { analyzersOf } from '../../../shared/values/analyzers.mts';
import { fieldOf } from '../../../shared/values/readers.mts';

const allowed = { contains: 'is no longer supported', reason: 'react 17 shim' };

describe('testConsole config', () => {
  it.each<[object]>([
    [{ testConsole: {} }],
    [{ testConsole: { allow: [] } }],
    [{ testConsole: { allow: [allowed, { ...allowed, paths: ['test/legacy/**'] }] } }],
    [{ testConsole: { allow: [{ ...allowed, paths: ['src/app/[id]/**'] }] } }],
    ...['typescript', 'javascript', 'java', 'kotlin'].map((preset): [object] => [
      { preset, testConsole: { allow: [allowed] } },
    ]),
    [{ preset: 'python', testConsole: { allow: [{ ...allowed, paths: ['tests/legacy/**'] }] } }],
  ])('accepts %j', (config) => {
    expect(validateConfig(config)).toEqual(config);
  });

  it.each([
    [{ testConsole: [] }, /"testConsole" must be an object/],
    [{ testConsole: { ignore: [] } }, /unknown testConsole key "ignore"/],
    [{ testConsole: { allow: {} } }, /"testConsole.allow" must be an array/],
    [{ testConsole: { allow: [1] } }, /"testConsole.allow\[0\]" must be an object/],
    [{ testConsole: { allow: [{ ...allowed, extra: 1 }] } }, /unknown key "extra"/],
    [
      { testConsole: { allow: [{ ...allowed, pattern: '^a+$' }] } },
      /unknown key "pattern" in "testConsole.allow\[0\]": use "contains"/,
    ],
    [{ testConsole: { allow: [{ reason: 'why' }] } }, /contains" must keep at least 3 characters/],
    [{ testConsole: { allow: [{ ...allowed, contains: ' a b ' }] } }, /at least 3 characters/],
    [{ testConsole: { allow: [{ ...allowed, contains: '404' }] } }, /at least 3 characters/],
    [{ testConsole: { allow: [{ ...allowed, contains: '\u001b[31m\u001b[0m' }] } }, /at least 3/],
    [{ testConsole: { allow: [{ ...allowed, contains: ' 12 <n> ' }] } }, /at least 3 characters/],
    [{ testConsole: { allow: [{ ...allowed, paths: [] }] } }, /needs at least one path glob/],
    [{ testConsole: { allow: [{ ...allowed, paths: 'test/**' }] } }, /paths" must be an array/],
    [{ testConsole: { allow: [{ contains: 'abc' }] } }, /reason" is required/],
    [{ testConsole: { allow: [{ contains: 'abc', reason: ' ' }] } }, /reason" is required/],
  ])('rejects %j', (config, message) => {
    expect(() => validateConfig(config)).toThrow(message);
  });

  it('is valid with the javascript preset', () => {
    const config = { preset: 'javascript', testConsole: { allow: [allowed] } };

    expect(validateConfig(config)).toEqual(config);
  });

  it.each([
    ['./test/**', 'drop the leading "./": globs match from the project root'],
    ['test/legacy/', 'drop the trailing "/": write "test/legacy/**"'],
  ])('rejects the allow path %s, which can never match', (glob, problem) => {
    const config = { testConsole: { allow: [{ ...allowed, paths: [glob] }] } };

    expect(() => validateConfig(config)).toThrow(
      `nitpicker.config.json: "testConsole.allow[0].paths" glob ${JSON.stringify(glob)} can never match: ${problem}`,
    );
  });

  it('reaches every analyzer through the head policy and changes the policy hash', () => {
    const testConsole = { allow: [allowed] };

    expect(fieldOf(resolveHeadPolicy({ testConsole }), 'testConsole')).toEqual(testConsole);
    expect(resolveHeadPolicy({})).not.toHaveProperty('testConsole');
    expect(describeConfigOverrides({ testConsole })).toEqual([
      `testConsole: ${JSON.stringify(testConsole)}`,
    ]);
  });
});

describe('test-console analyzer and disable', () => {
  const analyzers = analyzersOf(configuredAnalyzers({}));

  it('is turned off by name', () => {
    const names = applyDisable(analyzers, { disable: ['test-console'] }).map(({ name }) => name);

    expect(names).toEqual(
      analyzers.map(({ name }) => name).filter((name) => name !== 'test-console'),
    );
  });

  it('drops test-console and crap when coverage is disabled', () => {
    const names = applyDisable(analyzers, { disable: ['coverage'] }).map(({ name }) => name);

    expect(names).toEqual(
      analyzers
        .map(({ name }) => name)
        .filter((name) => !['coverage', 'crap', 'test-console'].includes(name)),
    );
  });

  it('applies a config written before test-console existed', () => {
    const config = validateConfig({ disable: ['coverage', 'crap'] });

    const names = applyDisable(analyzers, config).map(({ name }) => name);

    expect(names).toEqual(
      analyzers
        .map(({ name }) => name)
        .filter((name) => !['coverage', 'crap', 'test-console'].includes(name)),
    );
    expect(describeDisableCascade(analyzers, config)).toEqual([
      'coverage is disabled, so test-console is off too',
    ]);
  });

  it('keeps test-console while coverage runs', () => {
    const names = applyDisable(analyzers, { disable: ['crap'] }).map(({ name }) => name);

    expect(names).toEqual(analyzers.map(({ name }) => name).filter((name) => name !== 'crap'));
  });

  it('still rejects an unknown name next to a cascading one', () => {
    expect(() => applyDisable(analyzers, { disable: ['coverage', 'nope'] })).toThrow(
      /"disable" names unknown analyzers: nope/,
    );
  });
});

describe('config keys the python preset shares', () => {
  it('names what python does not support and what it shares', () => {
    expect(() => validateConfig({ preset: 'python', react: {} })).toThrow(
      new Error(
        'nitpicker.config.json: "react" is not supported with "preset": "python": it describes the TypeScript source layout and ESLint rules, which the Python preset does not have. Not supported with python: exceptions, react, i18n, except exceptions for function-lines-limit, function-statements-limit, function-control-nesting-limit, function-parameters-limit, function-complexity-limit, crap-score-limit, crap-coverage-unknown, changed-branch-coverage, mutant-survived, mutant-nocoverage, file-lines-limit, line-length-limit, folder-files-limit, slow-test, committed-env-file, committed-private-key, committed-binary, large-file, committed-build-output, committed-minified-bundle, migration-order, migration-hardcoded-name, migration-changed, migration-not-null, persisted-enum-changed, test-mirrors-implementation, start-schema-push, foreign-key-index, field-limit-mismatch, musl-default-allocator, lint-check-suppressed-everywhere, pmd-xpath-rule-mistake, co-change, duplicate-definition, exported-name-collision, sibling-copy-edit, near-duplicate, decided-condition, duplicate-branch, result-slip, integer-slip, shorter-condition, shared-used-by-one-feature, feature-internal-import, shared-imports-feature, feature-cycle, foreign-feature-persistence, public-alternative-bypass, test-only-export, doc-comment-content, test-console-output, mutable-state-escape, context-threading, caller-protocol, protocol-contract, forwarding-chain, disjoint-consumer-groups, data-clump, repeated-policy-decision, foreign-state-decision, shallow-module, refused-member, folder-depth-limit, class-methods-limit, class-fields-limit, inheritance-depth-limit, unused-option. Shared by all presets: thresholds, exclude, legacyInventory',
      ),
    );
  });

  it('lifts test-console-output in the top-level exceptions, beside the file limits', () => {
    const exceptions = [
      { rule: 'line-length-limit', paths: ['src/urls.py'], reason: 'URL table' },
      { rule: 'test-console-output', paths: ['tests/legacy/**'], reason: 'Old client warns' },
    ];
    const testConsole = { allow: [{ contains: 'old client', reason: 'Vendored client' }] };

    expect(validateConfig({ preset: 'python', exceptions, testConsole })).toEqual({
      preset: 'python',
      exceptions,
      testConsole,
    });
    expect(() =>
      validateConfig({
        preset: 'python',
        exceptions: [
          { rule: 'test-console-output', paths: ['a'], reason: 'r' },
          { rule: 'T201', paths: ['a'], reason: 'r' },
        ],
      }),
    ).toThrow('"exceptions" is not supported with "preset": "python"');
  });
});
