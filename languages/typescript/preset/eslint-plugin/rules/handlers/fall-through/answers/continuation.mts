import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { isLoop } from '../../../decided/statement-flow.mts';
import { ancestorsOf, isIdentifierNamed, nameOf } from '../../../typed/node-views.mts';
import { enclosingFunction, type FunctionNode } from '../../../typed/syntax-views.mts';
import {
  definitionOf,
  enclosingStatement,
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
  if (place === undefined || place.index !== place.fn.params.length - 1) {
    return undefined;
  }
  const before = place.fn.params.slice(0, place.index).at(-1);
  const isGivingBack = node.name === 'done' && isIdentifierNamed(before, 'client');
  return isGivingBack ? undefined : place.fn;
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

function leaves(statement: TSESTree.Node): boolean {
  const { parent } = statement;
  const siblings: readonly TSESTree.Node[] =
    parent?.type === AST_NODE_TYPES.BlockStatement ? parent.body : [];
  const next = siblings[siblings.indexOf(statement) + 1]?.type;
  return (
    statement.type === AST_NODE_TYPES.ReturnStatement ||
    (siblings.length > 0 &&
      (next === AST_NODE_TYPES.ReturnStatement || next === AST_NODE_TYPES.BreakStatement))
  );
}

function isInLoop(call: TSESTree.Node, fn: FunctionNode): boolean {
  const around = ancestorsOf(call);
  return around.slice(0, around.indexOf(fn)).some((parent) => isLoop(parent));
}

function isCalledOften(file: File, fn: FunctionNode, name: string): boolean {
  return subtree(fn).some((call) => {
    if (
      call.type !== AST_NODE_TYPES.CallExpression ||
      !isIdentifierNamed(call.callee, name) ||
      enclosingFunction(call) !== fn
    ) {
      return false;
    }
    const [first] = call.arguments;
    const statement = enclosingStatement(call);
    const isPassedOn = first !== undefined && isError(file, first);
    return !isPassedOn && isInLoop(call, fn) && !(statement !== undefined && leaves(statement));
  });
}

function isPlainAnswer(file: File, name: string, fn: FunctionNode, first?: TSESTree.Node): boolean {
  return (
    STEPS.has(name) || ((first === undefined || isPlain(first)) && !isCalledOften(file, fn, name))
  );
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
  const { name } = callee;
  return isPlainAnswer(file, name, fn, first) && !goesOnLater(call, name, fn) ? 'plain' : undefined;
}
