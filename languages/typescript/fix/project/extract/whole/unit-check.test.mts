import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../../../../adapters/typed/typescript-program.mts';
import type { UnitNode } from '../typed/extract-types.mts';
import { unitProblem } from './unit-check.mts';

const ts = typescriptApi();
const PARAMETER = 'a parameter is optional, destructured, a rest or has a default';
const GENERIC = 'a copy is a generator or has type parameters';

function unitOf(source: string): UnitNode {
  const file = ts.createSourceFile('a.ts', source, ts.ScriptTarget.Latest, true);
  const [statement] = file.statements;
  if (statement === undefined) {
    throw new TypeError('No statement');
  }
  if (ts.isFunctionDeclaration(statement)) {
    return statement;
  }
  const value = ts.isVariableStatement(statement)
    ? statement.declarationList.declarations[0]?.initializer
    : undefined;
  if (value === undefined || !(ts.isArrowFunction(value) || ts.isFunctionExpression(value))) {
    throw new TypeError('No function');
  }
  return value;
}

describe('unitProblem', () => {
  it('accepts two plain functions', () => {
    expect(unitProblem([unitOf('function a(x) {}'), unitOf('function b(y) {}')])).toBeUndefined();
  });

  it.each([
    [
      'kinds',
      'function a() {}',
      'const b = () => {};',
      'the copies are not both functions or methods of one kind',
    ],
    [
      'bodies',
      'const a = () => {};',
      'const b = () => 1;',
      'the copies have different kinds of body',
    ],
    [
      'missing bodies',
      'function a();',
      'function b() {}',
      'the copies have different kinds of body',
    ],
    ['generator', 'function a() {}', 'function* b() {}', GENERIC],
    ['type parameters', 'function a<T>() {}', 'function b() {}', GENERIC],
    [
      'async',
      'async function a() {}',
      'function b() {}',
      'the copies differ in async or in their parameters',
    ],
    [
      'parameter counts',
      'function a(x) {}',
      'function b() {}',
      'the copies differ in async or in their parameters',
    ],
    [
      'return types',
      'function a(): void {}',
      'function b() {}',
      'the copies declare different return types',
    ],
    ['optional parameters', 'function a(x?) {}', 'function b(x?) {}', PARAMETER],
  ])('declines on %s', (_name, first, second, problem) => {
    expect(unitProblem([unitOf(first), unitOf(second)])).toBe(problem);
  });
});
