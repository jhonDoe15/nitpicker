import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { resolveConstant, referencesOf } from '../../../analysis/constant-resolution.mts';
import { memberName, unwrapped, type Context } from '../../../security/security-values.mts';
import { outerOf } from '../../result-uses.mts';

const ORDER_KEYS = new Set(['orderBy', 'order']);
const PLAIN_READS = new Set<string>([AST_NODE_TYPES.SpreadElement, AST_NODE_TYPES.ReturnStatement]);

function isFindCall(call: TSESTree.CallExpression): boolean {
  const callee = unwrapped(call.callee);
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    memberName(callee)?.startsWith('find') === true
  );
}

function isOtherKey(member: TSESTree.MemberExpression, options: TSESTree.Node): boolean {
  const name = memberName(member);
  return member.object === options && name !== undefined && !ORDER_KEYS.has(name);
}

function keepsOrder({ identifier, init }: TSESLint.Scope.Reference): boolean {
  const site = outerOf(identifier);
  const { parent } = site;
  return (
    init === true ||
    parent === undefined ||
    PLAIN_READS.has(parent.type) ||
    (parent.type === AST_NODE_TYPES.MemberExpression && isOtherKey(parent, site)) ||
    (parent.type === AST_NODE_TYPES.CallExpression && isFindCall(parent))
  );
}

export function namedOptions(context: Context, argument: TSESTree.Node): TSESTree.Node | undefined {
  const target = unwrapped(argument);
  if (target.type !== AST_NODE_TYPES.Identifier) {
    return target;
  }
  return referencesOf(context, target, target.name).every(keepsOrder)
    ? unwrapped(resolveConstant(context, target))
    : undefined;
}
