import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import * as parser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import { describe, expect, it } from 'vitest';
import { ruleModule } from '../../../test-support/rule-tester.mts';
import { rule as noSilentCatch } from '../no-silent-catch.mts';

const fixtures = path.resolve(
  import.meta.dirname,
  '../../../../../../../engine/tests/fixtures/silent-catch-shapes',
);

function reportedLines(code: string): number[] {
  const messages = new Linter().verify(
    code,
    [
      {
        files: ['**/*.ts'],
        languageOptions: { parser, sourceType: 'module' },
        plugins: { nitpicker: { rules: { 'no-silent-catch': ruleModule(noSilentCatch) } } },
        rules: { 'nitpicker/no-silent-catch': 'error' },
      },
    ],
    { filename: 'feature.ts' },
  );
  return messages.map((message) => message.line).toSorted((left, right) => left - right);
}

describe('no-silent-catch design shapes', () => {
  it.each(readdirSync(fixtures))('reports exactly the marked lines of %s', (file) => {
    const code = readFileSync(path.join(fixtures, file), 'utf8');
    const marked = code
      .split('\n')
      .flatMap((line, index) => (line.includes('// swallowed') ? [index + 1] : []));
    expect(reportedLines(code)).toEqual(marked);
  });

  it('reads a method call on this outside a class', () => {
    const code =
      'export const pool = { stop() { try { run(); } catch { return this.reload(); } } };';
    expect(reportedLines(code)).toEqual([]);
  });
});
