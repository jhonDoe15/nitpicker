import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  equalitySides,
  methodCallOn,
  numberValue,
  outerOf,
  referencesName,
  returnedExpression,
  singleParameter,
  unwrapped,
} from '../../repeated-runs.mts';
import { identifierName } from '../../../../typed/node-views.mts';

export type Membership = {
  readonly replaced: TSESTree.Node;
  readonly element: TSESTree.Node;
  readonly present: boolean;
  readonly strict: boolean;
};

const ABSENT_COMPARISONS = new Set(['=== -1', '== -1', '< 0', '<= -1']);
const PRESENT_COMPARISONS = new Set(['!== -1', '!= -1', '>= 0', '> -1']);

function strictSides(body: TSESTree.Node | undefined): [TSESTree.Node, TSESTree.Node] | undefined {
  const comparison = body && unwrapped(body);
  return comparison?.type === AST_NODE_TYPES.BinaryExpression && comparison.operator === '==='
    ? equalitySides(comparison)
    : undefined;
}

function otherSide(
  [first, second]: [TSESTree.Node, TSESTree.Node],
  name: string,
): TSESTree.Node | undefined {
  const left = unwrapped(first);
  const right = unwrapped(second);
  if (identifierName(left) === name && !referencesName(right, name)) {
    return right;
  }
  return identifierName(right) === name && !referencesName(left, name) ? left : undefined;
}

function identityElement(callback: TSESTree.Node): TSESTree.Node | undefined {
  const name = singleParameter(callback);
  const sides = strictSides(returnedExpression(callback));
  return name === undefined || sides === undefined ? undefined : otherSide(sides, name);
}

type Presence = { readonly replaced: TSESTree.Node; readonly present: boolean };

function presenceTest(call: TSESTree.CallExpression): Presence | undefined {
  const comparison = call.parent;
  if (comparison.type !== AST_NODE_TYPES.BinaryExpression || comparison.left !== call) {
    return undefined;
  }
  const key = `${comparison.operator} ${String(numberValue(comparison.right))}`;
  const present = PRESENT_COMPARISONS.has(key);
  return present || ABSENT_COMPARISONS.has(key) ? { replaced: comparison, present } : undefined;
}

function plainCall(call: TSESTree.CallExpression): boolean {
  const [argument] = call.arguments;
  return (
    !call.optional &&
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    !call.callee.optional &&
    call.arguments.length === 1 &&
    argument?.type !== AST_NODE_TYPES.SpreadElement
  );
}

type Found = Membership & { readonly call: TSESTree.CallExpression };

function indexMembership(call: TSESTree.CallExpression, element: TSESTree.Node): Found | undefined {
  const test = presenceTest(call);
  return test && { call, ...test, element, strict: true };
}

function methodMembership(
  call: TSESTree.CallExpression,
  argument: TSESTree.Node,
  name: string | undefined,
): Found | undefined {
  if (name === 'indexOf') {
    return indexMembership(call, argument);
  }
  const strict = name === 'some';
  const searched = name === 'includes' ? argument : undefined;
  const element = strict ? identityElement(argument) : searched;
  return element && { call, replaced: call, element, present: true, strict };
}

function isBarePlainCall(call: TSESTree.CallExpression, reference: TSESTree.Identifier): boolean {
  return plainCall(call) && outerOf(reference) === reference;
}

export function membershipOf(reference: TSESTree.Identifier): Found | undefined {
  const method = methodCallOn(reference);
  const call = method?.call;
  const [argument] = call?.arguments ?? [];
  return call !== undefined && argument !== undefined && isBarePlainCall(call, reference)
    ? methodMembership(call, argument, method?.name)
    : undefined;
}
