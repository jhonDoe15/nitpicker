import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { isLiteralValue } from './syntax.mts';

const ts = typescriptApi();

function initializerOf(expression: string) {
  const source = ts.createSourceFile(
    'a.ts',
    `const x = ${expression};`,
    ts.ScriptTarget.Latest,
    true,
  );
  const [statement] = source.statements;
  if (statement === undefined || !ts.isVariableStatement(statement)) {
    throw new TypeError('Not a variable statement');
  }
  const value = statement.declarationList.declarations[0]?.initializer;
  if (value === undefined) {
    throw new TypeError('No initializer');
  }
  return value;
}

describe('isLiteralValue', () => {
  it.each([
    ['-1', true],
    ['+1', true],
    ['-x', false],
    ['!1', false],
    ['~1', false],
    ["'a'", true],
    ['`a`', true],
    ['true', true],
    ['x', false],
  ])('reads %s', (text, literal) => {
    expect(isLiteralValue(initializerOf(text))).toBe(literal);
  });
});
