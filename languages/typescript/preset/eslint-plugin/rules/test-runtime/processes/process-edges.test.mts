import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule as approvedHarness } from './integration-test-uses-approved-harness.mts';
import { rule as noExternalExecutables } from './no-external-executables-in-unit-tests.mts';
import { rule as processTimeout } from './timeouts/require-test-process-timeout.mts';

const tester = typescriptRuleTester();
const filename = '/repo/tests/integration/app.test.ts';

tester.run('integration-test-uses-approved-harness imports', approvedHarness, {
  valid: [{ filename, code: "import { 'startApp' as boot } from './harness'; boot();" }],
  invalid: [
    {
      filename,
      code: "import startApp from './harness'; startApp();",
      errors: [{ messageId: 'missingHarness' }],
    },
  ],
});

tester.run('no-external-executables-in-unit-tests non-loads', noExternalExecutables, {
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

tester.run('require-test-process-timeout edges', processTimeout, {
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
