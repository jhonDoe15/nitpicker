import { rule } from '../no-switched-off-tests.mts';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';

typescriptRuleTester().run('no-switched-off-tests with computed, quoted and private names', rule, {
  valid: [
    "test('x', ({ [a + b]: skip }) => { skip(); });",
    "test('x', { [a + b]: true }, () => {});",
    "test('x', () => { pause(); });",
    "test('x', (t) => { other.skip(); });",
    "test('x', (t) => { let done; t.run(); });",
    "test('x', { 'timeout': 1 }, () => {});",
  ],
  invalid: [
    { code: "test('x', { 'skip': true }, () => {});", errors: [{ messageId: 'fixedOption' }] },
    {
      code: "test('x', (t) => { t.skip(); });",
      errors: [{ messageId: 'unconditionalSkip' }],
    },
  ],
});
