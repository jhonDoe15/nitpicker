import { describe, expect, it } from 'vitest';
import { holdsSources } from './output-sources.mts';

describe('holdsSources', () => {
  it.each([
    ['source files', ['build/a.ts', 'build/b.gradle'], true],
    ['a file without an extension', ['build/a.ts', 'build/app'], false],
    ['a compiled name', ['build/a.min.js'], false],
  ])('judges %s', (_name, files, expected) => {
    expect(holdsSources(files)).toBe(expected);
  });
});
