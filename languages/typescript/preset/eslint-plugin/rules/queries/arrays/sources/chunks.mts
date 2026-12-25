import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
  isFunctionNode,
  resolveConstant,
} from '../../../analysis/constant-resolution.mts';
import {
  callName,
  memberName,
  staticKey,
  unwrapped,
  type Context,
} from '../../../security/security-values.mts';
import { descendants } from '../../../concurrency/io-origin.mts';
import { isNode, nameOf, type FunctionNode } from '../../../typed/node-views.mts';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';

type MaybeNode = TSESTree.Node | undefined;

const { DefinitionType } = TSESLint.Scope;
const CHUNK_NAME = /chunk|batch|partition|paginat/iu;
const NO_LIMITS = new Set<string | undefined>([
  'undefined',
  'length',
  'size',
  'Infinity',
  'MAX_SAFE_INTEGER',
  'MAX_VALUE',
  'POSITIVE_INFINITY',
]);
const ITERATING = new Set<string | undefined>([
  'map',
  'forEach',
  'flatMap',
  'reduce',
  'every',
  'some',
]);

export function constInit(context: Context, identifier: TSESTree.Identifier): MaybeNode {
  const definition = findVariable(context, identifier, identifier.name)?.defs[0];
  const variable = definition?.type === DefinitionType.Variable ? definition : undefined;
  return variable?.node.id.type === AST_NODE_TYPES.Identifier && variable.parent.kind === 'const'
    ? unwrapped(variable.node.init ?? undefined)
    : undefined;
}

function compiledName(call: TSESTree.CallExpression): string | undefined {
  const callee = unwrapped(call.callee);
  const last =
    callee.type === AST_NODE_TYPES.SequenceExpression ? callee.expressions.at(-1) : undefined;
  if (last?.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const name = memberName(last);
  return name === 'default' ? nameOf(last.object) : name;
}

function isChunkCall(node: MaybeNode): boolean {
  const target = unwrapped(node);
  return (
    target?.type === AST_NODE_TYPES.CallExpression &&
    CHUNK_NAME.test(callName(target) ?? compiledName(target) ?? '')
  );
}

function isChunkList(context: Context, node: TSESTree.Node): boolean {
  const target = unwrapped(node);
  return (
    isChunkCall(target) ||
    (target.type === AST_NODE_TYPES.Identifier && isChunkCall(constInit(context, target)))
  );
}

export function isChunkLoop(context: Context, node: MaybeNode): boolean {
  return node?.type === AST_NODE_TYPES.ForOfStatement && isChunkList(context, node.right);
}

/** Whether `limit` is a number that keeps a list small, not `undefined`, `Infinity` or the size of a list. */
export function isLimit(limit: MaybeNode): boolean {
  const target = unwrapped(limit);
  if (target === undefined || isFunctionNode(target)) {
    return false;
  }
  const isNothing =
    NO_LIMITS.has(nameOf(target)) ||
    (target.type === AST_NODE_TYPES.Literal && target.value === null);
  const readsSize = [target, ...descendants(target)]
    .filter(isNode)
    .some(
      (child) => child.type === AST_NODE_TYPES.MemberExpression && NO_LIMITS.has(memberName(child)),
    );
  return !(isNothing || readsSize);
}

/** Whether `batch` is the batch function of a data loader with a `maxBatchSize`. */
export function isLimitedLoader(context: Context, batch: TSESTree.Node): boolean {
  const loader = batch.parent;
  if (
    loader?.type !== AST_NODE_TYPES.NewExpression ||
    loader.arguments[0] !== batch ||
    callName(loader)?.endsWith('DataLoader') !== true
  ) {
    return false;
  }
  const options = unwrapped(resolveConstant(context, loader.arguments[1]));
  const properties = options?.type === AST_NODE_TYPES.ObjectExpression ? options.properties : [];
  return properties.some(
    (property) =>
      property.type === AST_NODE_TYPES.Property &&
      staticKey(property) === 'maxBatchSize' &&
      isLimit(property.value),
  );
}

export function chunkedCallback(context: Context, fn: FunctionNode): boolean {
  const call = fn.parent;
  if (
    call.type !== AST_NODE_TYPES.CallExpression ||
    !call.arguments.some((argument) => argument === fn)
  ) {
    return false;
  }
  if (isChunkCall(call)) {
    return true;
  }
  const callee = unwrapped(call.callee);
  if (callee.type !== AST_NODE_TYPES.MemberExpression || !ITERATING.has(memberName(callee))) {
    return false;
  }
  return isChunkList(context, callee.object);
}

export function chunkedLoop(context: Context, node: TSESTree.Node): boolean {
  return ancestorsOf(node).some((ancestor) => isChunkLoop(context, ancestor));
}

export function decorated(fn: FunctionNode): boolean {
  const method = fn.parent.type === AST_NODE_TYPES.MethodDefinition ? fn.parent : undefined;
  return (method?.decorators ?? []).some((decorator) => CHUNK_NAME.test(decoratorName(decorator)));
}

function decoratorName(decorator: TSESTree.Decorator): string {
  const expression = unwrapped(decorator.expression);
  const callee =
    expression.type === AST_NODE_TYPES.CallExpression ? unwrapped(expression.callee) : expression;
  const name =
    callee.type === AST_NODE_TYPES.MemberExpression ? memberName(callee) : nameOf(callee);
  return name ?? '';
}
