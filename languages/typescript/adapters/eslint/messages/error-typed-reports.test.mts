import { rmSync } from 'node:fs';
import path from 'node:path';
import { ESLint } from 'eslint';
import { afterAll, describe, expect, it } from 'vitest';
import { normalizeEslintResults } from '../normalize.mts';
import { lintWithOxlint } from '../../oxlint/oxlint-runner.mts';
import { createProject } from '../../oxlint/test-support/oxlint-project.mts';
import { oxlintOptions } from '../../oxlint/test-support/oxlint-runs.mts';
import { withoutErrorTypedReports } from './error-typed-reports.mts';

const RULES = [
  'no-unsafe-member-access',
  'no-unsafe-call',
  'no-unsafe-assignment',
  'no-unsafe-argument',
  'no-unsafe-return',
  'no-redundant-type-constituents',
].map((rule) => `@typescript-eslint/${rule}`);

const POLICY = `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};

export default [
  {
    files: ['src/**/*.ts'],
    languageOptions: {
      parser: tseslint.parser,
      parserOptions: { project: './tsconfig.json', tsconfigRootDir: import.meta.dirname },
    },
    plugins: { '@typescript-eslint': tseslint.plugin },
    rules: Object.fromEntries(${JSON.stringify(RULES)}.map((rule) => [rule, 'error'])),
  },
];
`;

const TSCONFIG = JSON.stringify({
  compilerOptions: {
    strict: true,
    noEmit: true,
    types: [],
    lib: ['es2023'],
    target: 'es2023',
    module: 'nodenext',
  },
  include: ['src'],
});

const USES = [
  'export function use(): number {',
  '  const client = makeClient();',
  '  client.users.list();',
  '  takeNumber(client.count);',
  '  return client.count;',
  '}',
  'function takeNumber(value: number): number {',
  '  return value;',
  '}',
  'export type Row = MissingRow | null;',
].join('\n');

const BROKEN = `import { makeClient, type MissingRow } from '@acme/not-generated';\n${USES}\n`;

const LEGACY_ANY = [
  'type MissingRow = { readonly id: number } | any;',
  'const makeClient = (): any => JSON.parse("{}") as any;',
  USES,
  '',
].join('\n');

const roots: string[] = [];

afterAll(() => {
  for (const root of roots) rmSync(root, { recursive: true, force: true });
});

function project(): string {
  const root = createProject('nitpicker-error-typed-', {
    'policy.mjs': POLICY,
    'tsconfig.json': TSCONFIG,
    'src/broken.ts': BROKEN,
    'src/legacy.ts': LEGACY_ANY,
  });
  roots.push(root);
  return root;
}

function reported(root: string, results: unknown): string[] {
  return normalizeEslintResults({ value: results, projectRoot: root, analyzerName: 'eslint-lint' })
    .filter(({ rule }) => RULES.includes(rule))
    .map(({ path: file, rule }) => `${file} ${rule}`);
}

const LEGACY = 'src/legacy.ts @typescript-eslint/';

const EXPECTED_ESLINT_LEGACY = [
  `${LEGACY}no-redundant-type-constituents`,
  `${LEGACY}no-redundant-type-constituents`,
  `${LEGACY}no-unsafe-member-access`,
  `${LEGACY}no-unsafe-member-access`,
];

const EXPECTED_OXLINT_LEGACY = [
  `${LEGACY}no-redundant-type-constituents`,
  `${LEGACY}no-redundant-type-constituents`,
  `${LEGACY}no-unsafe-argument`,
  `${LEGACY}no-unsafe-assignment`,
  `${LEGACY}no-unsafe-member-access`,
];

function expectOnlyLegacyReports(found: readonly string[], expected: readonly string[]): void {
  expect([...found].sort()).toEqual(expected);
}

describe('unsafe-any reports on error-typed values', () => {
  it('drops the reports on an unresolved import and keeps them on a legacy any', async () => {
    const root = project();
    const eslint = new ESLint({ cwd: root, overrideConfigFile: path.join(root, 'policy.mjs') });
    const fromEslint = reported(root, await eslint.lintFiles(['src/**/*.ts']));
    const fromOxlint = reported(
      root,
      await lintWithOxlint({
        options: oxlintOptions(root, ['src/**/*.ts']),
        projectConfigPath: undefined,
        environment: {
          ...process.env,
          NITPICKER_DIFF_ESLINT_POLICY_CONFIG: path.join(root, 'policy.mjs'),
          NITPICKER_DIFF_ESLINT_PROJECT_ROOT: root,
        },
        runEslintCli: () => Promise.resolve([]),
      }),
    );

    expectOnlyLegacyReports(fromEslint, EXPECTED_ESLINT_LEGACY);
    expectOnlyLegacyReports(fromOxlint, EXPECTED_OXLINT_LEGACY);
  });

  it('keeps reports of other rules and of an any type that is not an error type', () => {
    const kept = [
      {
        ruleId: '@typescript-eslint/no-unsafe-call',
        message: 'Unsafe call of an `any` typed value.',
      },
      {
        ruleId: '@typescript-eslint/no-unsafe-argument',
        message:
          'Unsafe argument of type `ValidationError` assigned to a parameter of type `number`.',
      },
      {
        ruleId: '@typescript-eslint/no-unsafe-return',
        message: 'Unsafe return of type `errors[]` from function with return type `string[]`.',
      },
      { ruleId: 'no-console', message: 'Unexpected console statement of type error typed.' },
      {
        ruleId: '@typescript-eslint/no-redundant-type-constituents',
        message: "'any' overrides all other types in this union type.",
      },
    ];
    const dropped = [
      'Unsafe return of a value of type error.',
      'Unsafe assignment of an error typed value.',
      'Unsafe argument of type error typed assigned to a parameter of type `number`.',
      'Unsafe member access .stdout on a type that cannot be resolved.',
      'Unsafe call of a type that could not be resolved.',
      'Unsafe spread of an error array type.',
      'Unsafe call of a(n) `error` type typed value.',
      'Unsafe member access .users on an `error` typed value.',
      'Unsafe return of a value of type `error`.',
    ].map((message) => ({ ruleId: '@typescript-eslint/no-unsafe-return', message }));
    const constituent = {
      ruleId: '@typescript-eslint/no-redundant-type-constituents',
      message:
        "'Row1' is an 'error' type that acts as 'any' and overrides all other types in this union type.",
    };

    expect(withoutErrorTypedReports([...kept, ...dropped, constituent])).toEqual(kept);
  });
});
