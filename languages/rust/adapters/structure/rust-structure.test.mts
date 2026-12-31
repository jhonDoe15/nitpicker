import { describe, expect, it } from 'vitest';
import { rustStructureFindings } from './rust-structure.mts';
import type { RustSource } from '../rust-types.mts';

function lines(count: number, text = 'let x = 1;'): string[] {
  return Array.from({ length: count }, () => text);
}

function source(path: string, body: readonly string[], testLines: RustSource['testLines'] = []) {
  return { path, text: `${body.join('\n')}\n`, test: path.startsWith('tests/'), testLines };
}

function rules(sources: readonly RustSource[], fileLimits = {}): string[] {
  return rustStructureFindings(sources, { fileLimits }).map(({ rule, path }) => `${rule} ${path}`);
}

describe('rustStructureFindings', () => {
  it('counts only production lines of a file with inline tests against fileLines', () => {
    const production = lines(250);
    const tests = lines(200);
    const file = source('src/lib.rs', [...production, ...tests], [[251, 450]]);

    expect(rules([file])).toEqual([]);
    expect(rules([file], { fileLines: 240 })).toEqual(['file-lines-limit src/lib.rs']);
  });

  it('holds a file with inline tests to testFileLines in total', () => {
    const file = source('src/lib.rs', [...lines(100), ...lines(450)], [[101, 550]]);

    expect(rules([file])).toEqual(['file-lines-limit src/lib.rs']);
  });

  it('holds test files to testFileLines and source files to fileLines', () => {
    expect(rules([source('tests/api.rs', lines(450)), source('src/a.rs', lines(301))])).toEqual([
      'file-lines-limit src/a.rs',
    ]);
  });

  it('checks line length and the source files in one folder', () => {
    const files = Array.from({ length: 7 }, (_, index) =>
      source(`src/m${String(index)}.rs`, ['fn a() {}']),
    );
    const long = source('src/long.rs', [`let total = ${'value + '.repeat(20)}value;`]);

    expect(rules([...files, long]).toSorted()).toEqual([
      'folder-files-limit src',
      'line-length-limit src/long.rs',
    ]);
  });

  it('leaves generated files out of the file, line and folder limits', () => {
    const generated = Array.from({ length: 7 }, (_, index) =>
      source(`src/generated/m${String(index)}.rs`, lines(305, `let v = ${'x + '.repeat(40)}x;`)),
    );

    expect(rules(generated)).toEqual([]);
  });
});
