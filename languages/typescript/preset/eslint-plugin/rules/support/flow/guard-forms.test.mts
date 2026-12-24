import { cases, typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule as noNegativeCount } from '../../counts/no-negative-count.mts';

typescriptRuleTester().run('no-negative-count with values it cannot trace', noNegativeCount, {
  valid: cases([
    'const line = "-".repeat(columns);',
    'for (const gap of gaps) { line += " ".repeat(gap); }',
    'function pad(gap) { return " ".repeat(gap); }',
  ]),
  invalid: [],
});
