import { afterAll, describe, expect, it } from 'vitest';
import { rmSync } from 'node:fs';
import path from 'node:path';
import { createProject, lintProject } from '../test-support/oxlint-project.mts';
import { spawnJsonAsync } from '../oxlint-process.mts';
import type { ReportSpawner } from './stage-lint.mts';

const rejection = { pending: 0 };

function rejectingSpawn(): ReportSpawner {
  return (...parameters) => {
    if (rejection.pending > 0) {
      rejection.pending -= 1;
      return Promise.reject(new Error('Invalid configuration for rule `no-debugger`: rejected'));
    }
    return spawnJsonAsync(...parameters);
  };
}

const POLICY = `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};

export default [
  {
    files: ['src/**/*.ts'],
    languageOptions: { parser: tseslint.parser },
    rules: { 'no-debugger': 'error' },
  },
];
`;

const root = createProject('nitpicker-oxlint-rejected-', {
  'policy.mjs': POLICY,
  'src/plain.ts': 'debugger;\n',
});

const DECORATOR_POLICY = `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};

export default [
  {
    files: ['src/**/*.ts'],
    languageOptions: {
      parser: tseslint.parser,
      parserOptions: { project: './tsconfig.json', tsconfigRootDir: import.meta.dirname },
    },
    plugins: { '@typescript-eslint': tseslint.plugin },
    rules: { '@typescript-eslint/consistent-type-imports': 'error' },
  },
];
`;

const decoratedRoot = createProject('nitpicker-oxlint-residual-failure-', {
  'policy.mjs': DECORATOR_POLICY,
  'tsconfig.json': JSON.stringify({
    compilerOptions: {
      experimentalDecorators: true,
      emitDecoratorMetadata: true,
      types: [],
      lib: ['ES2022'],
    },
    include: ['src'],
  }),
  'src/store.ts': 'export type Store = { size: number };\n',
  'src/cats.ts': [
    "import { Store } from './store';",
    'function Injectable() {',
    '  return (target: object) => target;',
    '}',
    '@Injectable()',
    'export class Cats {',
    '  constructor(private readonly store: Store) {}',
    '}',
    '',
  ].join('\n'),
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
  rmSync(decoratedRoot, { recursive: true, force: true });
});

function linted(patterns: readonly string[]) {
  return lintProject({
    root,
    patterns,
    runEslintCli: () => Promise.resolve([]),
    spawnReport: rejectingSpawn(),
  });
}

describe('oxlint configurations rejected while linting', () => {
  it('bridges the rejected rule and lints again', async () => {
    rejection.pending = 1;
    const results = await linted(['src/**/*.ts']);

    expect(rejection.pending).toBe(0);
    expect(
      results.map(({ filePath, messages }) => [
        path.relative(root, filePath),
        messages.map(({ ruleId }) => ruleId),
      ]),
    ).toEqual([['src/plain.ts', ['no-debugger']]]);
  });

  it('stops when the same rule is rejected again after it was bridged', async () => {
    rejection.pending = 2;
    await expect(linted(['src/**/*.ts'])).rejects.toThrow(
      'Invalid configuration for rule `no-debugger`',
    );
  });

  it('stops when the residual ESLint pass fails', async () => {
    await expect(
      lintProject({
        root: decoratedRoot,
        patterns: ['src/**/*.ts'],
        runEslintCli: () => Promise.reject(new Error('ESLint failed')),
      }),
    ).rejects.toThrow('ESLint failed');
  });

  it('lints nothing when no file matches', async () => {
    expect(await linted(['missing/**/*.ts'])).toEqual([]);
  });
});
