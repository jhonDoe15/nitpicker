import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { createProject, presetModule } from '../../test-support/oxlint-project.mts';
import {
  removedAfterAll,
  reportedLines,
  writeStubEngine,
} from '../../test-support/engine-stub.mts';

const ENGINE_TESTS = new URL('../../../../../../engine/tests/fixtures/', import.meta.url);

const policy = [
  `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
  `import { functionalPlugin } from ${presetModule('eslint-plugin/type-identity/functional-plugin.mjs')};`,
  'export default [',
  '  {',
  "    files: ['src/**/*.{js,ts}'],",
  '    languageOptions: { parser: tseslint.parser },',
  '    plugins: { functional: functionalPlugin },',
  '    rules: {',
  "      'no-dupe-args': 'error',",
  "      'functional/no-let': 'error',",
  "      'functional/no-classes': 'error',",
  "      'functional/no-this-expressions': 'error',",
  '    },',
  '  },',
  '];',
].join('\n');

function fixture(folder: string, name: string): string {
  return readFileSync(new URL(`${folder}/${name}`, ENGINE_TESTS), 'utf8');
}

const root = createProject('nitpicker-functional-engine-', {
  'policy.mjs': policy,
  'package.json': JSON.stringify({ name: 'app' }),
  'src/declarations.ts': fixture('typescript-functional-rules', 'declarations.ts'),
  'src/classes.ts': fixture('typescript-functional-rules', 'classes.ts'),
  'src/script.js': fixture('typescript-functional-rules', 'script.js'),
  'src/dupe-args.js': fixture('typescript-core-rules', 'dupe-args.js'),
});

removedAfterAll(root);

const RULES = /^(?:no-dupe-args|functional\/)/u;

async function reported(engine: string): Promise<string[]> {
  const lines = await reportedLines(
    { root, patterns: ['src/**/*.{js,ts}'], engine, environment: process.env },
    (file, { ruleId, line, column, endLine, endColumn, message }) =>
      RULES.test(ruleId ?? '')
        ? [file, line, column, endLine, endColumn, ruleId, message].join(' | ')
        : undefined,
  );
  return lines.sort();
}

describe('functional rules and no-dupe-args handed to the engine', () => {
  it.skipIf(findEngine(process.env) === undefined)(
    'gets the same report from the engine as from the plugin rules',
    async () => {
      const [fromEngine, fromRules] = await Promise.all([
        reported(String(findEngine(process.env))),
        reported('off'),
      ]);

      expect(fromEngine).toEqual(fromRules);
      expect(new Set(fromEngine.map((line) => line.split(' | ')[5]))).toEqual(
        new Set([
          'no-dupe-args',
          'functional/no-let',
          'functional/no-classes',
          'functional/no-this-expressions',
        ]),
      );
    },
  );

  it.skipIf(process.platform === 'win32')('reports what the engine found', async () => {
    const stub = writeStubEngine(root, [
      ['src/classes.ts', 'functional/no-classes', 1, 1, 'from the engine', 1, 2],
      ['src/dupe-args.js', 'no-dupe-args', 1, 1, 'from the engine too', 1, 2],
    ]);

    expect(await reported(stub)).toEqual([
      'classes.ts | 1 | 1 | 1 | 2 | functional/no-classes | from the engine',
      'dupe-args.js | 1 | 1 | 1 | 2 | no-dupe-args | from the engine too',
    ]);
  });
});
