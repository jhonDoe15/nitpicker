import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { isIdentifierNamed, nameOf } from '../../../typed/node-views.mts';
import { enclosingFunction, type FunctionNode } from '../../../typed/syntax-views.mts';
import {
  definitionOf,
  isNullish,
  namedMember,
  parameterOf,
  subtree,
  type File,
} from '../file-view.mts';
import type { Weight } from './response.mts';

const { DefinitionType } = TSESLint.Scope;
const STEPS = new Set(['next', 'done']);
const CALLBACKS = new Set(['callback', 'cb']);
const KEEPERS = new Set([
  'on',
  'once',
  'off',
  'addListener',
  'addEventListener',
  'prependListener',
  'subscribe',
  'add',
  'push',
  'unshift',
  'set',
  'then',
]);
const TIMERS = new Set<string | undefined>([
  'setTimeout',
  'setInterval',
  'setImmediate',
  'requestAnimationFrame',
  'queueMicrotask',
]);

type Place = { readonly fn: FunctionNode; readonly index: number };

export function parameterPlace(file: File, identifier: TSESTree.Identifier): Place | undefined {
  const fn = parameterOf(file, identifier);
  if (fn === undefined) {
    return undefined;
  }
  const index = fn.params.findIndex((param) => isIdentifierNamed(param, identifier.name));
  return index === -1 ? undefined : { fn, index };
}

export function continuationOwner(file: File, node: TSESTree.Identifier): FunctionNode | undefined {
  if (!(STEPS.has(node.name) || CALLBACKS.has(node.name))) {
    return undefined;
  }
  const place = parameterPlace(file, node);
  return place !== undefined && place.index === place.fn.params.length - 1 ? place.fn : undefined;
}

export function isErrorName(name: string | undefined): boolean {
  return name !== undefined && /^_*e$|(?:err|error|exception)$/iu.test(name);
}

function isError(file: File, value: TSESTree.Node): boolean {
  if (value.type === AST_NODE_TYPES.NewExpression) {
    return true;
  }
  if (value.type === AST_NODE_TYPES.Identifier) {
    const isCaught = definitionOf(file, value)?.type === DefinitionType.CatchClause;
    return isCaught || isErrorName(value.name);
  }
  if (value.type === AST_NODE_TYPES.CallExpression) {
    return isErrorName(namedMember(value.callee) ?? nameOf(value.callee));
  }
  return isErrorName(namedMember(value));
}

function isPlain(value: TSESTree.Node): boolean {
  return (
    value.type === AST_NODE_TYPES.Literal ||
    value.type === AST_NODE_TYPES.TemplateLiteral ||
    isNullish(value)
  );
}

function isKept(fn: FunctionNode, name: string): boolean {
  return subtree(fn).some((call) => {
    if (call.type !== AST_NODE_TYPES.CallExpression) {
      return false;
    }
    const method = namedMember(call.callee);
    const isKeeper = method === undefined ? TIMERS.has(nameOf(call.callee)) : KEEPERS.has(method);
    return (
      isKeeper &&
      call.arguments.some((argument) =>
        subtree(argument).some((node) => isIdentifierNamed(node, name)),
      )
    );
  });
}

function goesOnLater(call: TSESTree.CallExpression, name: string, fn: FunctionNode): boolean {
  const isWaitedFor =
    call.arguments.length === 0 && call.parent.type === AST_NODE_TYPES.AwaitExpression;
  return isWaitedFor || enclosingFunction(call) !== fn || isKept(fn, name);
}

export function continuationWeight(
  file: File,
  call: TSESTree.CallExpression,
  callee: TSESTree.Identifier,
): Weight | undefined {
  const fn = continuationOwner(file, callee);
  if (fn === undefined) {
    return undefined;
  }
  const [first] = call.arguments;
  if (first !== undefined && isError(file, first)) {
    return 'refusal';
  }
  const isPlainStep = STEPS.has(callee.name) || first === undefined || isPlain(first);
  return isPlainStep && !goesOnLater(call, callee.name, fn) ? 'plain' : undefined;
}
