import { withJavascriptOracle } from '../../../../../shared/engine/notices/javascript-oracle.mts';
import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import type TypeScript from 'typescript';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { fieldOf, fieldsOf } from '../../../../../shared/values/readers.mts';
import { nativeCompilerPath } from '../../../adapters/typed-engine/compiler-binary.mts';
import { analyzeTypedStructure } from '../../design/typed-structure.mts';
import { engineProjectConfig } from './project-inputs.mts';

const engine = findEngine(process.env);
const hasEngine =
  engine !== undefined && nativeCompilerPath() !== undefined && process.platform !== 'win32';

let root: string;

beforeAll(() => {
  root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-legacy-')));
  const files = {
    'package.json': JSON.stringify({ name: 'fixture', private: true }),
    'tsconfig.json': JSON.stringify({
      compilerOptions: {
        strict: true,
        target: 'ES5',
        module: 'commonjs',
        moduleResolution: 'node',
        esModuleInterop: false,
        types: [],
        lib: ['ES2022'],
        baseUrl: 'src',
        paths: { '@app/*': ['app/*'] },
      },
      include: ['src'],
    }),
    'src/lib/options.ts':
      'export function render(options: { title: string; verbose?: boolean }): string {\n' +
      "  return options.verbose === true ? options.title : '';\n}\n",
    'src/app/name.ts': "export const name = 'app';\n",
    'src/use.ts':
      "import { render } from 'lib/options';\nimport { name } from '@app/name';\n\n" +
      'export const shown = render({ title: name });\n',
    'src/views/about.ts':
      'export function about(options: { title: string; verbose?: boolean }): string {\n' +
      '  return options.title;\n}\n',
    'src/load.ts': "export const views = import.meta.glob('./views/*.ts');\n",
  };
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
    writeFileSync(path.join(root, name), text);
  }
});

function statusLoggingEngine(): { readonly binary: string; readonly statuses: () => string[] } {
  const log = path.join(root, 'statuses.log');
  const binary = path.join(root, 'engine');
  writeFileSync(log, '');
  writeFileSync(
    binary,
    `#!/bin/sh\n'${engine ?? ''}' "$@"\nstatus=$?\necho $status $1 >> '${log}'\nexit $status\n`,
  );
  chmodSync(binary, 0o755);
  return { binary, statuses: () => readFileSync(log, 'utf8').split('\n').filter(Boolean) };
}

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function typedStructure(environment: NodeJS.ProcessEnv): ReturnType<typeof analyzeTypedStructure> {
  return analyzeTypedStructure({
    projectRoot: root,
    configPath: path.join(root, 'tsconfig.json'),
    environment: { ...process.env, ...environment },
    analyzerName: 'structure',
  });
}

it.runIf(hasEngine)(
  'keeps a project with removed options and loaded modules on the engine and reports what Node reports',
  () => {
    const logged = statusLoggingEngine();
    const viaEngine = typedStructure({
      NITPICKER_ENGINE: logged.binary,
      NITPICKER_TYPED_ENGINE: 'required',
    });

    expect(logged.statuses().filter((line) => line.endsWith(' typescript-typed'))).toEqual([
      '0 typescript-typed',
    ]);
    expect(viaEngine).toEqual(withJavascriptOracle(() => typedStructure({})));
    const unused = viaEngine['unused-api'];
    expect(
      Array.isArray(unused) ? unused.map(({ rule, identity }) => [rule, identity]) : unused,
    ).toEqual([['unused-option', 'render.verbose']]);
  },
);

describe('the project config the engine reads', () => {
  const projectRoot = path.resolve('/project');
  const configOf = (options: TypeScript.CompilerOptions, parsed: TypeScript.CompilerOptions = {}) =>
    engineProjectConfig(
      { parsed: { options: parsed, fileNames: [], errors: [] }, options, rootNames: ['a.ts'] },
      { configPath: path.join(projectRoot, 'tsconfig.json'), projectRoot },
    );
  const compilerOptionsOf = (config: unknown) => fieldsOf(fieldOf(config, 'compilerOptions'));

  it.each([
    ['the base URL', { baseUrl: path.resolve('/base') }, path.resolve('/base')],
    ['the folder of the paths', { pathsBasePath: path.resolve('/paths') }, path.resolve('/paths')],
    ['the project root', {}, projectRoot],
  ])('resolves the paths against %s', (_name, base, folder) => {
    const options = compilerOptionsOf(configOf({ ...base, paths: { '@app/*': ['app/*'] } }));

    expect(fieldsOf(options['paths'])['@app/*']).toEqual([path.resolve(folder, 'app/*')]);
  });

  it('keeps the JSX setting of the project and maps no paths when it has none', () => {
    const options = compilerOptionsOf(configOf({}, { jsx: 4 }));

    expect(options['paths']).toEqual({});
    expect(options['jsx']).toBeUndefined();
    expect(compilerOptionsOf(configOf({}))['jsx']).toBe('react-jsx');
  });

  it('roots a project without a root folder at the disk, so its files are not outside it', () => {
    const disk = path.parse(projectRoot).root;

    expect(compilerOptionsOf(configOf({}))['rootDir']).toBe(disk);
  });

  it('keeps the root folder the project chose', () => {
    const options = compilerOptionsOf(configOf({ rootDir: path.resolve('/project/src') }));

    expect(options['rootDir']).toBeUndefined();
  });
});
