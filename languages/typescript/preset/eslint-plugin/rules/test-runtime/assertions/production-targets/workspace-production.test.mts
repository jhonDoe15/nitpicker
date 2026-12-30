import { Linter } from 'eslint';
import { mkdirSync, renameSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import tseslint from 'typescript-eslint';
import { describe, expect, it, vi } from 'vitest';
import { scratchTrees } from '../../../../../../../../shared/test-support/scratch-trees.mts';
import { productionRuntimeRule } from '../../../../../test-roots/test-support/runtime-rule.mts';
import { analyzeTestRuntime } from '../../../../../test-runtime/analyze.mts';
import { reachesProduction } from '../test-must-use-production-runtime.mts';
import { packageProductionFile } from './package-production.mts';

const tree = scratchTrees('nitpicker-built-workspace-');
const TEST = 'test/a.test.ts';
const NAME = '@scope/kit';
const CODE = `import { a } from '${NAME}';\nit('runs', () => a());`;

function workspace(manifest: object, files: Readonly<Record<string, string>>, code = CODE) {
  const root = tree({
    '.git/HEAD': 'ref: refs/heads/main\n',
    'package.json': JSON.stringify({ workspaces: ['packages/*'] }),
    'policy.json': JSON.stringify({ layout: { sourceRoots: ['src'], testRoots: ['test'] } }),
    'packages/app/package.json': '{"name":"app"}',
    [`packages/app/${TEST}`]: code,
    'packages/kit/package.json': JSON.stringify({ name: NAME, ...manifest }),
    ...Object.fromEntries(
      Object.entries(files).map(([file, text]) => [`packages/kit/${file}`, text]),
    ),
  });
  const project = path.join(root, 'packages/app');
  mkdirSync(path.join(project, 'node_modules/@scope'), { recursive: true });
  symlinkSync(path.join(root, 'packages/kit'), path.join(project, 'node_modules', NAME));
  return { root, project, test: path.join(project, TEST) };
}

function lint(project: string, code: string): string[] {
  return new Linter({ cwd: project })
    .verify(
      code,
      [
        {
          files: ['**/*.ts'],
          languageOptions: { parser: tseslint.parser },
          plugins: { nitpicker: { rules: { runtime: productionRuntimeRule() } } },
          rules: { 'nitpicker/runtime': 'error' },
        },
      ],
      path.join(project, TEST),
    )
    .map(({ messageId }) => messageId ?? '');
}

function category(project: string) {
  return analyzeTestRuntime(
    { modules: [{ source: TEST, dependencies: [] }] },
    { projectRoot: project },
  ).tests[0]?.category;
}

describe('a test importing the built entry of a workspace sibling', () => {
  it.each([
    ['dist', { main: 'dist/index.js' }, { 'dist/index.js': 'export const a = () => 1;' }],
    ['build', { main: 'build/index.js' }, {}],
    ['lib', { exports: { '.': './lib/index.js' } }, {}],
    ['out', { exports: './out/index.js' }, {}],
    ['esm', { exports: { import: './dist/esm/index.js' } }, {}],
    ['types', { types: './dist/index.d.ts', main: './dist/index.js' }, {}],
    ['JavaScript', { main: 'dist/index.js' }, {}, 'src/index.js'],
  ])(
    'uses the source of %s even before a build',
    (_name, manifest, built, source = 'src/index.ts') => {
      const { root, project, test } = workspace(manifest, {
        [source]: 'export const a = () => 1;',
        ...built,
      });
      vi.stubEnv('NITPICKER_POLICY', path.join(root, 'policy.json'));
      try {
        expect(packageProductionFile(test, NAME)).toBe(path.join(root, 'packages/kit', source));
        expect(reachesProduction(test, NAME)).toBe(true);
        expect(category(project)).toBe('direct-production-runtime');
        expect(lint(project, CODE)).toEqual([]);
      } finally {
        vi.unstubAllEnvs();
      }
    },
  );

  it('keeps a type-only import type-only when it maps a declared subpath', () => {
    const code = `import type { A } from '${NAME}/tool';\nit('runs', () => 1);`;
    const { project, test } = workspace(
      { exports: { './tool': './dist/tool.js' } },
      { 'src/tool.ts': 'export type A = number;' },
      code,
    );
    expect(packageProductionFile(test, `${NAME}/tool`)).toBe(
      path.resolve(project, '../kit/src/tool.ts'),
    );
    expect(category(project)).toBe('type-only-production-dependency');
  });

  it('resolves a package self-reference without a node_modules link', () => {
    const { root } = workspace(
      { exports: './src/index.ts' },
      { 'src/index.ts': 'export const a = 1;' },
    );
    const test = path.join(root, 'packages/kit/test/own.test.ts');
    mkdirSync(path.dirname(test), { recursive: true });
    writeFileSync(test, CODE);
    expect(packageProductionFile(test, NAME)).toBe(path.join(root, 'packages/kit/src/index.ts'));
  });

  it('leaves an unresolved package without a production target', () => {
    const { test } = workspace({}, { 'src/index.ts': 'export const a = 1;' });
    expect(packageProductionFile(test, 'missing-package')).toBeUndefined();
  });

  it.each([
    [
      'an entry outside the package',
      { main: '../other/index.ts' },
      { '../other/index.ts': 'export const a = 1;' },
    ],
    [
      'a type-only export',
      { exports: { types: './src/index.ts' } },
      { 'src/index.ts': 'export const a = 1;' },
    ],
    [
      'a declaration field without a runtime entry',
      { types: 'dist/index.d.ts' },
      { 'src/index.ts': 'export const a = 1;' },
    ],
    [
      'a root not exported',
      { main: 'dist/index.js', exports: { './tool': './dist/tool.js' } },
      { 'src/index.ts': 'export const a = 1;' },
    ],
    [
      'a blocked root',
      { main: 'dist/index.js', exports: { '.': null } },
      { 'src/index.ts': 'export const a = 1;' },
    ],
    [
      'test helpers',
      { main: 'dist/test/helpers.js' },
      { 'test/helpers.ts': 'export const a = 1;' },
    ],
    [
      'declarations alone',
      { types: 'dist/index.d.ts' },
      { 'dist/index.d.ts': 'export declare const a: 1;' },
    ],
    [
      'an entry without a matching source',
      { main: 'dist/missing.js' },
      { 'src/other.ts': 'export {};' },
    ],
  ])('still reports %s', (_name, manifest, files) => {
    const { project, test } = workspace(manifest, files);
    expect(packageProductionFile(test, NAME)).toBeUndefined();
    expect(category(project)).toBe('no-production-runtime');
    expect(lint(project, CODE)).toEqual(['missingRuntime']);
  });

  it.each(['node_modules', 'external', 'test-utils'])(
    'does not count a package installed in %s as production code',
    (location) => {
      const { root, project, test } = workspace(
        { main: 'dist/index.js' },
        {
          'src/index.ts': 'export const a = () => 1;',
          'dist/index.js': 'export const a = () => 1;',
        },
      );
      const destination =
        location === 'external'
          ? path.join(tree({}), 'kit')
          : path.join(root, location === 'test-utils' ? 'packages' : location, 'test-utils');
      mkdirSync(path.dirname(destination), { recursive: true });
      renameSync(path.join(root, 'packages/kit'), destination);
      rmSync(path.join(project, 'node_modules', NAME));
      symlinkSync(destination, path.join(project, 'node_modules', NAME));
      expect(packageProductionFile(test, NAME)).toBeUndefined();
      expect(category(project)).toBe('no-production-runtime');
      expect(lint(project, CODE)).toEqual(['missingRuntime']);
    },
  );
});
