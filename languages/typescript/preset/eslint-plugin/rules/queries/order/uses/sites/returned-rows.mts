import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../../../analysis/constant-resolution.mts';
import { memberName, unwrapped } from '../../../../security/security-values.mts';
import { enclosingFunction, soleReturnedValue } from '../../../../typed/syntax-views.mts';
import { outerOf } from '../../../result-uses.mts';

type MaybeNode = TSESTree.Node | undefined;

const ID = 'id';
const PLAIN_FACTS = new Set<string | undefined>(['length', ID]);
const VALUE_HOLDERS = new Set<string>([
  AST_NODE_TYPES.ArrayExpression,
  AST_NODE_TYPES.AwaitExpression,
  AST_NODE_TYPES.LogicalExpression,
  AST_NODE_TYPES.MemberExpression,
  AST_NODE_TYPES.ObjectExpression,
  AST_NODE_TYPES.Property,
  AST_NODE_TYPES.SpreadElement,
]);

const RESULTS = new Set<string>([AST_NODE_TYPES.ReturnStatement, AST_NODE_TYPES.YieldExpression]);

export function mapsToId(callback: MaybeNode): boolean {
  if (!isFunctionNode(callback)) {
    return false;
  }
  const returned = unwrapped(soleReturnedValue(callback));
  if (returned?.type === AST_NODE_TYPES.MemberExpression) {
    return memberName(returned) === ID;
  }
  return returned?.type === AST_NODE_TYPES.Identifier && returned.name === ID;
}

function holdsValue(parent: TSESTree.Node, child: TSESTree.Node): boolean {
  if (parent.type === AST_NODE_TYPES.MemberExpression) {
    return parent.object === child && !PLAIN_FACTS.has(memberName(parent));
  }
  if (parent.type === AST_NODE_TYPES.CallExpression) {
    return parent.callee === child && !mapsToId(parent.arguments[0]);
  }
  if (parent.type === AST_NODE_TYPES.ConditionalExpression) {
    return parent.test !== child;
  }
  return VALUE_HOLDERS.has(parent.type) || outerOf(child) !== child;
}

function receivingFunction(parent: MaybeNode): MaybeNode {
  if (parent !== undefined && RESULTS.has(parent.type)) {
    return enclosingFunction(parent);
  }
  return isFunctionNode(parent) ? parent : undefined;
}

/** Whether the function `home` returns the rows in `node`, whole or as a part of its result. */
export function isReturned(home: TSESTree.Node | undefined, node: TSESTree.Node): boolean {
  const path = [node];
  for (const child of path) {
    const { parent } = child;
    const receiver = receivingFunction(parent);
    if (receiver !== undefined) {
      return receiver === home;
    }
    if (parent !== undefined && holdsValue(parent, child)) {
      path.push(parent);
    }
  }
  return false;
}
