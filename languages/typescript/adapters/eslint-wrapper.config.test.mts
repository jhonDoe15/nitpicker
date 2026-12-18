import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fieldOf, listOf } from '../../../shared/values/readers.mts';

const root = mkdtempSync(path.join(tmpdir(), 'eslint-wrapper-'));
const POLICY = path.join(root, 'policy.mjs');
const EXTRA = path.join(root, 'extra.mjs');
const BROKEN = path.join(root, 'broken.mjs');
const PROJECT_CONFIG = path.join(root, 'tsconfig.lint.json');

writeFileSync(
  POLICY,
  `export default [
  { rules: { 'no-debugger': 'error', 'no-console': 'warn' } },
  { languageOptions: { parserOptions: { tsconfigRootDir: '/elsewhere' } } },
  { languageOptions: { parserOptions: { tsconfigRootDir: '/elsewhere', project: './tsconfig.json' } } },
  {
    languageOptions: {
      parser: { parseForESLint() { return {}; } },
      parserOptions: { tsconfigRootDir: '/elsewhere', project: './tsconfig.json' },
    },
  },
  {
    languageOptions: {
      parser: 'not a parser',
      parserOptions: { tsconfigRootDir: '/elsewhere', project: './tsconfig.json' },
    },
  },
];
`,
);
writeFileSync(
  EXTRA,
  `export default [
  { ignores: ['generated/**'] },
  { files: ['src/**'], ignores: ['src/legacy/**'], rules: { 'no-alert': 'error' } },
];
`,
);
writeFileSync(BROKEN, "export default 'not a list';\n");

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

type Entry = Record<string, unknown>;

function entryOf(value: unknown): Entry {
  return typeof value === 'object' && value !== null
    ? Object.fromEntries(Object.entries(value))
    : {};
}

async function wrapped(environment: Record<string, string>): Promise<Entry[]> {
  vi.resetModules();
  for (const [name, value] of Object.entries(environment)) {
    vi.stubEnv(name, value);
  }
  const loaded: unknown = await import('./eslint-wrapper.config.mts');
  return listOf(fieldOf(loaded, 'default')).map((entry) => entryOf(entry));
}

function rulesOf(entries: readonly Entry[]): unknown[] {
  return entries.map((entry) => entry['rules']);
}

const BASE = {
  NITPICKER_DIFF_ESLINT_POLICY_CONFIG: POLICY,
  NITPICKER_DIFF_ESLINT_PROJECT_ROOT: root,
  NITPICKER_DIFF_ESLINT_PROJECT_LAYER: '',
  NITPICKER_DIFF_ESLINT_EXTRA_POLICY_CONFIG: '',
  NITPICKER_DIFF_ESLINT_PROJECT_CONFIG: '',
  NITPICKER_DIFF_ESLINT_ONLY_RULES: '',
};

beforeEach(() => {
  vi.unstubAllEnvs();
});

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('the ESLint wrapper configuration', () => {
  it('exports the policy entries as they are', async () => {
    const entries = await wrapped(BASE);
    expect(rulesOf(entries).slice(0, 1)).toEqual([
      { 'no-debugger': 'error', 'no-console': 'warn' },
    ]);
  });

  it('appends the extra policy scoped by the ignores of its own ignore-only entries', async () => {
    const entries = await wrapped({ ...BASE, NITPICKER_DIFF_ESLINT_EXTRA_POLICY_CONFIG: EXTRA });
    const extra = entries.at(-1);
    expect(extra).toEqual({
      files: ['src/**'],
      ignores: ['src/legacy/**', 'generated/**'],
      rules: { 'no-alert': 'error' },
    });
    expect(entries).toHaveLength(6);
  });

  it('turns off the rules that are not selected', async () => {
    const entries = await wrapped({
      ...BASE,
      NITPICKER_DIFF_ESLINT_ONLY_RULES: JSON.stringify(['no-console']),
    });
    expect(rulesOf(entries).slice(0, 1)).toEqual([{ 'no-debugger': 'off', 'no-console': 'warn' }]);
  });

  it('points the TypeScript project at the project root and its configuration', async () => {
    const entries = await wrapped({
      ...BASE,
      NITPICKER_DIFF_ESLINT_PROJECT_CONFIG: PROJECT_CONFIG,
    });
    const options = entries.map((entry) =>
      fieldOf(fieldOf(entry, 'languageOptions'), 'parserOptions'),
    );
    expect(options.slice(1, 3)).toEqual([
      { tsconfigRootDir: root },
      { tsconfigRootDir: root, project: PROJECT_CONFIG },
    ]);
  });

  it('keeps the project the policy names when no project configuration is given', async () => {
    const entries = await wrapped(BASE);
    const options = entries.map((entry) =>
      fieldOf(fieldOf(entry, 'languageOptions'), 'parserOptions'),
    );
    expect(options.at(2)).toEqual({ tsconfigRootDir: root, project: './tsconfig.json' });
  });

  it('keeps a parser of the policy that can release its compiler', async () => {
    const entries = await wrapped(BASE);
    const parsers = entries.map((entry) => fieldOf(fieldOf(entry, 'languageOptions'), 'parser'));
    expect(parsers.slice(3).map((parser) => typeof fieldOf(parser, 'parseForESLint'))).toEqual([
      'function',
      'undefined',
    ]);
  });

  it('rejects a policy that is not a list of entries', async () => {
    await expect(wrapped({ ...BASE, NITPICKER_DIFF_ESLINT_POLICY_CONFIG: BROKEN })).rejects.toThrow(
      `ESLint policy ${BROKEN} must export a flat configuration array`,
    );
  });

  it('rejects an extra policy that is not a list of entries', async () => {
    await expect(
      wrapped({ ...BASE, NITPICKER_DIFF_ESLINT_EXTRA_POLICY_CONFIG: BROKEN }),
    ).rejects.toThrow(`ESLint policy ${POLICY} must export a flat configuration array`);
  });

  it.each(['NITPICKER_DIFF_ESLINT_POLICY_CONFIG', 'NITPICKER_DIFF_ESLINT_PROJECT_ROOT'])(
    'requires %s',
    async (name) => {
      await expect(wrapped({ ...BASE, [name]: '' })).rejects.toThrow(`${name} is required`);
    },
  );
});
