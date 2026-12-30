import { describe, expect, it } from 'vitest';
import { familyBuckets } from './family-buckets.mts';

const SIZE = { modules: 3, maxModules: 4, parts: 4, codeParts: 2 };

function bucket(key: string, group: string, files: readonly string[]) {
  const members = files.map((file) => ({ file, folder: file.slice(0, 1), group }));
  return [key, members] as const;
}

function keptOf(...buckets: ReturnType<typeof bucket>[]): string[] {
  return familyBuckets(new Map(buckets), SIZE).map(([key]) => key);
}

const TRIO = ['a/x', 'b/x', 'c/x'];
const FAMILY = [
  bucket('load', 'code', TRIO),
  bucket('save', 'code', TRIO),
  bucket('row', 'shape', TRIO),
  bucket('id', 'shape', TRIO),
];

describe('familyBuckets', () => {
  it('keeps the buckets of three folders that share four parts, two of them code', () => {
    expect(keptOf(...FAMILY)).toEqual(['load', 'save', 'row', 'id']);
  });

  it.each([
    ['fewer parts than a family has', FAMILY.slice(0, 3)],
    ['too little code', [...FAMILY.slice(1), bucket('name', 'shape', TRIO)]],
    [
      'two of the modules in one folder',
      FAMILY.map(([key]) => bucket(key, 'code', ['a/x', 'a/y', 'b/x'])),
    ],
    [
      'more modules than are compared',
      FAMILY.map(([key]) => bucket(key, 'code', [...TRIO, 'd/x', 'e/x'])),
    ],
  ])('drops all buckets with %s', (_, buckets) => {
    expect(keptOf(...buckets)).toEqual([]);
  });

  it('drops a bucket whose modules belong to no family once the others are gone', () => {
    const lone = bucket('lone', 'code', ['a/x', 'd/x', 'e/x']);

    expect(keptOf(...FAMILY, lone)).toEqual(['load', 'save', 'row', 'id']);
  });

  it('counts every part that one module has in a bucket', () => {
    const twice = FAMILY.slice(0, 2).map(([key]) => bucket(key, 'code', [...TRIO, 'a/x']));

    expect(keptOf(...twice)).toEqual(['load', 'save']);
  });
});
