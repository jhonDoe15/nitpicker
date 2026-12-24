import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { writeFileTree } from '../../adapters/test-support/file-tree.mts';
import { realDirectoryMaker } from '../../adapters/test-support/temporary-roots.mts';
import { nativeCompilerPath } from '../../adapters/typed-engine/compiler-binary.mts';
import { lazyTypeScriptApi } from '../lazy-typescript-api.mts';
import { olderOptions, parsedByOlderApi } from './older-config.mts';

const ESNEXT_TARGET = 99;
const temporaryDirectory = realDirectoryMaker(afterAll);

function writtenProject(files: Readonly<Record<string, string>>): string {
  const root = temporaryDirectory('nitpicker-older-config-');
  writeFileTree(root, { 'a.ts': 'export {};\n', ...files });
  return root;
}

function olderResult(compilerOptions: object, files: Readonly<Record<string, string>> = {}) {
  const root = writtenProject(files);
  const ts = lazyTypeScriptApi();
  const config = Object.hasOwn(files, 'base.json') ? { extends: './base.json' } : {};
  const { errors, options } = parsedByOlderApi(
    ts,
    { ...config, compilerOptions },
    { directory: root, configPath: path.join(root, 'tsconfig.json') },
  );
  return {
    options,
    errors: errors.map(({ messageText }) => ts.flattenDiagnosticMessageText(messageText, ' ')),
  };
}

function typescript7Output(compilerOptions: object): string {
  const root = writtenProject({
    'tsconfig.json': JSON.stringify({ compilerOptions, files: ['a.ts'] }),
  });
  const { stdout, error } = spawnSync(
    nativeCompilerPath() ?? 'no TypeScript 7',
    ['-p', root, '--noEmit', '--pretty', 'false'],
    { encoding: 'utf8', timeout: 60_000 },
  );
  if (error !== undefined) {
    throw error;
  }
  return stdout;
}

describe('what only TypeScript 7 knows in a config', () => {
  it.each([
    { checkers: 4 },
    { deduplicatePackages: false },
    { disableDynamicImportExtensionRewriting: true },
    { pprofDir: 'profiles' },
    { quiet: true },
    { singleThreaded: true },
    { target: 'ES2026' },
    {
      lib: [
        'es2026',
        'es2026.array',
        'es2026.collection',
        'es2026.error',
        'es2026.iterator',
        'es2026.json',
        'es2026.math',
        'es2026.typedarrays',
        'esnext.modulesource',
      ],
    },
  ])('is no error, and TypeScript 7 accepts it: %o', (compilerOptions) => {
    expect(olderResult(compilerOptions).errors).toEqual([]);
    expect(typescript7Output(compilerOptions)).toBe('');
  });

  it('leaves out what TypeScript 7 rejects in a config too', () => {
    const rejected = { builders: 2, CHECKERS: 4, target: 'es2099' };

    expect(olderResult(rejected).errors).toHaveLength(3);
    expect(
      [...typescript7Output(rejected).matchAll(/error (TS\d+)/gu)].map(([, code]) => code),
    ).toEqual(['TS5023', 'TS5025', 'TS6046']);
  });

  it.each([
    { target: 'es2026.array' },
    { target: 'esnext.modulesource' },
    { lib: ['es2026.nope'] },
  ])('does not cover another name: %o', (compilerOptions) => {
    expect(olderResult(compilerOptions).errors).toHaveLength(1);
  });

  it('is read from an extended config too, with the newest edition the older API has', () => {
    const base = '{ // newest\n "compilerOptions": { "checkers": 4, "target": "es2026" } }';
    const { errors, options } = olderResult({ lib: ['ES2026', 'DOM'] }, { 'base.json': base });

    expect(errors).toEqual([]);
    expect(options.target).toBe(ESNEXT_TARGET);
    expect(options.lib).toEqual(['lib.esnext.d.ts', 'lib.dom.d.ts']);
  });

  it.each([
    ['invalid', '{'],
    ['missing', undefined],
  ])('keeps the error of an extended config that is %s', (_name, base) => {
    const files = base === undefined ? {} : { 'base.json': base };
    const root = writtenProject(files);

    const { errors } = parsedByOlderApi(
      lazyTypeScriptApi(),
      { extends: './base.json' },
      { directory: root, configPath: path.join(root, 'tsconfig.json') },
    );

    expect(errors).toHaveLength(1);
  });
});

describe('options every compiler knows', () => {
  it.each([
    { target: 'es2025', lib: ['es2025', 'esnext.array'] },
    { lib: 'es2026' },
    { target: 1 },
  ])('stay the same object: %o', (options) => {
    expect(olderOptions(options)).toBe(options);
  });
});
