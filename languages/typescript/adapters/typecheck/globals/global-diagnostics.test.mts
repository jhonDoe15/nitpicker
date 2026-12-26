import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { resolveTool } from '../../../../../core/tooling/tool-resolution.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { ownNativeDiagnostics } from '../native-diagnostics.mts';
import { projectFiles } from '../reported/reported-files.mts';
import { asksGlobalDiagnostics } from './global-diagnostics.mts';

const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-global-diagnostics-')));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function source(name: string, text: string): string {
  const file = path.join(root, name);
  writeFileSync(file, text);
  return file;
}

async function asks(options: Record<string, unknown>, names: readonly string[]) {
  return asksGlobalDiagnostics(options, {
    files: [],
    program: { getSourceFileNames: () => names },
  });
}

describe('whether a type check asks for global diagnostics', () => {
  it.each([
    { noLib: true },
    { libReplacement: true },
    { target: 4 },
    { target: 11, lib: ['lib.es2017.d.ts', 'lib.es2018.asynciterable.d.ts'] },
    { lib: [] },
  ])('asks with old, missing or replaced libraries: %j', async (options) => {
    expect(await asks(options, [])).toBe(true);
  });

  it.each([
    {},
    { target: 5 },
    { target: 2, lib: ['lib.dom.d.ts', 'lib.es2024.d.ts'] },
    { lib: ['/libs/lib.es2018.full.d.ts'] },
  ])('does not ask with full libraries and no using declaration: %j', async (options) => {
    const files = [
      source('plain.ts', '// written using the helper\nexport const using = 1;\n'),
      source('types.d.ts', 'using a: any;\n'),
      'bundled:///libs/lib.es5.d.ts',
    ];
    expect(await asks(options, files)).toBe(false);
  });

  it.each([
    'using a = open();',
    'async function f() { await using a: Disposable = open(); }',
    '{ using a /* c */ = open(); }',
    '{ using a // c\n = open(); }',
    '{ using \\u0061 = open(); }',
    '{ using a, b = open(); }',
    '{ using\uFEFFa = open(); }',
    'for (using a of all()) {}',
    '{ using a!: any = open(); }',
  ])('asks for %s only without the disposable types', async (text) => {
    const files = [source('using.ts', text)];
    expect(await asks({ lib: ['lib.es2024.d.ts'] }, files)).toBe(true);
    expect(await asks({ target: 11 }, files)).toBe(true);
    const disposable = ['lib.es2024.d.ts', 'lib.esnext.disposable.d.ts'];
    expect(await asks({ lib: disposable }, files)).toBe(false);
    expect(await asks({ lib: ['lib.esnext.d.ts'] }, files)).toBe(false);
    expect(await asks({ target: 99 }, files)).toBe(false);
  });

  it.each([
    ['little', (bytes: Buffer) => bytes],
    ['big', (bytes: Buffer) => bytes.swap16()],
  ])('finds a using declaration in a %s-endian UTF-16 file', async (order, ordered) => {
    const file = path.join(root, `wide-${order}.ts`);
    writeFileSync(file, ordered(Buffer.from('\uFEFF{ using a = b(); }', 'utf16le')));
    expect(await asks({ lib: ['lib.es2024.d.ts'] }, [file])).toBe(true);
  });

  it('asks when a source cannot be read', async () => {
    expect(await asks({}, [path.join(root, 'absent.ts')])).toBe(true);
  });

  it('always asks when the whole program is checked anyway', async () => {
    const program = { getSourceFileNames: () => [] };
    expect(await asksGlobalDiagnostics({}, { files: undefined, program })).toBe(true);
  });
});

describe('a narrowed type check of a sibling package that declares a using', () => {
  it.each([
    ['lib.es2024.d.ts', [2318]],
    ['lib.esnext.d.ts', []],
  ])('reports the missing global types with %s', async (lib, codes) => {
    const folder = path.join(root, lib);
    mkdirSync(path.join(folder, 'own'), { recursive: true });
    writeFileSync(path.join(folder, 'own/a.ts'), "import '../sibling';\n");
    writeFileSync(path.join(folder, 'sibling.ts'), 'export {};\n{\n  using a = null;\n}\n');
    const config = path.join(folder, 'own/tsconfig.json');
    const compilerOptions = { lib: [lib.slice(4, -5)], types: [], noEmit: true, strict: true };
    writeFileSync(config, JSON.stringify({ compilerOptions, files: ['a.ts'] }));
    const checked = await ownNativeDiagnostics({
      ts: typescriptApi(),
      configPath: config,
      projectRoot: folder,
      apiRoot: resolveTool('@typescript/native').root,
      reportsFile: projectFiles(path.join(folder, 'own')),
    });
    expect(checked.diagnostics.map(({ code }) => code)).toEqual(codes);
  });
});
