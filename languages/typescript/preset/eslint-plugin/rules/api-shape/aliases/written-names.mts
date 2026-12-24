import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { depthFirst, isNode, objectChildren } from '../../typed/node-views.mts';

export type WrittenNames = WeakMap<TSESTree.ClassDeclaration, Set<string | undefined>>;

export function propertyName(property: TSESTree.Identifier | TSESTree.PrivateIdentifier): string {
  return property.type === AST_NODE_TYPES.PrivateIdentifier ? `#${property.name}` : property.name;
}

function writtenName(node: object): string | undefined {
  const left =
    isNode(node) && node.type === AST_NODE_TYPES.AssignmentExpression ? node.left : undefined;
  if (
    left?.type !== AST_NODE_TYPES.MemberExpression ||
    left.object.type !== AST_NODE_TYPES.ThisExpression
  ) {
    return undefined;
  }
  return left.computed ? '[]' : propertyName(left.property);
}

function namesWrittenOnThis(
  writtenNames: WrittenNames,
  classNode: TSESTree.ClassDeclaration,
): Set<string | undefined> {
  const cached = writtenNames.get(classNode);
  if (cached !== undefined) {
    return cached;
  }
  const names = new Set([...depthFirst<object>(classNode.body, objectChildren)].map(writtenName));
  writtenNames.set(classNode, names);
  return names;
}

export function isReassigned(
  writtenNames: WrittenNames,
  classNode: TSESTree.ClassDeclaration,
  names: readonly (string | undefined)[],
): boolean {
  const written = namesWrittenOnThis(writtenNames, classNode);
  return written.has('[]') || names.some((name) => written.has(name));
}
