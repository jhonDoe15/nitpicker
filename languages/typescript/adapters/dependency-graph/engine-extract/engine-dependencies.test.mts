import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import ts from 'typescript';
import { afterAll, describe, expect, it } from 'vitest';
import { callOf, type CruiserCall } from './test-support/cruiser-calls.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import {
  ENGINE_SWITCH,
  engineExtraction,
  readExtraction,
  type EngineExtraction,
} from './engine-dependencies.mts';
const hasEngine = findEngine(process.env) !== undefined;
const POLICY_TSCONFIG = path.resolve(
  import.meta.dirname,
  '../../../preset/defaults/tsconfig.quality.json',
);
const EXTRACT = new URL('../extract/', import.meta.resolve('dependency-cruiser'));

const SOURCES: Readonly<Record<string, string>> = {
  'a.ts': [
    '/// <reference path="./globals.d.ts" />',
    '/// <reference types="node" />',
    "import type { Only } from './types';",
    "import { used, unused } from './values';",
    "import { type Shape } from './shapes';",
    "import {} from './empty';",
    "import './side-effect';",
    "import Keys from './keys';",
    "import fs = require('fs');",
    "export * from './everything';",
    "export { type Hidden } from './hidden';",
    "export { shown } from './shown';",
    'type Keyed = { [Keys.name]: string };',
    "export const lazy = () => import('./lazy');",
    "export const loaded = require('./required');",
    "type Imported = import('./imported').Thing;",
    "declare const ambient: typeof import('./ambient');",
    'export const value: Only | Shape | Keyed | Imported = used;',
    '',
  ].join('\n'),
  'b.tsx': [
    "import React from 'react';",
    "import { Thing } from './thing';",
    'export const View = () => <><div /></>;',
    'export type T = Thing;',
    '',
  ].join('\n'),
  'c.js': [
    "import x from './x';",
    "const y = require('./y');",
    "define(['./amd-one', './amd-two'], () => {});",
    "export default import('./z').then(() => x + y);",
    '',
  ].join('\n'),
  'd.ts': "import { a } from './a';\nnamespace Inner { export const b = a; }\n",
  'e.ts': "export = { a: require('./b') };\n",
  'f.ts': "import './a';\nexport = require('./b');\n",
  'g.ts': "import { A } from './a';\nexport = A;\n",
  'h.ts': "import { A } from './a';\nimport B from './b';\nexport = { k: A.k, b: B };\n",
  'i.ts': "import { A } from './a';\ndeclare const x: { [A.k]: number };\nexport const y = x;\n",
  'j.ts': "import { A } from './a';\ndeclare enum F { Y = A.z }\nexport const y = F.Y;\n",
  'k.ts':
    "import { A } from './a';\ndeclare namespace N { const v: { [A.k]: number }; }\nexport const y = N;\n",
  'l.ts':
    "import { A } from './a';\ndeclare class C { [A.k]: number; m(): void }\nexport const y = C;\n",
  'm.ts':
    "import { A } from './a';\ndeclare module 'x' { const v: { [A.k]: number }; }\nexport {};\n",
  'n.ts': "import { A } from './a';\ndeclare global { var v: { [A.k]: number }; }\nexport {};\n",
  'o.ts':
    "import { A } from './a';\nconst x: { [A.k]: number } = { [A.k]: 1 };\nexport const y = x;\n",
  'p.ts': "import { A } from './a';\nclass C { declare [A.k]: number }\nexport const y = C;\n",
  'r.ts':
    "import { A } from './a';\nnamespace N { declare const v: { [A.k]: number }; }\nexport const y = N;\n",
  's.ts': "import { A } from './a';\nenum F { Y = A.z }\nexport const y = F;\n",
  't.ts': "import { A } from './a';\ndeclare enum F { Y = require('./b') }\nexport const y = F;\n",
  'v.ts':
    "import { A } from './a';\nnamespace N { import X = A.B; export const z = 1; }\nexport {};\n",
  'w.ts': "import { A } from './a';\nimport X = A.B;\nexport {};\n",
  'x.ts': "import { A } from './a';\nimport X = A.B;\nexport const y = X;\n",
  'y.ts': "import { A } from './a';\nimport X = A.B;\nimport Y = X.C;\nexport const y = Y;\n",
  'z.ts':
    "import { A } from './a';\nimport X = A.B;\nimport Y = X.C;\nexport const y: Y = null!;\n",
  'v2.ts': "import { A } from './a';\nexport import X = A.B;\n",
  'w2.ts':
    "import { A } from './a';\nnamespace N { export import X = A.B; }\nexport const y = N;\n",
  'u.d.ts': "import { A } from './a';\nexport const y: { [A.k]: number };\nexport = A;\n",
};

const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-import-extract-'));
for (const [file, text] of Object.entries(SOURCES)) writeFileSync(path.join(folder, file), text);

afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

type CruiserModules = {
  readonly extract: CruiserCall;
  readonly detect: CruiserCall;
  readonly acorn: CruiserCall;
};

async function cruiserModules(): Promise<CruiserModules> {
  const tsc: unknown = await import(new URL('tsc/extract.mjs', EXTRACT).href);
  const acorn: unknown = await import(new URL('acorn/extract.mjs', EXTRACT).href);
  const helpers: unknown = await import(new URL('helpers.mjs', EXTRACT).href);
  return {
    extract: callOf(tsc, 'extract'),
    acorn: callOf(acorn, 'extract'),
    detect: callOf(helpers, 'detectPreCompilationNess'),
  };
}

async function cruiserExtraction(file: string): Promise<unknown> {
  const { extract, acorn, detect } = await cruiserModules();
  const read: unknown = ts.readConfigFile(POLICY_TSCONFIG, (file) => ts.sys.readFile(file)).config;
  const tsConfig = ts.parseJsonConfigFileContent(read, ts.sys, folder, {}, POLICY_TSCONFIG);
  const options = {
    baseDir: folder,
    moduleSystems: ['es6', 'cjs', 'tsd', 'amd'],
    exoticRequireStrings: [],
    tsPreCompilationDeps: 'specify',
  };
  return detect(extract(options, file, { tsConfig }), acorn(options, file, { tsConfig }));
}

function requiredExtraction(file: string): EngineExtraction {
  const extraction = engineExtraction(
    { baseDirectory: folder, files: [file] },
    { ...process.env, [ENGINE_SWITCH]: 'required' },
  ).get(file);
  if (extraction === undefined) {
    throw new Error(`the engine did not extract ${file}`);
  }
  return extraction;
}

describe('import extraction on the engine', () => {
  it.skipIf(!hasEngine).each(Object.keys(SOURCES))(
    'lists the dependencies of %s as dependency-cruiser does',
    async (file) => {
      const { detect } = await cruiserModules();
      const extraction = requiredExtraction(file);
      expect(detect(extraction.dependencies, extraction.kept)).toEqual(
        await cruiserExtraction(file),
      );
    },
  );

  it.skipIf(!hasEngine)('leaves files with an import phase to dependency-cruiser', () => {
    const phased: Readonly<Record<string, string>> = {
      'phased-defer.ts': "import defer * as ns from './a';\nexport const y = ns;\n",
      'phased-source.ts': "import source x from './b';\nexport const y = x;\n",
      'phased-call.ts': "export const y = import.defer('./a');\n",
    };
    for (const [file, text] of Object.entries(phased)) writeFileSync(path.join(folder, file), text);
    const extraction = engineExtraction(
      { baseDirectory: folder, files: Object.keys(phased) },
      { ...process.env, [ENGINE_SWITCH]: 'required' },
    );

    expect(Object.keys(phased).filter((file) => extraction.has(file))).toEqual([]);
  });

  it('reads the engine lines and leaves the unread files to dependency-cruiser', () => {
    const text = [
      JSON.stringify({ schemaVersion: 1, command: 'typescript-import-extract' }),
      JSON.stringify({ file: 'a.ts', dependencies: [['./b', 'import-type-only']], kept: [] }),
      JSON.stringify({ handBack: { file: 'c.ts', reason: 'unparsed', detail: 'a JSX pragma' } }),
      JSON.stringify({ file: 'd.ts', unread: 'a JSX factory pragma' }),
      '',
    ].join('\n');

    expect([...readExtraction(text)]).toEqual([
      [
        'a.ts',
        {
          dependencies: [
            {
              dynamic: false,
              module: './b',
              moduleSystem: 'es6',
              exoticallyRequired: false,
              dependencyTypes: ['type-only', 'import'],
            },
          ],
          kept: [],
          resolved: new Map(),
          missing: new Set(),
        },
      ],
    ]);
  });

  it('checks for the engine when it is required, even with no file to extract', () => {
    const environment = { ...process.env, NITPICKER_ENGINE: 'off', [ENGINE_SWITCH]: 'required' };
    expect(() => engineExtraction({ baseDirectory: folder, files: [] }, environment)).toThrow(
      'no engine binary',
    );
  });

  it('reads the relative names the engine resolved', () => {
    const text = JSON.stringify({
      file: 'a.ts',
      dependencies: [['./b', 'import']],
      kept: [],
      resolved: { './b': '/project/b.ts' },
    });
    expect(readExtraction(text).get('a.ts')?.resolved).toEqual(new Map([['./b', '/project/b.ts']]));
  });

  it('refuses a dependency kind it does not know', () => {
    const text = JSON.stringify({ file: 'a.ts', dependencies: [['./b', 'other']], kept: [] });
    expect(() => readExtraction(text)).toThrow('Unknown engine dependency');
  });

  it('refuses a dependency with no kind', () => {
    const text = JSON.stringify({ file: 'a.ts', dependencies: [['./b']], kept: [] });
    expect(() => readExtraction(text)).toThrow('Unknown engine dependency');
  });
});

function stubEngine(name: string, body: readonly string[]): string {
  const stub = path.join(folder, name);
  writeFileSync(
    stub,
    [
      '#!/bin/sh',
      'while [ $# -gt 0 ]; do',
      '  if [ "$1" = "--out" ]; then out="$2"; fi',
      '  if [ "$1" = "--files" ]; then list="$2"; fi',
      '  if [ "$1" = "--extensions" ]; then extensions="$2"; fi',
      '  if [ "$1" = "--paths" ]; then paths="$2"; fi',
      '  if [ "$1" = "--transpile" ]; then transpile="$2"; fi',
      '  shift',
      'done',
      ...body,
    ].join('\n'),
  );
  chmodSync(stub, 0o755);
  return stub;
}

const FOUND = JSON.stringify({ file: 'a.ts', dependencies: [['./b', 'import']], kept: [] });

describe.skipIf(process.platform === 'win32')('engine runs for the import graph', () => {
  const working = stubEngine('working-engine.sh', [
    `echo '${FOUND}' > "$out"`,
    `cp "$list" ${JSON.stringify(path.join(folder, 'listed.tsv'))}`,
    `printf '%s' "$extensions" > ${JSON.stringify(path.join(folder, 'extensions.txt'))}`,
    `printf '%s|%s' "$transpile" "$(cat "$paths" 2>/dev/null)" > ${JSON.stringify(path.join(folder, 'mapping.txt'))}`,
  ]);
  const failing = stubEngine('failing-engine.sh', ['echo "broken engine" >&2', 'exit 3']);

  it('reads what the engine extracted and leaves out file names that break the list', () => {
    const extraction = engineExtraction(
      { baseDirectory: folder, files: ['a.ts', 'bad\nname.ts'] },
      { ...process.env, NITPICKER_ENGINE: working },
    );

    expect([...extraction.keys()]).toEqual(['a.ts']);
    expect(readFileSync(path.join(folder, 'listed.tsv'), 'utf8')).toBe(
      `${path.join(folder, 'a.ts')}\ta.ts\n`,
    );
  });

  it('passes the dependency resolver extension order to the engine', () => {
    const extraction = engineExtraction(
      { baseDirectory: folder, files: ['a.ts'], extensions: ['.ts', '.js'] },
      { ...process.env, NITPICKER_ENGINE: working },
    );

    expect([...extraction.keys()]).toEqual(['a.ts']);
    expect(readFileSync(path.join(folder, 'extensions.txt'), 'utf8')).toBe('.ts,.js');
  });

  it('passes the path mapping and the transpile profile to the engine', () => {
    const extraction = engineExtraction(
      { baseDirectory: folder, files: ['a.ts'], paths: [{ pattern: '*' }], transpile: 'cjs' },
      { ...process.env, NITPICKER_ENGINE: working },
    );

    expect([...extraction.keys()]).toEqual(['a.ts']);
    expect(readFileSync(path.join(folder, 'mapping.txt'), 'utf8')).toBe('cjs|[{"pattern":"*"}]');
  });

  it('skips the engine when it is switched off or has no file to read', () => {
    const files = { baseDirectory: folder, files: ['a.ts'] };
    const environment = { ...process.env, NITPICKER_ENGINE: failing, [ENGINE_SWITCH]: 'required' };

    expect(engineExtraction(files, { ...environment, [ENGINE_SWITCH]: 'off' }).size).toBe(0);
    expect(engineExtraction({ baseDirectory: folder, files: [] }, environment).size).toBe(0);
  });

  it('leaves every file to dependency-cruiser when the engine fails, unless it is required', () => {
    const files = { baseDirectory: folder, files: ['a.ts'] };
    const environment = { ...process.env, NITPICKER_ENGINE: failing };

    expect(engineExtraction(files, environment).size).toBe(0);
    expect(() => engineExtraction(files, { ...environment, [ENGINE_SWITCH]: 'required' })).toThrow(
      'ended with status 3: broken engine',
    );
  });

  it('leaves every file to dependency-cruiser when there is no engine and it is not required', () => {
    const environment = { ...process.env, NITPICKER_ENGINE: path.join(folder, 'missing-engine') };
    expect(engineExtraction({ baseDirectory: folder, files: ['a.ts'] }, environment).size).toBe(0);
  });
});
