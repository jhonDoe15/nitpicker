import { afterAll, describe, expect, it } from 'vitest';
import { rmSync } from 'node:fs';
import path from 'node:path';
import { createProject, lintProject } from '../test-support/oxlint-project.mts';
import { spawnJsonAsync } from '../oxlint-process.mts';
import type { ReportSpawner } from './stage-lint.mts';

type Rejection = { pending: number };

function rejectingSpawn(rejection: Rejection): ReportSpawner {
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

const TYPED_POLICY = `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};

const typed = {
  meta: { docs: { requiresTypeChecking: true }, schema: [], messages: {} },
  create: () => ({}),
};

export default [
  {
    files: ['src/**/*.ts'],
    languageOptions: {
      parser: tseslint.parser,
      parserOptions: { project: './tsconfig.json', tsconfigRootDir: import.meta.dirname },
    },
    plugins: { local: { rules: { typed } } },
    rules: { 'local/typed': 'error' },
  },
];
`;

const typedRoot = createProject('nitpicker-oxlint-residual-failure-', {
  'policy.mjs': TYPED_POLICY,
  'tsconfig.json': JSON.stringify({
    compilerOptions: { types: [], lib: ['ES2022'] },
    include: ['src'],
  }),
  'src/store.ts': 'export type Store = { size: number };\n',
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
  rmSync(typedRoot, { recursive: true, force: true });
});

function linted(patterns: readonly string[], rejection: Rejection = { pending: 0 }) {
  return lintProject({
    root,
    patterns,
    runEslintCli: () => Promise.resolve([]),
    spawnReport: rejectingSpawn(rejection),
  });
}

describe('oxlint configurations rejected while linting', () => {
  it('bridges the rejected rule and lints again', async () => {
    const rejection = { pending: 1 };
    const results = await linted(['src/**/*.ts'], rejection);

    expect(rejection.pending).toBe(0);
    expect(
      results.map(({ filePath, messages }) => [
        path.relative(root, filePath),
        messages.map(({ ruleId }) => ruleId),
      ]),
    ).toEqual([['src/plain.ts', ['no-debugger']]]);
  });

  it('stops when the same rule is rejected again after it was bridged', async () => {
    await expect(linted(['src/**/*.ts'], { pending: 2 })).rejects.toThrow(
      'Invalid configuration for rule `no-debugger`',
    );
  });

  it('stops when the residual ESLint pass fails', async () => {
    await expect(
      lintProject({
        root: typedRoot,
        patterns: ['src/**/*.ts'],
        runEslintCli: () => Promise.reject(new Error('ESLint failed')),
      }),
    ).rejects.toThrow('ESLint failed');
  });

  it('lints nothing when no file matches', async () => {
    expect(await linted(['missing/**/*.ts'])).toEqual([]);
  });
});
