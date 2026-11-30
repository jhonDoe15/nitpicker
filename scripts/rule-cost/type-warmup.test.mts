import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseTyped, warmTypes } from './type-warmup.mts';

const fixtureDir = path.join(import.meta.dirname, 'fixtures/typed');
const parserOptions = { project: './tsconfig.json', tsconfigRootDir: fixtureDir };

describe('warmTypes', () => {
  it('builds the type program the later lint reuses', () => {
    const a = path.join(fixtureDir, 'a.mts');
    const b = path.join(fixtureDir, 'b.mts');
    const { program, ms } = warmTypes([a, b], parserOptions);
    expect(program.getSourceFile(a)).toBeDefined();
    expect(program.getSourceFile(b)).toBeDefined();
    expect(ms).toBeGreaterThanOrEqual(0);
    const later = parseTyped(readFileSync(b, 'utf8'), {
      filePath: b,
      ...parserOptions,
      range: true,
      loc: true,
    });
    expect(later.services.program).toBe(program);
  });
});
