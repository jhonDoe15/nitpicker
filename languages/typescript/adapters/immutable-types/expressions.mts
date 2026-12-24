import type TypeScript from 'typescript';
import { typescriptApi } from '../typed/typescript-program.mts';
import { chainEnd } from '../../../../shared/traversal.mts';
import { baseIdentifier } from '../../typescript-api/syntax/base-identifier.mts';
import type { Kind } from './kinds.mts';
import { kindOfTypeName } from './types.mts';

type Expression = TypeScript.Expression;

const ts = typescriptApi();

const ARRAY_PRODUCING_METHODS = new Set([
  'concat',
  'filter',
  'flat',
  'flatMap',
  'map',
  'slice',
  'split',
  'toReversed',
  'toSorted',
  'toSpliced',
  'with',
]);

const ARRAY_PRODUCING_STATICS = new Set([
  'Array.from',
  'Array.of',
  'Object.entries',
  'Object.keys',
  'Object.values',
]);

function wrappedExpression(expression: Expression): Expression | undefined {
  return ts.isParenthesizedExpression(expression) ||
    ts.isAsExpression(expression) ||
    ts.isSatisfiesExpression(expression) ||
    ts.isNonNullExpression(expression) ||
    ts.isAwaitExpression(expression)
    ? expression.expression
    : undefined;
}

export function unwrapExpression(expression: Expression): Expression {
  return chainEnd(expression, wrappedExpression);
}

export function kindOfExpression(expression: Expression): Kind | undefined {
  const unwrapped = unwrapExpression(expression);
  if (ts.isArrayLiteralExpression(unwrapped)) {
    return 'array';
  }
  if (ts.isRegularExpressionLiteral(unwrapped)) {
    return 'regexp';
  }
  if (ts.isNewExpression(unwrapped)) {
    return kindOfTypeName(unwrapped.expression.getText());
  }
  return ts.isCallExpression(unwrapped) ? kindOfCall(unwrapped) : undefined;
}

function kindOfNamedCall(callText: string, method: string): Kind | undefined {
  if (callText === 'Map.groupBy') {
    return 'map';
  }
  if (callText === 'Object.groupBy') {
    return 'groupBy';
  }
  if (method === 'exec' || method === 'match') {
    return 'execArray';
  }
  if (ARRAY_PRODUCING_STATICS.has(callText) || ARRAY_PRODUCING_METHODS.has(method)) {
    return 'array';
  }
  return undefined;
}

function kindOfCall(call: TypeScript.CallExpression): Kind | undefined {
  const callee = call.expression;
  if (!ts.isPropertyAccessExpression(callee)) {
    return undefined;
  }
  const named = kindOfNamedCall(
    `${callee.expression.getText()}.${callee.name.text}`,
    callee.name.text,
  );
  if (named !== undefined) {
    return named;
  }
  return baseIdentifier(callee)?.text === 'z' ? 'schema' : undefined;
}
