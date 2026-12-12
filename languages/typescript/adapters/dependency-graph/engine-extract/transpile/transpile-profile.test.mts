import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import ts from 'typescript';
import { afterAll, describe, expect, it } from 'vitest';
import { callOf } from '../test-support/cruiser-calls.mts';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { ENGINE_SWITCH, engineExtraction } from '../engine-dependencies.mts';
import { transpileProfile } from './transpile-profile.mts';

const hasEngine = findEngine(process.env) !== undefined;
const EXTRACT = new URL('../extract/', import.meta.resolve('dependency-cruiser'));

const SOURCES: Readonly<Record<string, string>> = {
  'imports.ts': [
    "import type { Only } from './types';",
    "import { type Shape } from './shapes';",
    "import { unused } from './unused';",
    "import { used } from './used';",
    "import {} from './empty';",
    "import './side-effect';",
    "export { type Hidden } from './hidden';",
    "export type { Typed } from './typed';",
    "export {} from './nothing';",
    "export * from './everything';",
    "export type * from './types-only';",
    "export * as space from './space';",
    'export const value: Only | Shape = used;',
    '',
  ].join('\n'),
  'equals.ts': [
    "import unusedEquals = require('./unused-equals');",
    "import usedEquals = require('./used-equals');",
    "import typeEquals = require('./type-equals');",
    "import type onlyType = require('./only-type');",
    "export import exported = require('./exported');",
    'export const value: typeEquals.T | onlyType.T = usedEquals;',
    '',
  ].join('\n'),
  'assigned.ts': "import { A } from './a';\nexport = { a: require('./b'), c: import('./c'), A };\n",
  'view.tsx': [
    "import React from 'react';",
    "import * as Everything from 'react-everything';",
    "import { Thing } from './thing';",
    'export const View = (props: object) => <><Thing {...props} key="k" /></>;',
    'export const Plain = () => <div />;',
    'export const Shown = typeof Everything;',
    '',
  ].join('\n'),
  'keyless.tsx': [
    "import React from 'react';",
    "import { createElement } from 'react';",
    "import { jsx } from 'react/jsx-runtime';",
    "import { jsxDEV } from 'react/jsx-dev-runtime';",
    "import { h } from 'preact';",
    "import { a } from 'preact/jsx-runtime';",
    'export const Spread = (p: object) => <div {...{ a: 1 }} key="k" {...p} />;',
    'export type T = typeof createElement | typeof jsx | typeof jsxDEV | typeof h | typeof a;',
    '',
  ].join('\n'),
  'created.tsx': [
    "import { createElement } from 'react';",
    "import { h } from 'preact';",
    'export const Spread = (p: object) => <div {...p} key="k" />;',
    'export type T = typeof createElement | typeof h;',
    '',
  ].join('\n'),
  'casts.ts': "import { A } from './a';\nexport const y = <A>(null as unknown);\n",
  'fields.ts': [
    "import { A } from './a';",
    "export class C { x = A; static { void 0; } m() { return import('./inner'); } }",
    "export const later = () => import('./later');",
    '',
  ].join('\n'),
  'decorated.ts':
    "class Z { @dec m() {} }\nexport { default } from './m1';\ndeclare const dec: never;\n",
  'tags.tsx': "import b1 from './m3';\nimport b2 from './m4';\nexport const x = <b1 />;\nb2;\n",
  'keyword.ts': "export * as default from './tg';\nexport class A { x = 1 }\n",
};

const PROFILES: readonly Readonly<Record<string, unknown>>[] = [
  { module: 'ESNext' },
  { module: 'ESNext', verbatimModuleSyntax: true },
  { module: 'NodeNext', moduleResolution: 'NodeNext' },
  { module: 'NodeNext', moduleResolution: 'NodeNext', verbatimModuleSyntax: true },
  { module: 'Node16', moduleResolution: 'Node16', verbatimModuleSyntax: false },
  { module: 'ESNext', jsx: 'react-jsx' },
  { module: 'ESNext', jsx: 'preserve' },
  { module: 'ESNext', jsx: 'react' },
  { module: 'ESNext', jsx: 'react-native' },
  {
    module: 'NodeNext',
    moduleResolution: 'NodeNext',
    jsx: 'react-jsxdev',
    jsxImportSource: 'preact',
  },
  { module: 'Node20', moduleResolution: 'Node16', verbatimModuleSyntax: true, jsx: 'react-jsx' },
  { module: 'ESNext', target: 'ES2021' },
  { module: 'NodeNext', moduleResolution: 'NodeNext', target: 'ES2022' },
  { module: 'ESNext', target: 'ESNext' },
  { module: 'ES2020', experimentalDecorators: false, emitDecoratorMetadata: false },
  { module: 'ES2022', jsx: 'react-jsx', target: 'ES2024', preserveValueImports: false },
];

const FIELD_TARGETS: ReadonlySet<unknown> = new Set(['ES2022', 'ES2024', 'ESNext']);

const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-transpile-profile-'));

function sourcesIn(name: string): string {
  const directory = path.join(folder, name);
  mkdirSync(directory);
  for (const [file, text] of Object.entries(SOURCES))
    writeFileSync(path.join(directory, file), text);
  return directory;
}

afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

type Cruise = { readonly directory: string; readonly tsConfig: ts.ParsedCommandLine };

async function cruiserExtraction(file: string, { directory, tsConfig }: Cruise): Promise<unknown> {
  const tsc: unknown = await import(new URL('tsc/extract.mjs', EXTRACT).href);
  const acorn: unknown = await import(new URL('acorn/extract.mjs', EXTRACT).href);
  const helpers: unknown = await import(new URL('helpers.mjs', EXTRACT).href);
  const options = {
    baseDir: directory,
    moduleSystems: ['es6', 'cjs', 'tsd', 'amd'],
    exoticRequireStrings: [],
    tsPreCompilationDeps: 'specify',
  };
  return callOf(helpers, 'detectPreCompilationNess')(
    callOf(tsc, 'extract')(options, file, { tsConfig }),
    callOf(acorn, 'extract')(options, file, { tsConfig }),
  );
}

function profile(options: Readonly<Record<string, unknown>>): string | undefined {
  return transpileProfile({ tsConfig: { options } });
}

describe('transpile profiles', () => {
  it('names the module format, verbatim imports, the JSX transform and class fields', () => {
    expect(profile({ module: 99, target: 2 })).toBe('');
    expect(profile({ module: 99 })).toBe('mts-fields');
    expect(profile({ module: 199, verbatimModuleSyntax: true, target: 99 })).toBe(
      'cjs,verbatim,fields,decorators',
    );
    expect(profile({ module: 100, verbatimModuleSyntax: false, jsx: 1, target: 8 })).toBe(
      'cjs,tsx',
    );
    expect(profile({ module: 99, jsx: 4, target: 9 })).toBe(
      'tsx,runtime=react/jsx-runtime,source=react,fields',
    );
    expect(profile({ module: 99, jsx: 5, jsxImportSource: 'preact', target: 1 })).toBe(
      'tsx,runtime=preact/jsx-dev-runtime,source=preact',
    );
    expect(profile({ module: 6, experimentalDecorators: false, target: 11 })).toBe('fields');
    expect(profile({ module: 7, preserveValueImports: false, target: 2 })).toBe('');
  });

  it('refuses setups whose transpile the engine does not reproduce', () => {
    const refused = [
      { module: 1 },
      { module: 200 },
      { module: 99, jsx: 2, jsxImportSource: 'preact' },
      { module: 99, jsx: 4, jsxImportSource: 'a,b' },
      { module: 99, jsxFactory: 'h' },
      { module: 5 },
      { module: 99, experimentalDecorators: true },
      { module: 99, emitDecoratorMetadata: true },
      { module: 99, jsxFactory: '' },
      { module: 99, rewriteRelativeImportExtensions: true },
      { module: 99, verbatimModuleSyntax: 'yes' },
      { module: 99, jsx: 6 },
      { module: 99, target: 'es2022' },
    ];

    expect(refused.map(profile)).toEqual(refused.map(() => undefined));
    expect(transpileProfile({ tsConfig: { options: { module: 99 } }, babelConfig: { a: 1 } })).toBe(
      undefined,
    );
  });

  it.skipIf(!hasEngine).each(PROFILES.map((options, index) => [JSON.stringify(options), index]))(
    'keeps the imports dependency-cruiser keeps under %s',
    async (_name, index) => {
      const compilerOptions = PROFILES[index] ?? {};
      const directory = sourcesIn(`profile-${String(index)}`);
      const tsConfig = ts.parseJsonConfigFileContent(
        { compilerOptions, files: [] },
        ts.sys,
        directory,
      );
      const transpile = transpileProfile({ tsConfig });
      const extraction = engineExtraction(
        { baseDirectory: directory, files: Object.keys(SOURCES), transpile: transpile ?? '' },
        { ...process.env, [ENGINE_SWITCH]: 'required' },
      );
      const helpers: unknown = await import(new URL('helpers.mjs', EXTRACT).href);
      const detect = callOf(helpers, 'detectPreCompilationNess');

      const files = [...extraction.keys()];
      const fromEngine = files.map((file) => {
        const found = extraction.get(file);
        return [file, detect(found?.dependencies, found?.kept)];
      });
      const fromCruiser = await Promise.all(
        files.map(async (file) => [file, await cruiserExtraction(file, { directory, tsConfig })]),
      );
      const target = compilerOptions['target'];

      expect(fromEngine).toEqual(fromCruiser);
      expect(typeof transpile).toBe('string');
      expect(extraction.has('casts.ts')).toBe(compilerOptions['jsx'] === undefined);
      expect(extraction.has('fields.ts')).toBe(!FIELD_TARGETS.has(target));
      expect(extraction.has('tags.tsx')).toBe(compilerOptions['verbatimModuleSyntax'] === true);
    },
  );
});
