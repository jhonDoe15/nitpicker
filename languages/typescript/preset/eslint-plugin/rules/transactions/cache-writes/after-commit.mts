import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../analysis/constant-resolution.mts';
import { nameOf } from '../../typed/node-views.mts';
import { ancestorsOf, contains } from '../../analysis/ancestry/ancestry.mts';

function isHookCall(call: TSESTree.CallExpression): boolean {
  const { callee } = call;
  return (
    callee.type === AST_NODE_TYPES.MemberExpression && nameOf(callee.property) === 'afterCommit'
  );
}

function passesCallback(fn: TSESTree.Node): boolean {
  const call = fn.parent;
  return (
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.arguments.some((argument) => argument === fn) &&
    isHookCall(call)
  );
}

export function inAfterCommitHook(node: TSESTree.Node, boundary: TSESTree.Node): boolean {
  return ancestorsOf(node)
    .filter((ancestor) => isFunctionNode(ancestor) && contains(boundary, ancestor))
    .some(passesCallback);
}
