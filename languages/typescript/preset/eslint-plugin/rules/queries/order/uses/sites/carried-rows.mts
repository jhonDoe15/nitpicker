import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../../../analysis/constant-resolution.mts';
import { callName, memberName, staticKey } from '../../../../security/security-values.mts';
import { enclosingFunction } from '../../../../typed/syntax-views.mts';
import { nextStep } from '../../../query-chains.mts';

type MaybeNode = TSESTree.Node | undefined;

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

function returningCallback(site: TSESTree.Node): MaybeNode {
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

export function carrierCall(site: TSESTree.Node): TSESTree.CallExpression | undefined {
  const callback = returningCallback(site);
  const holder = callback?.parent;
  const isTried = holder?.type === AST_NODE_TYPES.Property && staticKey(holder) === 'try';
  const call = calledWith(isTried ? holder.parent : callback);
  return call === undefined || OTHER_RESULTS.has(callName(call)) ? undefined : call;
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
