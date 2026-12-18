import { parse } from '@typescript-eslint/parser';
import { expect, it } from 'vitest';
import { docCommentContentReports } from './doc-comment-content.mts';

type Statement = Parameters<typeof docCommentContentReports>[1];

function isStatement(value: object): value is Statement {
  return 'type' in value;
}

function reportsFor(code: string) {
  const ast = parse(code, { comment: true, range: true, loc: true });
  const [comment] = ast.comments;
  const [statement] = ast.body;
  if (comment === undefined || statement === undefined || !isStatement(statement)) {
    throw new Error('The fixture needs a comment and a statement.');
  }
  return docCommentContentReports(comment, statement);
}

it.each([
  [
    'a declaration that is not exported',
    '/** Gets the value. */\nfunction getValue() { return 1; }',
  ],
  [
    'an exported function that restates nothing',
    '/** Reads it. */\nexport function load() { return 1; }',
  ],
])('reports nothing for %s', (_name, code) => {
  expect(reportsFor(code)).toEqual([]);
});

it('names the restated declaration of an exported function', () => {
  const reports = reportsFor('/** Gets the value. */\nexport function getValue() { return 1; }');

  expect(reports.map(({ messageId }) => messageId)).toEqual(['restatingDocComment']);
});
