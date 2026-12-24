import { COPY_PASTED_TESTS } from '../../../catalog/rules/ids/test-rule-ids.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import type { RuleHint } from '../hint-types.mts';

export const COPY_PASTED_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [COPY_PASTED_TESTS],
    describe: (subject: string): string => {
      const [name, ...rest] = subject.split(':');
      const count = rest.join(':') || '<count>';
      return `Test \`${String(name)}\` repeats the body of ${count} others and differs only in its literals`;
    },
    allowed:
      'Put the cases in one table: `@pytest.mark.parametrize("price, total", [(10, 12), (20, 24)])` over one test function, or a loop of `with self.subTest(price=price):` in a `unittest.TestCase`. A test whose copies differ in a call is not a copy.',
  },
];
