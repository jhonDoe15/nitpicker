import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { resolveLayoutFor } from '../../layout.mts';
import { publicEntryGlobs, publicEntryGlobsUnder, workspacePaths } from './entries.mts';

const layout = resolveLayoutFor({ layout: { sourceRoots: ['src/main'] } });
let directory: string;

function packageAt(name: string, manifest: unknown, files: readonly string[]) {
  const dir = path.join(directory, name);
  for (const file of files) {
    mkdirSync(path.dirname(path.join(dir, file)), { recursive: true });
    writeFileSync(path.join(dir, file), 'export {};\n');
  }
  return { dir, name, manifest };
}

afterEach(() => {
  rmSync(directory, { recursive: true, force: true });
});

describe('workspace package paths', () => {
  it('maps a package to the source its exports name, else to the index of a source root', () => {
    directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-entries-'));
    const exported = packageAt(
      'exported',
      { exports: { '.': { types: './dist/index.d.ts', import: './lib/entry.ts' } } },
      ['lib/entry.ts'],
    );
    const built = packageAt('built', { main: 'dist/index.js' }, ['src/main/index.tsx']);
    const roots = (dir: string) => ['src/main/*', 'src/*', '*'].map((root) => path.join(dir, root));

    expect(workspacePaths([exported, built], layout)).toEqual({
      exported: [path.join(exported.dir, 'lib/entry.ts')],
      'exported/*': roots(exported.dir),
      built: [path.join(built.dir, 'src/main/index.tsx')],
      'built/*': roots(built.dir),
    });
  });
});

describe('public entry globs', () => {
  it('lists every source file the manifest names, subpaths and conditions included', () => {
    directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-entries-'));
    const entry = packageAt(
      'lib',
      {
        main: 'lib/main.ts',
        types: 'dist/index.d.ts',
        exports: {
          '.': { types: './dist/index.d.ts', import: './lib/entry.ts' },
          './extra': './lib/extra.ts',
          './icons/*': './lib/icons/*.ts',
          './gone': './lib/missing.ts',
        },
      },
      ['lib/main.ts', 'lib/entry.ts', 'lib/extra.ts'],
    );

    expect(publicEntryGlobs(entry, layout).map((glob) => path.relative(entry.dir, glob))).toEqual([
      'lib/main.ts',
      'lib/entry.ts',
      'lib/extra.ts',
      'lib/icons/*.ts',
    ]);
  });

  it('falls back to the index of a source root when the manifest names no source file', () => {
    directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-entries-'));
    const built = packageAt('built', { main: 'dist/index.js', types: 'dist/index.d.ts' }, [
      'src/main/index.tsx',
    ]);
    const bare = packageAt('bare', { name: 'bare' }, ['docs/readme.ts']);

    expect(publicEntryGlobs(built, layout)).toEqual([path.join(built.dir, 'src/main/index.tsx')]);
    expect(publicEntryGlobs(bare, layout)).toEqual([]);
  });

  it('gives the entry globs of a package only when one of them can name a file under the root', () => {
    directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-entries-'));
    const own = packageAt('own', { main: 'src/index.ts' }, ['src/index.ts']);
    const other = packageAt('other', { main: 'src/index.ts' }, ['src/index.ts']);
    const pointing = packageAt('pointing', { exports: { './x': '../own/src/*.ts' } }, []);
    const wide = packageAt('wide', { exports: { './x': '../*/src/index.ts' } }, []);
    const inner = packageAt('inner', { exports: { './x': '*/src/index.ts' } }, []);
    const root = path.join(own.dir, 'src');

    expect(publicEntryGlobsUnder(own, layout, own.dir)).toEqual(publicEntryGlobs(own, layout));
    expect(publicEntryGlobsUnder(own, layout, root)).toEqual(publicEntryGlobs(own, layout));
    expect(publicEntryGlobsUnder(own, layout, `${own.dir}/./`)).toEqual(
      publicEntryGlobs(own, layout),
    );
    expect(publicEntryGlobsUnder(other, layout, own.dir)).toEqual([]);
    expect(publicEntryGlobsUnder(pointing, layout, own.dir)).toEqual([
      path.join(own.dir, 'src/*.ts'),
    ]);
    expect(publicEntryGlobsUnder(wide, layout, own.dir)).toEqual([
      path.join(directory, '*/src/index.ts'),
    ]);
    expect(publicEntryGlobsUnder(inner, layout, own.dir)).toEqual([]);
  });
});

describe('the excluded globs of the entries', () => {
  it('compiles a glob only for a file that has its plain text', () => {
    directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-entries-'));
    const entry = packageAt('lib', { main: 'lib/main.ts', types: 'vendor/types.ts' }, [
      'lib/main.ts',
      'vendor/types.ts',
    ]);
    const excluding = { ...layout, excludedGlobs: ['**/vendor/**'] };
    const compiled = vi.spyOn(path.posix, 'matchesGlob');

    const sources = publicEntryGlobs(entry, excluding);

    expect(sources).toEqual([path.join(entry.dir, 'lib/main.ts')]);
    expect(compiled.mock.calls.map(([value]) => value)).toEqual([
      path.join(entry.dir, 'vendor/types.ts'),
    ]);
    compiled.mockRestore();
  });
});
