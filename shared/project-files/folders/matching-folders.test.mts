import { expect, it } from 'vitest';
import { inMatchingFolder } from './matching-folders.mts';

it('finds a matching folder at any depth above a file, and never the file itself', () => {
  const isInVendor = inMatchingFolder((folder) => folder.split('/').at(-1) === 'vendor');

  expect(['vendor/a.go', 'x/vendor/y/a.go', 'x/vendor', 'a.go'].map(isInVendor)).toEqual([
    true,
    true,
    false,
    false,
  ]);
});

it('asks about each folder once', () => {
  const asked: string[] = [];
  const isInside = inMatchingFolder((folder) => {
    asked.push(folder);
    return false;
  });

  const verdicts = ['a/b/one.go', 'a/b/two.go', 'a/three.go'].map(isInside);

  expect([verdicts, asked]).toEqual([
    [false, false, false],
    ['a', 'a/b'],
  ]);
});
