import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { importedFrom, moduleFile } from './module-files.mts';

const ts = typescriptApi();
const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-module-files-'));
const IMPORTER = path.join(root, 'src/importer.ts');

for (const file of ['a.ts', 'b.d.ts', 'c.mjs', 'deep/index.ts', 'folder/index.js']) {
  mkdirSync(path.dirname(path.join(root, 'src', file)), { recursive: true });
  writeFileSync(path.join(root, 'src', file), '');
}
mkdirSync(path.join(root, 'src/a-folder'));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('the file a relative module specifier names', () => {
  it.each([
    ['a file with its extension', './a.ts', 'a.ts'],
    ['a file without an extension', './a', 'a.ts'],
    ['a declaration file', './b', 'b.d.ts'],
    ['a TypeScript file named by its JavaScript output', './c.js', 'c.mjs'],
    ['a folder with an index', './deep', 'deep/index.ts'],
    ['a folder with a JavaScript index', './folder', 'folder/index.js'],
  ])('is found for %s', (_, specifier, expected) => {
    expect(moduleFile(IMPORTER, specifier)).toBe(path.join(root, 'src', expected));
  });

  it.each([
    ['a package', 'vitest'],
    ['a file that does not exist', './missing'],
    ['a folder without an index', './a-folder'],
  ])('is not found for %s', (_, specifier) => {
    expect(moduleFile(IMPORTER, specifier)).toBeUndefined();
  });
});

describe('the module a name is imported from', () => {
  const source = ts.createSourceFile(
    'importer.ts',
    [
      "import fallback, { first, second as renamed } from './named';",
      "import * as everything from './namespace';",
      "import './effect';",
      "import type { Shape } from './types';",
      'export const value = first;',
    ].join('\n'),
    ts.ScriptTarget.Latest,
    true,
  );

  it.each([
    ['a default import', 'fallback', './named'],
    ['a named import', 'first', './named'],
    ['a renamed import', 'renamed', './named'],
    ['a type import', 'Shape', './types'],
    ['a namespace import', 'everything', undefined],
    ['a name that is not imported', 'second', undefined],
  ])('is found for %s', (_, name, expected) => {
    expect(importedFrom(source, name)).toBe(expected);
  });
});
