import { rule as noFloatEquality } from '../no-float-equality-in-tests.mts';
import { rule as noWeakAssertion } from '../weak-assertion/no-weak-assertion.mts';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';

typescriptRuleTester().run('no-float-equality-in-tests outside assert', noFloatEquality, {
  valid: ['items.strict.equal(total, 0.3);', 'lib.equal(total, 0.3);'],
  invalid: [],
});

typescriptRuleTester().run('no-weak-assertion with computed names', noWeakAssertion, {
  valid: [
    'expect(value)[matcher](null);',
    'expect(spy).toHaveBeenCalledWith(expect[kind](Number));',
  ],
  invalid: [],
});
