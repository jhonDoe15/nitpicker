import { afterEach, describe, expect, it } from 'vitest';
import {
  removeTypecheckProjects,
  ruleLines,
  typecheckFindings,
  typecheckProject,
} from './test-support/typecheck-project.mts';

afterEach(removeTypecheckProjects);

const LIBRARY = 'node_modules/shapes';
const NESTED = `${LIBRARY}/node_modules/shape-types`;

async function project(engine: string): Promise<string[]> {
  const root = typecheckProject(
    {
      'tsconfig.json': JSON.stringify({
        compilerOptions: {
          declaration: true,
          strict: true,
          types: [],
          lib: ['ES2023'],
          target: 'ES2023',
          module: 'NodeNext',
        },
        include: ['src'],
      }),
      [`${LIBRARY}/package.json`]: '{ "name": "shapes", "types": "index.d.ts" }',
      [`${LIBRARY}/index.d.ts`]:
        "import type { Shape } from 'shape-types';\nexport declare function make(): Shape;\n",
      [`${NESTED}/package.json`]: '{ "name": "shape-types", "types": "index.d.ts" }',
      [`${NESTED}/index.d.ts`]: 'export interface Shape { readonly id: string }\n',
      'src/index.ts': "import { make } from 'shapes';\nexport const shape = make();\n",
      'src/count.ts': "export const count: number = 'one';\n",
    },
    { linkModules: false },
  );
  return ruleLines(await typecheckFindings(root, { tools: { typescript: { engine } } }));
}

describe('declaration emit diagnostics of a project with declaration on', () => {
  it.each(['native', 'project'])(
    'leave out an inferred type that cannot be named, and keep other errors (%s engine)',
    async (engine) => {
      expect(await project(engine)).toEqual(['src/count.ts:1 TS2322']);
    },
  );
});
