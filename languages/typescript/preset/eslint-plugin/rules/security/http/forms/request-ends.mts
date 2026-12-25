import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  isFunctionNode,
  referencesOf,
  resolveFunction,
  stringValue,
} from '../../../analysis/constant-resolution.mts';
import { nodeChildren } from '../../../typed/node-views.mts';
import { ancestorsOf, contains } from '../../../analysis/ancestry/ancestry.mts';
import { depthFirst } from '../../../../../../../../shared/traversal.mts';
import { memberName, type Context } from '../../security-values.mts';

export type SentRequest = {
  readonly context: Context;
  readonly call: TSESTree.CallExpression;
  readonly values: ReadonlySet<TSESTree.Node>;
};

const ENDS = new Set<string | undefined>(['destroy', 'abort']);
const BEFORE_ANSWER = new Set<string | undefined>(['socket', 'finish']);

function calledOn({ values }: SentRequest, call: TSESTree.CallExpression): boolean {
  const { callee } = call;
  return callee.type === AST_NODE_TYPES.MemberExpression && values.has(callee.object);
}

function isAnswerListener(request: SentRequest, node: TSESTree.Node): boolean {
  const call = node.parent;
  if (call?.type !== AST_NODE_TYPES.CallExpression || call.callee === node) {
    return false;
  }
  return (
    call === request.call ||
    (calledOn(request, call) && !BEFORE_ANSWER.has(stringValue(call.arguments[0])))
  );
}

function functionName(node: TSESTree.Node): TSESTree.Identifier | undefined {
  if (node.type === AST_NODE_TYPES.FunctionDeclaration) {
    return node.id ?? undefined;
  }
  return node.parent?.type === AST_NODE_TYPES.VariableDeclarator &&
    node.parent.id.type === AST_NODE_TYPES.Identifier
    ? node.parent.id
    : undefined;
}

function usesOfFunction(context: Context, node: TSESTree.Node): readonly TSESTree.Node[] {
  const name = functionName(node);
  return name === undefined
    ? []
    : referencesOf(context, name, name.name)
        .map(({ identifier }) => identifier)
        .filter((identifier) => identifier !== name);
}

function stepOf(request: SentRequest, node: TSESTree.Node): boolean | readonly TSESTree.Node[] {
  const later = ancestorsOf(node).filter(
    (outer) => isFunctionNode(outer) && !contains(outer, request.call),
  );
  if ([node, ...later].some((each) => isAnswerListener(request, each))) {
    return false;
  }
  const outermost = later.at(-1);
  if (outermost === undefined) {
    return !request.values.has(node);
  }
  const uses = usesOfFunction(request.context, outermost);
  return uses.length === 0 || uses;
}

function runsBeforeAnswer(request: SentRequest, start: readonly TSESTree.Node[]): boolean {
  const pending = new Set(start);
  for (const node of pending) {
    const step = stepOf(request, node);
    if (step === true) {
      return true;
    }
    for (const use of step === false ? [] : step) {
      pending.add(use);
    }
  }
  return false;
}

function socketListener(request: SentRequest, value: TSESTree.Node): TSESTree.Node | undefined {
  const call = value.parent?.parent;
  return call?.type === AST_NODE_TYPES.CallExpression &&
    calledOn(request, call) &&
    stringValue(call.arguments[0]) === 'socket'
    ? call.arguments[1]
    : undefined;
}

function limitsSocket(request: SentRequest, value: TSESTree.Node): boolean {
  const listener = socketListener(request, value);
  const body = resolveFunction(request.context, listener) ?? listener;
  return (
    body !== undefined &&
    [...depthFirst<TSESTree.Node>(body, nodeChildren)].some(
      (node) => node.type === AST_NODE_TYPES.MemberExpression && memberName(node) === 'setTimeout',
    )
  );
}

function memberRead(value: TSESTree.Node): string | undefined {
  const { parent } = value;
  return parent?.type === AST_NODE_TYPES.MemberExpression && parent.object === value
    ? memberName(parent)
    : undefined;
}

export function endsWithoutAnswer(request: SentRequest): boolean {
  const values = [...request.values];
  return (
    values.some((value) => memberRead(value) === 'setTimeout' || limitsSocket(request, value)) ||
    runsBeforeAnswer(
      request,
      values.filter((value) => ENDS.has(memberRead(value))),
    )
  );
}
