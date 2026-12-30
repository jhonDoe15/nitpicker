import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { nativeCompilerPath } from '../../../typed-engine/compiler-binary.mts';
import { createProject, lintProject, presetModule } from '../../test-support/oxlint-project.mts';
import { removedAfterAll } from '../../test-support/engine-stub.mts';
import { isFunctionalRuleOnEngine } from '../../../../preset/eslint-plugin/type-identity/functional-engine.mts';
import { typedDomainPolicy } from '../../../../preset/eslint-config/test-support/typed-domain-rules.mts';
import { type EngineRequests, functionalRulesOnEngine } from './engine-requests.mts';

const typedDomainRules = await typedDomainPolicy();
const ENGINE_TESTS = new URL('../../../../../../engine/tests/', import.meta.url);
const FIXTURE = 'src/basics/parameters.ts';

const policy = [
  `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
  `import { functionalPlugin } from ${presetModule('eslint-plugin/type-identity/functional-plugin.mjs')};`,
  'export default [',
  '  {',
  "    files: ['src/**/*.ts'],",
  '    languageOptions: {',
  '      parser: tseslint.parser,',
  "      parserOptions: { project: './tsconfig.json', tsconfigRootDir: import.meta.dirname },",
  '    },',
  '    plugins: { functional: functionalPlugin },',
  '    rules: {',
  "      'functional/prefer-immutable-types':",
  `        ${JSON.stringify(typedDomainRules['functional/prefer-immutable-types'])},`,
  '    },',
  '  },',
  '];',
].join('\n');

function expectedLines(): string[] {
  const rows: unknown = JSON.parse(
    readFileSync(new URL('expected/typescript-typed-immutable.json', ENGINE_TESTS), 'utf8'),
  );
  return (Array.isArray(rows) ? rows : [])
    .filter((row): row is unknown[] => Array.isArray(row) && row[0] === FIXTURE)
    .map(([, ruleId, line, column, message]) => [line, column, ruleId, message].join(' | '))
    .sort();
}

const root = createProject('nitpicker-immutable-engine-', {
  'policy.mjs': policy,
  'package.json': JSON.stringify({ name: 'app' }),
  'tsconfig.json': JSON.stringify({
    compilerOptions: { strict: true, target: 'es2022', types: [], lib: ['es2022', 'dom'] },
    include: ['src/**/*.ts'],
  }),
  'src/domain/parameters.ts': readFileSync(
    new URL(`fixtures/typescript-typed-immutable/${FIXTURE}`, ENGINE_TESTS),
    'utf8',
  ),
});

removedAfterAll(root);

describe('prefer-immutable-types handed to the engine', () => {
  it.skipIf(findEngine(process.env) === undefined || nativeCompilerPath() === undefined)(
    'replays what the plugin rule reports on a domain file without the residual ESLint pass',
    async () => {
      const results = await lintProject({
        root,
        patterns: ['src/**/*.ts'],
        projectConfigName: 'tsconfig.json',
      });
      const lines = results.flatMap(({ messages }) =>
        messages.map(({ ruleId, line, column, message }) =>
          [line, column, ruleId, message].join(' | '),
        ),
      );

      expect(lines.sort()).toEqual(expectedLines());
      expect(lines).toHaveLength(12);
    },
  );

  it('keeps the rule with the plugin for a group with immutability settings', () => {
    const rules = {
      'functional/no-let': 'error',
      'functional/prefer-immutable-types': [
        'error',
        { enforcement: 'ReadonlyDeep', variables: { ignoreInFunctions: true } },
      ],
    };
    const requests: Pick<EngineRequests, 'isFunctionalRuleOnEngine'> = { isFunctionalRuleOnEngine };
    const plain = { files: ['src/domain/a.ts'], rules };
    const tuned = { ...plain, settings: { immutability: { overrides: [] } } };

    expect(functionalRulesOnEngine([plain], requests)).toEqual([
      'functional/no-let',
      'functional/prefer-immutable-types',
    ]);
    expect(functionalRulesOnEngine([plain, tuned], requests)).toEqual(['functional/no-let']);
  });
});
