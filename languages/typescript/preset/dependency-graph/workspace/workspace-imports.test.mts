import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { graphImports } from '../workspace-imports.mts';

const tree = scratchTrees('nitpicker-workspace-imports-');
const MAIN = 'app/main.ts';

function importsFrom(manifest: object, files: readonly string[], specifier: string) {
  const projectRoot = tree({
    'kit/package.json': JSON.stringify(manifest),
    [MAIN]: `import '${specifier}';\n`,
    ...Object.fromEntries(files.map((file) => [file, ''])),
  });
  const modules = [MAIN, ...files].map((source) => ({ source }));
  return graphImports({ modules }, { isSourceFile: () => true, projectRoot });
}

const name = 'kit';

describe('imports of a package of the same workspace', () => {
  it.each([
    ['its exports string', { name, exports: './entry.js' }, 'kit/entry.ts', 'kit'],
    ['its exports dot', { name, exports: { '.': './entry.mjs' } }, 'kit/entry.mts', 'kit'],
    ['its exports list', { name, exports: ['./entry.cjs'] }, 'kit/entry.cts', 'kit'],
    ['its condition map', { name, exports: { import: './entry.jsx' } }, 'kit/entry.tsx', 'kit'],
    ['the source of a built file', { name, main: 'dist/entry.js' }, 'kit/src/entry.ts', 'kit'],
    ['a declaration', { name, types: 'entry.d.ts' }, 'kit/entry.tsx', 'kit'],
    ['a file without an extension', { name, main: 'entry' }, 'kit/entry.tsx', 'kit'],
    ['index.js by default', { name, exports: { './other': './o.js' } }, 'kit/index.js', 'kit'],
    ['a named subpath', { name, exports: { './tool': './t.js' } }, 'kit/t.ts', 'kit/tool'],
    ['a subpath as a file', { name }, 'kit/tool.ts', 'kit/tool'],
    ['a scoped subpath', { name: '@org/kit' }, 'kit/tool.ts', '@org/kit/tool'],
  ])('resolves %s', (_case, manifest, target, specifier) => {
    expect(importsFrom(manifest, [target], specifier)).toEqual([{ from: MAIN, to: target }]);
  });

  it('names the package folder when no source matches', () => {
    expect(importsFrom({ name }, ['kit/notes.md'], 'kit')).toEqual([
      { from: MAIN, package: 'kit' },
    ]);
  });

  it.each(['./kit', '/kit', 'node:kit', 'other'])('ignores %s', (specifier) => {
    expect(importsFrom({ name }, ['kit/notes.md'], specifier)).toEqual([]);
  });

  it('finds no imports when no folder holds a named package', () => {
    expect(importsFrom({}, ['kit/notes.md'], 'kit')).toEqual([]);
  });
});
