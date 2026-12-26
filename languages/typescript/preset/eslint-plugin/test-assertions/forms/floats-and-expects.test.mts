import { typescriptRuleTester } from '../../test-support/rule-tester.mts';

typescriptRuleTester().run('no-float-equality-in-tests outside assert', {
  valid: ['items.strict.equal(total, 0.3);', 'lib.equal(total, 0.3);'],
  invalid: [],
});

typescriptRuleTester().run('no-weak-assertion with computed names', {
  valid: [
    'expect(value)[matcher](null);',
    'expect(spy).toHaveBeenCalledWith(expect[kind](Number));',
  ],
  invalid: [],
});
