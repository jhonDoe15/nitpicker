import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseForESLint } from '@typescript-eslint/parser';
import { writeFiles } from '../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../core/diff/git/test-support/git-repository.mts';
import { callUntyped } from '../../shared/values/boundaries/untyped-call.mts';
import { warmTypes } from './type-warmup.mts';

const { temporaryRoot } = useGitFixtures();

describe('warmTypes', () => {
  it('builds the type program the later lint reuses', () => {
    const fixtureDir = temporaryRoot('nitpicker-rule-cost-');
    const parserOptions = { project: './tsconfig.json', tsconfigRootDir: fixtureDir };
    writeFiles(fixtureDir, {
      'a.mts': 'export const a = 1;',
      'b.mts': "import { a } from './a.mts'; export const b = a + 1;",
      'outside/c.mts': 'export const c = 1;',
      'tsconfig.json': JSON.stringify({
        compilerOptions: {
          lib: ['ES2024'],
          types: [],
          allowImportingTsExtensions: true,
          noEmit: true,
        },
        include: ['*.mts'],
      }),
    });
    const a = path.join(fixtureDir, 'a.mts');
    const b = path.join(fixtureDir, 'b.mts');
    const outside = path.join(fixtureDir, 'outside', 'c.mts');
    const { program, ms } = warmTypes([a, b, outside], parserOptions);
    expect(program.getSourceFile(outside)).toBe(undefined);
    expect(program.getSourceFile(a)?.text).toBe('export const a = 1;');
    expect(program.getSourceFile(b)?.text).toBe(
      "import { a } from './a.mts'; export const b = a + 1;",
    );
    expect(ms).toBeGreaterThanOrEqual(0);
    const later = parseForESLint(readFileSync(b, 'utf8'), {
      filePath: b,
      ...parserOptions,
      range: true,
      loc: true,
    });
    expect(later.services.program).toBe(program);
  });

  it('needs a file to build the program from', () => {
    expect(() => warmTypes([], { project: './tsconfig.json', tsconfigRootDir: '/' })).toThrow(
      new Error('warmTypes needs at least one file to build the type program from'),
    );
  });

  it('names the project when the parser builds no type program', () => {
    const fixtureDir = temporaryRoot('nitpicker-rule-cost-untyped-');
    writeFiles(fixtureDir, { 'a.mts': 'export const a = 1;' });
    const a = path.join(fixtureDir, 'a.mts');

    expect(() => callUntyped(warmTypes, [a], { tsconfigRootDir: fixtureDir })).toThrow(
      new Error(`No type program was built for ${a}; check undefined`),
    );
  });
});
