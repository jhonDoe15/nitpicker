import path from 'node:path';
import { scratchTrees } from '../../../../../../../shared/test-support/scratch-trees.mts';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../no-ui-framework-in-domain.mts';

const root = scratchTrees('nitpicker-ui-framework-rule-')({
  'src/main/shared/ui/toggle.ts': "import { useState } from 'react';\nexport const t = useState;\n",
  'src/main/shared/format.ts': "export { t } from './ui/toggle';\n",
  'src/main/shared/plain.ts': 'export const plain = 1;\n',
});

const filename = path.join(root, 'src/main/features/a/domain/total.ts');
const jsxFilename = path.join(root, 'src/main/features/a/domain/total.tsx');
const SHARED_FORMAT = '../../../shared/format';

function reported(code: string, messageId: string, data?: Record<string, string>) {
  return { filename, code, errors: [{ messageId, ...(data === undefined ? {} : { data }) }] };
}

typescriptRuleTester({ ecmaFeatures: { jsx: true } }).run('no-ui-framework-in-domain', rule, {
  valid: [
    { filename, code: "import { plain } from '../../../shared/plain';" },
    { filename, code: "import { local } from './local';" },
    { filename, code: 'import Alias = Namespace.Member;' },
    { filename, code: 'run();' },
    { filename: 'domain/total.ts', code: "import { local } from './local';" },
    { filename: jsxFilename, code: 'const parts = [1];' },
  ],
  invalid: [
    reported("import { useState } from 'react';", 'uiFramework', { source: 'react' }),
    reported("export * from 'react';", 'uiFramework', { source: 'react' }),
    reported(`import { t } from '${SHARED_FORMAT}';`, 'uiFrameworkThroughShared', {
      framework: 'react',
      source: SHARED_FORMAT,
    }),
    {
      filename: jsxFilename,
      code: 'const view = <div><span /></div>;',
      errors: [{ messageId: 'jsxInDomain' }],
    },
    { filename: jsxFilename, code: 'const view = <></>;', errors: [{ messageId: 'jsxInDomain' }] },
  ],
});
