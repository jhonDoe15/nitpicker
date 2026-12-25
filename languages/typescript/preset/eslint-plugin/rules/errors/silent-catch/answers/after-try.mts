import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFailureReturn } from '../../catch-handling/handling-shapes.mts';
import { isLog } from '../logs.mts';
import { saysFailed } from '../recovery.mts';
import { lastName, memberName, unwrap } from '../support/names.mts';
import type { SourceCode } from '../../../typed/node-views.mts';

const STATUS_METHODS: ReadonlySet<string> = new Set(['status', 'sendStatus', 'code']);
const FIRST_ERROR_STATUS = 400;

function onlyLogs(sourceCode: SourceCode, handler: TSESTree.CatchClause): boolean {
  return handler.body.body.every(
    (statement) =>
      statement.type === AST_NODE_TYPES.ExpressionStatement &&
      statement.expression.type === AST_NODE_TYPES.CallExpression &&
      isLog(sourceCode, statement.expression),
  );
}

function siblingsOf(parent: TSESTree.Node): readonly TSESTree.Node[] {
  if (parent.type === AST_NODE_TYPES.SwitchCase) {
    return parent.consequent;
  }
  const listed =
    parent.type === AST_NODE_TYPES.BlockStatement ||
    parent.type === AST_NODE_TYPES.Program ||
    parent.type === AST_NODE_TYPES.StaticBlock;
  return listed ? parent.body : [];
}

function statementAfter(statement: TSESTree.TryStatement): TSESTree.Node | undefined {
  const siblings = siblingsOf(statement.parent);
  const at = siblings.indexOf(statement);
  return at < 0 ? undefined : siblings[at + 1];
}

function firstNumber(call: TSESTree.CallExpression): number | undefined {
  const [first] = call.arguments;
  return first?.type === AST_NODE_TYPES.Literal && typeof first.value === 'number'
    ? first.value
    : undefined;
}

function rejects(call: TSESTree.CallExpression): boolean {
  const callee = unwrap(call.callee);
  const owner =
    callee.type === AST_NODE_TYPES.MemberExpression ? lastName(callee.object) : undefined;
  const name = callee.type === AST_NODE_TYPES.Identifier ? callee.name : memberName(callee);
  if (name === 'reject') {
    return callee.type === AST_NODE_TYPES.Identifier || owner === 'Promise';
  }
  return name === 'exit' && owner === 'process' && (firstNumber(call) ?? 0) !== 0;
}

function answersAnError(call: TSESTree.CallExpression): boolean {
  const callee = unwrap(call.callee);
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return false;
  }
  if (
    STATUS_METHODS.has(memberName(callee) ?? '') &&
    (firstNumber(call) ?? 0) >= FIRST_ERROR_STATUS
  ) {
    return true;
  }
  const inner = unwrap(callee.object);
  return inner.type === AST_NODE_TYPES.CallExpression && answersAnError(inner);
}

function isFailureAnswer(statement: TSESTree.ReturnStatement): boolean {
  if (statement.argument === null) {
    return false;
  }
  const value = unwrap(statement.argument);
  if (value.type === AST_NODE_TYPES.CallExpression) {
    return rejects(value) || answersAnError(value) || isFailureReturn(statement);
  }
  if (value.type === AST_NODE_TYPES.NewExpression) {
    return (lastName(value.callee) ?? '').endsWith('Error');
  }
  return value.type === AST_NODE_TYPES.ObjectExpression
    ? saysFailed(value)
    : isFailureReturn(statement);
}

function fails(statement: TSESTree.Node): boolean {
  if (statement.type === AST_NODE_TYPES.ThrowStatement) {
    return true;
  }
  if (statement.type === AST_NODE_TYPES.ReturnStatement) {
    return isFailureAnswer(statement);
  }
  return (
    statement.type === AST_NODE_TYPES.ExpressionStatement &&
    statement.expression.type === AST_NODE_TYPES.CallExpression &&
    (rejects(statement.expression) || answersAnError(statement.expression))
  );
}

export function fallsThroughToFailure(
  sourceCode: SourceCode,
  handler: TSESTree.CatchClause,
): boolean {
  const next = statementAfter(handler.parent);
  return next !== undefined && fails(next) && onlyLogs(sourceCode, handler);
}
