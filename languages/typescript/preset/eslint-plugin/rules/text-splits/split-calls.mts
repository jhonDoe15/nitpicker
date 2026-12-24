import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  resolveConstant,
  stringValue,
  type SourceContext,
} from '../analysis/constant-resolution.mts';
import { ASSERTION_FORMS, unwrapOf } from '../typed/syntax-views.mts';

export type SplitCall = {
  readonly call: TSESTree.CallExpression;
  readonly receiver: TSESTree.Node;
  readonly separator: string;
  readonly limited: boolean;
};

const NULLISH_FALLBACKS = new Set(['??', '||']);

export function unchained(node: TSESTree.Node): TSESTree.Node {
  const chain: TSESTree.Node[] = [node];
  for (const current of chain) {
    const inner = unwrapOf(current, ASSERTION_FORMS);
    if (inner.type === AST_NODE_TYPES.ChainExpression) {
      chain.push(inner.expression);
    } else if (
      inner.type === AST_NODE_TYPES.LogicalExpression &&
      NULLISH_FALLBACKS.has(inner.operator)
    ) {
      chain.push(inner.left);
    } else {
      return inner;
    }
  }
  return node;
}

function isSplit(callee: TSESTree.Node): callee is TSESTree.MemberExpression {
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    callee.property.name === 'split'
  );
}

export function splitCallOf(context: SourceContext, node: TSESTree.Node): SplitCall | undefined {
  const call = unchained(node);
  if (call.type !== AST_NODE_TYPES.CallExpression || !isSplit(call.callee)) {
    return undefined;
  }
  const [first, limit] = call.arguments;
  const separator = stringValue(first === undefined ? undefined : resolveConstant(context, first));
  return separator === undefined || call.arguments.length > 2
    ? undefined
    : { call, receiver: call.callee.object, separator, limited: limit !== undefined };
}

export function constantText(context: SourceContext, node: TSESTree.Node): string | undefined {
  return stringValue(resolveConstant(context, node));
}
