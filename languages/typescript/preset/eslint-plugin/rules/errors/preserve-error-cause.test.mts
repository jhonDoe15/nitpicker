import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './preserve-error-cause.mts';

const tester = typescriptRuleTester();
const caught = (body: string) => `try { run(); } catch (error) { ${body} }`;

tester.run('preserve-error-cause on unusual constructors and option keys', rule, {
  valid: [
    caught("throw new Error('failed', { 'cause': error });"),
    caught("throw new (pickError())('failed');"),
  ],
  invalid: [
    ...["'reason': error", '1: error'].map((option) => ({
      code: caught(`throw new Error('failed', { ${option} });`),
      output: caught(`throw new Error('failed', { ${option}, cause: error });`),
      errors: [{ messageId: 'lostCause' }],
    })),
    {
      code: caught("throw new Error('failed', { [keyName()]: error });"),
      output: null,
      errors: [{ messageId: 'lostCause' }],
    },
  ],
});
