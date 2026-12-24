import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../../../rules/security/security-values.mts';
import { hasArrayType } from '../../../../rules/support/checked-types.mts';
import { isReference, plainChainRoot } from '../invariants.mts';
import { isItemStable, isIterableStable } from '../item-uses.mts';
import { descendants } from '../../../../rules/loops/shapes/loop-shapes.mts';
import type { SourceCode } from '../../../../rules/typed/node-views.mts';

function isPlainChain(node: TSESTree.Node): boolean {
  const root = plainChainRoot(node);
  return root?.type === AST_NODE_TYPES.Identifier || root?.type === AST_NODE_TYPES.ThisExpression;
}

function touchesIterable(
  sourceCode: SourceCode,
  iterable: TSESTree.Node,
  body: TSESTree.Node,
): boolean {
  const text = sourceCode.getText(iterable);
  return descendants(body, sourceCode.visitorKeys, () => false).some(
    (node) =>
      ((node.type === AST_NODE_TYPES.Identifier && isReference(node)) ||
        node.type === AST_NODE_TYPES.MemberExpression) &&
      sourceCode.getText(node) === text,
  );
}

function isArrayOf(context: Context, iterable: TSESTree.Node): boolean {
  return isPlainChain(iterable) && hasArrayType(context, iterable) === 'yes';
}

type Use = {
  readonly iterable: TSESTree.Expression;
  readonly item: TSESTree.Identifier;
  readonly body: TSESTree.Node;
  readonly call: TSESTree.CallExpression;
};

export function isSafeUse(context: Context, { iterable, item, body, call }: Use): boolean {
  return (
    isArrayOf(context, iterable) &&
    !touchesIterable(context.sourceCode, iterable, body) &&
    isItemStable(context, item, { body, target: call }) &&
    isIterableStable(context, iterable, { body, target: call })
  );
}
