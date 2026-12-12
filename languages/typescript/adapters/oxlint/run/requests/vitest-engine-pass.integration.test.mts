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
  '../../../../../../engine/tests/fixtures/typescript-vitest/',
  import.meta.url,
);
const VITEST_RULES = new Set([
  'vitest/expect-expect',
  'vitest/no-conditional-expect',
  'vitest/no-conditional-in-test',
  'vitest/no-identical-title',
  'vitest/valid-expect',
]);

const policy = [
  `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
  `import vitest from ${JSON.stringify(import.meta.resolve('@vitest/eslint-plugin'))};`,
  'export default [',
  '  {',
  "    files: ['src/**/*.ts'],",
  '    languageOptions: { parser: tseslint.parser },',
  '    plugins: { vitest },',
  '    rules: {',
  "      'vitest/expect-expect': ['error', { assertFunctionNames: ['expect', 'assert'] }],",
  "      'vitest/no-conditional-expect': 'error',",
  "      'vitest/no-conditional-in-test': 'error',",
  "      'vitest/no-identical-title': 'error',",
  "      'vitest/valid-expect': ['error', { maxArgs: 2 }],",
  '    },',
  '  },',
  '];',
].join('\n');

const root = createProject('nitpicker-vitest-engine-', {
  'policy.mjs': policy,
  'package.json': JSON.stringify({ name: 'app' }),
  'src/structure.test.ts': readFileSync(new URL('structure.test.ts', FIXTURES), 'utf8'),
  'src/expects.test.ts': readFileSync(new URL('expects.test.ts', FIXTURES), 'utf8'),
  'src/scopes.test.ts': readFileSync(new URL('scopes.test.ts', FIXTURES), 'utf8'),
});

removedAfterAll(root);

const STUB_MESSAGE = 'from the engine';
const stub = writeStubEngine(root, [
  ['src/structure.test.ts', 'vitest/expect-expect', 1, 1, STUB_MESSAGE, 1, 2],
  ['src/scopes.test.ts', '!parse', 1, 1, ''],
]);

async function reported(engine: string): Promise<string[]> {
  const lines = await reportedLines(
    { root, patterns: ['src/**/*.ts'], engine, environment: process.env },
    (file, { ruleId, line, column, endLine, endColumn, message }) =>
      ruleId === undefined || VITEST_RULES.has(ruleId)
        ? [file, line, column, endLine, endColumn, ruleId, message].join(' | ')
        : undefined,
  );
  return lines.sort();
}

describe('vitest plugin rules handed to the engine', () => {
  it.skipIf(findEngine(process.env) === undefined)(
    'get the same report as from the rules in the plugin host',
    async () => {
      const [fromEngine, fromRules] = await Promise.all([
        reported(String(findEngine(process.env))),
        reported('off'),
      ]);

      expect(fromEngine).toEqual(fromRules);
      const rules = new Set(fromEngine.map((line) => line.split(' | ')[5]));
      expect([...VITEST_RULES].filter((ruleId) => !rules.has(ruleId))).toEqual([]);
    },
  );

  it.skipIf(process.platform === 'win32')(
    'report only the engine rows on the files the engine read, and run the rules on the rest',
    async () => {
      const lines = (await reported(stub)).filter((line) => line.includes('vitest/expect-expect'));
      const files = new Set(lines.map((line) => line.split(' | ')[0]));

      expect(lines.filter((line) => line.startsWith('structure.test.ts'))).toEqual([
        `structure.test.ts | 1 | 1 | 1 | 2 | vitest/expect-expect | ${STUB_MESSAGE}`,
      ]);
      expect(files.has('scopes.test.ts')).toBe(true);
      expect(lines.filter((line) => line.includes(STUB_MESSAGE))).toHaveLength(1);
    },
  );
});
