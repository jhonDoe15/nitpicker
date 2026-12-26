import path from 'node:path';
import { scratchTrees } from '../../../../../../../shared/test-support/scratch-trees.mts';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';

const root = scratchTrees('nitpicker-ui-framework-rule-')({
  'src/main/shared/ui/toggle.ts': "import { useState } from 'react';\nexport const t = useState;\n",
  'src/main/shared/format.ts': "export { t } from './ui/toggle';\n",
  'src/main/shared/plain.ts': 'export const plain = 1;\n',
  'src/main/shared/bridge.ts': "export * from '../features/b/plain';\n",
  'src/main/features/b/plain.ts': "export * from 'react';\n",
  ...Object.fromEntries(
    Array.from({ length: 8 }, (_unused, index) => [
      `src/main/shared/deep/link${String(index)}.ts`,
      `export * from './link${String(index + 1)}';\n`,
    ]),
  ),
  'src/main/shared/deep/link8.ts': "export * from 'react';\n",
});

const filename = path.join(root, 'src/main/features/a/domain/total.ts');
const jsxFilename = path.join(root, 'src/main/features/a/domain/total.tsx');
const SHARED_FORMAT = '../../../shared/format';

function reported(code: string, messageId: string, data?: Record<string, string>) {
  return { filename, code, errors: [{ messageId, ...(data === undefined ? {} : { data }) }] };
}

typescriptRuleTester({ ecmaFeatures: { jsx: true } }).run('no-ui-framework-in-domain', {
  valid: [
    { filename, code: "import { plain } from '../../../shared/plain';" },
    { filename, code: "import { local } from './local';" },
    { filename, code: "import '../../../shared/bridge';" },
    { filename, code: "import '../../../shared/deep/link0';" },
    { filename, code: 'import Alias = Namespace.Member;' },
    { filename, code: 'run();' },
    { filename: path.join(root, 'domain/total.ts'), code: "import { local } from './local';" },
    { filename: path.join(root, 'domain/total.ts'), code: "import '../../shared/bridge';" },
    { filename: jsxFilename, code: 'const parts = [1];' },
  ],
  invalid: [
    reported("import { useState } from 'react';", 'uiFramework', { source: 'react' }),
    reported("export * from 'react';", 'uiFramework', { source: 'react' }),
    reported(`import { t } from '${SHARED_FORMAT}';`, 'uiFrameworkThroughShared', {
      framework: 'react',
      source: SHARED_FORMAT,
    }),
    reported("import '../../../shared/deep/link6';", 'uiFrameworkThroughShared', {
      framework: 'react',
      source: '../../../shared/deep/link6',
    }),
    {
      filename: jsxFilename,
      code: 'const view = <div><span /></div>;',
      errors: [{ messageId: 'jsxInDomain' }],
    },
    { filename: jsxFilename, code: 'const view = <></>;', errors: [{ messageId: 'jsxInDomain' }] },
  ],
});
