import type { Linter } from 'eslint';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { configPlan } from '../engine-plan.mts';
import { configData } from './config-data.mts';

const RULE = '@typescript-eslint/consistent-type-imports';

const tree = scratchTrees('nitpicker-decorated-files-');

function tsconfig(options: object): string {
  return JSON.stringify({
    compilerOptions: { types: [], lib: ['ES2022'], experimentalDecorators: true, ...options },
  });
}

const root = tree({
  'decorated.ts': '@Injectable()\nexport class A {}\n',
  'plain.ts': 'export const b = 1;\n',
  'comment.ts': '/** @param value */\nexport const c = (value: string) => value;\n',
  'tsconfig.json': tsconfig({ emitDecoratorMetadata: true }),
  'tsconfig.plain.json': tsconfig({}),
});

const typeImports = { meta: {}, create: () => ({}) };

async function filesWithRule(parserOptions: Linter.ParserOptions): Promise<readonly string[]> {
  const files = ['comment.ts', 'decorated.ts', 'plain.ts'];
  const { textFor } = await configData(root, [
    {
      files: ['**/*.ts'],
      plugins: { '@typescript-eslint': { rules: { 'consistent-type-imports': typeImports } } },
      languageOptions: { parserOptions },
      rules: { [RULE]: 'error' },
    },
  ]);
  const { groups } = await configPlan({ root, environment: process.env }, files, textFor(files));
  return groups.filter(({ rules }) => RULE in rules).flatMap((group) => group.files);
}

describe.skipIf(findEngine(process.env) === undefined)('the rule that wants `import type`', () => {
  it.each([
    ['tsconfig.json by default', true],
    ['the tsconfig that is named', ['tsconfig.json', 'tsconfig.plain.json']],
  ])('is off for files with decorators whose metadata %s emits', async (_, project) => {
    const files = await filesWithRule({ project, tsconfigRootDir: root });

    expect(files).toEqual(['comment.ts', 'plain.ts']);
  });

  it.each([
    ['no metadata is emitted', { project: 'tsconfig.plain.json', tsconfigRootDir: root }],
    ['no folder says where the tsconfig is', { project: true }],
    ['the parser uses no tsconfig', { project: false, tsconfigRootDir: root }],
  ])('stays on for all files when %s', async (_, parserOptions) => {
    expect(await filesWithRule(parserOptions)).toEqual(['comment.ts', 'decorated.ts', 'plain.ts']);
  });
});
