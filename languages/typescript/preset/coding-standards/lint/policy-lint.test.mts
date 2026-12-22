import { rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { createProject } from '../../../adapters/oxlint/test-support/oxlint-project.mts';
import { withEngineNotices } from '../../../../../shared/engine/notices/notice-scope.mts';
import { readHeadPolicy } from '../../../adapters/typed/head-policy.mts';
import { headPolicyEnvironment } from '../../../../../shared/head-policy.mts';
import { lintPolicy } from './policy-lint.mts';

const policyRoot = path.resolve(import.meta.dirname, '../../../../..');

const WRAPPED =
  "try { return read(); } catch (error) { throw new Error('failed: ' + String(error)); }";

const SOURCES: Readonly<Record<string, string>> = {
  'src/main/helper.ts': 'export const value = 1;\n',
  'src/main/wrap.ts': `export function load(read: () => string): string {\n  // eslint-disable-next-line nitpicker/preserve-error-cause\n  ${WRAPPED}\n}\n`,
  'src/main/[id].ts': `export function parse(read: () => string): string { ${WRAPPED} }\n`,
  'src/main/__tests__/consumer.test.ts':
    "import { vi, it } from 'vitest'; vi.mock('../helper.js'); it('polls', async () => { vi.useFakeTimers(); await vi.waitFor(() => {}); });\n",
  'src/main/broken.ts': 'export const = ;\n',
};

const REJECTED_BY_TYPESCRIPT: Readonly<Record<string, string>> = {
  'src/main/shape.ts': 'export abstract class Shape { abstract area() {} }\n',
  'src/main/parse.ts': `export function parse(read: () => string): string { ${WRAPPED} }\n`,
};

const HEAD_POLICY_VARIABLE = Object.keys(headPolicyEnvironment(''))[0] ?? '';

const roots: string[] = [];

afterEach(() => {
  vi.unstubAllEnvs();
});

afterAll(() => {
  for (const root of roots) {
    rmSync(root, { recursive: true, force: true });
  }
});

function project(sources: Readonly<Record<string, string>>): Project {
  const root = createProject('coding-standards-lint-', sources);
  roots.push(root);
  return { root, files: Object.keys(sources).map((file) => path.join(root, file)) };
}

type Project = { readonly root: string; readonly files: readonly string[] };

const ESLINT_ROUTE = {
  engine: () => Promise.resolve(undefined),
  headPolicy: () => {
    const policy = readHeadPolicy();
    return { ...policy, tools: { ...policy.tools, eslint: { engine: 'eslint' } } };
  },
};

async function reported({ root, files }: Project, engine?: string) {
  const results = await lintPolicy({
    root,
    policyRoot,
    files,
    environment: { ...process.env, NITPICKER_ENGINE: engine ?? 'off' },
    ...(engine === undefined ? { routes: ESLINT_ROUTE } : {}),
  });
  return results
    .filter((result) => result.messages.length > 0)
    .map((result) => ({
      file: path.relative(root, result.filePath),
      messages: result.messages.map(
        ({ ruleId, message, fatal, line, column, endLine, endColumn }) => ({
          ruleId,
          message,
          fatal,
          line,
          column,
          endLine,
          endColumn,
        }),
      ),
    }))
    .sort((left, right) => left.file.localeCompare(right.file, 'en'));
}

describe('coding-standards policy lint', () => {
  it('reports the expected rules through ESLint', async () => {
    const eslint = await reported(project(SOURCES));
    expect(
      eslint.map(({ file, messages }) => [
        file,
        messages
          .map(({ ruleId }) => ruleId ?? 'unparsed')
          .toSorted((left, right) => left.localeCompare(right, 'en')),
      ]),
    ).toEqual([
      [
        'src/main/__tests__/consumer.test.ts',
        ['nitpicker/no-internal-module-mocks', 'nitpicker/no-wait-for-with-fake-timers'],
      ],
      ['src/main/[id].ts', ['nitpicker/preserve-error-cause']],
      ['src/main/broken.ts', ['unparsed']],
      ['src/main/wrap.ts', ['nitpicker/preserve-error-cause']],
    ]);
  });

  it('lints nothing and notes it when the engine is off', async () => {
    const { value, runNotes, failures } = await withEngineNotices(() =>
      reported(project(SOURCES), 'off'),
    );

    expect([value, failures]).toEqual([[], []]);
    expect(runNotes.map(({ tool, message }) => [tool, message])).toEqual([
      [
        'coding-standards',
        'The coding-standards rules did not run: the engine is off (NITPICKER_ENGINE=off) or has no binary ' +
          'for this platform. nitpicker does not start ESLint or oxlint in their place; install or fix the ' +
          'engine to check them.',
      ],
    ]);
  });

  it.skipIf(findEngine(process.env) === undefined).each([
    ['files the compiler accepts', SOURCES],
    ['a file only the compiler rejects', REJECTED_BY_TYPESCRIPT],
  ])(
    'reports the same messages through the engine as through ESLint for %s',
    async (_, sources) => {
      const sample = project(sources);
      const [engine, eslint] = await Promise.all([
        reported(sample, String(findEngine(process.env))),
        reported(sample),
      ]);

      expect(engine).toEqual(eslint);
    },
  );

  it('lints nothing for a project without code files', async () => {
    expect(await lintPolicy({ root: policyRoot, policyRoot, files: [], environment: {} })).toEqual(
      [],
    );
  });
});

describe('coding-standards policy lint of one package after another', () => {
  it('applies the exceptions of the package it lints, not of the one before', async () => {
    const wrapped = project({
      'src/main/parse.ts': REJECTED_BY_TYPESCRIPT['src/main/parse.ts'] ?? '',
    });
    const excepted = path.join(wrapped.root, 'head-policy.json');
    const exception = { rule: 'nitpicker/preserve-error-cause', paths: ['**'], reason: 'legacy' };
    writeFileSync(excepted, JSON.stringify({ exceptions: [exception] }));

    vi.stubEnv(HEAD_POLICY_VARIABLE, excepted);
    const first = await reported(wrapped);
    vi.unstubAllEnvs();
    const second = await reported(wrapped);

    expect(first).toEqual([]);
    expect(second.map((entry) => entry.file)).toEqual(['src/main/parse.ts']);
  });
});
