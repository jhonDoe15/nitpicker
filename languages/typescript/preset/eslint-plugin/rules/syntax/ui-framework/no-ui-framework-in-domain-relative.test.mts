import { Linter } from 'eslint';
import { expect, it } from 'vitest';
import { ruleModule } from '../../../test-support/rule-tester.mts';
import { rule } from '../no-ui-framework-in-domain.mts';

const FRAMEWORK_RULE = 'nitpicker/no-ui-framework-in-domain';

function reportedIn(code: string): (string | undefined)[] {
  const config: Linter.Config = {
    plugins: { nitpicker: { rules: { 'no-ui-framework-in-domain': ruleModule(rule) } } },
    rules: { [FRAMEWORK_RULE]: 'error' },
  };
  return new Linter()
    .verify(code, config, { filename: 'domain/total.js' })
    .map(({ messageId }) => messageId);
}

it('checks only the direct imports of a file without an absolute path', () => {
  expect(reportedIn("import 'react';\nimport '../../shared/bridge';\n")).toEqual(['uiFramework']);
});
