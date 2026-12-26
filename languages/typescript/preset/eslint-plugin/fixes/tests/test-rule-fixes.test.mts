import { typescriptRuleTester } from '../../test-support/rule-tester.mts';

const tester = typescriptRuleTester();
const filename = '/repo/tests/unit/service.test.ts';
const retry = [{ messageId: 'retry' }];
const lines = (...parts: string[]) => parts.join('\n');

tester.run('no-test-retry fixes', {
  valid: [],
  invalid: [
    {
      filename,
      code: "it('runs', { retry: 2 }, () => {});",
      errors: retry,
      output: "it('runs', {}, () => {});",
    },
    {
      filename,
      code: "it('runs', { timeout: 5000, retries: 2 }, () => {});",
      errors: retry,
      output: "it('runs', { timeout: 5000 }, () => {});",
    },
    {
      filename,
      code: "it('runs', { retry: 2, timeout: 5000 }, () => {});",
      errors: retry,
      output: "it('runs', { timeout: 5000 }, () => {});",
    },
    {
      filename,
      code: 'vi.setConfig({ retry: 3 });',
      errors: retry,
      output: 'vi.setConfig({});',
    },
    {
      filename,
      code: lines('import { x } from "y";', 'jest.retryTimes(3);', 'x();'),
      errors: retry,
      output: lines('import { x } from "y";', 'x();'),
    },
    {
      filename,
      code: "describe('suite', function () { this.retries(2); });",
      errors: retry,
      output: "describe('suite', function () {  });",
    },
    {
      filename,
      code: "const options = { retry: 2 }; it('runs', options, () => {});",
      errors: retry,
      output: null,
    },
    {
      filename,
      code: "it('runs', { ...{ retry: 2 } }, () => {});",
      errors: retry,
      output: null,
    },
    {
      filename,
      code: "const attempts = jest.retryTimes(3);\nit('runs', () => {});",
      errors: retry,
      output: null,
    },
  ],
});

const raised = [{ messageId: 'raisedTimeout' }];
const dropped = (output: string) => [
  { messageId: 'raisedTimeout', suggestions: [{ messageId: 'dropTimeout', output }] },
];

tester.run('no-raised-test-timeout suggestions', {
  valid: [],
  invalid: [
    {
      filename,
      code: "it('runs', () => {}, 60_000);",
      errors: dropped("it('runs', () => {});"),
    },
    {
      filename,
      code: 'beforeAll(() => {}, 60_000);',
      errors: dropped('beforeAll(() => {});'),
    },
    {
      filename,
      code: "it('runs', { timeout: 60_000 }, () => {});",
      errors: dropped("it('runs', {}, () => {});"),
    },
    {
      filename,
      code: 'vi.setConfig({ testTimeout: 60_000, retry: 0 });',
      errors: dropped('vi.setConfig({ retry: 0 });'),
    },
    {
      filename,
      code: "const options = { timeout: 60_000 }; it('runs', options, () => {});",
      errors: raised,
    },
    {
      filename,
      code: "it('runs', 60_000, () => {});",
      errors: raised,
    },
  ],
});

tester.run('fake-timers-require-restore fixes', {
  valid: [],
  invalid: [
    {
      filename,
      code: lines(
        "import { afterEach, vi } from 'vitest';",
        "describe('suite', () => {",
        '  vi.useFakeTimers();',
        '});',
      ),
      errors: [{ messageId: 'unrestored' }],
      output: lines(
        "import { afterEach, vi } from 'vitest';",
        "describe('suite', () => {",
        '  vi.useFakeTimers();',
        '',
        '  afterEach(() => {',
        '    vi.useRealTimers();',
        '  });',
        '});',
      ),
    },
    {
      filename,
      options: [{ globals: true, envs: true }],
      code: lines(
        "import { afterEach, describe, vi } from 'vitest';",
        "describe('suite', () => {",
        "  it('runs', () => {",
        "    vi.stubEnv('MODE', 'test');",
        '  });',
        '});',
      ),
      errors: [{ messageId: 'unrestoredEnv' }],
      output: lines(
        "import { afterEach, describe, vi } from 'vitest';",
        "describe('suite', () => {",
        "  it('runs', () => {",
        "    vi.stubEnv('MODE', 'test');",
        '  });',
        '',
        '  afterEach(() => {',
        '    vi.unstubAllEnvs();',
        '  });',
        '});',
      ),
    },
    {
      filename,
      code: lines(
        "describe('suite', () => {",
        '  vi.useFakeTimers();',
        '  vi.useFakeTimers();',
        '});',
      ),
      errors: [{ messageId: 'unrestored' }, { messageId: 'unrestored' }],
      output: lines(
        "describe('suite', () => {",
        '  vi.useFakeTimers();',
        '',
        '  afterEach(() => {',
        '    vi.useRealTimers();',
        '  });',
        '  vi.useFakeTimers();',
        '});',
      ),
    },
    {
      filename,
      code: lines(
        "import { vi } from 'vitest';",
        "describe('suite', () => {",
        '  vi.useFakeTimers();',
        '});',
      ),
      errors: [{ messageId: 'unrestored' }],
      output: null,
    },
    {
      filename,
      code: 'function setup() { vi.useFakeTimers(); }',
      errors: [{ messageId: 'unrestored' }],
      output: null,
    },
  ],
});

const unpinned = [{ messageId: 'unpinnedTsconfig' }];

tester.run('test-tsconfig-pins-lib-and-types fixes', {
  valid: [],
  invalid: [
    {
      filename,
      code: 'JSON.stringify({ compilerOptions: { strict: true } });',
      errors: unpinned,
      output: "JSON.stringify({ compilerOptions: { strict: true, types: [], lib: ['ES2022'] } });",
    },
    {
      filename,
      code: 'JSON.stringify({ compilerOptions: { types: [] } });',
      errors: unpinned,
      output: "JSON.stringify({ compilerOptions: { types: [], lib: ['ES2022'] } });",
    },
    {
      filename,
      code: "JSON.stringify({ compilerOptions: { lib: ['ES2022'] } });",
      errors: unpinned,
      output: "JSON.stringify({ compilerOptions: { lib: ['ES2022'], types: [] } });",
    },
    {
      filename,
      code: 'JSON.stringify({ compilerOptions: {} });',
      errors: unpinned,
      output: "JSON.stringify({ compilerOptions: { types: [], lib: ['ES2022'] } });",
    },
    {
      filename,
      code: 'const options = { strict: true }; JSON.stringify({ compilerOptions: options });',
      errors: unpinned,
      output: null,
    },
  ],
});
