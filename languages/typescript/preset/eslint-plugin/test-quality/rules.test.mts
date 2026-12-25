import { rule as fakeTimersRequireRestore } from './fake-timers-require-restore.mts';
import { rule as noCopyPastedTests } from './no-copy-pasted-tests.mts';
import { rule as noSharedTestState } from './no-shared-test-state.mts';
import { withoutFixes } from '../../eslint-config/rule-hints.mts';
import { ruleModule, typescriptRuleTester } from '../test-support/rule-tester.mts';

const tester = typescriptRuleTester();
const lines = (...parts: string[]) => parts.join('\n');
const EACH_CASE = 'give each case its own test with it.each';

tester.run('no-shared-test-state', noSharedTestState, {
  valid: [
    "registry[name]('./session', () => ({}));",
    'const limit = 3;',
    'var legacy = 3;',
    'let handle; beforeEach(() => { handle = open(); });',
    'class Suite { run() { registry.#reset(); } #reset() {} }',
    "it('counts', () => { let calls = 0; run(() => { calls += 1; }); expect(calls).toBe(1); });",
    "describe('x', () => { let handle; beforeEach(() => { handle = open(); }); it('a', () => {}); });",
    "describe('x', () => { it('a', () => { let total = 0; expect(total).toBe(0); }); });",
    'for (let index = 0; index < 3; index += 1) { run(index); }',
    "describe('x', () => { if (flag) { let inner = 1; run(inner); } });",
    "let mockUser = { id: 'u1' }; beforeEach(() => { mockUser = { id: 'u1' }; }); it('a', () => {});",
    "describe('x', () => { let seen = []; afterEach(() => { seen = []; }); it('a', () => { seen.push(1); }); });",
    "let mockUser = { id: 'u1' }; jest.mock('./session', () => ({ useUser: () => mockUser }));",
    "let mockFlag = true; vi.mock('./flags', () => ({ enabled: () => mockFlag }));",
    "let calls = 0; test.beforeEach(() => { calls = 0; }); test('a', () => { calls += 1; });",
  ],
  invalid: [
    {
      code: "let attempts = 0; it('a', () => { attempts += 1; });",
      errors: [{ messageId: 'sharedState', data: { name: 'attempts' } }],
    },
    {
      code: 'export let counter = 0;',
      errors: [{ messageId: 'sharedState', data: { name: 'counter' } }],
    },
    {
      code: "describe('x', () => { let calls = 0; it('a', () => { calls += 1; }); });",
      errors: [{ messageId: 'sharedState', data: { name: 'calls' } }],
    },
    {
      code: "describe.skip('x', () => { let calls = 0; });",
      errors: [{ messageId: 'sharedState', data: { name: 'calls' } }],
    },
    {
      code: 'let first = 1, second;',
      errors: [{ messageId: 'sharedState', data: { name: 'first' } }],
    },
    {
      code: "let counter = 0; beforeAll(() => { counter = 0; }); it('a', () => { counter += 1; });",
      errors: [{ messageId: 'sharedState', data: { name: 'counter' } }],
    },
    {
      code: "let seen = []; beforeEach(() => { other = []; }); it('a', () => { seen.push(1); });",
      errors: [{ messageId: 'sharedState', data: { name: 'seen' } }],
    },
    {
      code: "let runs = 0; beforeEach(() => { runs += 1; }); it('a', () => { expect(runs).toBe(1); });",
      errors: [{ messageId: 'sharedState', data: { name: 'runs' } }],
    },
    {
      code: "let seen = []; vi.mock('./x', () => ({ seen: 1, list: other.seen }));",
      errors: [{ messageId: 'sharedState', data: { name: 'seen' } }],
    },
  ],
});

const copies = (
  count: number,
  body: (index: number) => string = (index) =>
    `expect(total(${String(index)})).toBe(${String(index * 2)});`,
) =>
  Array.from(
    { length: count },
    (_, index) => `it('case ${String(index)}', () => { ${body(index)} });`,
  ).join('\n');

tester.run('no-copy-pasted-tests', noCopyPastedTests, {
  valid: [
    copies(2),
    "it.each([[1, 2], [2, 4], [3, 6]])('doubles %s', (input, expected) => { expect(total(input)).toBe(expected); });",
    lines(
      "it('a', () => { expect(total(1)).toBe(2); });",
      "it('b', () => { expect(total(1)).toEqual(2); });",
      "it('c', () => { expect(other(1)).toBe(2); });",
    ),
    lines(
      "it('a', () => { expect(total(1)).toBe(2); });",
      "it('b', () => { expect(total(1)).toBe(2); expect(total(2)).toBe(4); });",
      "it('c', async () => { expect(total(1)).toBe(2); });",
    ),
    lines(
      "describe('a', () => { it('x', () => { expect(total(1)).toBe(2); }); });",
      "describe('b', () => { it('x', () => { expect(total(1)).toBe(2); }); });",
      "describe('c', () => { it('x', () => { expect(total(1)).toBe(2); }); });",
    ),
  ],
  invalid: [
    {
      code: copies(3),
      errors: [{ messageId: 'copiedTest', data: { count: '2', eachCase: EACH_CASE }, line: 3 }],
    },
    {
      code: copies(5),
      errors: [
        { messageId: 'copiedTest', data: { count: '4', eachCase: EACH_CASE }, line: 3 },
        { messageId: 'copiedTest', data: { count: '4', eachCase: EACH_CASE }, line: 4 },
        { messageId: 'copiedTest', data: { count: '4', eachCase: EACH_CASE }, line: 5 },
      ],
    },
    {
      code: `describe('x', () => {\n${copies(3)}\n});`,
      errors: [{ messageId: 'copiedTest', data: { count: '2', eachCase: EACH_CASE }, line: 4 }],
    },
    {
      code: lines(
        "test('a', () => { expect(`id-${make('a')}`).toBe('x'); });",
        "test('b', () => { expect(`id-${make('b')}`).toBe('y'); });",
        "test('c', () => { expect(`id-${make('c')}`).toBe('z'); });",
      ),
      errors: [{ messageId: 'copiedTest', data: { count: '2', eachCase: EACH_CASE } }],
    },
  ],
});

tester.run('fake-timers-require-restore', withoutFixes(ruleModule(fakeTimersRequireRestore)), {
  valid: [
    "it('real', () => { run(); });",
    "afterEach(() => { vi.useRealTimers(); }); it('fake', () => { vi.useFakeTimers(); });",
    'beforeEach(() => { vi.useFakeTimers(); }); afterEach(() => vi.useRealTimers());',
    'afterAll(() => { vi.useRealTimers(); }); beforeAll(() => { vi.useFakeTimers(); });',
    "it('fake', () => { vi.useFakeTimers(); try { run(); } finally { vi.useRealTimers(); } });",
    "import { vi as mocks } from 'vitest'; afterEach(() => mocks.useRealTimers()); mocks.useFakeTimers();",
    "describe('x', () => { afterEach(() => { vi.useRealTimers(); }); it('a', () => { vi.useFakeTimers(); }); });",
    "afterEach(vi.useRealTimers); it('a', () => { vi.useFakeTimers(); });",
    "it('a', ({ onTestFinished }) => { vi.useFakeTimers(); onTestFinished(() => vi.useRealTimers()); });",
    "it('a', () => { vi.stubGlobal('fetch', run); vi.stubEnv('MODE', 'x'); });",
    {
      code: "afterEach(vi.unstubAllGlobals); afterEach(() => { vi.unstubAllEnvs(); }); it('a', () => { vi.stubGlobal('fetch', run); vi.stubEnv('MODE', 'x'); });",
      options: [{ globals: true, envs: true }],
    },
    {
      code: "beforeEach(() => { vi.unstubAllEnvs(); }); it('uses a stub', () => { vi.stubEnv('MODE', 'x'); });",
      options: [{ globals: true, envs: true }],
    },
    {
      code: "describe('x', () => { beforeEach(vi.unstubAllGlobals); it('a', () => { vi.stubGlobal('fetch', run); }); });",
      options: [{ globals: true, envs: true }],
    },
    {
      code: "test('a', (t) => { vi.stubEnv('MODE', 'x'); t.after(() => vi.unstubAllEnvs()); });",
      options: [{ globals: true, envs: true }],
    },
    "vi.useFakeTimers(); it('a', () => { vi.advanceTimersByTime(10); });",
    "beforeEach(() => { vi.useRealTimers(); }); it('a', () => { vi.useFakeTimers(); });",
  ],
  invalid: [
    {
      code: "it('fake', () => { vi.useFakeTimers(); run(); });",
      errors: [{ messageId: 'unrestored' }],
    },
    {
      code: "it('fake', () => { vi.useFakeTimers(); run(); vi.useRealTimers(); });",
      errors: [{ messageId: 'unrestored' }],
    },
    {
      code: "beforeEach(() => { vi.useFakeTimers(); }); it('a', () => {}); it('b', () => { vi.useFakeTimers(); });",
      errors: [{ messageId: 'unrestored' }, { messageId: 'unrestored' }],
    },
    {
      code: "import { vi } from 'vitest'; it('a', () => { try { vi.useRealTimers(); } finally { run(); } vi.useFakeTimers(); });",
      errors: [{ messageId: 'unrestored' }],
    },
    {
      code: lines(
        "import userEvent from '@testing-library/user-event';",
        "it('clicks', async () => { vi.useFakeTimers(); await userEvent.setup().click(button); });",
      ),
      errors: [{ messageId: 'unrestoredWithUserEvent' }],
    },
    {
      code: "it('a', () => { vi.stubGlobal('fetch', run); vi.stubEnv('MODE', 'x'); vi.useRealTimers(); });",
      options: [{ globals: true, envs: true }],
      errors: [{ messageId: 'unrestoredGlobal' }, { messageId: 'unrestoredEnv' }],
    },
    {
      code: "it('a', () => { vi.stubGlobal('fetch', run); vi.stubEnv('MODE', 'x'); });",
      options: [{ globals: false, envs: true }],
      errors: [{ messageId: 'unrestoredEnv' }],
    },
    {
      code: "beforeEach(() => { vi.unstubAllGlobals(); }); it('a', () => { vi.stubEnv('MODE', 'x'); });",
      options: [{ globals: true, envs: true }],
      errors: [{ messageId: 'unrestoredEnv' }],
    },
  ],
});

tester.run('no-copy-pasted-tests names the table form of the runner', noCopyPastedTests, {
  valid: [],
  invalid: [
    {
      code: lines(
        "it('a', () => { assert.equal(add(1), 2); });",
        "it('b', () => { assert.equal(add(2), 3); });",
        "it('c', () => { assert.equal(add(3), 4); });",
      ),
      options: [{ runner: 'node' }],
      errors: [
        {
          messageId: 'copiedTest',
          data: {
            count: '2',
            eachCase:
              'give each case its own test: `for (const testCase of cases) { it(testCase.name, () => { ... }); }`',
          },
        },
      ],
    },
  ],
});

tester.run('fake-timers-require-restore under every runner', fakeTimersRequireRestore, {
  valid: [
    "afterEach(() => { jest.useRealTimers(); }); it('a', () => { jest.useFakeTimers(); });",
    "import { jest } from '@jest/globals'; afterAll(() => jest.useRealTimers()); jest.useFakeTimers();",
    "import { mock } from 'node:test'; afterEach(() => { mock.timers.reset(); }); it('a', () => { mock.timers.enable(); });",
    "import { mock } from 'node:test'; after(() => mock.reset()); before(() => { mock.timers.enable(); });",
    "test('a', (t) => { t.mock.timers.enable({ apis: ['Date'] }); });",
    'let clock; beforeEach(() => { clock = sinon.useFakeTimers(); }); afterEach(() => { clock.restore(); });',
    "import sinon from 'sinon'; afterEach(() => sinon.restore()); it('a', () => { sinon.useFakeTimers(); });",
    "import FakeTimers from '@sinonjs/fake-timers'; let clock; beforeEach(() => { clock = FakeTimers.install(); }); afterEach(() => clock.uninstall());",
    "it('a', () => { jest.useFakeTimers(); try { run(); } finally { jest.useRealTimers(); } });",
    'export const mochaHooks = { beforeEach() { this.clock = sinon.useFakeTimers(); }, afterEach() { this.clock.restore(); } };',
    "import { useFakeTimers } from 'sinon'; let clock; beforeEach(() => { clock = useFakeTimers(); }); afterEach(() => clock.restore());",
    "jest.useFakeTimers(); it('a', () => { jest.advanceTimersByTime(10); });",
    "import { jest } from '@jest/globals'; jest.useFakeTimers({ now: 0 });",
  ],
  invalid: [
    {
      code: "import { useFakeTimers } from 'sinon'; beforeEach(() => { useFakeTimers(); });",
      errors: [{ messageId: 'unrestored' }],
    },
    {
      code: "import sinon from 'sinon'; sinon.useFakeTimers();",
      errors: [{ messageId: 'unrestored' }],
    },
    {
      code: "import { mock } from 'node:test'; mock.timers.enable();",
      errors: [{ messageId: 'unrestored' }],
    },
    {
      code: "import test from 'node:test'; test('a', () => { test.mock.timers.enable(); });",
      errors: [{ messageId: 'unrestored' }],
    },
    {
      code: "import * as nt from 'node:test'; nt.it('a', () => { nt.mock.timers.enable(); });",
      errors: [{ messageId: 'unrestored' }],
    },
    {
      code: "it('a', () => { jest.useFakeTimers(); run(); });",
      errors: [
        {
          messageId: 'unrestored',
          data: { restore: '`afterEach(() => { jest.useRealTimers(); });`' },
        },
      ],
    },
    {
      code: "import { mock } from 'node:test'; afterEach(() => { mock.restoreAll(); }); it('a', () => { mock.timers.enable(); });",
      errors: [{ messageId: 'unrestored' }],
    },
    {
      code: "import sinon from 'sinon'; it('a', () => { const clock = sinon.useFakeTimers(); clock.tick(10); });",
      errors: [{ messageId: 'unrestored' }],
    },
    {
      code: "afterEach(() => { vi.useRealTimers(); }); it('a', () => { jest.useFakeTimers(); });",
      errors: [{ messageId: 'unrestored' }],
    },
    {
      code: lines(
        "import userEvent from '@testing-library/user-event';",
        "it('clicks', async () => { jest.useFakeTimers(); await userEvent.setup().click(button); });",
      ),
      errors: [
        {
          messageId: 'unrestoredWithUserEvent',
          data: {
            restore: '`afterEach(() => { jest.useRealTimers(); });`',
            advance: 'jest.advanceTimersByTime',
          },
        },
      ],
    },
  ],
});
