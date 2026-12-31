import { readFileSync, symlinkSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import type { Mutant, MutationReport } from '../../quality-areas/typed/mutation.mts';
import { testOptions } from '../../test-runners/test-support/test-options.mts';
import { strictProjects } from '../test-support/strict-project.mts';
import { statusesOf, tsconfigPathOf } from '../test-support/survivor-check.mts';
import { checkSurvivingMutants, openMutationChecker } from './check-survivors.mts';
import { openProjectSurvivorChecker } from './project-session.mts';
import { canonicalPath, hasSurvivingMutants, pathKeys } from './mutate-source.mts';
import { createSourceReader } from './native-projects.mts';
import { openNativeSurvivorChecker } from './native-session.mts';

const projects = strictProjects('nitpicker-survivor-fallback-');

function mutantFor(source: string, from: string, replacement: string): Mutant {
  const offset = source.indexOf(from);
  const before = source.slice(0, offset).split('\n');
  const startLine = before.length;
  const startColumn = (before.at(-1) ?? '').length + 1;
  return {
    mutatorName: 'TestMutator',
    replacement,
    status: 'Survived',
    location: {
      start: { line: startLine, column: startColumn },
      end: { line: startLine, column: startColumn + from.length },
    },
  };
}

function tsconfigFor(root: string) {
  return {
    tsconfigPath: tsconfigPathOf(root),
    writeRelaxed: () => Promise.resolve(),
  };
}

describe.each(['native', 'project'] as const)(
  'survivor checker edge cases (%s engine)',
  (engine) => {
    it('preserves ESM impliedNodeFormat under NodeNext for mutated files', async () => {
      const source =
        'export function here(n: number): string { return `${import.meta.url}:${String(n + 1)}`; }\n';
      const root = projects.create(
        'export {};\n',
        { module: 'NodeNext', moduleResolution: 'NodeNext', skipLibCheck: true },
        { 'src/esm.mts': source },
      );

      const result = await checkSurvivingMutants(
        {
          files: {
            'src/esm.mts': {
              mutants: [mutantFor(source, 'n + 1', 'n - 1'), mutantFor(source, 'n + 1', 'n.nope')],
            },
          },
        },
        {
          options: testOptions({ projectRoot: root, liveProjectRoot: PACKAGE_ROOT }),
          tsconfig: tsconfigFor(root),
          engine,
        },
      );

      expect(statusesOf(result, 'src/esm.mts')).toEqual(['Survived', 'CompileError']);
    });

    it('baselines pre-existing errors per referenced project so duplicates are caught', async () => {
      const libSource =
        "declare function take(v: number): void;\nexport function f(): number { take('bad'); return 1; }\n";
      const root = projects.create(
        'export {};\n',
        { skipLibCheck: true },
        {
          'tsconfig.json': JSON.stringify({
            files: [],
            references: [{ path: './lib' }, { path: './app' }],
          }),
          'lib/tsconfig.json': JSON.stringify({
            compilerOptions: {
              strict: true,
              types: [],
              lib: ['ES2022'],
              composite: true,
              skipLibCheck: true,
              rootDir: '.',
              outDir: 'dist',
            },
            include: ['*.ts'],
          }),
          'app/tsconfig.json': JSON.stringify({
            compilerOptions: {
              strict: true,
              types: [],
              lib: ['ES2022'],
              skipLibCheck: true,
              noEmit: true,
            },
            include: ['*.ts'],
            references: [{ path: '../lib' }],
          }),
          'lib/index.ts': libSource,
          'app/main.ts': "import { f } from '../lib/index.js';\nexport const n: number = f();\n",
        },
      );

      const result = await checkSurvivingMutants(
        {
          files: {
            'lib/index.ts': {
              mutants: [
                mutantFor(libSource, 'return 1', "take('bad'); return 1"),
                mutantFor(libSource, 'return 1', 'return 2'),
              ],
            },
          },
        },
        {
          options: testOptions({ projectRoot: root, liveProjectRoot: PACKAGE_ROOT }),
          tsconfig: tsconfigFor(root),
          engine,
        },
      );

      expect(statusesOf(result, 'lib/index.ts')).toEqual(['CompileError', 'Survived']);
    });

    it('handles an empty tsconfig with no input files without throwing', async () => {
      const root = projects.create(
        'export const a: number = 1;\n',
        { skipLibCheck: true },
        {
          'tsconfig.json': JSON.stringify({
            compilerOptions: { strict: true, lib: ['ES2022'], types: [] },
            files: [],
          }),
        },
      );
      const opened = await openMutationChecker({
        options: testOptions({ projectRoot: root, liveProjectRoot: PACKAGE_ROOT }),
        tsconfig: tsconfigFor(root),
        engine,
      });

      expect(opened.baselineErrors).toBe(false);
      await opened.checker.close();
    });
  },
);

describe('survivor checker fast paths and fallbacks', () => {
  it('skips opening any compiler when no mutant survived or lacked coverage', async () => {
    const root = projects.create('export const x = 1;\n', {}, { 'tsconfig.json': '{ broken' });
    const report: MutationReport = {
      files: {
        'src/main.ts': { mutants: [{ mutatorName: 'M', status: 'Killed', replacement: '2' }] },
      },
    };

    const result = await checkSurvivingMutants(report, {
      options: testOptions({ projectRoot: root, liveProjectRoot: PACKAGE_ROOT }),
      tsconfig: tsconfigFor(root),
      engine: 'native',
    });

    expect(result).toBe(report);
  });

  it('translates baseUrl for TypeScript 7 and falls back to TypeScript 6 for untranslatable options', async () => {
    const baseUrlSource =
      "import { helper } from 'src/helper';\nexport const n: number = helper + 1;\n";
    const baseUrlRoot = projects.create(
      baseUrlSource,
      { baseUrl: '.', skipLibCheck: true },
      { 'src/helper.ts': 'export const helper = 1;\n' },
    );
    const baseUrlOpened = await openMutationChecker({
      options: testOptions({ projectRoot: baseUrlRoot, liveProjectRoot: PACKAGE_ROOT }),
      tsconfig: tsconfigFor(baseUrlRoot),
      engine: 'native',
    });
    expect(baseUrlOpened.native).toBe(true);
    expect(baseUrlOpened.baselineErrors).toBe(false);
    await baseUrlOpened.checker.close();

    const source = 'export function add(a: number): number { return a + 1; }\n';
    const root = projects.create(source, { module: 'amd', moduleResolution: 'classic' }, {});
    const options = testOptions({ projectRoot: root, liveProjectRoot: PACKAGE_ROOT });

    const opened = await openMutationChecker({
      options,
      tsconfig: tsconfigFor(root),
      engine: 'native',
    });
    expect(opened.native).toBe(false);
    await opened.checker.close();

    const result = await checkSurvivingMutants(
      {
        files: {
          'src/main.ts': { mutants: [mutantFor(source, 'a + 1', "'bad'")] },
        },
      },
      { options, tsconfig: tsconfigFor(root), engine: 'native' },
    );
    expect(statusesOf(result)).toEqual(['CompileError']);
  });

  it('works with the async TypeScript 7 entry used under Deno', async () => {
    const source = 'export function one(): number { return 1; }\n';
    const asyncRoot = projects.create(source, { skipLibCheck: true }, {});
    const asyncChecker = await openNativeSurvivorChecker({
      projectRoot: asyncRoot,
      tsconfigPath: path.join(asyncRoot, 'tsconfig.json'),
      entry: 'typescript/async',
    });
    expect(asyncChecker?.baselineErrorCount).toBe(0);
    expect(
      await asyncChecker?.hasCompileError(
        path.join(asyncRoot, 'src/main.ts'),
        "export function one(): number { return 'bad'; }\n",
      ),
    ).toBe(true);
    await asyncChecker?.close();
    expect(readFileSync(path.join(asyncRoot, 'src/main.ts'), 'utf8')).toBe(source);
  });

  it('covers empty reports, symlinked paths, no-newline files, missing imports, and malformed configs', async () => {
    const noNewline = 'export const n: number = 1';
    const root = projects.create(
      noNewline,
      { skipLibCheck: true },
      { 'src/missing.ts': "import './does-not-exist.js';\nexport const x = 1;\n" },
    );
    const link = path.join(root, 'src/alias.ts');
    symlinkSync(path.join(root, 'src/main.ts'), link);
    expect(canonicalPath('/Tmp/Mixed.TS', { useCaseSensitiveFileNames: false })).toBe(
      '/tmp/mixed.ts',
    );
    expect(pathKeys(link).length).toBe(2);
    expect(hasSurvivingMutants({})).toBe(false);
    expect(hasSurvivingMutants({ files: { 'src/empty.ts': {} } })).toBe(false);

    const options = testOptions({ projectRoot: root, liveProjectRoot: PACKAGE_ROOT });
    expect(
      await checkSurvivingMutants({}, { options, tsconfig: tsconfigFor(root), engine: 'native' }),
    ).toEqual({});
    const mixed = await checkSurvivingMutants(
      {
        files: {
          'src/empty.ts': {},
          'src/main.ts': { mutants: [mutantFor(noNewline, '1', "'bad'")] },
        },
      },
      { options, tsconfig: tsconfigFor(root), engine: 'project' },
    );
    expect(statusesOf(mixed)).toEqual(['CompileError']);

    const badRefRoot = projects.create(
      'export const a = 1;\n',
      { skipLibCheck: true },
      {
        'tsconfig.json': JSON.stringify({
          compilerOptions: { strict: true, lib: ['ES2022'], types: [] },
          references: [{}],
        }),
      },
    );
    expect(
      await openNativeSurvivorChecker({
        projectRoot: badRefRoot,
        tsconfigPath: path.join(badRefRoot, 'tsconfig.json'),
      }),
    ).toBeUndefined();

    const reader = createSourceReader(new Map());
    expect(reader(path.join(root, 'src/nope.ts')).text).toBe('');
  });

  it('cleans up native resources when API startup is unavailable or throws', async () => {
    const root = projects.create('export const a = 1;\n', { skipLibCheck: true }, {});
    const tsconfigPath = path.join(root, 'tsconfig.json');
    let closed = 0;
    const baseApi = {
      ensureInitialized: () => undefined,
      close: () => {
        closed += 1;
      },
    };

    expect(
      await openNativeSurvivorChecker({
        projectRoot: root,
        tsconfigPath,
        start: () => Promise.resolve({ startError: new Error('missing') }),
      }),
    ).toBeUndefined();

    expect(
      await openNativeSurvivorChecker({
        projectRoot: root,
        tsconfigPath,
        start: () => Promise.resolve({ api: baseApi }),
      }),
    ).toBeUndefined();
    expect(closed).toBe(1);

    expect(
      await openNativeSurvivorChecker({
        projectRoot: root,
        tsconfigPath,
        start: () =>
          Promise.resolve({
            api: { ...baseApi, createSnapshot: () => ({ getProjects: () => [] }) },
          }),
      }),
    ).toBeUndefined();
    expect(closed).toBe(2);

    await expect(
      openNativeSurvivorChecker({
        projectRoot: root,
        tsconfigPath,
        start: () =>
          Promise.resolve({
            api: {
              ...baseApi,
              createSnapshot: () => {
                throw new Error('boom');
              },
            },
          }),
      }),
    ).rejects.toThrow('boom');
    expect(closed).toBe(3);

    await expect(
      openNativeSurvivorChecker({
        projectRoot: root,
        tsconfigPath: path.join(root, 'missing-dir/tsconfig.json'),
        start: () =>
          Promise.resolve({
            api: { ...baseApi, createSnapshot: () => ({ getProjects: () => [] }) },
          }),
      }),
    ).rejects.toThrow('ENOENT');
    expect(closed).toBe(4);
  });

  it('keeps strict checking on composite leaf packages without TS6379', async () => {
    const source = [
      'export function headLen(items: string[]): number {',
      '  const first = items[0];',
      '  if (first !== undefined) {',
      '    return first.length;',
      '  }',
      '  return 0;',
      '}',
      '',
    ].join('\n');
    const root = projects.create(
      source,
      { composite: true, strict: true, skipLibCheck: true },
      {
        'tsconfig.strict.json': JSON.stringify({
          extends: './tsconfig.json',
          compilerOptions: { noUncheckedIndexedAccess: true, lib: ['ES2022'], types: [] },
        }),
      },
    );
    const strictPath = path.join(root, 'tsconfig.strict.json');
    const checker = await openNativeSurvivorChecker({
      projectRoot: root,
      tsconfigPath: strictPath,
    });
    expect(checker?.baselineErrorCount).toBe(0);
    await checker?.close();

    const checked = await checkSurvivingMutants(
      { files: { 'src/main.ts': { mutants: [mutantFor(source, 'first !== undefined', 'true')] } } },
      {
        options: testOptions({ projectRoot: root, liveProjectRoot: PACKAGE_ROOT }),
        tsconfig: { tsconfigPath: strictPath, writeRelaxed: () => Promise.resolve() },
        engine: 'native',
      },
    );
    expect(statusesOf(checked)).toEqual(['CompileError']);
  });

  it('translates baseUrl when tsconfig has an empty references array', async () => {
    const source = "import { value } from 'src/dep';\nexport const n: number = value;\n";
    const root = projects.create(
      source,
      { skipLibCheck: true },
      {
        'src/dep.ts': 'export const value = 1;\n',
        'tsconfig.json': JSON.stringify({
          compilerOptions: {
            strict: true,
            baseUrl: '.',
            skipLibCheck: true,
            lib: ['ES2022'],
            types: [],
          },
          references: [],
        }),
      },
    );
    const tsconfigPath = path.join(root, 'tsconfig.json');
    const checker = await openNativeSurvivorChecker({ projectRoot: root, tsconfigPath });
    expect(checker?.baselineErrorCount).toBe(0);
    await checker?.close();

    const checked = await checkSurvivingMutants(
      { files: { 'src/main.ts': { mutants: [mutantFor(source, 'value;', "'bad';")] } } },
      {
        options: testOptions({ projectRoot: root, liveProjectRoot: PACKAGE_ROOT }),
        tsconfig: tsconfigFor(root),
        engine: 'native',
      },
    );
    expect(statusesOf(checked)).toEqual(['CompileError']);
  });
});

describe('survivor checker with a listed file that is missing (project engine)', () => {
  it('counts the missing file as a baseline error and still judges a mutant', async () => {
    const source = 'export const value: number = 1;\n';
    const root = projects.create(
      source,
      {},
      {
        'tsconfig.json': JSON.stringify({
          compilerOptions: { strict: true, types: [], lib: ['ES2022'] },
          files: ['src/main.ts', 'src/gone.ts'],
        }),
      },
    );
    const checker = openProjectSurvivorChecker(tsconfigPathOf(root));

    expect(checker.baselineErrorCount).toBe(1);
    const mutated = source.replace('1', "'bad'");
    await expect(checker.hasCompileError(path.join(root, 'src/main.ts'), mutated)).resolves.toBe(
      true,
    );
    await checker.close();
  });
});
