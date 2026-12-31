import { Linter } from 'eslint';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import tseslint from 'typescript-eslint';
import { afterAll, describe, expect, it, vi } from 'vitest';
import { productionRuntimeRule } from '../../../../../test-roots/test-support/runtime-rule.mts';

const roots: string[] = [];

afterAll(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

const PACKAGE = {
  'package.json': '{"name":"util","private":true}',
  'policy.json': JSON.stringify({ layout: { sourceRoots: ['.'] } }),
  'uniq.ts': 'export function uniq(values: number[]) { return [...new Set(values)]; }',
  'extract.mjs': 'export default function extract() { return 1; }',
  'tsconfig.json': JSON.stringify({
    compilerOptions: { baseUrl: '.', lib: ['esnext'], types: [] },
  }),
  'data.json': '{}',
  'decl.d.ts': 'export declare const declared: number;',
  'types.ts': 'export type Row = { readonly id: number };',
  'test/helpers.ts': 'export const rows = [1, 1];',
  'test/typed.ts': "import type { uniq } from '../uniq';\nexport const typed = 1;",
  'test/run.ts': "import { uniq } from '../uniq';\nexport const run = () => uniq([1]);",
  'vitest.config.ts': 'export default {};',
  'mocks/handlers.ts': 'export const handlers = [];',
  'node_modules/lib/package.json': '{"name":"lib","main":"index.js"}',
  'node_modules/lib/index.js': 'module.exports = 1;',
};

function findings(
  test: string,
  code: string,
  files: Readonly<Record<string, string>> = PACKAGE,
): string[] {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-package-production-'));
  roots.push(root);
  for (const [file, text] of Object.entries({ ...files, [test]: code })) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), text);
  }
  vi.stubEnv('NITPICKER_POLICY', path.join(root, 'policy.json'));
  try {
    return new Linter({ cwd: root })
      .verify(
        code,
        [
          {
            files: ['**/*.ts', '**/*.mjs'],
            languageOptions: { parser: tseslint.parser },
            plugins: { nitpicker: { rules: { runtime: productionRuntimeRule(process.cwd()) } } },
            rules: { 'nitpicker/runtime': 'error' },
          },
        ],
        path.join(root, test),
      )
      .map(({ message }) => message.split(' (')[0] ?? '');
  } finally {
    vi.unstubAllEnvs();
  }
}

const MISSING = 'This test imports no production code at runtime';

describe('a test in a package analysed from its own folder', () => {
  it.each([
    ['uniq.test.ts', "import { uniq } from './uniq';\nit('dedupes', () => uniq([1]));"],
    ['extract.test.mjs', "import extract from './extract.mjs';\nit('reads', () => extract());"],
    ['lib/a.test.ts', "import { uniq } from '../uniq';\nit('dedupes', () => uniq([1]));"],
    ['lib/b.test.ts', "import { uniq } from 'uniq';\nit('dedupes', () => uniq([1]));"],
  ])('uses production code when it imports a module of the package: %s', (test, code) => {
    expect(findings(test, code)).toEqual([]);
  });

  it.each([
    [
      'only a library and a type',
      "import lib from 'lib';\nimport type { Row } from './types';\nit('a', () => lib);",
    ],
    ['only a json file', "import data from './data.json';\nit('a', () => data);"],
    ['only a declaration file', "import { declared } from './decl';\nit('a', () => declared);"],
    ['only a file of a dependency', "import lib from 'lib/index.js';\nit('a', () => lib);"],
    [
      'only a helper in the test folder',
      "import { rows } from './test/helpers';\nit('a', () => rows);",
    ],
  ])('is still reported when it imports %s', (_name, code) => {
    expect(findings('uniq.test.ts', code)).toEqual([MISSING]);
  });

  it('only counts the source roots when the package has them', () => {
    const code = "import { uniq } from '../uniq';\nit('dedupes', () => uniq([1]));";
    const files = {
      'package.json': '{"name":"app","private":true}',
      'policy.json': JSON.stringify({ layout: { sourceRoots: ['src'] } }),
      'uniq.ts': 'export function uniq(values: number[]) { return values; }',
      'src/a.ts': 'export const a = 1;',
    };
    expect(findings('tools/uniq.test.ts', code, files)).toEqual([MISSING]);
  });
});

describe('the ways a test can load production code', () => {
  it.each(["import './uniq';", "import { run } from './test/run';\nit('a', () => run());"])(
    'accepts %s',
    (code) => {
      expect(findings('uniq.test.ts', code)).toEqual([]);
    },
  );

  it.each([
    "import { typed } from './test/typed';\nit('a', () => typed);",
    "it('a', () => import(name));",
  ])('reports %s', (code) => {
    expect(findings('uniq.test.ts', code)).toEqual([MISSING]);
  });

  it('counts no file as package production without a package manifest', () => {
    const files = {
      'policy.json': PACKAGE['policy.json'],
      'uniq.ts': PACKAGE['uniq.ts'],
    };
    const code = "import { uniq } from './uniq';\nit('dedupes', () => uniq([1]));";
    expect(findings('uniq.test.ts', code, files)).toEqual([MISSING]);
  });
});
