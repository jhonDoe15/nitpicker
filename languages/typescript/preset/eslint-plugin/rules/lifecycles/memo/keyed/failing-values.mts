import {
  AST_NODE_TYPES,
  TSESLint,
  type ParserServicesWithTypeInformation,
  type TSESTree,
} from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { partsOf } from '../../../analysis/narrowing/type-parts.mts';
import { calleeCannotReject, isThenable } from '../../../promises/cannot-reject.mts';
import {
  nameOf,
  nodesWithoutNested,
  staticMethod,
  type SourceCode,
} from '../../../typed/node-views.mts';
import {
  ancestorsOf,
  constantInitializer,
  variableNamed,
} from '../../../analysis/ancestry/ancestry.mts';
import { ts } from '../../../typed/typescript-views.mts';
import {
  astChildren,
  functionName,
  isFunctionNode,
  unwrapExpression,
  type FunctionNode,
} from '../../scope/close-scopes.mts';
import { NESTED, ownNodes, returnedFrom } from './makers.mts';

export type FailureScope = {
  readonly sourceCode: SourceCode;
  readonly checker: TypeScript.TypeChecker;
  readonly nodeMap: ParserServicesWithTypeInformation['esTreeNodeToTSNodeMap'];
  readonly map: string;
};
type Asked = FailureScope & { readonly seen: Set<TSESTree.Node> };

type Method = { readonly name: string; readonly receiver: TSESTree.Node };

const WEB_CRYPTO = /\bsubtle(?:\(\))?$/u;
const OPEN_TYPES = ts.TypeFlags.Any | ts.TypeFlags.Unknown | ts.TypeFlags.Instantiable;
const PROMISE = 'Promise';
const HOLDING = new Set<string>(['all', 'race', 'any', 'try']);

function assignedValues(name: TSESTree.Node): TSESTree.Node[] {
  const { parent } = name;
  if (parent?.type === AST_NODE_TYPES.VariableDeclarator && parent.id === name) {
    return [parent.init].filter((value) => value !== null);
  }
  return parent?.type === AST_NODE_TYPES.AssignmentExpression && parent.left === name
    ? [parent.right]
    : [];
}

function isStoredRead({ sourceCode, map }: FailureScope, value: TSESTree.Node): boolean {
  const inner = unwrapExpression(value);
  const called = inner.type === AST_NODE_TYPES.CallExpression ? staticMethod(inner) : undefined;
  return called?.name === 'get' && sourceCode.getText(unwrapExpression(called.receiver)) === map;
}

function mayBePromise({ checker, nodeMap }: FailureScope, value: TSESTree.Node): boolean {
  const node = nodeMap.get(value);
  return (
    isThenable(checker, node) ||
    partsOf(checker.getTypeAtLocation(node)).some(({ flags }) => (flags & OPEN_TYPES) !== 0)
  );
}

export function attemptsOf(scope: FailureScope, name: TSESTree.Identifier): TSESTree.Node[] {
  return (variableNamed(scope.sourceCode, name)?.references ?? [])
    .flatMap(({ identifier }) => assignedValues(identifier))
    .filter((value) => !isStoredRead(scope, value));
}

function methodsIn(member: TSESTree.ClassElement): FunctionNode[] {
  return (member.type === AST_NODE_TYPES.MethodDefinition ||
    member.type === AST_NODE_TYPES.PropertyDefinition) &&
    member.value !== null &&
    isFunctionNode(member.value)
    ? [member.value]
    : [];
}

function memberFunction(call: TSESTree.CallExpression): FunctionNode | undefined {
  const called = staticMethod(call);
  const body = ancestorsOf(call).find((node) => node.type === AST_NODE_TYPES.ClassBody);
  if (called?.receiver.type !== AST_NODE_TYPES.ThisExpression || body === undefined) {
    return undefined;
  }
  return body.body.flatMap(methodsIn).find((fn) => functionName(fn) === called.name);
}

function namedFunction(asked: Asked, callee: TSESTree.Identifier): FunctionNode | undefined {
  const definition = variableNamed(asked.sourceCode, callee)?.defs[0];
  if (
    definition?.type === TSESLint.Scope.DefinitionType.FunctionName &&
    isFunctionNode(definition.node)
  ) {
    return definition.node;
  }
  const value = constantInitializer(asked.sourceCode, callee);
  return value !== undefined && isFunctionNode(value) ? value : undefined;
}

function calledFunction(asked: Asked, call: TSESTree.CallExpression): FunctionNode | undefined {
  const callee = unwrapExpression(call.callee);
  if (isFunctionNode(callee)) {
    return callee;
  }
  return callee.type === AST_NODE_TYPES.Identifier
    ? namedFunction(asked, callee)
    : memberFunction(call);
}

function unguardedChildren(node: TSESTree.Node): TSESTree.Node[] {
  return node.type === AST_NODE_TYPES.TryStatement && node.handler !== null
    ? astChildren(node).filter((child) => child !== node.block)
    : astChildren(node);
}

function unguardedNodes(root: TSESTree.Node): TSESTree.Node[] {
  return nodesWithoutNested(root, NESTED, unguardedChildren);
}

function awaitedCanReject(asked: Asked, value: TSESTree.Node): boolean {
  return mayBePromise(asked, value) && canReject(asked, value, true);
}

function functionCanFail(asked: Asked, fn: FunctionNode): boolean {
  if (asked.seen.has(fn)) {
    return false;
  }
  asked.seen.add(fn);
  const open = unguardedNodes(fn.body);
  const fails = open.some(
    (node) =>
      node.type === AST_NODE_TYPES.ThrowStatement ||
      (node.type === AST_NODE_TYPES.ForOfStatement && node.await) ||
      (node.type === AST_NODE_TYPES.AwaitExpression && awaitedCanReject(asked, node.argument)),
  );
  const kept = new Set(open);
  return (
    fails ||
    returnedFrom(fn).some(
      (value) =>
        kept.has(value) &&
        isThenable(asked.checker, asked.nodeMap.get(value)) &&
        canReject(asked, value, false),
    )
  );
}

function rethrows(handler: TSESTree.Node | undefined): boolean {
  return (
    handler !== undefined &&
    isFunctionNode(handler) &&
    ownNodes(handler.body).some(
      (node) =>
        node.type === AST_NODE_TYPES.ThrowStatement ||
        (node.type === AST_NODE_TYPES.CallExpression &&
          staticMethod(node)?.name === 'reject' &&
          nameOf(staticMethod(node)?.receiver) === PROMISE),
    )
  );
}

function readsDefaultExport(handler: TSESTree.Node | undefined): boolean {
  return (
    handler?.type === AST_NODE_TYPES.ArrowFunctionExpression &&
    handler.body.type === AST_NODE_TYPES.MemberExpression &&
    nameOf(handler.body.property) === 'default'
  );
}

function togetherCanReject(asked: Asked, list: TSESTree.Node | undefined): boolean {
  return (
    list?.type !== AST_NODE_TYPES.ArrayExpression ||
    list.elements.some((element) => element !== null && awaitedCanReject(asked, element))
  );
}

function failsTheSameAgain(
  asked: Asked,
  { name, receiver }: Method,
  first: TSESTree.Node | undefined,
): boolean {
  return (
    WEB_CRYPTO.test(asked.sourceCode.getText(receiver)) ||
    (name === 'then' && readsDefaultExport(first))
  );
}

function thenCanReject(asked: Asked, call: TSESTree.CallExpression, before: boolean): boolean {
  const [first, second] = call.arguments;
  if (second !== undefined) {
    return rethrows(second) && before;
  }
  return before || (first !== undefined && isFunctionNode(first) && functionCanFail(asked, first));
}

function combinedCanReject(
  asked: Asked,
  { name, receiver }: Method,
  list: TSESTree.Node | undefined,
) {
  if (nameOf(receiver) !== PROMISE) {
    return undefined;
  }
  return HOLDING.has(name) && togetherCanReject(asked, list);
}

function chainedCanReject(asked: Asked, call: TSESTree.CallExpression, unknown: boolean) {
  const called = staticMethod(call);
  const [first] = call.arguments;
  if (called === undefined) {
    return undefined;
  }
  if (failsTheSameAgain(asked, called, first)) {
    return false;
  }
  switch (called.name) {
    case 'catch':
      return rethrows(first) && canReject(asked, called.receiver, unknown);
    case 'then':
      return thenCanReject(asked, call, canReject(asked, called.receiver, unknown));
    case 'finally':
      return canReject(asked, called.receiver, unknown);
    default:
      return combinedCanReject(asked, called, first);
  }
}

function callCanReject(asked: Asked, call: TSESTree.CallExpression, unknown: boolean): boolean {
  const chained = chainedCanReject(asked, call, unknown);
  if (chained !== undefined) {
    return chained;
  }
  const fn = calledFunction(asked, call);
  return fn === undefined
    ? !calleeCannotReject(asked.checker, asked.nodeMap.get(call.callee))
    : functionCanFail(asked, fn);
}

function executorCanReject(made: TSESTree.NewExpression): boolean {
  const [executor] = made.arguments;
  return (
    nameOf(made.callee) === PROMISE &&
    executor !== undefined &&
    isFunctionNode(executor) &&
    executor.params.length > 1
  );
}

function nameCanReject(asked: Asked, name: TSESTree.Identifier, unknown: boolean): boolean {
  const attempts = attemptsOf(asked, name);
  const values = attempts.filter((value) => !asked.seen.has(value));
  for (const value of values) {
    asked.seen.add(value);
  }
  return attempts.length === 0 ? unknown : values.some((value) => canReject(asked, value, false));
}

function choicesOf(value: TSESTree.Node): TSESTree.Node[] {
  if (value.type === AST_NODE_TYPES.AssignmentExpression) {
    return [value.right];
  }
  if (value.type === AST_NODE_TYPES.LogicalExpression) {
    return [value.left, value.right];
  }
  return value.type === AST_NODE_TYPES.ConditionalExpression
    ? [value.consequent, value.alternate]
    : [];
}

function canReject(asked: Asked, written: TSESTree.Node, unknown: boolean): boolean {
  const value = unwrapExpression(written);
  const choices = choicesOf(value);
  if (choices.length > 0) {
    return choices.some((choice) => canReject(asked, choice, unknown));
  }
  if (value.type === AST_NODE_TYPES.CallExpression) {
    return callCanReject(asked, value, unknown);
  }
  if (value.type === AST_NODE_TYPES.NewExpression) {
    return executorCanReject(value);
  }
  if (value.type === AST_NODE_TYPES.Identifier) {
    return nameCanReject(asked, value, unknown);
  }
  return value.type !== AST_NODE_TYPES.ImportExpression && unknown;
}

export function canStoreFailure(scope: FailureScope, value: TSESTree.Node): boolean {
  return canReject({ ...scope, seen: new Set() }, value, false);
}
