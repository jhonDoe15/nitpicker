import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../typed/typescript-program.mts';
import { kindOfExpression } from './expressions.mts';

const ts = typescriptApi();

function kindOf(code: string) {
  const file = ts.createSourceFile('x.ts', `const value = ${code};`, ts.ScriptTarget.Latest, true);
  const [statement] = file.statements;
  if (statement === undefined || !ts.isVariableStatement(statement)) {
    return undefined;
  }
  const initializer = statement.declarationList.declarations[0]?.initializer;
  return initializer === undefined ? undefined : kindOfExpression(initializer);
}

describe('kindOfExpression for calls', () => {
  it.each([
    ['Map.groupBy(items, key)', 'map'],
    ['Object.groupBy(items, key)', 'groupBy'],
    ['/a/.exec(text)', 'execArray'],
    ['Array.from(items)', 'array'],
    ['items.filter(keep)', 'array'],
    ['z.object({})', 'schema'],
    ['z.string().min(1)', 'schema'],
  ])('classifies %s', (code, expected) => {
    expect(kindOf(code)).toBe(expected);
  });

  it.each([
    'value',
    'render()',
    'service.load()',
    'this.service.load()',
    'service.load().result()',
  ])('leaves %s unclassified', (code) => {
    expect(kindOf(code)).toBeUndefined();
  });
});
