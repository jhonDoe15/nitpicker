import { execFileSync } from 'node:child_process';
import {
  existsSync,
  globSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import nodeModule from 'node:module';
import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import {
  PACKAGE_ROOT,
  resolveTool as untypedResolveTool,
} from '../../../core/tooling/tool-resolution.mts';
import { fieldOf, fieldsOf, parseJson } from '../../../shared/values/readers.mts';
import { typescriptApi } from '../adapters/typed/typescript-program.mts';
import {
  apiResolution,
  drivesApi,
  errorCode,
  hasJavaScriptApi,
  KEEP_PROJECT_TYPESCRIPT,
  NITPICKER_LOADER_PACKAGES,
  redirectTypeScriptApi,
  supportsRedirect,
  withRedirectPreload as untypedWithRedirectPreload,
} from './api-redirect.mts';
import { redirectToBundledTypeScriptApi, selectTypeScriptApi } from './api-selection.mts';

const resolveTool: (name: string) => { readonly root: string; readonly version: string } =
  untypedResolveTool;
const withRedirectPreload: (nodeOptions: string | undefined, apiRoot: string) => string =
  untypedWithRedirectPreload;

const probe = vi.hoisted(() => {
  const state: { override: (() => string | undefined) | undefined } = { override: undefined };
  return state;
});

vi.mock('node:module', async (importOriginal) => {
  const actual = await importOriginal<typeof import('node:module')>();
  return Object.assign({}, actual, {
    findPackageJSON: (...args: Parameters<typeof actual.findPackageJSON>) =>
      probe.override === undefined ? actual.findPackageJSON(...args) : probe.override(),
  });
});

afterEach(() => {
  probe.override = undefined;
  vi.restoreAllMocks();
});

const require = createRequire(import.meta.url);
const bundledFile = require.resolve('typescript-js-api');
const bundledRoot = path.dirname(path.dirname(bundledFile));
const nativeRoot = resolveTool('@typescript/native').root;
const nativeMain = path.join(nativeRoot, 'lib/version.cjs');
const bundledVersion = resolveTool('typescript-js-api').version;

type Resolved = {
  readonly url: string;
  readonly format?: 'json' | 'commonjs';
  readonly shortCircuit?: true;
};

function notFound(code: string): Error {
  return Object.assign(new Error(code), { code });
}

function resolverOf(files: Readonly<Record<string, string>>): (specifier: string) => string {
  return function resolve(specifier) {
    const found = files[specifier];
    if (found === undefined) throw notFound('MODULE_NOT_FOUND');
    return found;
  };
}

function olderTypeScript(version: string): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker old typescript-'));
  mkdirSync(path.join(root, 'lib'));
  writeFileSync(path.join(root, 'package.json'), JSON.stringify({ version }));
  writeFileSync(path.join(root, 'lib/typescript.js'), '');
  return path.join(root, 'lib/typescript.js');
}

function manifestAt(directory: string): unknown {
  return parseJson(readFileSync(path.join(directory, 'package.json'), 'utf8'));
}

function typeScriptReaders(): string[] {
  const root = path.resolve(import.meta.dirname, '../../..');
  const pending = Object.keys(fieldsOf(fieldOf(manifestAt(root), 'dependencies')));
  const seen = new Set<string>();
  const readers: string[] = [];
  for (const name of pending) {
    const installed = path.join(root, 'node_modules', name);
    if (seen.has(name) || !existsSync(path.join(installed, 'package.json'))) {
      continue;
    }
    seen.add(name);
    const manifest = manifestAt(installed);
    const optional = fieldOf(manifest, 'peerDependenciesMeta');
    const needed = ['dependencies', 'peerDependencies']
      .flatMap((field) => Object.keys(fieldsOf(fieldOf(manifest, field))))
      .filter((dependency) => fieldOf(fieldOf(optional, dependency), 'optional') !== true);
    if (needed.includes('typescript')) {
      readers.push(name);
    }
    pending.push(...needed);
  }
  return readers;
}

function supports(versions: { readonly node: string }, hooks: unknown): unknown {
  return Reflect.apply(supportsRedirect, undefined, [versions, hooks]);
}

describe('choosing the TypeScript API nitpicker reads source files with', () => {
  it('uses the installed typescript when it has a JavaScript API', () => {
    const installed = require.resolve('typescript');

    expect(selectTypeScriptApi(resolverOf({ typescript: installed }))).toEqual({
      file: installed,
      bundled: false,
    });
    expect(selectTypeScriptApi().bundled).toBe(false);
    expect(typescriptApi().createSourceFile).toBeTypeOf('function');
  });

  it('still reports the bundled API once the redirect sends typescript to it', () => {
    const resolve = resolverOf({ typescript: bundledFile, 'typescript-js-api': bundledFile });

    expect(selectTypeScriptApi(resolve, nativeRoot)).toEqual({ file: bundledFile, bundled: true });
  });

  it('reports an installed TypeScript 6 as installed when it shares its files with the bundled API', () => {
    const resolve = resolverOf({ typescript: bundledFile, 'typescript-js-api': bundledFile });

    expect(selectTypeScriptApi(resolve, bundledRoot)).toEqual({
      file: bundledFile,
      bundled: false,
    });
  });

  it('uses the bundled TypeScript 6 when the installed one is TypeScript 7', () => {
    const resolve = resolverOf({ typescript: nativeMain, 'typescript-js-api': bundledFile });

    expect(hasJavaScriptApi(nativeMain)).toBe(false);
    expect(selectTypeScriptApi(resolve, nativeRoot)).toEqual({ file: bundledFile, bundled: true });
  });

  it('uses the bundled TypeScript 6 when the installed one is older than 5.7', () => {
    const old = olderTypeScript('5.4.5');
    const resolve = resolverOf({ typescript: old, 'typescript-js-api': bundledFile });

    expect(selectTypeScriptApi(resolve, nativeRoot)).toEqual({ file: bundledFile, bundled: true });
    expect(drivesApi(old)).toBe(false);
    expect(drivesApi(olderTypeScript('5.7.0'))).toBe(true);
  });

  it('finds the bundled API by its own name where the installed one cannot be driven', () => {
    expect(selectTypeScriptApi(undefined, nativeRoot)).toEqual({
      file: bundledFile,
      bundled: true,
    });
  });

  it('takes the bundled API from inside the package where the compiler ships there', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker shipped compiler-'));
    mkdirSync(path.join(root, 'compilers/typescript6'), { recursive: true });
    writeFileSync(path.join(root, 'compilers/typescript6/package.json'), '{}');

    expect(selectTypeScriptApi(undefined, nativeRoot, root)).toEqual({
      file: path.join(root, 'compilers/typescript6/lib/typescript.js'),
      bundled: true,
    });
  });

  it('keeps an older installed TypeScript where Node.js cannot redirect', () => {
    vi.spyOn(process, 'versions', 'get').mockReturnValue({ ...process.versions, node: '20.0.0' });
    const old = olderTypeScript('5.4.5');
    const resolve = resolverOf({ typescript: old, 'typescript-js-api': bundledFile });

    expect(selectTypeScriptApi(resolve, bundledRoot)).toEqual({ file: old, bundled: false });
  });

  it('uses the bundled TypeScript 6 when no typescript is installed', () => {
    expect(selectTypeScriptApi(resolverOf({ 'typescript-js-api': bundledFile }))).toEqual({
      file: bundledFile,
      bundled: true,
    });
  });
});

describe('the installed typescript that is looked up when none is given', () => {
  const bundled = { typescript: bundledFile, 'typescript-js-api': bundledFile };

  it('is none when the package is not found, and the bundled API is used', () => {
    probe.override = () => {
      throw notFound('ERR_MODULE_NOT_FOUND');
    };

    expect(selectTypeScriptApi(resolverOf(bundled))).toEqual({ file: bundledFile, bundled: true });
  });

  it('is none when the lookup finds no package file', () => {
    probe.override = () => undefined;

    expect(selectTypeScriptApi(resolverOf(bundled))).toEqual({ file: bundledFile, bundled: true });
  });

  it('is the package of the file the lookup finds', () => {
    probe.override = () => path.join(bundledRoot, 'package.json');

    expect(selectTypeScriptApi(resolverOf(bundled))).toEqual({ file: bundledFile, bundled: false });
  });

  it('fails on any other lookup error and any other resolve error', () => {
    probe.override = () => {
      throw notFound('ERR_INVALID_PACKAGE_CONFIG');
    };

    expect(() => selectTypeScriptApi(resolverOf(bundled))).toThrow('ERR_INVALID_PACKAGE_CONFIG');
    expect(() =>
      selectTypeScriptApi(() => {
        throw notFound('ERR_UNKNOWN');
      }, bundledRoot),
    ).toThrow('ERR_UNKNOWN');
  });
});

describe('the error code of a failure', () => {
  it('is the code an error carries, and nothing for an error or value without one', () => {
    expect(errorCode(notFound('ERR_X'))).toBe('ERR_X');
    expect(errorCode(new Error('plain'))).toBe(undefined);
    expect(errorCode('ERR_X')).toBe(undefined);
  });
});

describe('redirecting a process to the bundled API', () => {
  it('registers the resolve hook and sets NODE_OPTIONS for a bundled selection only', () => {
    const register = vi
      .spyOn(nodeModule, 'registerHooks')
      .mockReturnValue({ deregister: () => {} });
    const environment = { NODE_OPTIONS: '--max-old-space-size=4096' };

    const redirected = redirectToBundledTypeScriptApi(environment, {
      file: bundledFile,
      bundled: true,
    });

    expect(redirected).toEqual({
      NODE_OPTIONS: withRedirectPreload('--max-old-space-size=4096', bundledRoot),
    });
    expect(register).toHaveBeenCalledTimes(1);
    expect(
      redirectToBundledTypeScriptApi(environment, { file: bundledFile, bundled: false }),
    ).toEqual({});
    expect(register).toHaveBeenCalledTimes(1);
  });

  it('refuses a Node.js that cannot redirect', () => {
    vi.spyOn(process, 'versions', 'get').mockReturnValue({ ...process.versions, node: '20.0.0' });

    expect(() => redirectTypeScriptApi(bundledRoot, undefined)).toThrow(
      'which needs Node.js 22.19 or newer; this is Node.js 20.0.0.',
    );
  });
});

describe('the resolve hook for TypeScript 7 projects', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  const resolve = apiResolution(bundledRoot);
  function toNative(): Resolved {
    return { url: pathToFileURL(nativeMain).href };
  }
  const dependency = { parentURL: 'file:///project/node_modules/typescript-eslint/dist/index.js' };
  function redirected(file: string, format: 'json' | 'commonjs' = 'commonjs'): Resolved {
    return {
      url: pathToFileURL(path.join(bundledRoot, file)).href,
      format,
      shortCircuit: true,
    };
  }

  it('redirects typescript, its manifest and its libraries for a package without an API', () => {
    expect(resolve('typescript', dependency, toNative)).toEqual(redirected('lib/typescript.js'));
    expect(resolve('typescript/package.json', dependency, toNative)).toEqual(
      redirected('package.json', 'json'),
    );
    expect(resolve('typescript/lib/tsserverlibrary', dependency, toNative)).toEqual(
      redirected('lib/tsserverlibrary.js'),
    );
  });

  it('redirects the library path that TypeScript 7 does not export, and a missing package', () => {
    function unexported(): never {
      throw notFound('ERR_PACKAGE_PATH_NOT_EXPORTED');
    }
    function missing(): never {
      throw notFound('ERR_MODULE_NOT_FOUND');
    }

    expect(resolve('typescript/lib/typescript.js', dependency, unexported)).toEqual(
      redirected('lib/typescript.js'),
    );
    expect(resolve('typescript', dependency, missing)).toEqual(redirected('lib/typescript.js'));
  });

  it("leaves the project's own code, a typescript with an API and other specifiers alone", () => {
    const native = { url: pathToFileURL(nativeMain).href };
    const installed = { url: pathToFileURL(require.resolve('typescript')).href };
    const other = { url: 'node:fs' };
    function broken(): never {
      throw notFound('ERR_INVALID_PACKAGE_CONFIG');
    }

    expect(
      resolve('typescript', { parentURL: 'file:///project/test/a.test.js' }, () => native),
    ).toBe(native);
    expect(resolve('typescript', {}, () => native)).toBe(native);
    expect(resolve('typescript', dependency, () => installed)).toBe(installed);
    expect(resolve('typescript/package.json', dependency, () => installed)).toBe(installed);
    expect(resolve('typescript-eslint', dependency, () => other)).toBe(other);
    expect(() => resolve('typescript', dependency, broken)).toThrow('ERR_INVALID_PACKAGE_CONFIG');
  });

  it("redirects only the packages nitpicker loads an older project's TypeScript through", () => {
    const old = { url: pathToFileURL(olderTypeScript('5.4.5')).href };
    const runner = { parentURL: 'file:///project/node_modules/ts-jest/dist/index.js' };

    expect(resolve('typescript', dependency, () => old)).toEqual(redirected('lib/typescript.js'));
    expect(resolve('typescript', runner, () => old)).toBe(old);
  });

  it("keeps the project's TypeScript in a process that runs its tests", () => {
    const old = { url: pathToFileURL(olderTypeScript('5.4.5')).href };
    vi.stubEnv(KEEP_PROJECT_TYPESCRIPT, '1');

    expect(resolve('typescript', dependency, () => old)).toBe(old);
  });

  it('counts every package nitpicker installs that reads TypeScript as one of its loaders', () => {
    const loaders = new RegExp(`^(?:${NITPICKER_LOADER_PACKAGES.join('|')})$`, 'u');

    expect(typeScriptReaders().filter((name) => !loaders.test(name))).toEqual([]);
  });

  it('adds the preload to NODE_OPTIONS once, after the options already set', () => {
    const once = withRedirectPreload('--max-old-space-size=4096', bundledRoot);

    expect(once).toMatch(/^--max-old-space-size=4096 --import=data:text\/javascript,\S+$/u);
    expect(withRedirectPreload(once, bundledRoot)).toBe(once);
    expect(withRedirectPreload(undefined, bundledRoot)).toBe(once.split(' ')[1]);
  });

  it('needs Node.js 22.19 or newer with module.registerHooks', () => {
    function hooks(): undefined {
      return undefined;
    }

    expect(supports({ node: '22.19.0' }, hooks)).toBe(true);
    expect(supports({ node: '24.1.0' }, hooks)).toBe(true);
    expect(supports({ node: '22.18.1' }, hooks)).toBe(false);
    expect(supports({ node: '20.19.0' }, hooks)).toBe(false);
    expect(supports({ node: '22.19.0' }, false)).toBe(false);
  });
});

describe('a Node process started with the preload in a TypeScript 7 project', () => {
  let project: string;
  let loaded: unknown;

  beforeAll(() => {
    project = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker ts7 project-')));
    mkdirSync(path.join(project, 'node_modules'));
    symlinkSync(nativeRoot, path.join(project, 'node_modules/typescript'));
    mkdirSync(path.join(project, 'node_modules/probe'));
    writeFileSync(path.join(project, 'node_modules/probe/package.json'), '{"name":"probe"}');
    writeFileSync(
      path.join(project, 'node_modules/probe/index.js'),
      "const ts = require('typescript');\n" +
        "const lib = require('typescript/lib/typescript.js');\n" +
        "const manifest = require('typescript/package.json');\n" +
        "const server = require('typescript/lib/tsserverlibrary.js');\n" +
        "module.exports = import('typescript').then(({ default: esm }) => ({\n" +
        '  cjs: ts.version, lib: lib === ts, esm: esm === ts, parses: typeof ts.createSourceFile,\n' +
        '  manifest: manifest.version, server: typeof server.server,\n' +
        '}));\n',
    );
    writeFileSync(
      path.join(project, 'load.cjs'),
      "const own = require('typescript/package.json').version;\n" +
        "require('probe').then((probe) => console.log(JSON.stringify({ ...probe, own })));\n",
    );
    const output = execFileSync(process.execPath, ['load.cjs'], {
      cwd: project,
      encoding: 'utf8',
      timeout: 30_000,
      env: { ...process.env, NODE_OPTIONS: withRedirectPreload(undefined, bundledRoot) },
    });
    loaded = parseJson(output);
  });

  afterAll(() => {
    rmSync(project, { recursive: true, force: true });
  });

  it('gives packages the bundled API and leaves the project its own typescript', () => {
    expect(loaded).toEqual({
      cjs: bundledVersion,
      lib: true,
      esm: true,
      parses: 'function',
      manifest: bundledVersion,
      server: 'object',
      own: resolveTool('@typescript/native').version,
    });
  });
});

describe('modules that load TypeScript', () => {
  it('go through the selected API instead of importing typescript directly', () => {
    const typeOnlyImport = /\bimport\s+type\b[^;]*;/gu;
    const direct = /(?:\bfrom\s+|\brequire\(\s*|\bimport\(\s*)['"]typescript(?:\/[^'"]*)?['"]/u;
    const sources = globSync('{core,languages,shared}/**/*.{mjs,cjs,js,mts}', {
      cwd: PACKAGE_ROOT,
      exclude: (name) => ['node_modules', 'fixtures', 'test-support'].includes(name),
    }).filter((file) => !(file.endsWith('.test.mjs') || file.endsWith('.test.mts')));

    expect(
      sources.filter((file) =>
        direct.test(
          readFileSync(path.join(PACKAGE_ROOT, file), 'utf8').replaceAll(typeOnlyImport, ''),
        ),
      ),
    ).toEqual([]);
  });
});
