import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { ENGINE_SWITCH } from '../engine-extract/engine-dependencies.mts';
import { scannableExtensions } from '../engine-extract/engine-hooks.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { type SourceOptions, plainSources } from './gather-sources.mts';

const gatherModule: unknown = await import(
  new URL('../extract/gather-initial-sources.mjs', import.meta.resolve('dependency-cruiser')).href
);
const gatherDefault = fieldOf(gatherModule, 'default');

function gather(inputs: readonly string[], options: SourceOptions): string[] {
  if (typeof gatherDefault !== 'function') {
    throw new TypeError('gather-initial-sources has no default export');
  }

  return listOf(Reflect.apply(gatherDefault, undefined, [inputs, options])).map(String);
}
const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-plain-sources-')));

const FILES = [
  'src/a.ts',
  'src/b.tsx',
  'src/c.d.ts',
  'src/notes.md',
  'src/.hidden/d.js',
  'src/deep/e.mjs',
  'src/deep/e.test.ts',
  'src/node_modules/pkg/index.js',
  'dist/out.js',
  'lib/f.cjs',
  'lib/ünïcode.ts',
  'package.json',
];

for (const file of FILES) {
  mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
  writeFileSync(path.join(root, file), '');
}

symlinkSync(path.join(root, 'lib'), path.join(root, 'src/linked'));
symlinkSync(path.join(root, 'gone'), path.join(root, 'src/broken.ts'));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const POLICY = '^(?:dist|build)(?:/|$)|(?:^|/)node_modules(?:/|$)';

const OPTIONS: Readonly<Record<string, SourceOptions>> = {
  policy: { exclude: { path: POLICY }, doNotFollow: { path: POLICY } },
  none: {},
  includeOnly: { includeOnly: { path: '^src/' }, exclude: { path: '\\.test\\.' } },
  lookaround: { exclude: { path: '(?<!src)/deep|^lib/(?=f)' } },
  empty: { exclude: { path: '' }, includeOnly: { path: '' } },
};

const INPUTS: readonly (readonly string[])[] = [
  ['.'],
  ['./'],
  ['src/', 'lib'],
  ['src', 'src/deep', 'package.json'],
  [`../${path.basename(root)}/src`],
];

function gathered(inputs: readonly string[], options: SourceOptions): string[] | undefined {
  return plainSources(
    {
      fileAndDirectoryArray: inputs,
      options: { baseDir: root, ...options },
      extensions: scannableExtensions,
    },
    process.env,
  );
}

const srcInputs = {
  fileAndDirectoryArray: ['src'],
  options: { baseDir: root },
  extensions: scannableExtensions,
};

describe('the files a cruise starts from', () => {
  it.each(
    Object.entries(OPTIONS).flatMap(([name, options]) =>
      INPUTS.map((inputs) => ({ name, options, inputs })),
    ),
  )('are the ones dependency-cruiser gathers: $name $inputs', ({ options, inputs }) => {
    expect(gathered(inputs, options)).toEqual(gather(inputs, { baseDir: root, ...options }));
  });

  it('leaves out a file whose name is not UTF-8, as dependency-cruiser does', () => {
    const folder = path.join(root, 'undecoded');
    mkdirSync(folder);
    writeFileSync(
      Buffer.concat([Buffer.from(`${folder}/a`), Buffer.of(0xff), Buffer.from('.ts')]),
      '',
    );

    expect(gathered(['undecoded'], {})).toEqual(gather(['undecoded'], { baseDir: root }));
  });

  it('leaves globs and extra extensions to dependency-cruiser', () => {
    expect(gathered(['src/**/*.ts'], {})).toBeUndefined();
    expect(gathered(['src'], { extraExtensionsToScan: ['.md'] })).toBeUndefined();
  });

  it.each([
    [['missing'], {}, 'ENOENT'],
    [['src'], { exclude: { path: '(' } }, 'Invalid regular expression'],
    [['src'], { includeOnly: { path: '[' } }, 'Invalid regular expression'],
  ])('fails like dependency-cruiser for %o with %o', (inputs, options, message) => {
    expect(() => gather(inputs, { baseDir: root, ...options })).toThrow(message);
    expect(() => gathered(inputs, options)).toThrow(message);
  });

  it('stays out of the way when the switch is off', () => {
    const off = { ...process.env, [ENGINE_SWITCH]: 'off' };

    expect(plainSources(srcInputs, off)).toBeUndefined();
  });
});
