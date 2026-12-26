import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { programOf } from '../../test-support/parser-program.mts';
import { nameOf, nodeChildren, nodesWithoutNested } from './node-views.mts';
import { calleeNameOf, soleReturnedValue } from './syntax-views.mts';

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
  it('skips the content of nested nodes but not of the root', () => {
    const root = initializer('const x = () => { f(() => g); };');
    const names = nodesWithoutNested(root, new Set([root.type]), nodeChildren).map(nameOf);

    expect(names.filter((name) => name !== undefined)).toEqual(['f']);
  });

  it('names a callee that is a name or a plain member', () => {
    const names = ['f', 'a.f', "a['f']", 'f()'].map((code) =>
      calleeNameOf(initializer(`const x = ${code};`)),
    );

    expect(names).toEqual(['f', 'f', undefined, undefined]);
  });

  it('gives no returned value for a bare return', () => {
    expect(returned('const f = () => { g(); return 1; };')).toBe(undefined);
    expect(returned('const f = () => { return; };')).toBe(undefined);
    expect(returned('const f = () => { return 1; };')?.type).toBe(AST_NODE_TYPES.Literal);
  });
});
