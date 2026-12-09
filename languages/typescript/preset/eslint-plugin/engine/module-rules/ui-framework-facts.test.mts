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

  it('reaches nothing from a relative file name', () => {
    expect(uiFrameworkFacts('src/a.ts')['through-shared']).toBe('{}');
  });
});
