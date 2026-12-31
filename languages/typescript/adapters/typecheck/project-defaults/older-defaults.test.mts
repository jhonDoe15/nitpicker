import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { preEmitResult } from '../typescript-program.mts';
import { withTypescript7Config } from '../removed-options/typescript7-config.mts';
import { defaultsBeforeTypescript6 } from './older-defaults.mts';

const CONFIG =
  '{"compilerOptions":{"noEmit":true,"module":"nodenext","moduleResolution":"nodenext"},"include":["src"]}';

let root: string;

function write(file: string, text: string): void {
  mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
  writeFileSync(path.join(root, file), text);
}

function project(name: string, version: string): void {
  write(`${name}/package.json`, '{"type":"module"}');
  write(`${name}/node_modules/typescript/package.json`, `{"version":"${version}"}`);
  write(`${name}/node_modules/@types/ambient/index.d.ts`, 'declare const ambientValue: string;\n');
  write(`${name}/src/read.ts`, 'export const read: string = ambientValue;\n');
  write(`${name}/tsconfig.json`, CONFIG);
  write(`${name}/es5/a.ts`, 'function one(): number {\n  return 1;\n}\nexport = one;\n');
  write(
    `${name}/es5/b.ts`,
    'import one = require("./a");\nexport class Doubled {\n  readonly doubled: number = this.base * one();\n  constructor(private readonly base: number) {}\n}\n',
  );
  write(
    `${name}/node_modules/esm-only/package.json`,
    '{"name":"esm-only","type":"module","exports":{".":{"import":"./index.js"}}}',
  );
  write(`${name}/node_modules/esm-only/index.d.ts`, 'export declare const one: number;\n');
  write(`${name}/node_modules/esm-only/index.js`, 'export const one = 1;\n');
  write(
    `${name}/es5/c.ts`,
    'import { one } from "esm-only";\nexport const two: number = one + one;\n',
  );
  write(`${name}/es5.json`, '{"compilerOptions":{"noEmit":true,"strict":true},"include":["es5"]}');
}

beforeAll(() => {
  root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-older-defaults-')));
  project('older', '5.0.4');
  project('newer', '6.0.3');
  write(
    'older/pinned.json',
    '{"extends":"./tsconfig.json","compilerOptions":{"types":[]},"include":["src"]}',
  );
  project('failing', '5.0.4');
  write('failing/src/type.ts', "export const count: number = 'none';\n");
  write('failing/scoped.json', '{"extends":"./tsconfig.json","files":["src/read.ts"]}');
  write('older/scoped.json', '{"extends":"./tsconfig.json","files":["src/read.ts"]}');
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

async function check(folder: string, config: string, scoped?: string) {
  const projectRoot = path.join(root, folder);
  const { diagnostics, files } = await preEmitResult({
    ts: typescriptApi(),
    engine: 'native',
    configPath: path.join(projectRoot, config),
    configName: config,
    projectRoot,
    projectNative: undefined,
    scopedConfigPath: scoped === undefined ? undefined : path.join(projectRoot, scoped),
  });
  return { codes: diagnostics.map(({ code }) => code), files };
}

describe('the defaults of a project below TypeScript 6', () => {
  it.each([
    [
      'es5',
      {
        types: ['*'],
        module: 'preserve',
        resolvePackageJsonExports: false,
        resolvePackageJsonImports: false,
      },
    ],
    ['es2022', { types: ['*'] }],
  ])('keeps the module format that target %s gives without a module', (target, defaults) => {
    const { options } = typescriptApi().convertCompilerOptionsFromJson({ target }, root);

    expect(defaultsBeforeTypescript6(options, root)).toEqual(defaults);
  });

  it('loads every @types package, in the scoped program too, and restores the config', async () => {
    expect((await check('older', 'tsconfig.json', 'scoped.json')).codes).toEqual([]);
    const { codes, files } = await check('failing', 'tsconfig.json', 'scoped.json');
    expect(codes).toEqual([2322]);
    expect(files?.scoped.some((file) => file.endsWith('@types/ambient/index.d.ts'))).toBe(true);
    expect(readFileSync(path.join(root, 'older/tsconfig.json'), 'utf8')).toBe(CONFIG);
    expect(readFileSync(path.join(root, 'failing/tsconfig.json'), 'utf8')).toBe(CONFIG);
  });

  it('keeps the TypeScript 6 default from TypeScript 6 on', async () => {
    expect((await check('newer', 'tsconfig.json')).codes).toEqual([2304]);
  });

  it('keeps a types list the config or its base sets', async () => {
    expect((await check('older', 'pinned.json')).codes).toEqual([2304]);
  });

  it('gives the engine passes the same default, keeping the project references', () => {
    write('older/referencing.json', '{"references":[{"path":"./lib"}],"include":["src"]}');
    const given = withTypescript7Config(path.join(root, 'older/referencing.json'), (translated) =>
      readFileSync(translated, 'utf8'),
    );
    expect(JSON.parse(given)).toEqual({
      references: [{ path: './lib' }],
      extends: './referencing.json',
      compilerOptions: {
        types: ['*'],
        module: 'preserve',
        resolvePackageJsonExports: false,
        resolvePackageJsonImports: false,
        useDefineForClassFields: false,
      },
    });
  });

  it.each(['nodenext', 'node16'])(
    'keeps define semantics where module %s sets the target',
    async (module) => {
      write(
        'older/fields/a.ts',
        'export class A {\n  readonly b: number = this.base;\n  constructor(private readonly base: number) {}\n}\n',
      );
      write(
        `older/${module}.json`,
        `{"compilerOptions":{"noEmit":true,"module":"${module}"},"include":["fields"]}`,
      );
      expect((await check('older', `${module}.json`)).codes).toEqual([2729]);
    },
  );

  it('keeps the module format and class field semantics of an unset target', async () => {
    expect((await check('older', 'es5.json')).codes).toEqual([]);
    expect((await check('newer', 'es5.json')).codes).toEqual([1203, 1202, 2729]);
  });
});
