import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isIdentifierNamed, nameOf } from '../../../typed/node-views.mts';
import type { FunctionNode } from '../../../typed/syntax-views.mts';
import { isResponse, subtree, type File } from '../file-view.mts';
import { continuationOwner, continuationWeight, parameterPlace } from './continuation.mts';
import { callOf, responseWeight, sentBy, sentOrLoadedBy, type Weight } from './response.mts';

type Channel = 'response' | 'continuation' | 'rejection';
export type Answer = {
  readonly text: string;
  readonly name: string;
  readonly channel: Channel;
  readonly weight: Weight;
};

function isValueName(node: TSESTree.Identifier): boolean {
  const { parent } = node;
  if (parent.type === AST_NODE_TYPES.MemberExpression) {
    return parent.property !== node || parent.computed;
  }
  return !(
    parent.type === AST_NODE_TYPES.Property &&
    parent.key === node &&
    !parent.computed &&
    !parent.shorthand
  );
}

function isExecutor(fn: FunctionNode): boolean {
  const { parent } = fn;
  return (
    parent.type === AST_NODE_TYPES.NewExpression &&
    isIdentifierNamed(parent.callee, 'Promise') &&
    parent.arguments[0] === fn
  );
}

export function settledPlace(file: File, node: TSESTree.Node): number | undefined {
  const place = node.type === AST_NODE_TYPES.Identifier ? parameterPlace(file, node) : undefined;
  return place !== undefined && place.index < 2 && isExecutor(place.fn) ? place.index : undefined;
}

function answersAsFunction(file: File, node: TSESTree.Identifier): boolean {
  return continuationOwner(file, node) !== undefined || settledPlace(file, node) !== undefined;
}

export function isAnyAnswer(file: File, call: TSESTree.Node): boolean {
  if (call.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  return call.callee.type === AST_NODE_TYPES.Identifier
    ? answersAsFunction(file, call.callee)
    : sentOrLoadedBy(file, call) !== undefined;
}

export function handsOn(file: File, argument: TSESTree.Node): boolean {
  return subtree(argument).some((node) => {
    if (node.type !== AST_NODE_TYPES.Identifier) {
      return isAnyAnswer(file, node);
    }
    const { parent } = node;
    const isObject = parent.type === AST_NODE_TYPES.MemberExpression && parent.object === node;
    return (
      !isObject && isValueName(node) && (isResponse(file, node) || answersAsFunction(file, node))
    );
  });
}

export function answerOf(file: File, expression: TSESTree.Node): Answer | undefined {
  const call = callOf(expression);
  if (call === undefined) {
    return undefined;
  }
  const root = nameOf(sentBy(file, call));
  if (root !== undefined) {
    const weight = responseWeight(file, call, root);
    return { text: `${root} response`, name: root, channel: 'response', weight };
  }
  const { callee } = call;
  if (callee.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const { name } = callee;
  if (settledPlace(file, callee) === 1) {
    return { text: `${name}()`, name, channel: 'rejection', weight: 'refusal' };
  }
  const weight = continuationWeight(file, call, callee);
  return weight === undefined
    ? undefined
    : { text: `${name}()`, name, channel: 'continuation', weight };
}
