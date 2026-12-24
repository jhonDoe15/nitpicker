import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { rule as noProductionImportsInSetupFiles } from './no-production-imports-in-setup-files.mts';
import { rule as noRealTimeRandomOrNetwork } from './no-real-time-random-or-network.mts';
import { isCollected, rule as noUncollectedTests } from './no-uncollected-tests.mts';
import { typescriptRuleTester } from '../test-support/rule-tester.mts';

const tester = typescriptRuleTester();
const lines = (...parts: string[]) => parts.join('\n');
const setupFile = '/repo/test/setup.ts';

tester.run('no-production-imports-in-setup-files', noProductionImportsInSetupFiles, {
  valid: [
    { filename: setupFile, code: "import '@testing-library/jest-dom/vitest';" },
    { filename: setupFile, code: 'export const retries = 3;' },
    { filename: setupFile, code: "import { afterEach } from 'vitest'; afterEach(() => {});" },
    { filename: setupFile, code: "import { build } from './helpers/build.js';" },
    { filename: setupFile, code: "import { build } from '../src/main/feature.test.js';" },
    { filename: setupFile, code: "const loaded = await import('./helpers/db.js');" },
  ],
  invalid: [
    {
      filename: setupFile,
      code: "import { classify } from '../src/main/classify.js';",
      errors: [{ messageId: 'productionImport', data: { source: '../src/main/classify.js' } }],
    },
    {
      filename: setupFile,
      code: "export * from '../src/main/classify.js';",
      errors: [{ messageId: 'productionImport' }],
    },
    {
      filename: setupFile,
      code: "export { classify } from '../src/main/classify.js';",
      errors: [{ messageId: 'productionImport' }],
    },
    {
      filename: setupFile,
      code: "const { classify } = await import('../src/main/classify.js');",
      errors: [{ messageId: 'productionImport' }],
    },
    {
      filename: setupFile,
      code: "const classify = require('../src/main/classify.js');",
      errors: [{ messageId: 'productionImport' }],
    },
    {
      filename: '/repo/vitest.setup.ts',
      code: "import './src/boot.js';",
      errors: [{ messageId: 'productionImport' }],
    },
  ],
});

const unitOptions = [{ network: true }];

tester.run('no-real-time-random-or-network', noRealTimeRandomOrNetwork, {
  valid: [
    "it('x', () => { expect(new Date(0).getTime()).toBe(0); });",
    "it('x', () => { vi.useFakeTimers(); vi.setSystemTime(0); expect(Date.now()).toBe(0); });",
    "it('x', () => { vi.setSystemTime(new Date('2026-01-01')); expect(new Date().getFullYear()).toBe(2026); });",
    "it('x', () => { vi.spyOn(Math, 'random').mockReturnValue(0.5); expect(Math.random()).toBe(0.5); });",
    { code: "it('x', async () => { await fetch('http://127.0.0.1:9'); });" },
    {
      code: "import { fetch } from './client.js'; it('x', async () => { await fetch(1); });",
      options: unitOptions,
    },
    {
      code: "it('x', async () => { const fetch = vi.fn(); await fetch(1); });",
      options: unitOptions,
    },
    {
      code: "import { createServer } from 'node:http'; createServer(handler);",
      options: unitOptions,
    },
  ],
  invalid: [
    {
      code: "it('x', () => { const start = Date.now(); run(); expect(start).toBe(1); });",
      errors: [{ messageId: 'clock' }],
    },
    {
      code: "it('x', () => { expect(new Date().getFullYear()).toBe(2026); });",
      errors: [{ messageId: 'clock' }],
    },
    {
      code: "it('x', () => { expect(pick(Math.random())).toBe(1); });",
      errors: [{ messageId: 'random' }],
    },
    {
      code: "it('x', async () => { await fetch('http://127.0.0.1:9'); });",
      options: unitOptions,
      errors: [{ messageId: 'network' }],
    },
    {
      code: "import http from 'node:http'; it('x', () => { http.get('http://x'); });",
      options: unitOptions,
      errors: [{ messageId: 'network' }],
    },
    {
      code: "import { request as send } from 'https'; it('x', () => { send('https://x'); });",
      options: unitOptions,
      errors: [{ messageId: 'network' }],
    },
    {
      code: "import * as net from 'node:net'; it('x', () => { net.connect(80); });",
      options: unitOptions,
      errors: [{ messageId: 'network' }],
    },
    {
      code: "it('x', () => { const socket = new WebSocket('ws://x'); });",
      options: unitOptions,
      errors: [{ messageId: 'network' }],
    },
  ],
});

const helperFile = '/repo/test/helpers/orders-check.ts';

tester.run('no-uncollected-tests', noUncollectedTests, {
  valid: [
    { filename: '/repo/test/orders.test.ts', code: "it('x', () => {});" },
    { filename: '/repo/src/orders.spec.ts', code: "describe('x', () => { it('y', () => {}); });" },
    { filename: '/repo/test/orders.test-d.ts', code: "it('types', () => {});" },
    { filename: helperFile, code: 'export function build() { return 1; }' },
    {
      filename: helperFile,
      code: "export function sharedSuite() { describe('x', () => { it('y', () => {}); }); }",
    },
    { filename: helperFile, code: "import { it } from 'vitest'; const cases = [1];" },
  ],
  invalid: [
    { filename: helperFile, code: "it('ships', () => {});", errors: [{ messageId: 'neverRuns' }] },
    {
      filename: '/repo/test/orders-check.ts',
      code: lines("import { test } from 'vitest';", "test('a', () => {});", "test('b', () => {});"),
      errors: [{ messageId: 'neverRuns', line: 2 }],
    },
    {
      filename: '/repo/test/orders.tests.ts',
      code: "describe.skip('x', () => {});",
      errors: [{ messageId: 'neverRuns' }],
    },
    {
      filename: '/repo/test/orders.test.d.ts',
      code: "test.each([1])('x', () => {});",
      errors: [{ messageId: 'neverRuns' }],
    },
  ],
});

const nodeTestFile = '/repo/src/orders.spec.ts';

tester.run('no-uncollected-tests follows the runner', noUncollectedTests, {
  valid: [
    { filename: '/repo/test/orders.js', code: "it('x', () => {});", options: [{ runner: 'node' }] },
    {
      filename: '/repo/test/orders.js',
      code: "it('x', () => {});",
      options: [{ runner: 'mocha' }],
    },
    {
      filename: '/repo/src/__tests__/orders.ts',
      code: "it('x', () => {});",
      options: [{ runner: 'jest' }],
    },
  ],
  invalid: [
    {
      filename: nodeTestFile,
      code: "it('x', () => {});",
      options: [{ runner: 'node' }],
      errors: [
        {
          messageId: 'neverRuns',
          data: {
            collectIt:
              'Rename it `*.test.ts`, or name its folder in the patterns of the `node --test` script.',
          },
        },
      ],
    },
    {
      filename: '/repo/test/unit/orders.test.js',
      code: "it('x', () => {});",
      options: [{ runner: 'mocha' }],
      errors: [{ messageId: 'neverRuns' }],
    },
    {
      filename: '/repo/test/orders.test-d.ts',
      code: "it('types', () => {});",
      options: [{ runner: 'jest' }],
      errors: [{ messageId: 'neverRuns' }],
    },
  ],
});

const workspace = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-uncollected-')));
afterAll(() => {
  rmSync(workspace, { recursive: true, force: true });
});

function workspaceFile(relative: string, text = ''): string {
  const file = path.join(workspace, relative);
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, text);
  return file;
}

mkdirSync(path.join(workspace, '.git'));
workspaceFile('package.json', JSON.stringify({ workspaces: ['packages/*'] }));
workspaceFile('packages/lib/package.json', JSON.stringify({ name: 'lib' }));
workspaceFile(
  'packages/backstage-like/package.json',
  JSON.stringify({ scripts: { test: 'backstage-cli package test' } }),
);
workspaceFile('packages/icons/jest.config.mjs', 'export default {};');
workspaceFile('packages/icons/package.json', '{}');
workspaceFile('packages/web/playwright.config.ts', 'export default {};');
workspaceFile('packages/web/package.json', '{}');
const collectedIn = (relative: string, cwd = workspace, runner = 'mocha') =>
  isCollected({ options: [{ runner }], filename: workspaceFile(relative), cwd });

describe('no-uncollected-tests in a workspace', () => {
  it.each([
    [
      'a package whose test script runs a Jest wrapper',
      'packages/backstage-like/src/detect.test.ts',
    ],
    ['a package with its own Jest config', 'packages/icons/src/exports.spec.tsx'],
    ['a package with its own Playwright config', 'packages/web/tests/login.e2e.ts'],
  ])('counts %s as collected', (_name, relative) => {
    expect(collectedIn(relative)).toBe(true);
  });

  it.each([
    ['a file no pattern names', 'packages/lib/src/helpers.e2e-notes.ts'],
    ['an end-to-end name under a Jest package', 'packages/backstage-like/src/detect.e2e.ts'],
    ['a plain package without a runner', 'packages/lib/src/slug.test.ts'],
  ])('still reports %s', (_name, relative) => {
    expect(collectedIn(relative)).toBe(false);
  });

  it('follows runtime imports from a collected entry, including cycles', () => {
    workspaceFile(
      'test/index.test.ts',
      "import '../src/direct.js'; import type { T } from '../src/types.js';",
    );
    workspaceFile('src/direct.ts', "import './nested.js';");
    workspaceFile('src/nested.ts', "import './direct.js'; test('nested', () => {});");
    workspaceFile('src/types.ts', "export type T = string; test('types', () => {});");
    workspaceFile('src/orphan.ts', "import './nested.js'; test('orphan', () => {});");
    const collected = (file: string) =>
      isCollected({
        filename: path.join(workspace, 'src', file),
        cwd: workspace,
        options: [{ runner: 'node' }],
      });
    expect(collected('direct.ts')).toBe(true);
    expect(collected('nested.ts')).toBe(true);
    expect(collected('types.ts')).toBe(false);
    expect(collected('orphan.ts')).toBe(false);
  });

  it('matches runner globs against the path from the repository root too', () => {
    workspaceFile('test/fixtures-package/package.json', '{}');
    const outside = path.join(workspace, 'test/fixtures-package');
    expect(collectedIn('test/fixtures-package/unit.mjs', outside, 'node')).toBe(true);
    expect(collectedIn('packages/lib/unit.mjs', outside, 'node')).toBe(false);
  });

  it('reads no script runner from a repository root that has no manifest', () => {
    workspaceFile('bare/.git/HEAD', 'ref: refs/heads/main\n');
    const bare = path.join(workspace, 'bare');
    expect(collectedIn('bare/src/unit.test.js', bare, 'mocha')).toBe(false);
  });

  it('leaves the package being analysed to its own runner patterns', () => {
    expect(
      collectedIn('packages/icons/src/other.spec.tsx', path.join(workspace, 'packages/icons')),
    ).toBe(false);
  });
});

tester.run('no-real-time-random-or-network under every runner', noRealTimeRandomOrNetwork, {
  valid: [
    "it('x', () => { jest.useFakeTimers(); jest.setSystemTime(0); expect(Date.now()).toBe(0); });",
    "it('x', () => { vi.useFakeTimers({ ...base, [mode]: 1, [`m`]: 1, 'toFake': ['Date', , kind] }); expect(Date.now()).toBe(0); });",
    "import { mock } from 'node:test'; it('x', () => { mock.timers.enable({ apis: ['Date'] }); assert.equal(Date.now(), 0); });",
    "it('x', () => { const clock = sinon.useFakeTimers(); assert.equal(Date.now(), 0); clock.restore(); });",
    "import { mock } from 'node:test'; it('x', () => { mock.method(Math, 'random', () => 0.5); assert.equal(Math.random(), 0.5); });",
    "it('x', () => { sinon.stub(Math, 'random').returns(0.5); assert.equal(Math.random(), 0.5); });",
    "import { useFakeTimers } from 'sinon'; it('x', () => { const clock = useFakeTimers(0); assert.equal(Date.now(), 0); clock.restore(); });",
    "import { stub } from 'sinon'; it('x', () => { stub(Math, 'random').returns(0.5); assert.equal(Math.random(), 0.5); });",
    "const { install } = require('@sinonjs/fake-timers'); it('x', () => { install(); assert.equal(Date.now(), 0); });",
    "import FakeTimers from '@sinonjs/fake-timers'; it('x', () => { FakeTimers.withGlobal(globalThis).install(); assert.equal(Date.now(), 0); });",
    "import { mock } from 'node:test'; it('x', (t) => { t.mock.timers.setTime(5); assert.equal(Date.now(), 5); });",
  ],
  invalid: [
    {
      code: "it('x', () => { assert.equal(Date.now() > 0, true); });",
      options: [{ runner: 'node' }],
      errors: [
        {
          messageId: 'clock',
          data: { fakeClock: "`mock.timers.enable({ apis: ['Date'], now: ... })`" },
        },
      ],
    },
    {
      code: "it('x', () => { assert.equal(Math.random() < 1, true); });",
      options: [{ runner: 'mocha' }],
      errors: [{ messageId: 'random', data: { fixRandom: '`sinon.stub(Math, "random")`' } }],
    },
    {
      code: "it('x', () => { store.setTime(5); assert.equal(Date.now(), 5); });",
      options: [{ runner: 'node' }],
      errors: [{ messageId: 'clock' }],
    },
    {
      code: "import { mock } from 'node:test'; it('x', () => { mock.timers.enable({ apis: ['setTimeout'] }); assert.equal(Date.now(), 0); });",
      options: [{ runner: 'node' }],
      errors: [{ messageId: 'clock' }],
    },
    {
      code: "it('x', () => { vi.useFakeTimers({ toFake: ['setTimeout'] }); expect(Date.now()).toBe(0); });",
      errors: [{ messageId: 'clock' }],
    },
    {
      code: "it('x', () => { jest.useFakeTimers({ doNotFake: ['Date'] }); expect(Date.now()).toBe(0); });",
      options: [{ runner: 'jest' }],
      errors: [{ messageId: 'clock' }],
    },
  ],
});
