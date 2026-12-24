import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { Linter } from 'eslint';
import { parser } from 'typescript-eslint';
import { describe, expect, it } from 'vitest';
import { rule } from './no-misplaced-middleware.mts';

const fixtures = path.resolve(
  import.meta.dirname,
  '../../../../../../engine/tests/fixtures/middlewareorder',
);

function reported(file: string): number[] {
  const filename = path.join(fixtures, file);
  const messages = new Linter({ cwd: fixtures }).verify(
    readFileSync(filename, 'utf8'),
    {
      files: ['**/*.{js,ts}'],
      languageOptions: { parser, sourceType: 'module' },
      plugins: { test: { rules: { order: rule as never } } },
      rules: { 'test/order': 'error' },
    },
    { filename },
  );
  return messages.map((message) => message.line).toSorted((left, right) => left - right);
}

describe('no-misplaced-middleware', () => {
  it('reports what the engine rule reports', () => {
    expect(reported('late.ts')).toEqual([8]);
    expect(reported('handlers.js')).toEqual([4, 5, 7]);
    expect(reported('fine.js')).toEqual([]);
    const kept = readdirSync(fixtures).filter((file) => file.startsWith('kept-'));
    expect(kept.filter((file) => reported(file).length > 0)).toEqual([]);
  });
});
