import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import {
  removeTypecheckProjects,
  ruleLines,
  typecheckFindings,
  typecheckProject,
} from './test-support/typecheck-project.mts';

afterEach(removeTypecheckProjects);

const SPEC = [
  "import { total } from '../src/total';",
  "describe('total', () => {",
  "  test('adds', () => {",
  '    expect(total([1, 2])).toBe(3);',
  '    notDeclared(total([]));',
  '  });',
  '});',
  '',
].join('\n');

function project(types: readonly string[], globals = true): string {
  return typecheckProject({
    'package.json': JSON.stringify({
      name: 'widgets',
      type: 'module',
      devDependencies: { vitest: '*', typescript: '*' },
    }),
    'vitest.config.ts': `export default { test: { globals: ${String(globals)} } };\n`,
    'config/base.json': JSON.stringify({
      compilerOptions: {
        strict: true,
        types,
        lib: ['ES2023'],
        target: 'ES2023',
        module: 'ESNext',
        moduleResolution: 'Bundler',
      },
    }),
    'tsconfig.json': JSON.stringify({ extends: './config/base.json', include: ['src', 'test'] }),
    'src/total.ts':
      'export const total = (values: readonly number[]): number => values.reduce((a, b) => a + b, 0);\n',
    'test/total.test.ts': SPEC,
  });
}

const BASE = (types: readonly string[]) =>
  JSON.stringify({
    compilerOptions: {
      strict: true,
      types,
      lib: ['ES2023'],
      target: 'ES2023',
      module: 'ESNext',
      moduleResolution: 'Bundler',
    },
    include: ['packages'],
  });

function packageUnderParentConfig(): string {
  const root = typecheckProject({
    '.git/HEAD': 'ref: refs/heads/main\n',
    'tsconfig.json': BASE(['node']),
    'packages/ui/package.json': JSON.stringify({
      name: 'ui',
      type: 'module',
      devDependencies: { vitest: '*' },
    }),
    'packages/ui/vitest.config.ts': 'export default { test: { globals: true } };\n',
    'packages/ui/src/total.ts':
      'export const total = (values: readonly number[]): number => values.length;\n',
    'packages/ui/test/total.test.ts': SPEC,
  });
  return path.join(root, 'packages/ui');
}

describe('Vitest globals under an extended project tsconfig', () => {
  it('knows describe, test and expect, and still reports an undeclared name', async () => {
    expect(ruleLines(await typecheckFindings(project(['node'])))).toEqual([
      'test/total.test.ts:5 TS2304',
    ]);
  });

  it('adds nothing when the project config already lists vitest/globals', async () => {
    expect(ruleLines(await typecheckFindings(project(['node', 'vitest/globals'])))).toEqual([
      'test/total.test.ts:5 TS2304',
    ]);
  });

  it('knows them in a package that a parent tsconfig includes', async () => {
    expect(ruleLines(await typecheckFindings(packageUnderParentConfig()))).toEqual([
      'test/total.test.ts:5 TS2304',
    ]);
  });

  it('adds nothing when the Vitest config leaves globals off', async () => {
    expect(ruleLines(await typecheckFindings(project(['node'], false)))).toEqual([
      'test/total.test.ts:2 TS2593',
      'test/total.test.ts:3 TS2593',
      'test/total.test.ts:4 TS2304',
      'test/total.test.ts:5 TS2304',
    ]);
  });

  it('leaves out the errors of the Jest globals when the Jest types are not installed', async () => {
    const root = typecheckProject(
      {
        'package.json': JSON.stringify({
          name: 'widgets',
          type: 'module',
          devDependencies: { jest: '*', typescript: '*' },
        }),
        'tsconfig.json': BASE([]).replace('"packages"', '"src", "test"'),
        'src/total.ts':
          'export const total = (values: readonly number[]): number => values.length;\n',
        'test/total.test.ts': SPEC,
      },
      { linkModules: false },
    );

    expect(ruleLines(await typecheckFindings(root))).toEqual(['test/total.test.ts:5 TS2304']);
  });
});
