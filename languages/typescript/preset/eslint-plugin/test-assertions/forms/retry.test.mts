import { rule } from '../no-test-retry.mts';
import { withoutFixes } from '../../../eslint-config/rule-hints.mts';
import { ruleModule, typescriptRuleTester } from '../../test-support/rule-tester.mts';

const filename = '/repo/tests/unit/service.test.ts';

typescriptRuleTester().run('no-test-retry options', withoutFixes(ruleModule(rule)), {
  valid: [
    { filename, code: 'vi.setConfig();' },
    { filename, code: "it('runs', { [a + b]: 2 }, () => {});" },
  ],
  invalid: [
    {
      filename,
      code: "it('runs', { retry: { ...extra, count: 2 } }, () => {});",
      errors: [{ messageId: 'retry' }],
    },
  ],
});
