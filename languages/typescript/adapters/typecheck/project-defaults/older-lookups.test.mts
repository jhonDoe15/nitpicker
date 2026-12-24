import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { preEmitDiagnostics } from '../typescript-program.mts';

const writtenProject = temporaryProjectMaker('nitpicker-older-lookups-');

const LIGHT = { lib: ['es5'], types: [] };
const COMMONJS = { ...LIGHT, module: 'commonjs', target: 'es2020' };

async function check(
  version: string,
  compilerOptions: object,
  files: Readonly<Record<string, string>>,
): Promise<string[]> {
  const root = writtenProject({
    'package.json': '{}',
    'node_modules/typescript/package.json': JSON.stringify({ version }),
    'packages/app/tsconfig.json': JSON.stringify({
      compilerOptions: { noEmit: true, strict: true, skipLibCheck: true, ...compilerOptions },
      include: ['src'],
    }),
    ...files,
  });
  const projectRoot = path.join(root, 'packages/app');
  const diagnostics = await preEmitDiagnostics({
    ts: typescriptApi(),
    engine: 'native',
    configPath: path.join(projectRoot, 'tsconfig.json'),
    configName: 'tsconfig.json',
    projectRoot,
    projectNative: undefined,
  });
  return diagnostics.map(
    ({ code, file, start }) =>
      `${path.basename(file?.fileName ?? '')}:${String(start)} TS${String(code)}`,
  );
}

describe('a deep import that the exports of a package hide', () => {
  const files = {
    'node_modules/deep/package.json': '{"name":"deep","exports":{".":"./index.js"}}',
    'node_modules/deep/lib/inner.d.ts': 'export declare const inner: number;\n',
    'packages/app/src/a.ts':
      'import { inner } from "deep/lib/inner";\nexport const a: number = inner;\n',
  };

  it('resolves as in the CommonJS default of a compiler below TypeScript 6', async () => {
    expect(await check('5.9.3', COMMONJS, files)).toEqual([]);
  });

  it('resolves in the default of a target below ES2015 too, but not of a later one', async () => {
    expect(await check('5.9.3', { ...LIGHT, target: 'es5' }, files)).toEqual([]);
    expect(await check('5.9.3', { ...LIGHT, target: 'es2020' }, files)).toEqual(['a.ts:22 TS2307']);
  });

  it('resolves where the config names node10, on any version', async () => {
    const node = { ...COMMONJS, module: 'esnext', moduleResolution: 'node' };

    expect(await check('6.0.3', { ...node, ignoreDeprecations: '6.0' }, files)).toEqual([]);
  });

  it('stays unresolved from TypeScript 6 on and where the config names bundler', async () => {
    const bundler = { ...COMMONJS, module: 'esnext', moduleResolution: 'bundler' };

    expect(await check('6.0.3', COMMONJS, files)).toEqual(['a.ts:22 TS2307']);
    expect(await check('5.9.3', bundler, files)).toEqual(['a.ts:22 TS2307']);
  });
});

describe('a library that an installed package replaces', () => {
  const files = {
    'node_modules/@typescript/lib-scripthost/package.json':
      '{"name":"@typescript/lib-scripthost","types":"index.d.ts"}',
    'node_modules/@typescript/lib-scripthost/index.d.ts': 'declare const replaced: number;\n',
    'packages/app/src/a.ts': 'export const a: number = replaced;\n',
  };
  const options = { ...COMMONJS, lib: ['es5', 'scripthost'] };

  it('is used by default only below TypeScript 6', async () => {
    expect(await check('5.9.3', options, files)).toEqual([]);
    expect(await check('6.0.3', options, files)).toEqual(['a.ts:25 TS2304']);
  });

  it('is left out where the config says so', async () => {
    const without = { ...options, libReplacement: false };

    expect(await check('5.9.3', without, files)).toEqual(['a.ts:25 TS2304']);
  });
});

describe('a callable module imported as a namespace', () => {
  const files = {
    'node_modules/callable/package.json': '{"name":"callable","types":"index.d.ts"}',
    'node_modules/callable/index.d.ts':
      'declare function f(x: number): string;\ndeclare namespace f { const v: number }\nexport = f;\n',
    'packages/app/src/calls.ts':
      'import * as f from "callable";\nexport const kept: string = f(1);\nexport const mapped = [1].map(f)[0];\nexport const wrong: string = f("no");\n',
    'packages/app/src/other.ts':
      'import { mapped } from "./calls";\nexport const text: string | undefined = mapped;\nexport const broken: number = "no";\n',
  };
  const REAL = ['calls.ts:133 TS2345'];
  const byName = (findings: string[]) => findings.toSorted();

  it('is called as the older compiler allows, keeping the real errors', async () => {
    expect(byName(await check('5.9.3', { ...COMMONJS, ignoreDeprecations: '6.0' }, files))).toEqual(
      [...REAL, 'other.ts:95 TS2322'],
    );
  });

  it('is called where the config turns esModuleInterop off, on any version', async () => {
    const off = { ...COMMONJS, esModuleInterop: false, ignoreDeprecations: '6.0' };

    expect(byName(await check('6.0.3', off, files))).toEqual([...REAL, 'other.ts:95 TS2322']);
  });

  it('leaves an error only TypeScript 7 reports as it is without such a call', async () => {
    const unset = { ...COMMONJS, strict: undefined };
    const untyped = 'export function untyped(value) { return value; }\n';

    expect(
      await check('5.9.3', unset, {
        ...files,
        'packages/app/src/calls.ts': `${files['packages/app/src/calls.ts']}${untyped}`,
        'packages/app/src/other.ts': untyped,
      }),
    ).toEqual(['calls.ts:164 TS7006', 'other.ts:24 TS7006', 'calls.ts:133 TS2345']);
  });

  it.each([
    { version: '6.0.3', options: COMMONJS },
    { version: '5.9.3', options: { ...COMMONJS, esModuleInterop: true } },
    { version: '5.9.3', options: { ...LIGHT, module: 'nodenext' } },
  ])('is not callable with interop: $version $options', async ({ version, options }) => {
    expect(byName(await check(version, options, files))).toEqual([
      'calls.ts:131 TS2349',
      'calls.ts:59 TS2349',
      'calls.ts:95 TS2345',
      'other.ts:47 TS2322',
      'other.ts:95 TS2322',
    ]);
  });
});
