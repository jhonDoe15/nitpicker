import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { isItemStable } from '../item-uses.mts';
import { probed } from '../../../support/test-support/probe.mts';

function stable(use: string): boolean | undefined {
  const code = `for (const t of items) { ${use} load(); }`;
  const [found] = probed(code, 'ForOfStatement', (node, context) => {
    if (
      node.type !== AST_NODE_TYPES.ForOfStatement ||
      node.body.type !== AST_NODE_TYPES.BlockStatement
    ) {
      return undefined;
    }
    const [declarator] =
      node.left.type === AST_NODE_TYPES.VariableDeclaration ? node.left.declarations : [];
    const target = node.body.body.at(-1);
    return declarator?.id.type === AST_NODE_TYPES.Identifier && target !== undefined
      ? isItemStable(context, declarator.id, { body: node.body, target })
      : undefined;
  });
  return found;
}

describe('isItemStable', () => {
  it.each(['t.name.trim();', 'console.log(t[0]);', 'out.push(t);', 'const { a } = other;'])(
    'keeps the item after %s',
    (use) => {
      expect(stable(use)).toStrictEqual(true);
    },
  );

  it.each([
    't[0]();',
    't.save();',
    't.count++;',
    't = null;',
    'delete t.name;',
    'const copy = t;',
    'for (const x of t) {}',
    'new Box(t);',
    'store(t);',
    '[t.id] = [1];',
    '({ a: t.id } = other);',
  ])('loses the item after %s', (use) => {
    expect(stable(use)).toStrictEqual(false);
  });

  it('has nothing to lose for a name that no scope declares', () => {
    expect(
      probed('for (;;) { use(free); }', 'CallExpression', (node, context) => {
        const [argument] = node.type === AST_NODE_TYPES.CallExpression ? node.arguments : [];
        return argument?.type === AST_NODE_TYPES.Identifier
          ? isItemStable(context, argument, { body: node, target: node })
          : undefined;
      }),
    ).toStrictEqual([true]);
  });
});
