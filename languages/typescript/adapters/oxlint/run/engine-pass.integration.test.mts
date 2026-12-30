import { readFileSync } from 'node:fs';
import path from 'node:path';
import { withEngineNotices } from '../../../../../shared/engine/notices/notice-scope.mts';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import type { LintMessage } from '../plan/oxlint-shapes.mts';
import { spawnJsonAsync } from '../oxlint-process.mts';
import { nativeCompilerPath } from '../../typed-engine/compiler-binary.mts';
import { createProject, lintProject, presetModule } from '../test-support/oxlint-project.mts';
import { removedAfterAll, reportedLines, writeStubEngine } from '../test-support/engine-stub.mts';

const STUB_MESSAGE = 'reported by the stub engine';

const policy = [
  `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
  `import { nitpickerRules } from ${presetModule('eslint-plugin/index.mjs')};`,
  'export default [',
  '  {',
  "    files: ['src/**/*.ts'],",
  '    languageOptions: { parser: tseslint.parser },',
  '    plugins: { nitpicker: nitpickerRules },',
  '    rules: {',
  "      'nitpicker/no-silent-catch': 'error',",
  "      'nitpicker/no-production-console': ['error', { allowStandardStreams: true }],",
  '    },',
  '  },',
  '];',
].join('\n');

const silent = [
  'export function load(read: () => string): string {',
  '  try {',
  '    return read();',
  '  } catch {',
  "    return '';",
  '  }',
  '}',
  '// eslint-disable-next-line nitpicker/no-silent-catch -- nothing to disable',
  "console.log('loaded');",
  "process.stdout.write('done');",
].join('\n');

const root = createProject('nitpicker-engine-pass-', {
  'policy.mjs': policy,
  'package.json': JSON.stringify({ name: 'app' }),
  'tsconfig.json': JSON.stringify({ compilerOptions: { types: [], lib: ['ES2022'] } }),
  'src/first.ts': silent,
  'src/second.ts': silent,
});

const argumentsFile = path.join(root, 'stub-arguments.txt');
const listFile = path.join(root, 'stub-files.tsv');
const stub = writeStubEngine(
  root,
  [
    ['src/first.ts', 'nitpicker/no-silent-catch', 2, 3, STUB_MESSAGE],
    ['src/second.ts', '!parse', 1, 1, ''],
  ],
  { argumentsFile, listFile },
);

removedAfterAll(root);

function describedLine(file: string, { ruleId, line, column, message }: LintMessage): string {
  return [file, line, column, ruleId, message.split('.')[0]].join(' | ');
}

async function reported(engine: string): Promise<string[]> {
  const request = { root, patterns: ['src/**/*.ts'], engine, environment: process.env };
  return (await reportedLines(request, describedLine)).sort();
}

describe('plugin rules handed to the engine', () => {
  it.skipIf(process.platform === 'win32')(
    'replays what the engine found, hands option facts over, and fails on a file only the engine cannot read',
    async () => {
      const { value: lines, failures } = await withEngineNotices(() => reported(stub));
      const silentCatch = lines.filter((line) => line.includes('nitpicker/no-silent-catch'));
      const engineArguments = readFileSync(argumentsFile, 'utf8').split(' ');

      const listed = readFileSync(listFile, 'utf8').replaceAll(/project=[^\t]+/gu, 'project');

      expect(engineArguments[engineArguments.indexOf('--rules') + 1]).toBe(
        'no-production-console,no-silent-catch',
      );
      const facts = 'facts:no-production-console=[{"allowStandardStreams":true}]';
      expect(listed).toBe(
        ['src/first.ts', 'src/second.ts']
          .map((file) => `${[path.join(root, file), file, 'project', facts].join('\t')}\n`)
          .join(''),
      );
      expect(engineArguments).not.toContain('--testing-library-scope');
      expect(silentCatch).toEqual([
        `first.ts | 2 | 3 | nitpicker/no-silent-catch | ${STUB_MESSAGE}`,
      ]);
      expect(failures.map(({ message }) => message)).toEqual([
        "Nitpicker's own lint rules did not run: the engine cannot read src/second.ts (). Rewrite what the engine cannot read as standard JavaScript or TypeScript, or exclude the files.",
      ]);
      expect(lines.filter((line) => line.includes('Unused eslint-disable directive'))).toHaveLength(
        2,
      );
    },
  );

  it.skipIf(findEngine(process.env) === undefined)(
    'reports what the engine found on every file',
    async () => {
      const lines = await reported(String(findEngine(process.env)));

      expect(lines.map((line) => line.split(' | ').slice(0, 4).join(' '))).toEqual(
        ['first.ts', 'second.ts'].flatMap((file) => [
          `${file} 4 5 nitpicker/no-silent-catch`,
          `${file} 8 1 `,
          `${file} 9 1 nitpicker/no-production-console`,
        ]),
      );
    },
  );
});

const typedPolicy = [
  `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
  `import { nitpickerRules } from ${presetModule('eslint-plugin/index.mjs')};`,
  'export default [',
  '  {',
  "    files: ['src/**/*.ts'],",
  '    languageOptions: {',
  '      parser: tseslint.parser,',
  "      parserOptions: { project: './tsconfig.json', tsconfigRootDir: import.meta.dirname },",
  '    },',
  '    plugins: { nitpicker: nitpickerRules },',
  "    rules: { 'nitpicker/no-mutating-method-in-domain': 'error' },",
  '  },',
  '];',
].join('\n');

const mutating = [
  'export function record(seen: Set<number>, when: Date, items: number[]): void {',
  '  seen.add(1);',
  '  when.setTime(0);',
  '  items.push(1);',
  '  // eslint-disable-next-line nitpicker/no-mutating-method-in-domain -- kept for the test',
  "  seen['delete'](2);",
  '}',
].join('\n');

describe('typed plugin rules handed to the engine', () => {
  const typedRoot = createProject('nitpicker-engine-typed-', {
    'policy.mjs': typedPolicy,
    'package.json': JSON.stringify({ name: 'app' }),
    'tsconfig.json': JSON.stringify({
      compilerOptions: { strict: true, types: [], lib: ['ES2022'] },
      include: ['src/**/*.ts'],
    }),
    'src/domain/record.ts': mutating,
  });
  removedAfterAll(typedRoot);
  const legacyRoot = createProject('nitpicker-engine-typed-legacy-', {
    'policy.mjs': typedPolicy,
    'package.json': JSON.stringify({ name: 'app' }),
    'tsconfig.json': JSON.stringify({
      compilerOptions: { strict: true, types: [], lib: ['ES2022'], baseUrl: '.' },
      include: ['src/**/*.ts'],
    }),
    'src/domain/record.ts': mutating,
  });
  removedAfterAll(legacyRoot);

  async function typedLines(root: string): Promise<(string | undefined)[]> {
    const results = await lintProject({
      root,
      patterns: ['src/**/*.ts'],
      projectConfigName: 'tsconfig.json',
    });
    return results.flatMap(({ messages }) =>
      messages.map(({ ruleId, line, column, message }) =>
        [line, column, ruleId, message.split(' changes')[0]?.split(', and ')[1]].join(' | '),
      ),
    );
  }
  const expected = [
    '2 | 3 | nitpicker/no-mutating-method-in-domain | Set.add',
    '3 | 3 | nitpicker/no-mutating-method-in-domain | Date.setTime',
  ];

  it.skipIf(findEngine(process.env) === undefined)(
    'replays the findings without the residual ESLint pass',
    async () => {
      expect(await typedLines(typedRoot)).toEqual(expected);
    },
  );

  it.skipIf(findEngine(process.env) === undefined || nativeCompilerPath() === undefined)(
    'replays the same findings for a config with options TypeScript 7 removed',
    async () => {
      expect(await typedLines(legacyRoot)).toEqual(expected);
    },
  );
});

const booleanPolicy = typedPolicy
  .replace("files: ['src/**/*.ts']", "files: ['{src,tools}/**/*.ts']")
  .replace(
    "rules: { 'nitpicker/no-mutating-method-in-domain': 'error' }",
    "rules: { 'nitpicker/simpler-boolean-logic': 'error', 'nitpicker/shorter-boolean-logic': 'error' }",
  );

const booleanLogic = [
  'export function same(ready: boolean): boolean {',
  '  return ready ? true : false;',
  '}',
  'export function narrower(a: boolean, b: boolean): boolean {',
  '  return (a && b) || (a && !b);',
  '}',
].join('\n');

const comparisonLogic = [
  'export function differs(a: number, b: number): boolean {',
  '  return !(a === b);',
  '}',
  'export function narrower(a: number, b: number): boolean {',
  '  return (a === 1 && b === 2) || (a === 1 && b !== 2);',
  '}',
].join('\n');

describe('boolean-logic rules handed to the engine', () => {
  const booleanRoot = createProject('nitpicker-engine-boolean-', {
    'policy.mjs': booleanPolicy,
    'package.json': JSON.stringify({ name: 'app' }),
    'tsconfig.json': JSON.stringify({
      compilerOptions: { strict: true, types: [], lib: ['ES2022'] },
      include: ['src/**/*.ts'],
    }),
    'src/logic.ts': booleanLogic,
    'tools/logic.ts': comparisonLogic,
  });
  removedAfterAll(booleanRoot);
  const reported = [
    '2 | 10 | nitpicker/simpler-boolean-logic',
    '5 | 10 | nitpicker/shorter-boolean-logic',
  ];

  it.skipIf(findEngine(process.env) === undefined || nativeCompilerPath() === undefined)(
    'run with the types of the file and replay without the residual ESLint pass',
    async () => {
      const staged: unknown[] = [];
      const results = await lintProject({
        root: booleanRoot,
        patterns: ['src/**/*.ts'],
        projectConfigName: 'tsconfig.json',
        spawnReport: (argumentList, run) => {
          const config = argumentList[argumentList.indexOf('--config') + 1];
          const text: unknown = JSON.parse(readFileSync(String(config), 'utf8'));
          staged.push(fieldOf(text, 'jsPlugins') ?? []);
          return spawnJsonAsync(argumentList, run);
        },
      });
      const lines = results.flatMap(({ messages }) =>
        messages.map(({ ruleId, line, column }) => [line, column, ruleId].join(' | ')),
      );

      expect(lines.sort()).toEqual(reported);
      expect(staged.flat()).toEqual([]);
    },
  );

  it.skipIf(findEngine(process.env) === undefined || nativeCompilerPath() === undefined)(
    'run without types on a file outside the TypeScript project',
    async () => {
      const results = await lintProject({
        root: booleanRoot,
        patterns: ['tools/**/*.ts'],
        projectConfigName: 'tsconfig.json',
      });
      const lines = results.flatMap(({ messages }) =>
        messages.map(({ ruleId, line, column }) => [line, column, ruleId].join(' | ')),
      );

      expect(lines.sort()).toEqual(reported);
    },
  );
});

const fixingPolicy = policy
  .split('\n')
  .filter((line) => !line.includes("'nitpicker/no-"))
  .join('\n')
  .replace('rules: {', "rules: { 'nitpicker/no-comments': 'error',");

describe('fixable plugin rules handed to the engine', () => {
  const fixingRoot = createProject('nitpicker-engine-fixing-', {
    'policy.mjs': fixingPolicy,
    'package.json': JSON.stringify({ name: 'app' }),
    'src/noted.ts':
      'const a = 1; // trailing\nconst b = a/* inline */+1;\n/* alone */\nexport { b };\n',
  });
  removedAfterAll(fixingRoot);

  async function fixingLines(engine: string): Promise<string[]> {
    const lines = await reportedLines(
      { root: fixingRoot, patterns: ['src/**/*.ts'], engine, environment: process.env },
      (file, { ruleId, line, column }) => [file, line, column, ruleId].join(' | '),
    );
    return lines.sort();
  }

  it.skipIf(findEngine(process.env) === undefined)(
    'replays the findings of a rule whose engine rows carry fixes',
    async () => {
      expect(await fixingLines(String(findEngine(process.env)))).toEqual([
        'noted.ts | 1 | 14 | nitpicker/no-comments',
        'noted.ts | 2 | 12 | nitpicker/no-comments',
        'noted.ts | 3 | 1 | nitpicker/no-comments',
      ]);
    },
  );
});
