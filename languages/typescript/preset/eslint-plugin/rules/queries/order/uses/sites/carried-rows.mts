import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../../../../analysis/ancestry/ancestry.mts';
import {
  isFunctionNode,
  resolveConstant,
  soleDefinition,
  stringValue,
} from '../../../../analysis/constant-resolution.mts';
import { matches } from '../../../../lifecycles/shared/scopes.mts';
import {
  callName,
  memberName,
  staticKey,
  type Context,
} from '../../../../security/security-values.mts';
import { enclosingFunction } from '../../../../typed/syntax-views.mts';
import { nextStep } from '../../../query-chains.mts';

type MaybeNode = TSESTree.Node | undefined;
type FunctionNode = Extract<TSESTree.Node, { params: TSESTree.Parameter[]; body: unknown }>;

const THEN = 'then';
const OTHER_RESULTS = new Set<string | undefined>([
  THEN,
  'catch',
  'every',
  'filter',
  'finally',
  'find',
  'findIndex',
  'flatMap',
  'forEach',
  'map',
  'reduce',
  'some',
]);
const PASSING_STEPS = new Set<string | undefined>([
  'annotateLogs',
  'catchAll',
  'catchTag',
  'catchTags',
  'mapError',
  'orDie',
  'provide',
  'provideService',
  'retry',
  'tapError',
  'timeout',
  'withSpan',
]);

const BOUNDS = /^(?:\$?(?:gt|lt)e?|(?:More|Less)Than(?:OrEqual)?|offset|skip|cursor)$/u;
const BEFORE_BOUND = /(?:(?:^|[^<>-])>=?|<=?|\b(?:offset|OFFSET))\s*$/u;
const COMPARISONS = new Set<string | undefined>(['<', '<=', '>', '>=']);

export function isWait(node: MaybeNode): node is TSESTree.Node {
  return (
    node?.type === AST_NODE_TYPES.AwaitExpression ||
    (node?.type === AST_NODE_TYPES.YieldExpression && node.delegate)
  );
}

function calledWith(argument: MaybeNode): TSESTree.CallExpression | undefined {
  const call = argument?.parent;
  return call?.type === AST_NODE_TYPES.CallExpression && call.arguments[0] === argument
    ? call
    : undefined;
}

function returningCallback(site: TSESTree.Node): FunctionNode | undefined {
  const { parent } = site;
  const callback =
    parent?.type === AST_NODE_TYPES.ReturnStatement ? enclosingFunction(parent) : parent;
  return isFunctionNode(callback) ? callback : undefined;
}

export function thenCall(site: TSESTree.Node): TSESTree.CallExpression | undefined {
  const call = calledWith(returningCallback(site));
  return call !== undefined && callName(call) === THEN && nextStep(call) === undefined
    ? call
    : undefined;
}

function isFunctionValue(context: Context, node: TSESTree.Node): boolean {
  const value = resolveConstant(context, node);
  return (
    isFunctionNode(value) ||
    (value.type === AST_NODE_TYPES.Identifier &&
      soleDefinition(context, value)?.type === TSESLint.Scope.DefinitionType.FunctionName)
  );
}

function isBoundArgument(call: TSESTree.CallExpression, value: TSESTree.Node): boolean {
  return (
    call.callee !== value &&
    (matches(BOUNDS, callName(call)) ||
      call.arguments.some((argument) => COMPARISONS.has(stringValue(argument))))
  );
}

function isTextBound(template: TSESTree.TemplateLiteral, value: TSESTree.Node): boolean {
  const at = template.expressions.findIndex((expression) => expression === value);
  return matches(BEFORE_BOUND, template.quasis[at]?.value.raw);
}

function isPageBound(value: TSESTree.Node): boolean {
  const { parent } = value;
  if (parent?.type === AST_NODE_TYPES.TemplateLiteral) {
    return isTextBound(parent, value);
  }
  if (parent?.type === AST_NODE_TYPES.Property) {
    return parent.value === value && matches(BOUNDS, staticKey(parent));
  }
  return parent?.type === AST_NODE_TYPES.CallExpression && isBoundArgument(parent, value);
}

function readsPages(context: Context, callback: FunctionNode): boolean {
  return context.sourceCode
    .getDeclaredVariables(callback)
    .flatMap(({ references }) => references.filter((reference) => reference.isRead()))
    .some(({ identifier }) => {
      const above = ancestorsOf(identifier);
      const path = [identifier, ...above.slice(0, above.indexOf(callback))];
      return path.some((node) => isPageBound(node));
    });
}

function givesSomethingElse(
  context: Context,
  callback: FunctionNode,
  call: TSESTree.CallExpression,
): boolean {
  return (
    OTHER_RESULTS.has(callName(call)) ||
    call.arguments.slice(1).some((other) => isFunctionValue(context, other)) ||
    readsPages(context, callback)
  );
}

export function carrierCall(
  context: Context,
  site: TSESTree.Node,
): TSESTree.CallExpression | undefined {
  const callback = returningCallback(site);
  const holder = callback?.parent;
  const isTried = holder?.type === AST_NODE_TYPES.Property && staticKey(holder) === 'try';
  const call = calledWith(isTried ? holder.parent : callback);
  return callback && call && !givesSomethingElse(context, callback, call) ? call : undefined;
}

export function calledName(node: MaybeNode): string | undefined {
  return node?.type === AST_NODE_TYPES.CallExpression ? callName(node) : undefined;
}

function changingStep(pipe: TSESTree.CallExpression): MaybeNode {
  return pipe.arguments.find((step) => {
    const isBare = step.type === AST_NODE_TYPES.MemberExpression;
    return !PASSING_STEPS.has(isBare ? memberName(step) : calledName(step));
  });
}

export function isPassedOn(pipe: TSESTree.CallExpression): boolean {
  return changingStep(pipe) === undefined && nextStep(pipe) === undefined;
}

export function mappingCallback(pipe: TSESTree.CallExpression): MaybeNode {
  const step = changingStep(pipe);
  return step?.type === AST_NODE_TYPES.CallExpression && calledName(step) === 'map'
    ? step.arguments[0]
    : undefined;
}
