import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberName } from '../../collections/costly-forms/repeated-runs.mts';
import type { SourceCode } from '../../typed/node-views.mts';
import { unwrapped } from '../../typed/syntax-views.mts';
import { isInputRead, isLiteralList, readsPerElement } from './input-reads.mts';

function mappedReads(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  const call = unwrapped(node);
  if (call.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const callee = unwrapped(call.callee);
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    memberName(callee) === 'map' &&
    !isLiteralList(callee.object) &&
    readsPerElement(sourceCode, call.arguments[0])
  );
}

function memberTarget(callee: TSESTree.Node): TSESTree.Node | undefined {
  return callee.type === AST_NODE_TYPES.MemberExpression ? unwrapped(callee.object) : undefined;
}

function isPromiseAll(callee: TSESTree.Node): boolean {
  const owner = memberTarget(callee);
  return (
    owner?.type === AST_NODE_TYPES.Identifier &&
    owner.name === 'Promise' &&
    memberName(callee) === 'all'
  );
}

function promiseAll(node: TSESTree.Node): TSESTree.Node | undefined {
  const value = unwrapped(node);
  const call =
    value.type === AST_NODE_TYPES.AwaitExpression ? unwrapped(value.argument) : undefined;
  return call?.type === AST_NODE_TYPES.CallExpression && isPromiseAll(unwrapped(call.callee))
    ? call.arguments[0]
    : undefined;
}

export function readAllInit(sourceCode: SourceCode, init: TSESTree.Node): boolean {
  const all = promiseAll(init);
  return all !== undefined ? mappedReads(sourceCode, all) : mappedReads(sourceCode, init);
}

function soleCall(body: TSESTree.Statement): TSESTree.CallExpression | undefined {
  const only =
    body.type === AST_NODE_TYPES.BlockStatement && body.body.length === 1 ? body.body[0] : body;
  const call =
    only?.type === AST_NODE_TYPES.ExpressionStatement ? unwrapped(only.expression) : undefined;
  return call?.type === AST_NODE_TYPES.CallExpression && call.arguments.length === 1
    ? call
    : undefined;
}

function pushesRead(sourceCode: SourceCode, call: TSESTree.CallExpression, name: string): boolean {
  const callee = unwrapped(call.callee);
  const target = memberTarget(callee);
  return (
    target?.type === AST_NODE_TYPES.Identifier &&
    target.name === name &&
    memberName(callee) === 'push' &&
    isInputRead(sourceCode, call.arguments[0])
  );
}

export function pushLoopFiller(
  sourceCode: SourceCode,
  statement: TSESTree.Node | undefined,
  name: string,
): TSESTree.ForOfStatement | undefined {
  if (statement?.type !== AST_NODE_TYPES.ForOfStatement || isLiteralList(statement.right)) {
    return undefined;
  }
  const call = soleCall(statement.body);
  return call !== undefined && pushesRead(sourceCode, call, name) ? statement : undefined;
}
