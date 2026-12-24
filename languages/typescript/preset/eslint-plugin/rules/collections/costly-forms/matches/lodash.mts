import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../../typed/node-views.mts';
import { unwrapped } from '../repeated-runs.mts';
import { methodOf } from '../receivers/lodash-imports.mts';
import { callbackComparison, isConstantValue, type Comparison } from './comparison.mts';

const METHODS = new Set(['filter', 'find', 'findIndex', 'some']);

export type LodashLookup = {
  readonly list: TSESTree.Node;
  readonly method: string;
  readonly comparison: Comparison;
};

function single(key: string, value: TSESTree.Node): Comparison | undefined {
  return isConstantValue(value) ? undefined : { keys: [key], compared: [value] };
}

function objectComparison(matcher: TSESTree.ObjectExpression): Comparison | undefined {
  const [only, more] = matcher.properties;
  if (more !== undefined || only?.type !== AST_NODE_TYPES.Property || only.computed) {
    return undefined;
  }
  const { key, value } = only;
  return key.type === AST_NODE_TYPES.Identifier ? single(key.name, value) : undefined;
}

function pairComparison(matcher: TSESTree.ArrayExpression): Comparison | undefined {
  const [key, value, more] = matcher.elements;
  return more === undefined &&
    key?.type === AST_NODE_TYPES.Literal &&
    typeof key.value === 'string' &&
    value
    ? single(key.value, value)
    : undefined;
}

function matcherComparison(matcher: TSESTree.Node): Comparison | undefined {
  if (matcher.type === AST_NODE_TYPES.ObjectExpression) {
    return objectComparison(matcher);
  }
  return matcher.type === AST_NODE_TYPES.ArrayExpression
    ? pairComparison(matcher)
    : callbackComparison(matcher);
}

export function lodashLookup(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
): LodashLookup | undefined {
  const method = methodOf(sourceCode, unwrapped(call.callee));
  const [list, matcher, more] = call.arguments;
  if (method === undefined || !METHODS.has(method) || !list || !matcher || more !== undefined) {
    return undefined;
  }
  const comparison = matcherComparison(matcher);
  return comparison && { list: unwrapped(list), method, comparison };
}
