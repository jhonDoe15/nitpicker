import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { createProject } from '../../test-support/oxlint-project.mts';
import {
  removedAfterAll,
  reportedLines,
  writeStubEngine,
} from '../../test-support/engine-stub.mts';

const FIXTURES = new URL(
  '../../../../../../engine/tests/fixtures/typescript-jest/',
  import.meta.url,
);
const JEST_RULES = new Set([
  'jest/expect-expect',
  'jest/no-conditional-expect',
  'jest/no-conditional-in-test',
  'jest/no-identical-title',
  'jest/valid-expect',
]);

const policy = [
  `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
  `import jest from ${JSON.stringify(import.meta.resolve('eslint-plugin-jest'))};`,
  'export default [',
  '  {',
  "    files: ['src/**/*.ts'],",
  '    languageOptions: { parser: tseslint.parser },',
  '    plugins: { jest },',
  '    rules: {',
  "      'jest/expect-expect': ['error', { assertFunctionNames: ['expect', 'assert'] }],",
  "      'jest/no-conditional-expect': 'error',",
  "      'jest/no-conditional-in-test': 'error',",
  "      'jest/no-identical-title': 'error',",
  "      'jest/valid-expect': 'error',",
  '    },',
  '  },',
  '];',
].join('\n');

const root = createProject('nitpicker-jest-engine-', {
  'policy.mjs': policy,
  'package.json': JSON.stringify({ name: 'app' }),
  'src/structure.test.ts': readFileSync(new URL('structure.test.ts', FIXTURES), 'utf8'),
  'src/expects.test.ts': readFileSync(new URL('expects.test.ts', FIXTURES), 'utf8'),
  'src/imports.test.ts': readFileSync(new URL('imports.test.ts', FIXTURES), 'utf8'),
});

removedAfterAll(root);

const STUB_MESSAGE = 'from the engine';
const stub = writeStubEngine(root, [
  ['src/structure.test.ts', 'jest/expect-expect', 1, 1, STUB_MESSAGE, 1, 2],
  ['src/imports.test.ts', '!parse', 1, 1, ''],
]);

async function reported(engine: string): Promise<string[]> {
  const lines = await reportedLines(
    { root, patterns: ['src/**/*.ts'], engine, environment: process.env },
    (file, { ruleId, line, column, endLine, endColumn, message }) =>
      ruleId === undefined || JEST_RULES.has(ruleId)
        ? [file, line, column, endLine, endColumn, ruleId, message].join(' | ')
        : undefined,
  );
  return lines.sort();
}

describe('jest plugin rules handed to the engine', () => {
  it.skipIf(findEngine(process.env) === undefined)(
    'get the same report as from the rules in the plugin host',
    async () => {
      const [fromEngine, fromRules] = await Promise.all([
        reported(String(findEngine(process.env))),
        reported('off'),
      ]);

      expect(fromEngine).toEqual(fromRules);
      const rules = new Set(fromEngine.map((line) => line.split(' | ')[5]));
      expect([...JEST_RULES].filter((ruleId) => !rules.has(ruleId))).toEqual([]);
    },
  );

  it.skipIf(process.platform === 'win32')(
    'report only the engine rows on the files the engine read, and run the rules on the rest',
    async () => {
      const lines = (await reported(stub)).filter((line) => line.includes('jest/expect-expect'));
      const files = new Set(lines.map((line) => line.split(' | ')[0]));

      expect(lines.filter((line) => line.startsWith('structure.test.ts'))).toEqual([
        `structure.test.ts | 1 | 1 | 1 | 2 | jest/expect-expect | ${STUB_MESSAGE}`,
      ]);
      expect(files.has('imports.test.ts')).toBe(true);
      expect(lines.filter((line) => line.includes(STUB_MESSAGE))).toHaveLength(1);
    },
  );
});
