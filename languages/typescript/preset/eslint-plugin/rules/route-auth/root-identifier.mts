import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { lastOf } from '../../../../../../shared/lists/lists.mts';

type Wrapper =
  | TSESTree.TSAsExpression
  | TSESTree.TSSatisfiesExpression
  | TSESTree.TSNonNullExpression
  | TSESTree.ChainExpression;
function isWrapper(node: TSESTree.Node): node is Wrapper {
  return (
    node.type === AST_NODE_TYPES.TSAsExpression ||
    node.type === AST_NODE_TYPES.TSSatisfiesExpression ||
    node.type === AST_NODE_TYPES.TSNonNullExpression ||
    node.type === AST_NODE_TYPES.ChainExpression
  );
}

function unwrapExpression(node: TSESTree.Node): TSESTree.Node {
  return chainEnd(node, (current) => (isWrapper(current) ? current.expression : undefined));
}

function chainEnd<Item>(start: Item, next: (current: Item) => Item | undefined): Item {
  const chain = [start];
  for (const current of chain) {
    const following = next(current);
    if (following !== undefined) {
      chain.push(following);
    }
  }
  return lastOf(chain, start);
}

export function rootIdentifier(expression: TSESTree.Node): TSESTree.Identifier | undefined {
  const root = chainEnd(unwrapExpression(expression), (current) => {
    const inner = unwrapExpression(current);
    return inner.type === AST_NODE_TYPES.MemberExpression ? inner.object : undefined;
  });
  const identifier = unwrapExpression(root);
  return identifier.type === AST_NODE_TYPES.Identifier ? identifier : undefined;
}
