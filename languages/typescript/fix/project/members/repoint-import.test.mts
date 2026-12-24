import { describe, expect, it } from 'vitest';
import { memoryContext, memoryProject } from '../test-support/program-project.mts';
import { repointImport } from './repoint-import.mts';

const MODULE = 'export const one = 1;\nexport const two = 2;\nexport default 3;\n';

function repointed(importer: string, accepts?: (name: string) => boolean) {
  const project = memoryProject({
    'src/a.ts': MODULE,
    'src/support.ts': '',
    'src/use.ts': importer,
  });
  const result = repointImport(memoryContext(project, accepts), project, {
    from: 'src/a.ts',
    target: 'src/support.ts',
    symbols: ['one'],
  });
  return result.declined ?? result.edits;
}

describe('repointImport', () => {
  it('splits the moved name off an import', () => {
    expect(repointed("import { one, two } from './a';\n")).toEqual([
      {
        type: 'replace',
        path: 'src/use.ts',
        start: 0,
        end: 31,
        text: "import { two } from './a';\nimport { one } from './support';",
      },
    ]);
  });

  it('leaves an import of other names alone', () => {
    expect(repointed("import { two } from './a';\n")).toEqual([]);
  });

  it.each([
    "export { one } from './a';\n",
    "import './a';\n",
    "import three from './a';\n",
    "import * as all from './a';\n",
    "export const load = () => import('./a');\n",
  ])('declines %s', (importer) => {
    expect(repointed(importer)).toBe(
      'src/use.ts refers to the module in a form --fix does not repoint',
    );
  });

  it('declines an importer --fix does not cover', () => {
    expect(repointed("import { one } from './a';\n", () => false)).toBe(
      'src/use.ts is outside the files --fix covers',
    );
  });
});
