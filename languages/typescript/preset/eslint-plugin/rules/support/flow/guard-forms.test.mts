import { cases, typescriptRuleTester } from '../../../test-support/rule-tester.mts';

typescriptRuleTester().run('no-negative-count with values it cannot trace', {
  valid: cases([
    'const line = "-".repeat(columns);',
    'for (const gap of gaps) { line += " ".repeat(gap); }',
    'function pad(gap) { return " ".repeat(gap); }',
  ]),
  invalid: [],
});
