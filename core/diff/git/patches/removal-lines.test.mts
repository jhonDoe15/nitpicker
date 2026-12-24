import { describe, expect, it } from 'vitest';
import { alignHunks, lineMapOf } from '../unchanged-lines.mts';

describe('lines of a file with one side missing', () => {
  it('aligns nothing without the base text', () => {
    expect(alignHunks([], 'src/a.ts', { base: undefined, head: 'const a = 1;\n' })).toBeUndefined();
  });

  it('finds no text on a line past the end of the file', () => {
    const lines = lineMapOf({ path: 'src/a.ts', sources: { base: 'a();\n', head: 'a();\n' } });

    expect([
      lines.hasSameText({ line: 1 }, { line: 1 }),
      lines.hasSameText({ line: 9 }, { line: 1 }),
    ]).toEqual([true, false]);
  });
});
