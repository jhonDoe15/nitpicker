import { afterEach, describe, expect, it } from 'vitest';
import {
  removeTypecheckProjects,
  ruleLines,
  typecheckFindings,
  typecheckProject,
} from './test-support/typecheck-project.mts';

afterEach(removeTypecheckProjects);

describe('a project tsconfig with rootDir and outDir', () => {
  it.each(['native', 'project'])(
    'does not report test files outside rootDir, and keeps their type errors (%s engine)',
    async (engine) => {
      const root = typecheckProject({
        'tsconfig.json': JSON.stringify({
          compilerOptions: {
            composite: true,
            rootDir: 'src',
            outDir: 'dist',
            strict: true,
            types: [],
            lib: ['ES2023'],
            target: 'ES2023',
            module: 'ESNext',
            moduleResolution: 'Bundler',
          },
          include: ['src'],
        }),
        'src/total.ts':
          'export const total = (values: readonly number[]): number => values.length;\n',
        'test/total.test.ts': [
          "import { total } from '../src/total';",
          'export const checked: number = total([1, 2]);',
          'export const wrong: string = total([1]);',
          '',
        ].join('\n'),
      });

      expect(
        ruleLines(await typecheckFindings(root, { tools: { typescript: { engine } } })),
      ).toEqual(['test/total.test.ts:3 TS2322']);
    },
  );

  it('keeps resolving a self-import through package exports that point at outDir', async () => {
    const root = typecheckProject({
      'package.json': JSON.stringify({
        name: 'selfpkg',
        type: 'module',
        exports: { './util': { types: './dist/util.d.ts', default: './dist/util.js' } },
      }),
      'tsconfig.json': JSON.stringify({
        compilerOptions: {
          strict: true,
          types: [],
          lib: ['ES2023'],
          target: 'ES2023',
          module: 'NodeNext',
          moduleResolution: 'NodeNext',
          outDir: 'dist',
          rootDir: 'src',
          declaration: true,
        },
        include: ['src'],
      }),
      'src/util.ts': 'export const u = 1;\n',
      'src/main.ts': "import { u } from 'selfpkg/util';\nexport const v: string = u;\n",
    });

    expect(ruleLines(await typecheckFindings(root))).toEqual(['src/main.ts:2 TS2322']);
  });
});
