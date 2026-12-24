import { describe, expect, it } from 'vitest';
import { parseBatchObjects } from './batch-objects.mts';

function file(name: string) {
  return { path: name, baseRepositoryPath: `base/${name}` };
}

function parsed(output: string, names: readonly string[]) {
  return parseBatchObjects({
    output: Buffer.from(output),
    files: names.map(file),
    objectNames: names.map((name) => `sha:base/${name}`),
  });
}

describe('parseBatchObjects', () => {
  it('reads the content of each blob and marks a missing one', () => {
    const output = 'id1 blob 4\nab\nc\nsha:base/b missing\nid3 blob 0\n\n';

    expect([...parsed(output, ['a', 'b', 'c'])]).toEqual([
      ['a', 'ab\nc'],
      ['b', undefined],
      ['c', ''],
    ]);
  });

  it.each([
    ['no header line', 'id1 blob 2', 'missing object header'],
    ['a tree', 'id1 tree 2\nab\n', 'object header: id1 tree 2'],
    ['a header with no size', 'id1 blob\nab\n', 'object header: id1 blob'],
    ['a negative size', 'id1 blob -1\n', 'object header: id1 blob -1'],
    ['a fourth field', 'id1 blob 2 x\nab\n', 'object header: id1 blob 2 x'],
    ['content cut short', 'id1 blob 9\nab\n', 'content for base/a'],
    ['content longer than its size', 'id1 blob 1\nab\n', 'content for base/a'],
    ['more output than files', 'id1 blob 2\nab\nrest', 'unexpected trailing data'],
  ])('refuses %s', (_name, output, message) => {
    expect(() => parsed(output, ['a'])).toThrow(message);
  });
});
