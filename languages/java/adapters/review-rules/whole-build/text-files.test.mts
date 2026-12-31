import { expect, it } from 'vitest';
import { isOwnFile } from './text-files.mts';

it.each([
  ['target/nitpicker/jdeps.txt', true],
  ['app/target/nitpicker/errorprone/plan.json', true],
  ['build/nitpicker/duplicates.json', true],
  ['build/nitpicker-checkstyle/checkstyle.xml', true],
  ['.nitpicker/cache.json', true],
  ['nitpicker.config.json', true],
  ['target/classes/names.txt', false],
  ['build/generated/names.txt', false],
  ['docs/nitpicker/readme.md', false],
])('knows the files nitpicker writes: %s', (file, own) => {
  expect(isOwnFile(file)).toBe(own);
});
