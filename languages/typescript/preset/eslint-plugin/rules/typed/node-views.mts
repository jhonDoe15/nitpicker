import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { depthFirst, objectChildren } from '../../../../../../shared/traversal.mts';

export type SourceCode = Readonly<TSESLint.SourceCode>;
export type VisitorKeys = SourceCode['visitorKeys'];

export function isNode(value: unknown): value is TSESTree.Node {
  return (
    typeof value === 'object' && value !== null && 'type' in value && typeof value.type === 'string'
  );
}

export function nodeChildren(node: unknown): TSESTree.Node[] {
  return objectChildren(node).filter(isNode);
}

export function nodesWithoutNested(
  root: TSESTree.Node,
  nested: ReadonlySet<string>,
  children: (node: TSESTree.Node) => readonly TSESTree.Node[],
): TSESTree.Node[] {
  return [
    ...depthFirst<TSESTree.Node>(root, (node) =>
      node !== root && nested.has(node.type) ? [] : children(node),
    ),
  ];
}

export function nameOf(node: unknown): string | undefined {
  return isNode(node) && 'name' in node && typeof node.name === 'string' ? node.name : undefined;
}

export function requiredLiteral(
  init: TSESTree.Node | TSESTree.VariableDeclarator['init'] | undefined,
): TSESTree.Literal['value'] | undefined {
  if (
    init?.type !== AST_NODE_TYPES.CallExpression ||
    init.callee.type !== AST_NODE_TYPES.Identifier ||
    init.callee.name !== 'require'
  ) {
    return undefined;
  }
  const [first] = init.arguments;
  return first?.type === AST_NODE_TYPES.Literal ? first.value : undefined;
}
