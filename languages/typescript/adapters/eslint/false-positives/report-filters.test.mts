import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { scriptKind } from '../syntax.mts';
import { withoutKnownFalsePositives } from './report-filters.mts';

const ts = typescriptApi();

const FILE = 'src/subject.ts';
const SOURCE = 'export const value = 1;\n';

function filtered(messages: readonly unknown[]): unknown[] {
  const sourceFile = ts.createSourceFile(
    FILE,
    SOURCE,
    ts.ScriptTarget.Latest,
    true,
    scriptKind(FILE),
  );
  return withoutKnownFalsePositives(messages, sourceFile, {
    relativePath: FILE,
    canonicalPath: `/project/${FILE}`,
  });
}

describe('withoutKnownFalsePositives', () => {
  it('keeps messages that carry no rule or that no filter covers', () => {
    const messages = [
      'stray',
      { message: 'no rule', line: 1, column: 1 },
      { ruleId: 3, message: 'numeric rule', line: 1, column: 1 },
      { ruleId: 'no-console', message: 'unfiltered', line: 1, column: 1 },
    ];
    expect(filtered(messages)).toEqual(messages);
  });

  it.each([
    ['without a line', { column: 1 }],
    ['after the last line', { line: 99, column: 1 }],
    ['at column zero', { line: 1, column: 0 }],
    ['with an end after the last line', { line: 1, column: 1, endLine: 99, endColumn: 1 }],
    ['with a half end', { line: 1, column: 1, endLine: 1 }],
  ])('keeps a filtered rule reported %s', (_, position) => {
    const message = { ruleId: 'vitest/no-standalone-expect', message: 'expect', ...position };
    expect(filtered([message])).toEqual([message]);
  });
});
