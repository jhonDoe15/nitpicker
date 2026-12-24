import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../../../analysis/constant-resolution.mts';
import { chainOf } from '../../../typed/node-views.mts';
import { memberName, type Context } from '../../security-values.mts';

const CHAINED_LISTENERS = new Set<string | undefined>([
  'on',
  'once',
  'prependListener',
  'setHeader',
  'setNoDelay',
]);

function chainedListener(call: TSESTree.CallExpression): TSESTree.CallExpression | undefined {
  const owner = call.parent;
  return owner.type === AST_NODE_TYPES.MemberExpression &&
    owner.object === call &&
    CHAINED_LISTENERS.has(memberName(owner)) &&
    owner.parent.type === AST_NODE_TYPES.CallExpression &&
    owner.parent.callee === owner
    ? owner.parent
    : undefined;
}

function requestHolder(call: TSESTree.CallExpression): TSESTree.CallExpression {
  return chainOf(call, chainedListener).reduce((_inner, outer) => outer, call);
}

export function hasSetTimeoutCall(context: Context, call: TSESTree.CallExpression): boolean {
  const holder = requestHolder(call);
  const owner = holder.parent;
  if (owner.type === AST_NODE_TYPES.MemberExpression && memberName(owner) === 'setTimeout') {
    return true;
  }
  const id = owner.type === AST_NODE_TYPES.VariableDeclarator ? owner.id : undefined;
  const variable =
    id?.type === AST_NODE_TYPES.Identifier ? findVariable(context, id, id.name) : undefined;
  return (
    variable?.references.some(
      (reference) =>
        reference.identifier.parent.type === AST_NODE_TYPES.MemberExpression &&
        memberName(reference.identifier.parent) === 'setTimeout',
    ) === true
  );
}
