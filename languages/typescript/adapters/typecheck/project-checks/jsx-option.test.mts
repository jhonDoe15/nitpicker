import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import {
  removeTypecheckProjects,
  ruleLines,
  typecheckFindings,
  typecheckProject,
} from './test-support/typecheck-project.mts';

afterEach(removeTypecheckProjects);

const SEARCH = [
  "import { Label } from './Label';",
  'export function Search() {',
  '  return <Label text={document.title} />;',
  '}',
  '',
].join('\n');

const LABEL = [
  'export function Label({ text }: { readonly text: string }) {',
  '  return <span>{text}</span>;',
  '}',
  '',
].join('\n');

const WRONG_PROP = [
  "import { Label } from './Label';",
  'export const broken = <Label text={42} />;',
  '',
].join('\n');

function sources(directory: string): Record<string, string> {
  return {
    [`${directory}/src/Search.tsx`]: SEARCH,
    [`${directory}/src/Label.tsx`]: LABEL,
    [`${directory}/src/Broken.tsx`]: WRONG_PROP,
  };
}

const EXPECTED = ['src/Broken.tsx:2 TS2322'];

describe('TSX in a package that no tsconfig covers', () => {
  it('takes jsx and lib from the nearest parent tsconfig that does not include the package', async () => {
    const root = typecheckProject({
      '.git/HEAD': 'ref: refs/heads/main\n',
      'apps/tsconfig.json': JSON.stringify({
        compilerOptions: { jsx: 'react-jsx', lib: ['ES2023', 'DOM'], types: [] },
        include: ['index.ts'],
      }),
      ...sources('apps/giphy'),
    });

    expect(ruleLines(await typecheckFindings(path.join(root, 'apps/giphy')))).toEqual(EXPECTED);
  });

  it('checks JSX with the shipped config when no parent tsconfig exists', async () => {
    const root = typecheckProject({
      ...sources('.'),
      'src/Search.tsx': SEARCH.replace('document.title', "'title'"),
    });

    expect(ruleLines(await typecheckFindings(root))).toEqual(EXPECTED);
  });
});
