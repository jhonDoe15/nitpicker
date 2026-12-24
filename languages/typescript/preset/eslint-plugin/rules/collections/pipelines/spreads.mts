import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../security/security-values.mts';
import { spreadCopyFix } from '../../../fixes/collections/spread-copy-fix.mts';
import { fallbackSpreadFix } from '../../../fixes/collections/fallback-spread-fix.mts';
import { hasArrayType } from '../../support/checked-types.mts';
import { fixable } from '../../../fixes/support/descriptors.mts';
import { calledMember, memberName, unwrapped } from '../costly-forms/repeated-runs.mts';

const ARRAY_RESULTS = new Set([
  'concat',
  'flat',
  'slice',
  'split',
  'toReversed',
  'toSorted',
  'toSpliced',
  'with',
]);
const STATIC_ARRAY_RESULTS = new Map([
  ['Array', new Set(['from', 'of'])],
  ['Object', new Set(['entries', 'keys', 'values'])],
]);
const ITERABLE_CONSTRUCTORS = new Set(['Map', 'Set', 'WeakMap', 'WeakSet']);
const PROMISE_METHODS = new Set(['all', 'allSettled', 'any', 'race']);
const PROMISE_ARRAYS = new Set(['all', 'allSettled']);
const FALLBACKS = new Set(['||', '??']);

function staticCall(
  node: TSESTree.Node,
  owners: ReadonlyMap<string, ReadonlySet<string>>,
): boolean {
  const call = unwrapped(node);
  const member = call.type === AST_NODE_TYPES.CallExpression ? calledMember(call) : undefined;
  const owner = member === undefined ? undefined : unwrapped(member.object);
  const name = member === undefined ? undefined : memberName(member);
  return (
    owner?.type === AST_NODE_TYPES.Identifier &&
    name !== undefined &&
    owners.get(owner.name)?.has(name) === true
  );
}

function isArrayMethodResult(context: Context, member: TSESTree.MemberExpression): boolean {
  const name = memberName(member);
  if (member.computed || name === undefined || !ARRAY_RESULTS.has(name)) {
    return false;
  }
  return name === 'split' || hasArrayType(context, member.object) === 'yes';
}

function isNewArray(context: Context, node: TSESTree.Node): boolean {
  const value = unwrapped(node);
  if (value.type === AST_NODE_TYPES.ArrayExpression) {
    return true;
  }
  if (value.type === AST_NODE_TYPES.AwaitExpression) {
    return staticCall(value.argument, new Map([['Promise', PROMISE_ARRAYS]]));
  }
  const member = value.type === AST_NODE_TYPES.CallExpression ? calledMember(value) : undefined;
  return (
    staticCall(value, STATIC_ARRAY_RESULTS) ||
    (member !== undefined && isArrayMethodResult(context, member))
  );
}

function takesIterable(outer: TSESTree.Node): boolean {
  const { parent } = outer;
  if (parent?.type === AST_NODE_TYPES.NewExpression) {
    const callee = unwrapped(parent.callee);
    return (
      parent.arguments[0] === outer &&
      callee.type === AST_NODE_TYPES.Identifier &&
      ITERABLE_CONSTRUCTORS.has(callee.name)
    );
  }
  return parent?.type === AST_NODE_TYPES.CallExpression && isSoleStaticArgument(parent, outer);
}

function isSoleStaticArgument(parent: TSESTree.CallExpression, outer: TSESTree.Node): boolean {
  return (
    parent.arguments.length === 1 &&
    parent.arguments[0] === outer &&
    staticCall(
      parent,
      new Map([
        ['Array', new Set(['from'])],
        ['Promise', PROMISE_METHODS],
      ]),
    )
  );
}

export function uselessSpread(
  context: Context,
  array: TSESTree.ArrayExpression,
): TSESLint.ReportDescriptor<'uselessSpread'> | undefined {
  const [only] = array.elements;
  if (array.elements.length !== 1 || only?.type !== AST_NODE_TYPES.SpreadElement) {
    return undefined;
  }
  const plan = spreadCopyFix(context, array, only);
  if (isNewArray(context, only.argument)) {
    return fixable(
      { node: only, messageId: 'uselessSpread', data: { what: 'an array that is already new' } },
      plan,
    );
  }
  return takesIterable(array)
    ? fixable(
        {
          node: only,
          messageId: 'uselessSpread',
          data: { what: 'an iterable that the receiver already takes' },
        },
        plan,
      )
    : undefined;
}

export function fallbackSpread(
  context: Context,
  spread: TSESTree.SpreadElement,
): TSESLint.ReportDescriptor<'fallbackInSpread'> | undefined {
  const value = unwrapped(spread.argument);
  if (value.type !== AST_NODE_TYPES.LogicalExpression) {
    return undefined;
  }
  const fallback = unwrapped(value.right);
  return FALLBACKS.has(value.operator) &&
    fallback.type === AST_NODE_TYPES.ObjectExpression &&
    fallback.properties.length === 0
    ? fixable(
        { node: spread, messageId: 'fallbackInSpread', data: { operator: value.operator } },
        fallbackSpreadFix(context, spread, value),
      )
    : undefined;
}
