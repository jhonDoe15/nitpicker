import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { failureMessagesFor } from '../failure-messages/test-support/typed/lint-fixture.mts';
import { TEST_TIMEOUT_CEILING_MS } from '../eslint-plugin/rules/test-runtime/assertions/no-raised-test-timeout.mts';
import tseslint from 'typescript-eslint';
import { testTimeouts } from '../../adapters/test-runners/test-run.mts';
import { resolveLayout } from '../layout.mts';
import { defaultTestFiles } from '../test-runner/test-files/test-file-patterns.mts';
import { isTypescriptStrictRule } from '../strict-rules.mts';
import { strictPresetConfig } from './strict.mts';
import { strictTestConfigFor, strictTestHelperRules, strictTestRules } from './strict-tests.mts';
import { strictTestsConfig } from './test-support/strict-scopes.mts';

const raisedTimeout = "it('slow', () => {}, 60_000);";
const loopMessage =
  'for...of is the only loop; iterate the items with for...of, or give each case its own test with it.each.';
const forEachMessage = 'Use a for...of loop instead of forEach.';
const chainMessage =
  'Use async/await (with try/catch) instead of promise chains, and Promise.all with a limiter for concurrent work.' +
  ' An exception fits only when a framework or library requires it.';
const asMessage =
  'Do not assert with `as`. Narrow the value (a discriminated union check or a zod parse) or give it the correct type at its source. `as const` is allowed.';
const angleMessage =
  'Do not assert with `<Type>value`. Narrow the value (a discriminated union check or a zod parse) or give it the correct type at its source.';
const moduleLevelArgv = 'export const [root] = process.argv.slice(2);';

function messages(code: string, filename: string, config: readonly object[] = strictTestsConfig) {
  return failureMessagesFor({ config, filename, code });
}

describe('strict test rules', () => {
  it('requires subprocess deadlines in integration tests and their shared helpers', () => {
    const code = "import { spawnSync } from 'node:child_process'; spawnSync('tool', []);";
    const expected = [
      'Give spawnSync a positive subprocess timeout, such as { timeout: 10_000 }. A test runner timeout cannot interrupt a synchronous child process, so a stuck command can hang the suite. An exception fits only when this process must wait without a deadline.',
    ];
    expect(
      [
        'test/integration/build.test.ts',
        'tests/support/command.mjs',
        'src/__tests__/helper.js',
        'src/build/test-support/command.ts',
      ].map((file) => messages(code, file)),
    ).toEqual([expected, expected, expected, expected]);
    expect(messages(code, 'src/main/command.ts')).toEqual([
      'No matching configuration found for src/main/command.ts.',
    ]);
  });

  it('apply to test files under the test roots and next to sources', () => {
    const files = ['test/a.test.ts', 'tests/unit/a.spec.ts', 'src/a.test.ts'];
    expect(files.map((file) => messages(raisedTimeout, file))).toEqual(
      files.map(() => [
        'Keep the test timeout between 1 and 10000 ms for this test project. Make the test faster or configure its named project timeout in tools.tests.timeouts.',
      ]),
    );
    expect(messages(raisedTimeout, 'src/__tests__/helpers.ts')).toHaveLength(1);
  });

  it('do not apply to production code or excluded files', () => {
    expect(messages(raisedTimeout, 'src/main/service.ts')).toEqual([
      'No matching configuration found for src/main/service.ts.',
    ]);
    expect(messages(raisedTimeout, 'tests/node_modules/a.test.ts')).toEqual([
      'No matching configuration found for tests/node_modules/a.test.ts.',
    ]);
    expect(messages(raisedTimeout, 'tests/generated/a.test.ts')).toHaveLength(1);
  });

  it('hold helper and fixture scripts, not test files, to the main guard', () => {
    expect(messages(moduleLevelArgv, 'tests/fixtures/fake-cli.ts')).toEqual([
      'A test helper or fixture script may use process.argv only inside a main guard such as `if (import.meta.main)`. Export a function that takes the arguments and returns the exit code, and call it from the main guard, so tests can import it instead of spawning it.',
    ]);
    expect(messages(moduleLevelArgv, 'tests/helpers/cli.mjs')).toHaveLength(1);
    expect(messages(moduleLevelArgv, 'tests/cli.test.ts')).toEqual([]);
  });

  it.each([
    ['jest', '__tests__/cli.ts', 'tests/helpers/cli.ts'],
    ['node', 'test/cli-test.mjs', 'tests/helpers/cli.mjs'],
    ['mocha', 'test/cli.js', 'test/helpers/cli.js'],
  ])(
    'treat the files %s runs as test files, not helper scripts',
    (runner: string, testFile: string, helper: string) => {
      const layout = resolveLayout({}, [], { testFiles: defaultTestFiles(runner) });
      const config = [
        { languageOptions: { parser: tseslint.parser } },
        ...strictTestConfigFor(layout),
      ];

      expect(messages(moduleLevelArgv, testFile, config)).toEqual([]);
      expect(messages(moduleLevelArgv, helper, config)).toHaveLength(1);
    },
  );

  it.each([
    ['for(;;)', 'for (let index = 0; index < 3; index += 1) { run(index); }', loopMessage],
    ['for...in', 'for (const key in table) { run(key); }', loopMessage],
    ['while', 'while (more()) { step(); }', loopMessage],
    ['do...while', 'do { step(); } while (more());', loopMessage],
    ['forEach', 'cases.forEach(run);', forEachMessage],
    ['.then()', 'run().then(check);', chainMessage],
    ['.catch()', 'run().catch(check);', chainMessage],
    ['.finally()', 'run().finally(check);', chainMessage],
    ['as', 'export const name = lookup() as string;', asMessage],
    ['<Type>', 'export const name = <string>lookup();', angleMessage],
  ])('ban %s in test files and name the allowed form', (_name, code, message) => {
    const files = ['test/a.test.ts', 'src/a.spec.ts', 'tests/support/helpers.ts'];
    expect(files.map((file) => messages(code, file))).toEqual(files.map(() => [message]));
  });

  it('allow for...of, async/await and as const in test files', () => {
    const allowed = [
      'for (const item of items) { run(item); }',
      "it('x', async () => { await run(); });",
      "export const modes = ['a', 'b'] as const;",
    ];
    expect(allowed.map((code) => messages(code, 'test/a.test.ts'))).toEqual(allowed.map(() => []));
  });

  it('follow the layout test roots', () => {
    const layout = resolveLayout({ testRoots: ['spec'] });
    const config = [
      { languageOptions: fieldOf(strictTestsConfig[0], 'languageOptions') },
      ...strictTestConfigFor(layout),
    ];
    expect(messages(raisedTimeout, 'spec/a.test.ts', config)).toHaveLength(1);
    expect(messages(raisedTimeout, 'tests/a.test.ts', config)).toEqual([
      'No matching configuration found for tests/a.test.ts.',
    ]);
  });

  it('are part of the strict preset, so touched code is held to them', () => {
    const presetRules = strictPresetConfig(resolveLayout(), {}).flatMap((entry) =>
      Object.keys(entry.rules ?? {}),
    );
    const testRules = Object.keys({ ...strictTestRules, ...strictTestHelperRules });
    const sampled = [
      'nitpicker/hermetic-git-in-tests',
      'nitpicker/no-process-globals-outside-main-guard',
    ];
    expect(sampled.filter((rule) => testRules.includes(rule))).toEqual(sampled);
    expect(testRules.filter((rule) => !presetRules.includes(rule))).toEqual([]);
    expect(testRules.filter((rule) => !isTypescriptStrictRule(rule))).toEqual([]);
  });

  it('keeps declaration ceilings separate from resolved runtime deadlines', () => {
    expect(testTimeouts(undefined, {})['testDeclarationCeilingMs']).toBe(TEST_TIMEOUT_CEILING_MS);
    expect(testTimeouts(undefined, {}).testTimeoutMs).toBe(40_000);
  });
});
