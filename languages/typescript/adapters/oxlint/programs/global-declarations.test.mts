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
    ['stage/script.ts', "// import { a } from './a';\nvar scripted = 1;\n"],
    ['stage/lazy.ts', "import('./a');\nvar lazy = 1;\n"],
    ['stage/commented.ts', "/* a * b */\n// c\nimport { a } from './a';\na;\n"],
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
      'script.ts',
      'lazy.ts',
      'commented.ts',
    ].map((file) => path.join(stage, file));

    expect(
      globalDeclarationFiles({
        files: [...files, path.join(root, 'lib', 'lib.d.ts'), path.join(stage, 'notes.md')],
        libraryDirectory: path.join(root, 'lib'),
      }).map((file) => path.basename(file)),
    ).toEqual([
      'ambient.d.ts',
      'referencing.ts',
      'augmenting.ts',
      'global.ts',
      'namespaced.ts',
      'script.ts',
      'lazy.ts',
    ]);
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
      {
        stage,
        files: ['a.ts', 'b.ts', 'c.ts'],
        compiler,
        linter: 'tsrs',
        environment,
        timeoutMs: 10_000,
      },
      (files) => {
        calls.push(files);
        return Promise.resolve([{ filePath: files.join(','), messages: [] }]);
      },
    );

    expect(calls).toEqual([['c.ts'], ['a.ts'], ['b.ts']]);
    expect(results.map(({ filePath }) => filePath)).toEqual(['c.ts', 'a.ts', 'b.ts']);
  });

  it('splits 600 files for tsgolint, which keeps more in memory, and not for tsrs', async () => {
    const files = Array.from({ length: 600 }, (_file, index) => `many/${String(index)}.ts`);
    mkdirSync(path.join(stage, 'many'), { recursive: true });
    for (const file of files) {
      writeFileSync(path.join(stage, file), 'export {};\n');
    }
    const environment = {
      ...process.env,
      ...listing(...files.map((file) => path.join(stage, file))),
    };
    const sizes = async (linter: 'tsrs' | 'tsgolint') => {
      const calls: number[] = [];
      await lintInPrograms(
        { stage, files, compiler, linter, environment, timeoutMs: 10_000 },
        (slice) => {
          calls.push(slice.length);
          return Promise.resolve([]);
        },
      );
      return calls;
    };

    expect(await sizes('tsgolint')).toEqual([300, 300]);
    expect(await sizes('tsrs')).toEqual([600]);
  });
});
