import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../../rules/security/security-values.mts';
import { descendants, enclosingLoop } from '../../../rules/loops/shapes/loop-shapes.mts';
import type { SourceCode } from '../../../rules/typed/node-views.mts';
import { ancestorsOf, contains } from '../../../rules/analysis/ancestry/ancestry.mts';
import { isFunction } from '../../../rules/typed/syntax-views.mts';
import { callbackCall } from './call/callback-call.mts';
import { isSafeUse } from './call/safe-use.mts';
import { isStatementIn, statementHolding, type LoopCall } from './call/statements.mts';

function isBreakTarget(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.ForStatement ||
    node.type === AST_NODE_TYPES.ForInStatement ||
    node.type === AST_NODE_TYPES.ForOfStatement ||
    node.type === AST_NODE_TYPES.WhileStatement ||
    node.type === AST_NODE_TYPES.DoWhileStatement ||
    node.type === AST_NODE_TYPES.SwitchStatement
  );
}

function leaves(node: TSESTree.Node, body: TSESTree.Node): boolean {
  if (
    node.type === AST_NODE_TYPES.ReturnStatement ||
    node.type === AST_NODE_TYPES.ThrowStatement ||
    node.type === AST_NODE_TYPES.YieldExpression
  ) {
    return true;
  }
  if (node.type !== AST_NODE_TYPES.BreakStatement) {
    return false;
  }
  const nested = ancestorsOf(node).some((each) => contains(body, each) && isBreakTarget(each));
  return node.label !== null || !nested;
}

function exitsEarly(sourceCode: SourceCode, body: TSESTree.Node): boolean {
  return descendants(body, sourceCode.visitorKeys, isFunction).some((node) => leaves(node, body));
}

function loopItem({ left }: TSESTree.ForOfStatement): TSESTree.Identifier | undefined {
  if (left.type !== AST_NODE_TYPES.VariableDeclaration || left.declarations.length !== 1) {
    return undefined;
  }
  const id = left.declarations[0].id;
  return id.type === AST_NODE_TYPES.Identifier ? id : undefined;
}

function forOfCall(
  context: Context,
  call: TSESTree.CallExpression,
  loop: TSESTree.ForOfStatement,
): LoopCall | undefined {
  const item = loopItem(loop);
  const statement = statementHolding(loop.body, call);
  if (
    loop.await ||
    item === undefined ||
    statement === undefined ||
    !isStatementIn(loop) ||
    !isSafeUse(context, { iterable: loop.right, item, body: loop.body, call }) ||
    exitsEarly(context.sourceCode, loop.body)
  ) {
    return undefined;
  }
  return {
    hoistBefore: loop,
    iterable: loop.right,
    item,
    body: loop.body,
    range: loop.range,
    statement,
    sequential: true,
    loop,
  };
}

export function loopCall(context: Context, call: TSESTree.CallExpression): LoopCall | undefined {
  const found = enclosingLoop(call, context);
  if (found?.loop?.type === AST_NODE_TYPES.ForOfStatement) {
    return forOfCall(context, call, found.loop);
  }
  return found?.callback === undefined ? undefined : callbackCall(context, call, found.callback);
}

export type ResultDeclarator = TSESTree.VariableDeclarator & { readonly id: TSESTree.Identifier };

function isNamed(declarator: TSESTree.VariableDeclarator): declarator is ResultDeclarator {
  return declarator.id.type === AST_NODE_TYPES.Identifier;
}

export function resultDeclarator(
  loop: LoopCall,
  call: TSESTree.CallExpression,
): ResultDeclarator | undefined {
  const { statement } = loop;
  if (
    statement.type !== AST_NODE_TYPES.VariableDeclaration ||
    statement.declarations.length !== 1
  ) {
    return undefined;
  }
  const [declarator] = statement.declarations;
  const { init } = declarator;
  const awaited = init?.type === AST_NODE_TYPES.AwaitExpression && init.argument === call;
  return isNamed(declarator) && awaited ? declarator : undefined;
}
