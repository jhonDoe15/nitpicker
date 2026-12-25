import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isNode } from '../../typed/node-views.mts';
import { depthFirst, objectChildren } from '../../../../../../../shared/traversal.mts';
import { cachedValue } from '../../../../../../../shared/values/caching/cached-value.mts';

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

function namesWrittenOnThis(classNode: TSESTree.ClassDeclaration): Set<string | undefined> {
  return new Set([...depthFirst<object>(classNode.body, objectChildren)].map(writtenName));
}

export function isReassigned(
  writtenNames: WrittenNames,
  classNode: TSESTree.ClassDeclaration,
  names: readonly (string | undefined)[],
): boolean {
  const written = cachedValue(writtenNames, classNode, namesWrittenOnThis);
  return written.has('[]') || names.some((name) => written.has(name));
}
