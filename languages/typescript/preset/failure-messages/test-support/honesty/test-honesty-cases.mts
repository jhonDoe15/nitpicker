import type { CaseRow, FailureMessageCase } from '../typed/case-types.mts';
import { listOf } from '../../../../../../shared/values/readers.mts';
import * as typescriptParser from '@typescript-eslint/parser';
import { resolveLayout } from '../../../layout.mts';
import { strictTestConfigFor } from '../../../eslint-config/strict-tests.mts';
import { testHonestyConfigFor } from '../../../eslint-config/test-honesty/index.mts';

const layout = resolveLayout();
const config = [
  { languageOptions: { parser: typescriptParser } },
  ...strictTestConfigFor(layout),
  ...listOf(
    Reflect.apply(testHonestyConfigFor, undefined, [layout, { setupFiles: ['test/setup.ts'] }]),
  ),
];

function honestyCase([
  name,
  banned,
  allowed,
  filename = 'test/orders.test.ts',
]: CaseRow): FailureMessageCase {
  return { name: `test honesty: ${name}`, config, filename, banned, allowed };
}

const HONESTY_ROWS = [
  [
    'literal expect subject names the value under test',
    "it('x', () => { expect(true).toBe(true); });",
    'Pass the value the code under test returns',
  ],
  [
    'toBeDefined names toEqual',
    "it('x', () => { expect(load()).toBeDefined(); });",
    'Assert the value itself with `toBe` or `toEqual`',
  ],
  [
    'toBeDefined names nitpicker.config.json',
    "it('x', () => { expect(load()).toBeDefined(); });",
    '{"rule":"vitest/no-restricted-matchers","paths":["test/orders.test.ts"],"reason":"..."}',
  ],
  [
    'not.toBe(null) names toEqual',
    "it('x', () => { expect(load()).not.toBe(null); });",
    'Assert the value itself with `toBe` or `toEqual`, such as `expect(user).toEqual({ id: 1 })`',
  ],
  [
    'a length above zero names the exact length',
    "it('x', () => { expect(load().length).toBeGreaterThan(0); });",
    '`expect(rows).toHaveLength(3)`',
  ],
  [
    'assert.ok on a length names deepStrictEqual',
    "it('x', () => { assert.ok(load().length > 0); });",
    '`assert.deepStrictEqual(rows, [...])`',
  ],
  [
    'wildcard-only call arguments name the expected arguments',
    "it('x', () => { expect(spy).toHaveBeenCalledWith(expect.anything()); });",
    '`expect(spy).toHaveBeenCalledWith(orderId)`',
  ],
  [
    'bare toHaveBeenCalled names the expected arguments',
    "it('x', () => { expect(spy).toHaveBeenCalled(); });",
    'toHaveBeenCalledWith',
  ],
  [
    'toThrow without a message names the message',
    "it('x', () => { expect(run).toThrow(); });",
    'Add an error message',
  ],
  [
    'shared let names beforeEach',
    "let calls = 0;\nit('x', () => { calls += 1; });",
    'declare it without a value and set it in `beforeEach`',
  ],
  [
    'unrestored fake timers name useRealTimers',
    "it('x', () => { vi.useFakeTimers(); });",
    'afterEach(() => { vi.useRealTimers(); })',
  ],
  ['real clock names setSystemTime', "it('x', () => { run(Date.now()); });", 'vi.setSystemTime'],
  [
    'real network in a unit test names injecting the client',
    "it('x', async () => { await fetch('http://127.0.0.1:9'); });",
    'Inject the client and fake it',
    'src/main/features/a/a.test.ts',
  ],
  [
    'copied tests name it.each',
    [1, 2, 3]
      .map((n) => `it('t${String(n)}', () => { expect(run(${String(n)})).toBe(1); });`)
      .join('\n'),
    'give each case its own test with it.each',
  ],
  ['todo tests name writing the test', "it.todo('later');", 'write the test'],
  [
    'float equality names toBeCloseTo',
    "it('x', () => { expect(run()).toBe(0.1); });",
    '`toBeCloseTo(0.1)`',
  ],
  [
    'float equality names the exception route',
    "it('x', () => { expect(run()).toBe(0.1); });",
    '{"rule":"nitpicker/no-float-equality-in-tests","paths":["test/orders.test.ts"],"reason":"..."}',
  ],
  [
    'an unowned timer assertion names awaiting the callback',
    "it('x', () => { setTimeout(() => { expect(run()).toBe(1); }, 10); });",
    'Await a promise the callback resolves',
  ],
  [
    'an assertion in a loop names asserting the whole collection',
    "it('x', () => { for (const order of orders) { expect(order.paid).toBe(true); } });",
    'Assert the whole collection at once (`expect(orders).toEqual([...])`',
  ],
  [
    'an assertion in a loop names the parameterized test',
    "it('x', () => { orders.forEach((order) => { expect(order.paid).toBe(true); }); });",
    'parameterized test (`it.each`/`test.each`',
  ],
  [
    'an assertion in a loop names building data first',
    "it('x', () => { for (const order of orders) { expect(order.paid).toBe(true); } });",
    'use the loop only to build data before an unconditional assertion',
  ],
  [
    'an assertion in a loop over a literal table names it.each',
    "it('x', () => { for (const row of [[1, 2], [3, 4]]) { expect(add(row[0], row[0])).toBe(row[1]); } });",
    "`it.each([...])('name', (row) => { ... })`",
  ],
  [
    'subtests registered over a collection name the literal table',
    "import test from 'node:test';\ntest('x', async (t) => { for (const c of cases) { await t.test(c.name, () => { run(c); }); } });",
    'Register them from a literal, non-empty table',
  ],
  [
    'skipIf(true) names the platform condition',
    "it.skipIf(true)('x', () => {});",
    'process.platform',
  ],
  [
    'stryker access names testing behaviour only',
    "it('x', () => { run(globalThis.__stryker__); });",
    'Test the behaviour only',
  ],
  [
    'activeMutant access names testing behaviour only',
    "it('x', () => { run(harness.activeMutant); });",
    'Test the behaviour only',
  ],
  [
    'reading a global by a computed key names reading it by name',
    "it('x', () => { run(Reflect.get(globalThis, key)); });",
    'Read a global by its name (`globalThis.name`)',
  ],
  [
    'indexing a global by a variable names reading it by name',
    "it('x', () => { run(globalThis[key]); });",
    'Read a global by its name (`globalThis.name`)',
  ],
  [
    'an uncollected test file names the test suffix',
    "it('x', () => {});",
    'Rename it `*.test.ts`',
    'test/orders-check.ts',
  ],
  [
    'production import in a setup file names the tests that need it',
    "import { classify } from '../src/main/classify.js';\nclassify(1);",
    'Import ../src/main/classify.js in the tests that need it',
    'test/setup.ts',
  ],
  [
    'a test helper in production source names the test-support folder under the test root',
    'export const labels = [1, -1, 0];\n',
    'move it to a test-support/ folder there (test/test-support/)',
    'src/main/features/labels/testing/make-labels.ts',
  ],
  [
    'inline eslint disable in a test names the config exception',
    "/* eslint-disable */\nit('x', () => {});",
    '"rule":"nitpicker/no-comments"',
  ],
] as const;

export const testHonestyFailureMessageCases: FailureMessageCase[] = HONESTY_ROWS.map(honestyCase);
