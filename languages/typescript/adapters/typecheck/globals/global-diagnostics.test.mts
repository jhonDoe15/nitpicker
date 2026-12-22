import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { asksGlobalDiagnostics } from './global-diagnostics.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-global-diagnostics-'));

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
      source('types.d.ts', 'using ignored = 1;\n'),
      'bundled:///libs/lib.es5.d.ts',
    ];
    expect(await asks(options, files)).toBe(false);
  });

  it.each([
    'using a = open();',
    'await using a: Disposable = open();',
    'using /* c */ a = open();',
    'for (using a of all()) {}',
    'for await (await using a of all()) {}',
  ])('asks for %s only without the disposable types', async (text) => {
    const files = [source('using.ts', text)];
    expect(await asks({ lib: ['lib.es2024.d.ts'] }, files)).toBe(true);
    expect(await asks({ target: 11 }, files)).toBe(true);
    const disposable = ['lib.es2024.d.ts', 'lib.esnext.disposable.d.ts'];
    expect(await asks({ lib: disposable }, files)).toBe(false);
    expect(await asks({ lib: ['lib.esnext.d.ts'] }, files)).toBe(false);
    expect(await asks({ target: 99 }, files)).toBe(false);
  });

  it('asks when a source cannot be read', async () => {
    expect(await asks({}, [path.join(root, 'absent.ts')])).toBe(true);
  });

  it('always asks when the whole program is checked anyway', async () => {
    const program = { getSourceFileNames: () => [] };
    expect(await asksGlobalDiagnostics({}, { files: undefined, program })).toBe(true);
  });
});
