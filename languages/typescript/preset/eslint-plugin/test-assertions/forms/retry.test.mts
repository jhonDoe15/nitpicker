import { typescriptRuleTester } from '../../test-support/rule-tester.mts';

const filename = '/repo/tests/unit/service.test.ts';

typescriptRuleTester().runWithoutFixes('no-test-retry options', {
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
