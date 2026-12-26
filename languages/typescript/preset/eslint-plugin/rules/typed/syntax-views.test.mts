import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { programOf } from '../../test-support/parser-program.mts';
import { soleReturnedValue } from './syntax-views.mts';

function initializer(code: string): TSESTree.Expression {
  const [statement] = programOf(code).body;
  const init =
    statement?.type === AST_NODE_TYPES.VariableDeclaration
      ? statement.declarations[0].init
      : undefined;
  if (!init) {
    throw new TypeError(`no initializer in ${code}`);
  }
  return init;
}

function returned(code: string) {
  const fn = initializer(code);
  return fn.type === AST_NODE_TYPES.ArrowFunctionExpression ? soleReturnedValue(fn) : fn;
}

describe('syntax views', () => {
  it('gives no returned value for a bare return', () => {
    expect(returned('const f = () => { return; };')).toBe(undefined);
    expect(returned('const f = () => { return 1; };')?.type).toBe(AST_NODE_TYPES.Literal);
  });
});
