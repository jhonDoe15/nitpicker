import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { globalDeclarationFiles, listProgramFiles } from './global-declarations.mts';
import { lintInPrograms, FILES_PER_PROGRAM_VARIABLE } from './type-aware-programs.mts';

const LISTING = 'NITPICKER_STUB_LISTING';
const STATUS = 'NITPICKER_STUB_STATUS';
const STUB = `#!${process.execPath}
process.stdout.write(process.env.${LISTING} ?? '');
process.exitCode = Number(process.env.${STATUS} ?? 0);
`;

let root: string;
let stage: string;
let compiler: string;

function listing(...files: string[]): Record<string, string> {
  return { [LISTING]: files.join('\n') };
}

beforeAll(() => {
  root = mkdtempSync(path.join(tmpdir(), 'nitpicker-oxlint-globals-'));
  stage = path.join(root, 'stage');
  compiler = path.join(root, 'lib', 'tsc');
  for (const [file, text] of [
    ['lib/tsc', STUB],
    ['stage/tsconfig.json', '{}'],
    ['stage/ambient.d.ts', 'declare const banner: string;\n'],
    ['stage/plain.ts', 'export const plain = 1;\n'],
    ['stage/a.ts', 'export const a = 1;\n'],
    ['stage/b.ts', 'export const b = 1;\n'],
    ['stage/referencing.ts', '/// <reference types="node" />\nexport const referencing = 1;\n'],
    ['stage/augmenting.ts', "export {};\ndeclare module './plain' {\n  interface Extra {}\n}\n"],
    ['stage/global.ts', 'export {};\ndeclare global {\n  var shared: string;\n}\n'],
    ['stage/namespaced.ts', 'export {};\nexport as namespace Library;\n'],
    ['lib/lib.d.ts', 'declare const lib: string;\n'],
  ] as const) {
    const full = path.join(root, file);
    mkdirSync(path.dirname(full), { recursive: true });
    writeFileSync(full, text);
  }
  chmodSync(compiler, 0o755);
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe.skipIf(process.platform === 'win32')('the files a type-aware program lists', () => {
  const runWith = (binary: string | undefined, environment: Record<string, string>) =>
    listProgramFiles({
      stage,
      compiler: binary,
      environment: { ...process.env, ...environment },
      timeoutMs: 10_000,
    });
  const run = (environment: Record<string, string>) => runWith(compiler, environment);

  it('lists the absolute paths the native compiler prints next to its library folder', async () => {
    const files = [path.join(stage, 'a.ts'), path.join(stage, 'b.ts')];

    expect(await run(listing(...files, 'not a file'))).toEqual({
      files,
      libraryDirectory: path.join(root, 'lib'),
    });
  });

  it('lists nothing when the compiler fails', async () => {
    expect(await run({ ...listing(path.join(stage, 'a.ts')), [STATUS]: '1' })).toBeUndefined();
  });

  it('lists nothing without a native compiler', async () => {
    expect(await runWith(undefined, listing())).toBeUndefined();
  });

  it('keeps the declarations that every program must see', () => {
    const files = [
      'ambient.d.ts',
      'plain.ts',
      'referencing.ts',
      'augmenting.ts',
      'global.ts',
      'namespaced.ts',
    ].map((file) => path.join(stage, file));

    expect(
      globalDeclarationFiles({
        files: [...files, path.join(root, 'lib', 'lib.d.ts'), path.join(stage, 'notes.md')],
        libraryDirectory: path.join(root, 'lib'),
      }).map((file) => path.basename(file)),
    ).toEqual(['ambient.d.ts', 'referencing.ts', 'augmenting.ts', 'global.ts', 'namespaced.ts']);
  });
});

describe.skipIf(process.platform === 'win32')('a type-aware pass that splits into programs', () => {
  it('lints the files outside the program first and then each slice of the rest', async () => {
    const calls: (readonly string[])[] = [];
    const environment = {
      ...process.env,
      ...listing(path.join(stage, 'a.ts'), path.join(stage, 'b.ts')),
      [FILES_PER_PROGRAM_VARIABLE]: '1',
    };
    const results = await lintInPrograms(
      { stage, files: ['a.ts', 'b.ts', 'c.ts'], compiler, environment, timeoutMs: 10_000 },
      (files) => {
        calls.push(files);
        return Promise.resolve([{ filePath: files.join(','), messages: [] }]);
      },
    );

    expect(calls).toEqual([['c.ts'], ['a.ts'], ['b.ts']]);
    expect(results.map(({ filePath }) => filePath)).toEqual(['c.ts', 'a.ts', 'b.ts']);
  });
});
