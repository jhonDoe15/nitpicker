import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { ESLint } from 'eslint';
import ts from 'typescript';
import tseslint from 'typescript-eslint';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { functionalPlugin } from './functional-plugin.mts';

const fixtures = {
  'a-nested.ts':
    'export function rows(grid: readonly (readonly string[])[]): number { return grid.length; }\n',
  'b-plain.ts': 'export function names(list: readonly string[]): number { return list.length; }\n',
  'c-alias.ts':
    'export function rowsAlias(grid: ReadonlyArray<ReadonlyArray<string>>): number { return grid.length; }\n',
  'd-map.ts':
    'export function lookup(m: ReadonlyMap<string, ReadonlyMap<string, readonly string[]>>): number ' +
    '{ return m.size; }\n',
  'e-inner-mutable.ts':
    'export function bad(grid: readonly (string[])[]): number { return grid.length; }\n',
  'f-plain-mutable.ts': 'export function worse(list: string[]): number { return list.length; }\n',
  'g-recursive.ts':
    'export interface Tree<T> { readonly kids: readonly Tree<readonly T[]>[] }\n' +
    'export function size(tree: Tree<string>): number { return tree.kids.length; }\n',
  'h-mutable-tree.ts':
    'import type { Tree } from "./g-recursive";\n' +
    'export function heights(tree: Tree<string[]>): number { return tree.kids.length; }\n',
};

function parameterBelowReadonlyDeep(actual: string) {
  return [
    `Parameter should have an immutability of at least "ReadonlyDeep" (actual: "${actual}").`,
  ];
}

const expectedFindings = {
  'a-nested.ts': [],
  'b-plain.ts': [],
  'c-alias.ts': [],
  'd-map.ts': [],
  'e-inner-mutable.ts': parameterBelowReadonlyDeep('ReadonlyShallow'),
  'f-plain-mutable.ts': parameterBelowReadonlyDeep('Mutable'),
  'g-recursive.ts': [],
  'h-mutable-tree.ts': parameterBelowReadonlyDeep('ReadonlyShallow'),
};

const root = mkdtempSync(path.join(os.tmpdir(), 'nitpicker-immutable-identity-'));
const directory = path.join(root, 'src/main/features/grids/domain');
mkdirSync(directory, { recursive: true });
for (const [name, code] of Object.entries(fixtures)) {
  writeFileSync(path.join(directory, name), code);
}

const compilerOptions = {
  strict: true,
  target: ts.ScriptTarget.ES2022,
  module: ts.ModuleKind.ESNext,
  lib: ['lib.es2022.d.ts'],
  types: [],
  noEmit: true,
};
const libraryFiles = new Map<string, ts.SourceFile | undefined>();

function compilerHostSharingLibraryFiles() {
  const host = ts.createCompilerHost(compilerOptions);
  const readSourceFile = host.getSourceFile.bind(host);
  host.getSourceFile = (fileName, ...rest) => {
    if (fileName.startsWith(root)) {
      return readSourceFile(fileName, ...rest);
    }
    if (!libraryFiles.has(fileName)) {
      libraryFiles.set(fileName, readSourceFile(fileName, ...rest));
    }
    return libraryFiles.get(fileName);
  };
  return host;
}

function freshProgram() {
  return ts.createProgram(
    Object.keys(fixtures).map((name) => path.join(directory, name)),
    compilerOptions,
    compilerHostSharingLibraryFiles(),
  );
}

function createLinter(program: ts.Program) {
  return new ESLint({
    cwd: root,
    overrideConfigFile: true,
    overrideConfig: [
      {
        files: ['**/*.ts'],
        languageOptions: { parser: tseslint.parser, parserOptions: { programs: [program] } },
        plugins: { functional: functionalPlugin },
        rules: { 'functional/prefer-immutable-types': ['error', { enforcement: 'ReadonlyDeep' }] },
      },
    ],
  });
}

async function lintInOrder(names: string[]) {
  const eslint = createLinter(freshProgram());
  const found: Record<string, string[]> = {};
  for (const name of names) {
    const [result] = await eslint.lintFiles([path.join(directory, name)]);
    if (result === undefined) {
      throw new Error(`No lint result for ${name}`);
    }
    found[name] = result.messages.map((message) => message.message);
  }
  return found;
}

const orders = {
  forward: Object.keys(fixtures),
  reversed: Object.keys(fixtures).toReversed(),
};

const linted: Record<string, Record<string, string[]>> = {};

beforeAll(async () => {
  vi.stubEnv('NODE_ENV', 'production');
  try {
    for (const [order, names] of Object.entries(orders)) {
      linted[order] = await lintInOrder(names);
    }
  } finally {
    vi.unstubAllEnvs();
  }
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('prefer-immutable-types with nested readonly types and the process-wide type cache', () => {
  it.each(Object.keys(orders))(
    'reports exactly the mutable parameters when a fresh program lints the files %s',
    (order) => {
      expect(linted[order]).toEqual(expectedFindings);
    },
  );
});

describe('prefer-immutable-types on a file without type information', () => {
  it('stops with the parser message, as the original rule does', async () => {
    const file = path.join(directory, 'b-plain.ts');
    const eslint = new ESLint({
      cwd: root,
      overrideConfigFile: true,
      overrideConfig: [
        {
          files: ['**/*.ts'],
          languageOptions: { parser: tseslint.parser },
          plugins: { functional: functionalPlugin },
          rules: { 'functional/prefer-immutable-types': 'error' },
        },
      ],
    });

    await expect(
      eslint.lintText(fixtures['b-plain.ts'], { filePath: file }),
    ).rejects.toHaveProperty(
      'message',
      [
        "You have used a rule which requires type information, but don't have parserOptions set to " +
          'generate type information for this file. See https://tseslint.com/typed-linting for ' +
          'enabling linting with type information.',
        'Parser: typescript-eslint/parser',
        `Occurred while linting ${file}:1`,
        'Rule: "functional/prefer-immutable-types"',
      ].join('\n'),
    );
  });
});

describe('prefer-immutable-types handed something that is not a rule context', () => {
  it('listens to nothing', () => {
    const rule = functionalPlugin.rules['prefer-immutable-types'];

    const context = { cwd: '/repo', filename: '/repo/a.ts', sourceCode: {} };

    expect(Reflect.apply(rule.create.bind(rule), undefined, [context])).toEqual({});
  });
});
