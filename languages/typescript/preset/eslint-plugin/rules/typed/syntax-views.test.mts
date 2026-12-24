import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { programOf } from '../../test-support/parser-program.mts';
import { probed } from '../../test-support/probes/probe.mts';
import { functionBinding } from './node-views.mts';
import {
  isExportedStatement,
  literalValue,
  onlySpread,
  soleReturnedValue,
} from './syntax-views.mts';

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

function exported(code: string) {
  const program = programOf(code);
  const [statement] = program.body;
  if (statement === undefined) {
    throw new TypeError(`no statement in ${code}`);
  }
  return isExportedStatement(program, statement);
}

describe('syntax views', () => {
  it.each([
    ['export function f() {}', true],
    ['function f() {} export { f };', true],
    ['const f = 1; export { f };', true],
    ["function f() {} export { f } from './other';", false],
    ['f(); export { f };', false],
  ])('tells whether %s exports its first statement', (code, expected) => {
    expect(exported(code)).toBe(expected);
  });

  it('reads a value from a literal only', () => {
    expect(literalValue(initializer('const a = 3;'))).toBe(3);
    expect(literalValue(initializer('const a = b;'))).toBe(undefined);
    expect(literalValue(undefined)).toBe(undefined);
  });

  it('gives no returned value for a bare return', () => {
    expect(returned('const f = () => { return; };')).toBe(undefined);
    expect(returned('const f = () => { return 1; };')?.type).toBe(AST_NODE_TYPES.Literal);
  });

  it('names a function after the variable that holds it', () => {
    const names = probed(
      'const f = () => 1; const { g } = () => 2;',
      'ArrowFunctionExpression',
      (node) => functionBinding(node)?.name,
    );

    expect(names).toEqual(['f', undefined]);
  });

  it.each([
    ['const all = [...rows];', AST_NODE_TYPES.Identifier],
    ['const all = [rows];', undefined],
    ['const all = [...rows, 1];', undefined],
  ])('finds the only thing spread in %s', (code, expected) => {
    const list = initializer(code);
    const spread = list.type === AST_NODE_TYPES.ArrayExpression ? onlySpread(list) : list;

    expect(spread?.type).toBe(expected);
  });
});
