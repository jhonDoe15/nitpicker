import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../../../core/diff/git/test-support/git-repository.mts';
import { uiFrameworkFacts } from './ui-framework-facts.mts';

const { temporaryRoot } = useGitFixtures();

function projectWith(files: Readonly<Record<string, string>>): string {
  const root = temporaryRoot('nitpicker-ui-framework-facts-');
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), text);
  }
  return root;
}

describe('facts of no-ui-framework-in-domain', () => {
  it('gives the framework each module source reaches through shared modules', () => {
    const root = projectWith({
      'src/main/shared/ui/toggle.ts':
        "import { useState } from 'react';\nexport const t = useState;\n",
      'src/main/shared/format.ts': "export { t } from './ui/toggle';\n",
      'src/main/shared/plain.ts': 'export const plain = 1;\n',
      'src/main/features/a/domain/total.ts': [
        "import { t } from '../../../shared/format';",
        "import { plain } from '../../../shared/plain';",
        "import { useEffect } from 'react';",
        'export const total = [t, plain, useEffect];',
      ].join('\n'),
    });

    const facts = uiFrameworkFacts(path.join(root, 'src/main/features/a/domain/total.ts'));

    expect(facts['through-shared']).toBe(JSON.stringify({ '../../../shared/format': 'react' }));
    expect(new RegExp(facts['frameworks'] ?? '', 'u').test('@mui/material')).toBe(true);
  });

  it('follows require calls, dynamic imports and import equals, and skips what is no module load', () => {
    const shared = (name: string) => [`src/main/shared/${name}.ts`, "import 'react';\n"] as const;
    const root = projectWith({
      ...Object.fromEntries([shared('one'), shared('two'), shared('three'), shared('four')]),
      'src/main/features/a/domain/total.ts': [
        "import one = require('../../../shared/one');",
        'import Alias = Namespace.Member;',
        "const two = require('../../../shared/two');",
        "const three = import('../../../shared/three');",
        `const four = (require)(\`../../../shared/\${'four'}\`);`,
        "const other = notRequire('../../../shared/four');",
        'const dynamic = require(name);',
        'const bare = require();',
        "export { two } from '../../../shared/two';",
        'export { three };',
        'export const total = [one, two, three, four, other, dynamic, bare, Alias];',
      ].join('\n'),
    });

    const facts = uiFrameworkFacts(path.join(root, 'src/main/features/a/domain/total.ts'));

    expect(facts['through-shared']).toBe(
      JSON.stringify({
        '../../../shared/one': 'react',
        '../../../shared/two': 'react',
        '../../../shared/three': 'react',
      }),
    );
  });

  it('reaches nothing from a relative file name', () => {
    expect(uiFrameworkFacts('src/a.ts')['through-shared']).toBe('{}');
  });
});
