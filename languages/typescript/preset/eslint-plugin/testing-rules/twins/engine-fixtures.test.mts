import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import parser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import { describe, expect, it } from 'vitest';
import { rule as noFixedSleep } from '../../rules/test-runtime/lifecycle/no-fixed-sleep-synchronization.mts';
import { rule as noSharedTestState } from '../../test-quality/no-shared-test-state.mts';
import { ruleModule } from '../../test-support/rule-tester.mts';

const FIXTURES = fileURLToPath(
  new URL('../../../../../../engine/tests/fixtures/', import.meta.url),
);

const TWINS = [
  {
    folder: 'fixed-sleep-forms',
    rule: noFixedSleep,
    mark: '// sleeps',
    options: [{ runner: 'vitest' }],
  },
  {
    folder: 'fixed-sleep-edges',
    rule: noFixedSleep,
    mark: '// sleeps',
    options: [{ runner: 'vitest' }],
  },
  { folder: 'shared-test-collections', rule: noSharedTestState, mark: '// shared', options: [] },
  { folder: 'shared-state-edges', rule: noSharedTestState, mark: '// shared', options: [] },
];

function reportedLines(code: string, file: string, twin: (typeof TWINS)[number]): number[] {
  const messages = new Linter().verify(
    code,
    [
      {
        files: ['**/*.ts'],
        languageOptions: { parser },
        plugins: { twin: { rules: { rule: ruleModule(twin.rule) } } },
        rules: { 'twin/rule': ['error', ...twin.options] },
      },
    ],
    { filename: `test/${file}` },
  );
  return messages.map((message) => message.line).toSorted((left, right) => left - right);
}

const markedLines = (code: string, mark: string): number[] =>
  code.split('\n').flatMap((line, index) => (line.endsWith(mark) ? [index + 1] : []));

describe('the ESLint twins of the engine test rules', () => {
  it.each(
    TWINS.flatMap((twin) =>
      readdirSync(`${FIXTURES}${twin.folder}`).map((file) => ({ ...twin, file })),
    ),
  )('reports the marked lines of $folder/$file', (twin) => {
    const code = readFileSync(`${FIXTURES}${twin.folder}/${twin.file}`, 'utf8');
    expect(reportedLines(code, twin.file, twin)).toEqual(markedLines(code, twin.mark));
  });
});
