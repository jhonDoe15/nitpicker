import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { FileContext } from '../typed/node-views.mts';
import { ancestorsOf } from '../analysis/ancestry/ancestry.mts';
import {
  isCallback,
  isFunction,
  TYPE_ASSERTIONS,
  unwrapOf,
  type Callback,
  type FunctionNode,
} from '../typed/syntax-views.mts';
import type { SpreadKind } from './accumulating-spread-messages.mts';
import { iteratesFixedList } from './costly-forms/scans/fixed-repeats.mts';
import { addsEntry } from './growing-copies/kept-short.mts';
import { namedReduceCall } from './growing-copies/spread-sites.mts';

type Variable = TSESLint.Scope.Variable;
type ParameterDefinition = TSESLint.Scope.Definitions.ParameterDefinition;
export type Report = {
  readonly kind: SpreadKind;
  readonly descriptor: { readonly node: TSESTree.Node };
  readonly callback?: Callback;
  readonly variable?: Variable;
  readonly primary: boolean;
};
const REDUCE_METHODS = new Set(['reduce', 'reduceRight']);
const FUNCTION_TYPES = new Set<string>([
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
]);
const WRAPPERS = [
  ...TYPE_ASSERTIONS,
  AST_NODE_TYPES.TSNonNullExpression,
  AST_NODE_TYPES.TSInstantiationExpression,
];
const REDUCE_KINDS = new Map<string, SpreadKind>([
  [AST_NODE_TYPES.ArrayExpression, 'reduceArray'],
  [AST_NODE_TYPES.ObjectExpression, 'reduceObject'],
]);

export function innerExpression(node: TSESTree.Node): TSESTree.Node {
  return unwrapOf(node, WRAPPERS);
}

function staticPropertyName(member: TSESTree.MemberExpression): string | undefined {
  const { property } = member;
  if (!member.computed) {
    return property.type === AST_NODE_TYPES.Identifier ? property.name : undefined;
  }
  return constantKey(property);
}

function constantKey(property: TSESTree.Expression | TSESTree.PrivateIdentifier) {
  if (property.type === AST_NODE_TYPES.Literal) {
    return typeof property.value === 'string' ? property.value : undefined;
  }
  return property.type === AST_NODE_TYPES.TemplateLiteral && property.expressions.length === 0
    ? String(property.quasis[0]?.value.cooked)
    : undefined;
}

function isReduceCall(node: TSESTree.Node): node is TSESTree.CallExpression {
  if (
    node.type !== AST_NODE_TYPES.CallExpression ||
    node.arguments.length < 1 ||
    node.arguments.length > 2
  ) {
    return false;
  }
  const callee =
    node.callee.type === AST_NODE_TYPES.ChainExpression ? node.callee.expression : node.callee;
  const name =
    callee.type === AST_NODE_TYPES.MemberExpression ? staticPropertyName(callee) : undefined;
  return name !== undefined && REDUCE_METHODS.has(name);
}

function bindingIdentifier(parameter: TSESTree.Node | undefined): TSESTree.Identifier | undefined {
  if (parameter?.type === AST_NODE_TYPES.Identifier) {
    return parameter;
  }
  return parameter?.type === AST_NODE_TYPES.AssignmentPattern &&
    parameter.left.type === AST_NODE_TYPES.Identifier
    ? parameter.left
    : undefined;
}

function formalParameters(fn: ParameterDefinition['node']): TSESTree.Parameter[] {
  return fn.params.filter(
    (parameter) => parameter.type !== AST_NODE_TYPES.Identifier || parameter.name !== 'this',
  );
}

function reduceKind(call: TSESTree.CallExpression): SpreadKind {
  const initial = call.arguments[1];
  const kind =
    initial === undefined || initial.type === AST_NODE_TYPES.SpreadElement
      ? undefined
      : REDUCE_KINDS.get(innerExpression(initial).type);
  return kind ?? 'reduce';
}

function inlineReduce(fn: Callback): TSESTree.CallExpression | undefined {
  const call = fn.parent;
  return isReduceCall(call) && call.arguments[0] === fn ? call : undefined;
}

function isOwnReducerSpread(
  { node: fn, name }: ParameterDefinition,
  spread: TSESTree.SpreadElement,
): boolean {
  const parameters = formalParameters(fn);
  return (
    parameters.length === 2 &&
    bindingIdentifier(parameters[0]) === name &&
    ancestorsOf(spread).find((node) => FUNCTION_TYPES.has(node.type)) === fn
  );
}

function reducingSite(
  context: FileContext,
  fn: FunctionNode,
  spread: TSESTree.SpreadElement,
): { call: ReturnType<typeof inlineReduce>; callback: { callback?: Callback } } {
  const inline = isCallback(fn) ? inlineReduce(fn) : undefined;
  if (inline !== undefined && isCallback(fn)) {
    return { call: inline, callback: { callback: fn } };
  }
  const call = addsEntry(context.sourceCode, spread.parent)
    ? namedReduceCall(context, fn)
    : undefined;
  return { call, callback: {} };
}

export function reduceReport(
  definition: ParameterDefinition,
  spread: TSESTree.SpreadElement,
  context: FileContext,
): Report | undefined {
  const fn = definition.node;
  if (!(isFunction(fn) && isOwnReducerSpread(definition, spread))) {
    return undefined;
  }
  const { call, callback } = reducingSite(context, fn, spread);
  if (call === undefined || (isCallback(fn) && iteratesFixedList(context, fn))) {
    return undefined;
  }
  return { kind: reduceKind(call), descriptor: { node: spread }, ...callback, primary: false };
}
