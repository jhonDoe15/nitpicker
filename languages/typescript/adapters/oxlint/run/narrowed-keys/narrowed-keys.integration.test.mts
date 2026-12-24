import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { HEAD_POLICY_ENV } from '../../../../../../shared/head-policy.mts';
import { typedLinterOf } from '../../programs/typed-linter/typed-linter-choice.mts';
import { removedAfterAll } from '../../test-support/engine-stub.mts';
import { createProject, lintProject, presetModule } from '../../test-support/oxlint-project.mts';

const policy = [
  `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
  `import { nitpickerRules } from ${presetModule('eslint-plugin/index.mjs')};`,
  'export default [',
  '  {',
  "    files: ['src/**/*.ts'],",
  '    languageOptions: {',
  '      parser: tseslint.parser,',
  "      parserOptions: { project: './tsconfig.json', tsconfigRootDir: import.meta.dirname },",
  '    },',
  "    plugins: { nitpicker: nitpickerRules, '@typescript-eslint': tseslint.plugin },",
  '    rules: {',
  "      '@typescript-eslint/no-deprecated': 'error',",
  '    },',
  '  },',
  "  { files: ['src/domain/**'], rules: { 'nitpicker/no-mutating-method-in-domain': 'error' } },",
  '];',
].join('\n');

const source = [
  'type EnumMember = {',
  "  type: 'enum';",
  '  /** @deprecated always false */',
  '  computed: boolean;',
  '};',
  "type Member = { type: 'member'; computed: boolean };",
  'declare function use(node: Member | EnumMember): void;',
  "use({ type: 'member', computed: true });",
  "use({ type: 'enum', computed: true });",
].join('\n');

const typedPolicy = { tools: { eslint: { typedLinter: 'tsrs' } } };
const root = createProject('nitpicker-narrowed-keys-run-', {
  'policy.mjs': policy,
  'policy.json': JSON.stringify(typedPolicy),
  'package.json': JSON.stringify({ name: 'app' }),
  'tsconfig.json': JSON.stringify({
    compilerOptions: { strict: true, types: [], lib: ['ES2022'] },
    include: ['src/**/*.ts'],
  }),
  'src/keys.ts': source,
  'src/domain/keys.ts': source,
});
removedAfterAll(root);

describe.skipIf(process.platform === 'win32' || findEngine(process.env) === undefined)(
  'no-deprecated in the linter inside tsrs',
  () => {
    it('reports a key only on the union member that deprecates it', async () => {
      expect(typedLinterOf(typedPolicy, process.env).name).toBe('tsrs');

      const results = await lintProject({
        root,
        patterns: ['src/**/*.ts'],
        projectConfigName: 'tsconfig.json',
        environment: { ...process.env, [HEAD_POLICY_ENV]: path.join(root, 'policy.json') },
      });

      const places = results.flatMap(({ filePath, messages }) =>
        messages.map(({ ruleId, line, column }) =>
          [path.relative(root, filePath), line, column, ruleId].join(' | '),
        ),
      );
      expect(places.toSorted((left, right) => left.localeCompare(right))).toEqual([
        'src/domain/keys.ts | 9 | 21 | @typescript-eslint/no-deprecated',
        'src/keys.ts | 9 | 21 | @typescript-eslint/no-deprecated',
      ]);
    });
  },
);
