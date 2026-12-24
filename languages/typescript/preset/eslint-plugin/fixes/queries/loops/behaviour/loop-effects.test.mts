import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import type { LoopCall } from '../call/statements.mts';
import { isAlwaysReached, isInert } from '../loop-effects.mts';
import { probed, type ProbeContext } from '../../../support/test-support/probe.mts';

function loopOf(node: TSESTree.ForOfStatement): LoopCall | undefined {
  const statement =
    node.body.type === AST_NODE_TYPES.BlockStatement ? node.body.body.at(-1) : node.body;
  const [declarator] =
    node.left.type === AST_NODE_TYPES.VariableDeclaration ? node.left.declarations : [];
  return statement === undefined || declarator?.id.type !== AST_NODE_TYPES.Identifier
    ? undefined
    : {
        hoistBefore: node,
        iterable: node.right,
        item: declarator.id,
        body: node.body,
        range: node.range,
        statement,
        sequential: true,
        loop: node,
      };
}

function onLoop<Value>(
  body: string,
  read: (context: ProbeContext, loop: LoopCall) => Value,
): (Value | undefined)[] {
  const code = `async function* run() { for (const id of ids) ${body} }`;
  return probed(code, 'ForOfStatement[left.type="VariableDeclaration"]:exit', (node, context) => {
    const loop = node.type === AST_NODE_TYPES.ForOfStatement ? loopOf(node) : undefined;
    return loop === undefined ? undefined : read(context, loop);
  }).slice(-1);
}

describe('isAlwaysReached', () => {
  it.each([
    ['load(id);', true],
    ['{ if (!id) { continue; } load(id); }', false],
    ['{ use(id); load(id); }', true],
  ])('judges a loop with body %s', (body, reached) => {
    expect(onLoop(body, isAlwaysReached)).toStrictEqual([reached]);
  });
});

describe('isInert', () => {
  it('counts a yield in the body as an effect', () => {
    expect(
      onLoop('{ yield id; load(id); }', (context, loop) => {
        const last =
          loop.statement.type === AST_NODE_TYPES.ExpressionStatement && loop.statement.expression;
        return last !== false && last.type === AST_NODE_TYPES.CallExpression
          ? isInert(context, loop, last)
          : undefined;
      }),
    ).toStrictEqual([false]);
  });
});
