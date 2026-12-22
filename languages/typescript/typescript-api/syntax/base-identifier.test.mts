import { describe, expect, it } from 'vitest';
import { lazyTypeScriptApi } from '../lazy-typescript-api.mts';
import { baseIdentifier } from './base-identifier.mts';

const ts = lazyTypeScriptApi();

function baseTextOf(code: string): string | undefined {
  const file = ts.createSourceFile('x.ts', `const value = ${code};`, ts.ScriptTarget.Latest, true);
  const [statement] = file.statements;
  if (statement === undefined || !ts.isVariableStatement(statement)) {
    return undefined;
  }
  const initializer = statement.declarationList.declarations[0]?.initializer;
  return initializer === undefined ? undefined : baseIdentifier(initializer)?.text;
}

describe('baseIdentifier', () => {
  it.each([
    ['a.b.c', 'a'],
    ['a.b().c()', 'a'],
    ['a', 'a'],
  ])('finds the root name of %s', (code, expected) => {
    expect(baseTextOf(code)).toBe(expected);
  });

  it.each(['this.b.c', '(a).b', '"text".length', '1 + 2'])('has no root name for %s', (code) => {
    expect(baseTextOf(code)).toBeUndefined();
  });
});
