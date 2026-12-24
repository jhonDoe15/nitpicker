import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { containsNode, importedName } from '../nodes.mts';
import { probed } from '../test-support/probe.mts';

function findsAwait(code: string, intoFunctions: boolean): boolean[] {
  return probed(code, 'Program', (node, context) =>
    containsNode(context.sourceCode, node, {
      matches: (each) => each.type === AST_NODE_TYPES.AwaitExpression,
      intoFunctions,
    }),
  );
}

describe('containsNode', () => {
  it.each([
    ['await a;', false, true],
    ['async () => { await a; };', false, false],
    ['async () => { await a; };', true, true],
    ['run(1);', true, false],
  ])('searches %s with intoFunctions %s', (code, intoFunctions, found) => {
    expect(findsAwait(code, intoFunctions)).toStrictEqual([found]);
  });
});

describe('importedName', () => {
  it.each([
    ["import { a as b } from 'x';", 'a'],
    ["import { 'a b' as c } from 'x';", 'a b'],
    ["import d from 'x';", undefined],
  ])('reads the exported name in %s', (code, name) => {
    expect(
      probed(code, 'ImportDeclaration > *.specifiers', (node) =>
        node.type === AST_NODE_TYPES.ImportSpecifier ||
        node.type === AST_NODE_TYPES.ImportDefaultSpecifier
          ? importedName(node)
          : undefined,
      ),
    ).toStrictEqual([name]);
  });
});
