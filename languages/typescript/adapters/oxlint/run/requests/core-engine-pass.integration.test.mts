import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { createProject } from '../../test-support/oxlint-project.mts';
import { removedAfterAll, reportedLines } from '../../test-support/engine-stub.mts';
import { forEachSelectors } from '../../../../preset/eslint-config/strict/strict-control-flow.mts';

const FIXTURES = new URL(
  '../../../../../../engine/tests/fixtures/typescript-core-rules/',
  import.meta.url,
);
const CORE_RULES = new Set(['no-restricted-syntax', 'preserve-caught-error']);

const restricted = [
  { selector: 'ForStatement', message: 'for...of is the only loop.' },
  { selector: 'TSEnumDeclaration', message: 'Do not declare an `enum`.' },
  ...forEachSelectors,
];

const codemod = [
  "root.find(j.Identifier, { name: 'old' }).forEach((path) => path);",
  "j(source).findJSXElements('Button').filter((path) => path).forEach((path) => path);",
  'root.find(j.ImportDeclaration).filter((path) => path).forEach((path) => path);',
  'j(source).forEach((path) => path);',
  'names.filter((name) => name).forEach((name) => name);',
  'names.find((name) => name).forEach((name) => name);',
  '',
].join('\n');

const policy = [
  `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
  'export default [',
  '  {',
  "    files: ['src/**/*.ts'],",
  '    languageOptions: { parser: tseslint.parser },',
  '    rules: {',
  `      'no-restricted-syntax': ['error', ...${JSON.stringify(restricted)}],`,
  "      'preserve-caught-error': ['error', { requireCatchParameter: true }],",
  '    },',
  '  },',
  '];',
].join('\n');

const directives = [
  '// eslint-disable-next-line no-restricted-syntax',
  'for (let index = 0; index < 1; index += 1) {}',
  'for (let index = 0; index < 1; index += 1) {} // eslint-disable-line preserve-caught-error',
  '/* eslint-disable no-restricted-syntax */',
  'enum Hidden { A }',
  '/* eslint-enable no-restricted-syntax */',
  '[1].forEach(String);',
  'try { String(1); } catch (error) { throw new Error("lost"); } // eslint-disable-line',
  '',
].join('\n');

const root = createProject('nitpicker-core-engine-', {
  'policy.mjs': policy,
  'package.json': JSON.stringify({ name: 'app' }),
  'src/catches.ts': readFileSync(new URL('catches.ts', FIXTURES), 'utf8'),
  'src/syntax.ts': readFileSync(new URL('syntax.ts', FIXTURES), 'utf8'),
  'src/directives.ts': directives,
  'src/codemod.ts': codemod,
});

removedAfterAll(root);

async function reported(engine: string): Promise<string[]> {
  const lines = await reportedLines(
    { root, patterns: ['src/**/*.ts'], engine, environment: process.env },
    (file, { ruleId, line, column, endLine, endColumn, message }) =>
      ruleId === undefined || CORE_RULES.has(ruleId)
        ? [file, line, column, endLine, endColumn, ruleId, message].join(' | ')
        : undefined,
  );
  return lines.sort();
}

describe('ESLint core rules handed to the engine', () => {
  it.skipIf(findEngine(process.env) === undefined)(
    'get the same report, unused directives included, as from the rules in the plugin host',
    async () => {
      const [fromEngine, fromRules] = await Promise.all([
        reported(String(findEngine(process.env))),
        reported('off'),
      ]);

      expect(fromEngine).toEqual(fromRules);
      expect(fromEngine.filter((line) => line.includes('Unused eslint-disable'))).not.toEqual([]);
      expect(fromEngine.filter((line) => line.startsWith('directives.ts'))).not.toEqual([]);
      expect(fromEngine.filter((line) => line.startsWith('codemod.ts'))).toHaveLength(2);
    },
  );
});
