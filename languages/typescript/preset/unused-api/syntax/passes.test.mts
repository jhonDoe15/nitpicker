import ts from 'typescript';
import { describe, expect, it } from 'vitest';
import { objectPasses } from './passes.mts';

function passed(expression: string): { all: boolean; names: string[] } {
  const sourceFile = ts.createSourceFile(
    'a.ts',
    `const x = ${expression};`,
    ts.ScriptTarget.Latest,
    true,
  );
  const [statement] = sourceFile.statements;
  const initializer =
    statement !== undefined && ts.isVariableStatement(statement)
      ? statement.declarationList.declarations[0]?.initializer
      : undefined;
  if (initializer === undefined) {
    throw new TypeError('no initializer');
  }
  const { all, names } = objectPasses(initializer);
  return { all, names: [...names] };
}

describe('the names an object passes', () => {
  it('reads plain, quoted, numeric and literal computed keys, through wrappers', () => {
    expect(passed("(({ a: 1, 'b': 2, 3: 4, ['c' as const]: 5, d() {} }) as object)!")).toEqual({
      all: false,
      names: ['a', 'b', '3', 'c', 'd'],
    });
  });

  it.each(['{ [key]: 1 }', '{ [1 + 1]: 1 }', '{ 1n: 1 }', 'options', '{ ...options }'])(
    'takes %s for everything',
    (expression) => {
      expect(passed(expression).all).toBe(true);
    },
  );
});
