import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainOf } from '../../../../../../../shared/traversal.mts';
import { referencesOf, type SourceContext } from '../constant-resolution.mts';

const MUTATORS = new Set(
  'add clear copyWithin delete fill pop push reverse set shift sort splice unshift'.split(' '),
);
const COPYING = new Set(['entries', 'freeze', 'fromEntries', 'keys', 'values']);

function isPassedOn(node: TSESTree.Node): boolean {
  const call = node.parent;
  if (
    call?.type !== AST_NODE_TYPES.CallExpression ||
    !call.arguments.some((argument) => argument === node)
  ) {
    return false;
  }
  const { callee } = call;
  return !(
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    callee.object.name === 'Object' &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    COPYING.has(callee.property.name)
  );
}

export function isWrittenMember(member: TSESTree.MemberExpression): boolean {
  const user = member.parent;
  return (
    (user.type === AST_NODE_TYPES.AssignmentExpression && user.left === member) ||
    user.type === AST_NODE_TYPES.UpdateExpression ||
    (user.type === AST_NODE_TYPES.UnaryExpression && user.operator === 'delete')
  );
}

function isMutatorCall(member: TSESTree.MemberExpression): boolean {
  return (
    member.parent.type === AST_NODE_TYPES.CallExpression &&
    member.parent.callee === member &&
    member.property.type === AST_NODE_TYPES.Identifier &&
    MUTATORS.has(member.property.name)
  );
}

function memberOver(node: TSESTree.Node): TSESTree.MemberExpression | undefined {
  const { parent } = node;
  return parent?.type === AST_NODE_TYPES.MemberExpression && parent.object === node
    ? parent
    : undefined;
}

function isMutatedThrough(identifier: TSESTree.Node): boolean {
  return chainOf(memberOver(identifier), memberOver).some(
    (member) => isWrittenMember(member) || isMutatorCall(member),
  );
}

function usesOf(context: SourceContext, node: TSESTree.Node): readonly TSESTree.Node[] {
  return node.type === AST_NODE_TYPES.Identifier
    ? referencesOf(context, node, node.name).map(({ identifier }): TSESTree.Node => identifier)
    : [];
}

export function isHandedOn(context: SourceContext, node: TSESTree.Node): boolean {
  return usesOf(context, node).some(isPassedOn);
}

export function isChanged(context: SourceContext, node: TSESTree.Node): boolean {
  return usesOf(context, node).some(
    (identifier) => isPassedOn(identifier) || isMutatedThrough(identifier),
  );
}
