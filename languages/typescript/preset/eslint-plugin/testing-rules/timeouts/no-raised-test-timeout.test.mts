import { rule as noRaisedTestTimeout } from '../../rules/test-runtime/assertions/no-raised-test-timeout.mts';
import { withoutFixes } from '../../../eslint-config/rule-hints.mts';
import { typescriptRuleTester, ruleModule } from '../../test-support/rule-tester.mts';

const ruleTester = typescriptRuleTester();

const testFile = '/repo/tests/repository.test.ts';
const lines = (...parts: string[]) => parts.join('\n');
ruleTester.run('no-raised-test-timeout', withoutFixes(ruleModule(noRaisedTestTimeout)), {
  valid: [
    {
      filename: testFile,
      code: "it('JVM build in JS test', () => {}, 120_000); beforeAll(() => {}, 180_000);",
      settings: {
        nitpickerTestTimeoutPolicy: {
          tools: {
            tests: {
              timeouts: {
                languages: {
                  java: { testDeclarationCeilingMs: 120_000, hookDeclarationCeilingMs: 180_000 },
                },
                projects: { jvm: { language: 'java', include: ['**/tests/*.test.ts'] } },
              },
            },
          },
        },
      },
    },
    {
      filename: '/repo/tests/flow.e2e.test.ts',
      code: "it('real build', () => {}, 180_000); beforeAll(() => {}, 300_000);",
    },
    {
      filename: '/repo/tests/store.integration.spec.ts',
      code: "it('real build', () => {}, 120_000); vi.setConfig({ hookTimeout: 200_000 });",
    },
    { filename: testFile, code: "it('runs', () => {});" },
    { filename: testFile, code: "it('runs', () => {}, 10_000);" },
    { filename: testFile, code: "const LIMIT = 5 * 1000; test('runs', async () => {}, LIMIT);" },
    { filename: testFile, code: "it('retries', { retry: 2 }, () => {});" },
    { filename: testFile, code: "it.each([1, 2])('case %s', () => {}, 2000);" },
    { filename: testFile, code: 'beforeAll(() => setup(), 10_000);' },
    { filename: testFile, code: "describe('suite', () => { it('runs', () => {}); });" },
    { filename: testFile, code: 'setTimeout(() => done(), 60_000);' },
    {
      filename: testFile,
      code: 'vi.setConfig({ testTimeout: 5000, sequence: { shuffle: true } });',
    },
    ...[
      "it('long build', () => {}, 60_000);",
      'beforeAll(() => setup(), 90_000);',
      'vi.setConfig({ testTimeout: 60_000, hookTimeout: 90_000 });',
    ].map((code) => ({
      filename: testFile,
      code,
      settings: {
        nitpickerTestTimeoutPolicy: {
          tools: {
            tests: {
              timeouts: {
                defaults: { testDeclarationCeilingMs: 60_000, hookDeclarationCeilingMs: 90_000 },
              },
            },
          },
        },
      },
    })),
  ],
  invalid: [
    {
      filename: '/repo/tests/flow.e2e.test.ts',
      code: "it('too long', () => {}, 180_001); beforeAll(() => {}, 300_001);",
      errors: [
        { messageId: 'raisedTimeout', data: { ceiling: '180000', kind: 'test' } },
        { messageId: 'raisedTimeout', data: { ceiling: '300000', kind: 'hook' } },
      ],
    },
    {
      filename: '/repo/tests/flow.test.ts',
      code: "it('unit tests keep the unit ceiling', () => {}, 20_000);",
      errors: [{ messageId: 'raisedTimeout', data: { ceiling: '10000', kind: 'test' } }],
    },
    ...["it('disabled', () => {}, 0);", 'beforeAll(() => {}, -1);'].map((code) => ({
      filename: testFile,
      code,
      errors: [{ messageId: 'raisedTimeout' }],
    })),
    {
      filename: testFile,
      code: "it('too long', () => {}, 60_001); beforeAll(() => {}, 90_001);",
      settings: {
        nitpickerTestTimeoutPolicy: {
          tools: {
            tests: {
              timeouts: {
                defaults: { testDeclarationCeilingMs: 60_000, hookDeclarationCeilingMs: 90_000 },
              },
            },
          },
        },
      },
      errors: [
        { messageId: 'raisedTimeout', data: { ceiling: '60000', kind: 'test' } },
        { messageId: 'raisedTimeout', data: { ceiling: '90000', kind: 'hook' } },
      ],
    },
    {
      filename: '/repo/tests/strict-clean.test.ts',
      code: lines(
        'const FIXTURE_TIMEOUT_MS = 300_000;',
        "it('passes --all', () => { run(); }, FIXTURE_TIMEOUT_MS);",
      ),
      errors: [{ messageId: 'raisedTimeout', line: 2 }],
    },
    {
      filename: '/repo/tests/eslint-diff-policy.test.ts',
      code: lines(
        "it('compares', () => {}, 60_000);",
        "it('compares typed', async () => {}, 120_000);",
      ),
      errors: [{ messageId: 'raisedTimeout' }, { messageId: 'raisedTimeout' }],
    },
    {
      filename: testFile,
      code: lines(
        "it('object form', { timeout: 60_000 }, () => {});",
        "describe('suite', { timeout: 20_000 }, () => {});",
        'beforeAll(async () => setup(), 5 * 60 * 1000);',
        'vi.setConfig({ testTimeout: 30_000, hookTimeout: 30_000 });',
        "it.concurrent('fast?', async () => {}, 11_000);",
      ),
      errors: [
        { messageId: 'raisedTimeout', line: 1 },
        { messageId: 'raisedTimeout', line: 2 },
        { messageId: 'raisedTimeout', line: 3 },
        { messageId: 'raisedTimeout', line: 4 },
        { messageId: 'raisedTimeout', line: 4 },
        { messageId: 'raisedTimeout', line: 5 },
      ],
    },
    {
      filename: testFile,
      code: "it('computed', () => {}, Number(process.env.SLOW_TIMEOUT));",
      errors: [{ messageId: 'unknownTimeout' }],
    },
  ],
});

ruleTester.run(
  'no-raised-test-timeout on a local helper named like a hook',
  withoutFixes(ruleModule(noRaisedTestTimeout)),
  {
    valid: [
      "function before(source, anchor, text) { return source; } before(code, 'a', 'b');",
      "const after = (source, text) => source + text; const moved = after(code, 'b');",
    ].map((code) => ({ filename: testFile, code })),
    invalid: [
      'before(async () => setup(), 60_000);',
      "import { beforeEach } from 'vitest'; beforeEach(async () => setup(), 60_000);",
      "const { before } = require('node:test'); before(async () => setup(), 60_000);",
    ].map((code) => ({ filename: testFile, code, errors: [{ messageId: 'raisedTimeout' }] })),
  },
);
