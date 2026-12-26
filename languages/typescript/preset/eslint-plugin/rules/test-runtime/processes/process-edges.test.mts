import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';

const tester = typescriptRuleTester();
const filename = '/repo/tests/integration/app.test.ts';

tester.run('integration-test-uses-approved-harness imports', {
  valid: [{ filename, code: "import { 'startApp' as boot } from './harness'; boot();" }],
  invalid: [
    {
      filename,
      code: "import startApp from './harness'; startApp();",
      errors: [{ messageId: 'missingHarness' }],
    },
  ],
});

tester.run('no-external-executables-in-unit-tests non-loads', {
  valid: ["import type { ChildProcess } from 'node:child_process';", "load('node:child_process');"],
  invalid: [],
});

const javascriptPolicy = {
  nitpickerTestTimeoutPolicy: {
    preset: 'javascript',
    tools: {
      tests: { timeouts: { languages: { javascript: { testDeclarationCeilingMs: 5000 } } } },
    },
  },
};
const IMPORT = "import { execSync } from 'node:child_process';";

tester.run('require-test-process-timeout edges', {
  valid: ["let cp = require('node:child_process'); cp = fake; cp.execSync('tool');"],
  invalid: [
    {
      code: `${IMPORT} execSync('tool');`,
      settings: javascriptPolicy,
      errors: [
        {
          messageId: 'missingTimeout',
          data: { method: 'execSync' },
          suggestions: [
            {
              messageId: 'addTimeout',
              data: { ms: '5000' },
              output: `${IMPORT} execSync('tool', { timeout: 5000 });`,
            },
          ],
        },
      ],
    },
  ],
});
