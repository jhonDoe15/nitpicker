import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isBindCall } from '../../security/imported-names.mts';
import type { Context } from '../../security/security-values.mts';
import { effectOf, passedSignature, referenceEffects } from '../../support/io-effects.mts';
import { nameOf } from '../../typed/node-views.mts';
import { ts } from '../../typed/typescript-views.mts';
import { isQueryBuilder } from '../builders/built-queries.mts';
import { holdsParts } from '../parts/part-lists.mts';
import { isConcurrentBatch } from '../shapes/concurrent-batches.mts';
import { isIterationCallback } from '../shapes/loop-shapes.mts';

type Effect = NonNullable<ReturnType<typeof effectOf>>;
export type PassedFunction = {
  readonly node: TSESTree.Node;
  readonly effect: Effect;
  readonly concurrent: boolean;
};

type NamedCallback = {
  readonly node: TSESTree.CallExpressionArgument;
  readonly iterated: TSESTree.Node;
};

const PER_ITEM_METHODS = new Set<string | undefined>(['map', 'flatMap', 'forEach']);

type Signature = NonNullable<ReturnType<typeof passedSignature>>;

function takesParts(
  { checker, parameter }: Signature,
  iterated: TSESTree.Node,
  context: Context,
): boolean {
  if (parameter === undefined) {
    return false;
  }
  const members = parameter.isUnion() ? parameter.types : [parameter];
  const isText = members.every(({ flags }) => (flags & ts.TypeFlags.StringLike) !== 0);
  return (
    members.every((member) => checker.isArrayType(member)) ||
    (!isText && holdsParts(iterated, context))
  );
}

function isNamed(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.Identifier ||
    node.type === AST_NODE_TYPES.MemberExpression ||
    isBindCall(node)
  );
}

function namedCallback(
  { callee, arguments: [node] }: TSESTree.CallExpression,
  context: Context,
): NamedCallback | undefined {
  return node !== undefined &&
    callee.type === AST_NODE_TYPES.MemberExpression &&
    PER_ITEM_METHODS.has(nameOf(callee.property)) &&
    isNamed(node) &&
    isIterationCallback(node, context)
    ? { node, iterated: callee.object }
    : undefined;
}

export function passedFunction(
  call: TSESTree.CallExpression,
  context: Context,
): PassedFunction | undefined {
  const callback = namedCallback(call, context);
  if (callback === undefined) {
    return undefined;
  }
  const { node, iterated } = callback;
  const effect = effectOf(referenceEffects(node, context));
  const signature = passedSignature(node, context);
  const concurrent = isConcurrentBatch(node, context.sourceCode);
  if (
    effect === undefined ||
    signature === undefined ||
    takesParts(signature, iterated, context) ||
    (!concurrent && isQueryBuilder(signature.checker, signature.result))
  ) {
    return undefined;
  }
  return { node, effect, concurrent };
}
