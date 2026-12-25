import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFailureReturn } from '../../catch-handling/handling-shapes.mts';
import { isLog } from '../logs.mts';
import { isEmptyValue } from '../recovery.mts';
import { awaited } from '../support/awaited.mts';
import { lastName, memberName, unwrap } from '../support/names.mts';
import type { SourceCode } from '../../../typed/node-views.mts';

const STATUS_METHODS: ReadonlySet<string> = new Set(['status', 'sendStatus', 'code']);
const FIRST_ERROR_STATUS = 400;
const VERDICTS: ReadonlySet<string> = new Set(['ok', 'success', 'valid']);

function bare(value: TSESTree.Node): TSESTree.Node {
  return unwrap(awaited(value));
}

function onlyLogs(sourceCode: SourceCode, handler: TSESTree.CatchClause): boolean {
  return handler.body.body.every((statement) => {
    const call =
      statement.type === AST_NODE_TYPES.ExpressionStatement
        ? bare(statement.expression)
        : undefined;
    return call?.type === AST_NODE_TYPES.CallExpression && isLog(sourceCode, call);
  });
}

function siblingsOf(parent: TSESTree.Node): readonly TSESTree.Node[] {
  if (parent.type === AST_NODE_TYPES.SwitchCase) {
    return parent.consequent;
  }
  return 'body' in parent && Array.isArray(parent.body) ? parent.body : [];
}

function statementAfter(statement: TSESTree.TryStatement): TSESTree.Node | undefined {
  const siblings = siblingsOf(statement.parent);
  return siblings[siblings.indexOf(statement) + 1];
}

function firstNumber(call: TSESTree.CallExpression): number {
  const [first] = call.arguments;
  if (first?.type === AST_NODE_TYPES.UnaryExpression && first.operator === '-') {
    return -Number(first.argument.type === AST_NODE_TYPES.Literal && first.argument.value);
  }
  return first?.type === AST_NODE_TYPES.Literal && typeof first.value === 'number'
    ? first.value
    : 0;
}

function rejects(call: TSESTree.CallExpression): boolean {
  const callee = unwrap(call.callee);
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return callee.type === AST_NODE_TYPES.Identifier && callee.name === 'reject';
  }
  const target = `${String(lastName(callee.object))}.${String(memberName(callee))}`;
  return target === 'Promise.reject' || (target === 'process.exit' && firstNumber(call) !== 0);
}

function chainOf(call: TSESTree.CallExpression): TSESTree.CallExpression[] {
  const chain = [call];
  for (const link of chain) {
    const callee = unwrap(link.callee);
    const inner =
      callee.type === AST_NODE_TYPES.MemberExpression ? unwrap(callee.object) : undefined;
    if (inner?.type === AST_NODE_TYPES.CallExpression) {
      chain.push(inner);
    }
  }
  return chain;
}

function answersAnError(call: TSESTree.CallExpression): boolean {
  return chainOf(call).some((link) => {
    const callee = unwrap(link.callee);
    return (
      callee.type === AST_NODE_TYPES.MemberExpression &&
      STATUS_METHODS.has(String(memberName(callee))) &&
      firstNumber(link) >= FIRST_ERROR_STATUS
    );
  });
}

type Entry = { readonly key: string; readonly value: TSESTree.Node };

function hasVerdict(entries: readonly Entry[], expected: boolean): boolean {
  return entries.some(
    ({ key, value }) =>
      VERDICTS.has(key) && value.type === AST_NODE_TYPES.Literal && value.value === expected,
  );
}

function saysItFailed(object: TSESTree.ObjectExpression): boolean {
  const entries = object.properties.flatMap((property) =>
    property.type === AST_NODE_TYPES.Property && property.key.type === AST_NODE_TYPES.Identifier
      ? [{ key: property.key.name, value: property.value }]
      : [],
  );
  const carriesAnError = entries.some(({ key, value }) => key === 'error' && !isEmptyValue(value));
  return hasVerdict(entries, false) || (carriesAnError && !hasVerdict(entries, true));
}

function isFailureAnswer(sourceCode: SourceCode, statement: TSESTree.ReturnStatement): boolean {
  if (statement.argument === null) {
    return false;
  }
  const value = bare(statement.argument);
  if (value.type === AST_NODE_TYPES.CallExpression) {
    const named = !isLog(sourceCode, value) && isFailureReturn(statement);
    return rejects(value) || answersAnError(value) || named;
  }
  if (value.type === AST_NODE_TYPES.NewExpression) {
    return String(lastName(value.callee)).endsWith('Error');
  }
  return value.type === AST_NODE_TYPES.ObjectExpression
    ? saysItFailed(value)
    : isFailureReturn(statement);
}

function fails(sourceCode: SourceCode, statement: TSESTree.Node): boolean {
  if (statement.type === AST_NODE_TYPES.ThrowStatement) {
    return true;
  }
  if (statement.type === AST_NODE_TYPES.ReturnStatement) {
    return isFailureAnswer(sourceCode, statement);
  }
  if (statement.type !== AST_NODE_TYPES.ExpressionStatement) {
    return false;
  }
  const call = bare(statement.expression);
  return call.type === AST_NODE_TYPES.CallExpression && (rejects(call) || answersAnError(call));
}

export function fallsThroughToFailure(
  sourceCode: SourceCode,
  handler: TSESTree.CatchClause,
): boolean {
  if (handler.parent.finalizer !== null) {
    return false;
  }
  const next = statementAfter(handler.parent);
  return next !== undefined && fails(sourceCode, next) && onlyLogs(sourceCode, handler);
}
