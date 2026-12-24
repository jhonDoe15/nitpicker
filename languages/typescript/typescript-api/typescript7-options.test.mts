import { spawnSync } from 'node:child_process';
import path from 'node:path';
import type TypeScript from 'typescript';
import { afterAll, describe, expect, it } from 'vitest';
import { writeFileTree } from '../adapters/test-support/file-tree.mts';
import { realDirectoryMaker } from '../adapters/test-support/temporary-roots.mts';
import { nativeCompilerPath } from '../adapters/typed-engine/compiler-binary.mts';
import { lazyTypeScriptApi } from './lazy-typescript-api.mts';
import { baseUrlPaths, knownToTypescript7, optionOverrides } from './typescript7-options.mts';

const BASE = path.resolve('/project/src');
const optionsOf = (fields: object) => Object.assign<TypeScript.CompilerOptions, object>({}, fields);
const absolute = (target: string) => path.resolve(BASE, target).replaceAll('\\', '/');

const temporaryDirectory = realDirectoryMaker(afterAll);

function olderErrors(compilerOptions: object): string[] {
  const ts = lazyTypeScriptApi();
  const { errors } = ts.convertCompilerOptionsFromJson(compilerOptions, BASE);
  return knownToTypescript7(ts, errors).map(({ messageText }) =>
    ts.flattenDiagnosticMessageText(messageText, ' '),
  );
}

function typescript7Output(compilerOptions: object): string {
  const root = temporaryDirectory('nitpicker-typescript7-options-');
  writeFileTree(root, {
    'a.ts': 'export {};\n',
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

describe('the options only TypeScript 7 knows', () => {
  it.each([
    { checkers: 4 },
    { deduplicatePackages: false },
    { disableDynamicImportExtensionRewriting: true },
    { pprofDir: 'profiles' },
    { quiet: true },
    { singleThreaded: true },
  ])('are no error, and TypeScript 7 accepts them: %o', (compilerOptions) => {
    expect(olderErrors(compilerOptions)).toEqual([]);
    expect(typescript7Output(compilerOptions)).toBe('');
  });

  it('leave out what TypeScript 7 rejects in a config too', () => {
    expect(olderErrors({ builders: 2, CHECKERS: 4 })).toEqual([
      "Unknown compiler option 'builders'.",
      expect.stringMatching(/^Unknown compiler option 'CHECKERS'\./u),
    ]);
    expect(typescript7Output({ builders: 2, CHECKERS: 4 })).toMatch(/'builders'.*\n.*'CHECKERS'/u);
  });

  it('keep the other errors of a config', () => {
    expect(olderErrors({ checkers: 4, target: 'es1' })).toEqual([
      expect.stringMatching(/^Argument for '--target' option must be/u),
    ]);
  });
});

describe('the options TypeScript 7 removed', () => {
  it('raises the target and drops the removed options of a config without a base URL', () => {
    expect(optionOverrides(optionsOf({ target: 1, downlevelIteration: true }))).toEqual({
      set: { target: 'ES2015' },
      unset: ['downlevelIteration'],
    });
  });

  it('drops the base URL and the removed options and keeps the target', () => {
    expect(optionOverrides(optionsOf({ baseUrl: BASE, esModuleInterop: false }))).toEqual({
      set: { paths: { '*': [absolute('*')] } },
      unset: ['baseUrl', 'esModuleInterop'],
    });
  });

  it('keeps nothing for a config TypeScript 7 reads as it is', () => {
    expect(optionOverrides(optionsOf({ strict: true }))).toBeUndefined();
  });

  it('maps the paths of a base URL onto absolute targets with a bare lookup', () => {
    expect(
      baseUrlPaths(optionsOf({ baseUrl: BASE, paths: { '@app/*': ['app/*'], '*': ['types/*'] } })),
    ).toEqual({
      paths: { '@app/*': [absolute('app/*')], '*': [absolute('types/*'), absolute('*')] },
    });
  });

  it.each([
    ['a catch-all that is not a list', { '*': 'types/*' }, { paths: { '*': 'types/*' } }],
    ['paths that are not a map', 'paths', {}],
    [
      'a target that is not text',
      { '@app/*': [1] },
      { paths: { '@app/*': [1], '*': [absolute('*')] } },
    ],
  ])('keeps %s as it is', (_name, paths, expected) => {
    expect(baseUrlPaths(optionsOf({ baseUrl: BASE, paths }))).toEqual(expected);
  });
});
