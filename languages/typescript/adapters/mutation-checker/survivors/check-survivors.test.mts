import { readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import type { Mutant, MutationReport } from '../../quality-areas/typed/mutation.mts';
import { testOptions } from '../../test-runners/test-support/test-options.mts';
import { strictProjects } from '../test-support/strict-project.mts';
import { checkSurvivingMutants } from './check-survivors.mts';

const projects = strictProjects('nitpicker-survivor-check-');

function mutantFor(
  source: string,
  {
    from,
    replacement,
    status = 'Survived',
  }: { readonly from: string; readonly replacement: string; readonly status?: string },
): Mutant {
  const offset = source.indexOf(from);
  const before = source.slice(0, offset).split('\n');
  const startLine = before.length;
  const startColumn = (before.at(-1) ?? '').length + 1;
  const span = from.split('\n');
  const endLine = startLine + span.length - 1;
  const endColumn = span.length === 1 ? startColumn + from.length : (span.at(-1) ?? '').length + 1;
  return {
    mutatorName: 'TestMutator',
    replacement,
    status,
    location: {
      start: { line: startLine, column: startColumn },
      end: { line: endLine, column: endColumn },
    },
  };
}

function tsconfigFor(root: string, relaxed?: object) {
  const tsconfigPath = path.join(root, 'tsconfig.json');
  return {
    tsconfigPath,
    writeRelaxed: () => {
      if (relaxed !== undefined) {
        writeFileSync(tsconfigPath, JSON.stringify(relaxed));
      }
      return Promise.resolve();
    },
  };
}

function statusesOf(report: MutationReport, file = 'src/main.ts'): string[] {
  return (report.files?.[file]?.mutants ?? []).map(({ status }) => status);
}

describe.each(['native', 'project'] as const)(
  'post-run survivor checking (%s engine)',
  (engine) => {
    async function check(
      root: string,
      report: MutationReport,
      relaxed?: object,
    ): Promise<MutationReport> {
      return checkSurvivingMutants(report, {
        options: testOptions({ projectRoot: root, liveProjectRoot: PACKAGE_ROOT }),
        tsconfig: tsconfigFor(root, relaxed),
        engine,
      });
    }

    it('marks non-compiling Survived and NoCoverage mutants as CompileError and leaves killed ones alone', async () => {
      const source = 'export function add(a: number, b: number): number {\n  return a + b;\n}\n';
      const root = projects.create(source, { skipLibCheck: true }, {});
      const report: MutationReport = {
        files: {
          'src/main.ts': {
            mutants: [
              mutantFor(source, { from: 'a + b', replacement: 'a - b', status: 'Survived' }),
              mutantFor(source, { from: 'a + b', replacement: "'bad'", status: 'Survived' }),
              mutantFor(source, { from: 'a + b', replacement: "'bad'", status: 'NoCoverage' }),
              mutantFor(source, { from: 'a + b', replacement: 'a * b', status: 'NoCoverage' }),
              mutantFor(source, { from: 'a + b', replacement: "'bad'", status: 'Killed' }),
              mutantFor(source, {
                from: 'return a + b;',
                replacement: 'return (;',
                status: 'Survived',
              }),
            ],
          },
        },
      };

      const result = await check(root, report);

      expect(statusesOf(result)).toEqual([
        'Survived',
        'CompileError',
        'CompileError',
        'NoCoverage',
        'Killed',
        'CompileError',
      ]);
    });

    it('catches cross-file type errors, multi-line replacements, and declaration errors', async () => {
      const source = 'export function value() {\n  return 1 +\n    2;\n}\n';
      const root = projects.create(
        source,
        { skipLibCheck: true, declaration: true },
        {
          'src/caller.ts':
            "import { value } from './main.js';\nexport const n: number = value();\n",
        },
      );
      const report: MutationReport = {
        files: {
          'src/main.ts': {
            mutants: [
              mutantFor(source, { from: '1 +\n    2', replacement: "'text'" }),
              mutantFor(source, { from: '1 +\n    2', replacement: '3' }),
            ],
          },
        },
      };

      expect(statusesOf(await check(root, report))).toEqual(['CompileError', 'Survived']);
    });

    it('baselines pre-existing errors, catches duplicate added errors, and ignores line shifts', async () => {
      const source =
        "declare function take(value: number): void;\nexport const legacy: number = 'oops';\n" +
        "export function run(a: number): number { take('bad'); return a + 1; }\n";
      const root = projects.create(source, { skipLibCheck: true }, {});
      const report: MutationReport = {
        files: {
          'src/main.ts': {
            mutants: [
              mutantFor(source, { from: 'a + 1', replacement: 'a - 1' }),
              mutantFor(source, { from: 'a + 1', replacement: "'wrong'" }),
              mutantFor(source, { from: 'return a + 1', replacement: "take('bad'); return a + 1" }),
              mutantFor(source, {
                from: 'take(value: number)',
                replacement: 'take(\n  value: number,\n)',
              }),
            ],
          },
        },
      };

      expect(statusesOf(await check(root, report))).toEqual([
        'Survived',
        'CompileError',
        'CompileError',
        'Survived',
      ]);
    });

    it('checks mutants across referenced projects including cross-project callers', async () => {
      const libSource = 'export function greet() { return 1; }\n';
      const root = projects.create(
        'export {};\n',
        { skipLibCheck: true },
        {
          'tsconfig.json': JSON.stringify({
            files: [],
            references: [{ path: './lib' }, { path: './app/tsconfig.json' }],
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
          'app/main.ts':
            "import { greet } from '../lib/index.js';\nexport const n: number = greet();\n",
        },
      );
      const report: MutationReport = {
        files: {
          'lib/index.ts': {
            mutants: [
              mutantFor(libSource, { from: 'return 1', replacement: "return 'wrong'" }),
              mutantFor(libSource, { from: 'return 1', replacement: 'return 2' }),
            ],
          },
        },
      };

      expect(statusesOf(await check(root, report), 'lib/index.ts')).toEqual([
        'CompileError',
        'Survived',
      ]);
    });

    it.each([
      [
        'js',
        '/** @returns {number} */\nexport function add() { return 1; }\n',
        { allowJs: true, checkJs: true },
      ],
      [
        'tsx',
        [
          'declare global { namespace JSX { interface IntrinsicElements { div: object; } } }',
          'export function add(): number { const el = <div/>; return 1; }',
          '',
        ].join('\n'),
        { jsx: 'preserve' },
      ],
    ])('checks %s files cleanly', async (extension, source, compilerOptions) => {
      const root = projects.create(
        'export const ok = 1;\n',
        { skipLibCheck: true, ...compilerOptions },
        {
          [`src/extra.${extension}`]: source,
        },
      );
      const file = `src/extra.${extension}`;
      const report: MutationReport = {
        files: {
          [file]: {
            mutants: [
              mutantFor(source, { from: 'return 1', replacement: "return 'wrong'" }),
              mutantFor(source, { from: 'return 1', replacement: 'return 2' }),
            ],
          },
        },
      };

      expect(statusesOf(await check(root, report), file)).toEqual(['CompileError', 'Survived']);
      expect(readdirSync(root).sort()).toEqual(['src', 'tsconfig.json']);
    });

    it('leaves files outside the tsconfig, invalid locations, and outside paths untouched', async () => {
      const source = 'export const x: number = 1;\n';
      const root = projects.create(
        source,
        { skipLibCheck: true },
        {
          'other/extra.ts': 'export const y = 1;\n',
        },
      );
      const report: MutationReport = {
        files: {
          'src/main.ts': {
            mutants: [
              {
                mutatorName: 'MissingReplacement',
                status: 'Survived',
                location: { start: { line: 1, column: 1 }, end: { line: 1, column: 2 } },
              },
              {
                mutatorName: 'BadLine',
                status: 'Survived',
                replacement: '2',
                location: { start: { line: 99, column: 1 }, end: { line: 99, column: 2 } },
              },
              {
                mutatorName: 'BadCol',
                status: 'Survived',
                replacement: '2',
                location: { start: { line: 1, column: 999 }, end: { line: 1, column: 1000 } },
              },
              {
                mutatorName: 'Reversed',
                status: 'Survived',
                replacement: '2',
                location: { start: { line: 1, column: 5 }, end: { line: 1, column: 2 } },
              },
              { mutatorName: 'NoLoc', status: 'Survived', replacement: '2' },
            ],
          },
          'other/extra.ts': {
            mutants: [mutantFor('export const y = 1;\n', { from: '1', replacement: "'str'" })],
          },
          '../outside.ts': {
            mutants: [
              {
                mutatorName: 'Outside',
                status: 'Survived',
                replacement: '2',
                location: { start: { line: 1, column: 1 }, end: { line: 1, column: 2 } },
              },
            ],
          },
        },
      };

      const result = await check(root, report);

      expect(statusesOf(result, 'src/main.ts')).toEqual(Array(5).fill('Survived'));
      expect(statusesOf(result, 'other/extra.ts')).toEqual(['Survived']);
      expect(statusesOf(result, '../outside.ts')).toEqual(['Survived']);
    });
  },
);
