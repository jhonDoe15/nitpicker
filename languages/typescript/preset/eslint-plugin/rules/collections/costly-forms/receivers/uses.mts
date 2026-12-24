import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { variableNamed, type SourceCode } from '../../../typed/node-views.mts';
import {
  constDeclarator,
  memberName,
  methodCallOn,
  numberValue,
  unwrapped,
} from '../repeated-runs.mts';
import { isAssignmentTarget } from './read-only-uses.mts';

export const MUTATORS: ReadonlySet<string> = new Set([
  'copyWithin',
  'fill',
  'pop',
  'push',
  'reverse',
  'shift',
  'sort',
  'splice',
  'unshift',
]);
export const KEEPING_METHODS: ReadonlySet<string> = new Set([
  'at',
  'concat',
  'entries',
  'every',
  'filter',
  'find',
  'findIndex',
  'findLast',
  'findLastIndex',
  'flatMap',
  'forEach',
  'get',
  'has',
  'includes',
  'indexOf',
  'join',
  'keys',
  'lastIndexOf',
  'map',
  'reduce',
  'reduceRight',
  'slice',
  'some',
  'values',
]);
export function isMutation(node: TSESTree.Node): boolean {
  const method = methodCallOn(node);
  if (method === undefined) {
    return false;
  }
  if (method.call !== undefined) {
    return method.name !== undefined && MUTATORS.has(method.name);
  }
  return isAssignmentTarget(method.member);
}

function isLiteralList(node: TSESTree.Node): boolean {
  const value = unwrapped(node);
  return (
    value.type === AST_NODE_TYPES.ArrayExpression &&
    value.elements.length > 0 &&
    value.elements.every(
      (element) => element !== null && element.type !== AST_NODE_TYPES.SpreadElement,
    )
  );
}

const GROWING = new Set(['push', 'splice', 'unshift']);

function isGrown(sourceCode: SourceCode, identifier: TSESTree.Identifier): boolean {
  const references = variableNamed(sourceCode, identifier)?.references ?? [];
  return references.some((reference) => {
    const method = methodCallOn(reference.identifier);
    if (method?.call !== undefined) {
      return method.name !== undefined && GROWING.has(method.name);
    }
    return method !== undefined && isAssignmentTarget(method.member);
  });
}

function constantValue(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node {
  const value = unwrapped(node);
  const held =
    value.type === AST_NODE_TYPES.Identifier && !isGrown(sourceCode, value)
      ? constDeclarator(sourceCode, value)
      : undefined;
  return held?.id.type === AST_NODE_TYPES.Identifier && held.init ? held.init : value;
}

function hasLiteralBounds(call: TSESTree.CallExpression): boolean {
  const bounds = call.arguments.map((argument) => numberValue(argument));
  const [first, second] = bounds;
  if (first === undefined) {
    return false;
  }
  return bounds.length === 1 ? first < 0 : second !== undefined;
}

export function isShortList(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  const value = constantValue(sourceCode, node);
  if (value.type !== AST_NODE_TYPES.CallExpression) {
    return isLiteralList(value);
  }
  const callee = unwrapped(value.callee);
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return false;
  }
  return memberName(callee) === 'slice' && hasLiteralBounds(value);
}
