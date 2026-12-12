import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { ENGINE_SWITCH } from '../engine-extract/engine-dependencies.mts';
import { scannableExtensions } from '../engine-extract/engine-hooks.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { type SourceOptions, engineSources } from './gather-sources.mts';

const hasEngine = findEngine(process.env) !== undefined;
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
const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-sources-')));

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

function engineGather(inputs: readonly string[], options: SourceOptions): string[] | undefined {
  return engineSources(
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

describe('engine source gathering', () => {
  for (const [name, options] of Object.entries(OPTIONS)) {
    for (const inputs of INPUTS) {
      it.skipIf(!hasEngine)(
        `gathers what dependency-cruiser gathers: ${name} ${inputs.join(' ')}`,
        () => {
          expect(engineGather(inputs, options)).toEqual(
            gather(inputs, { baseDir: root, ...options }),
          );
        },
      );
    }
  }

  it('leaves globs and missing paths to dependency-cruiser', () => {
    expect(engineGather(['src/**/*.ts'], {})).toBeUndefined();
    expect(engineGather(['missing'], {})).toBeUndefined();
    expect(engineGather([root], {})).toBeUndefined();
  });

  it('leaves patterns the engine does not match to dependency-cruiser', () => {
    expect(engineGather(['src'], { exclude: { path: '(' } })).toBeUndefined();
    expect(engineGather(['src'], { includeOnly: { path: '(?<n>a)|(?<n>b)' } })).toBeUndefined();
    expect(engineGather(['src'], { extraExtensionsToScan: ['.md'] })).toBeUndefined();
  });

  it('stays out of the way when the switch is off', () => {
    const off = { ...process.env, [ENGINE_SWITCH]: 'off' };

    expect(engineSources(srcInputs, off)).toBeUndefined();
  });

  it('fails when the engine is required but missing', () => {
    const environment = { ...process.env, NITPICKER_ENGINE: 'off', [ENGINE_SWITCH]: 'required' };

    expect(() => engineSources(srcInputs, environment)).toThrow(
      /required, but there is no engine binary/u,
    );
  });
});

describe.skipIf(process.platform === 'win32')('engine source gathering with a stub engine', () => {
  const stubs = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-gather-stubs-')));
  const requestsFile = path.join(stubs, 'requests.json');

  afterAll(() => {
    rmSync(stubs, { recursive: true, force: true });
  });

  function stubEngine(name: string, body: string): NodeJS.ProcessEnv {
    const stub = path.join(stubs, name);
    const script = [
      `#!${process.execPath}`,
      "const fs = require('node:fs');",
      'const argv = process.argv;',
      "const out = argv[argv.indexOf('--out') + 1];",
      "const request = argv[argv.indexOf('--request') + 1];",
      `fs.writeFileSync(${JSON.stringify(requestsFile)}, fs.readFileSync(request));`,
      body,
    ].join('\n');
    writeFileSync(stub, script);
    chmodSync(stub, 0o755);
    return { ...process.env, NITPICKER_ENGINE: stub };
  }

  const answering = stubEngine(
    'answering',
    'fs.writeFileSync(out, \'{"files":["src/z.ts","src/a.ts"]}\');',
  );
  const failing = stubEngine('failing', "console.error('broken engine'); process.exit(3);");
  const giving = stubEngine('giving', 'fs.writeFileSync(out, \'{"fallback":"too hard"}\');');
  const required = (environment: NodeJS.ProcessEnv) => ({
    ...environment,
    [ENGINE_SWITCH]: 'required',
  });

  it('returns the walked files together with the plain files, sorted', () => {
    expect(
      engineSources({ ...srcInputs, fileAndDirectoryArray: ['src', 'package.json'] }, answering),
    ).toEqual(['package.json', 'src/a.ts', 'src/z.ts']);
  });

  it('sends the roots, the skip patterns and the include pattern to the engine', () => {
    const options = { baseDir: root, exclude: { path: 'x' }, includeOnly: { path: '^src/' } };

    engineSources({ ...srcInputs, options, extensions: ['.ts'] }, answering);

    expect(JSON.parse(readFileSync(requestsFile, 'utf8'))).toEqual({
      roots: [{ path: path.join(root, 'src'), prefix: 'src/' }],
      skip: ['x'],
      includeOnly: '^src/',
      extensions: ['.ts'],
    });
  });

  it('needs no engine when every input is a file', () => {
    expect(
      engineSources({ ...srcInputs, fileAndDirectoryArray: ['package.json'] }, failing),
    ).toEqual(['package.json']);
  });

  it('leaves the gathering to dependency-cruiser when the engine fails or gives up', () => {
    expect(engineSources(srcInputs, failing)).toBeUndefined();
    expect(engineSources(srcInputs, giving)).toBeUndefined();
  });

  it('fails when the engine is required and fails or gives up', () => {
    expect(() => engineSources(srcInputs, required(failing))).toThrow(
      'required, but Error: typescript-gather-sources ended with status 3: broken engine',
    );
    expect(() => engineSources(srcInputs, required(giving))).toThrow(
      'required, but the engine gave up gathering: too hard',
    );
  });
});
