import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { memberName } from '../../analysis/test-code-analysis.mts';
import { childrenExcept, type Ranged, type SourceCode } from '../../typed/node-views.mts';
import { isFunction, type FunctionNode } from '../../typed/syntax-views.mts';
import { unwrapped } from '../../security/security-values.mts';
import {
  outermostWrapper,
  ancestorsOf,
  contains,
  variableNamed,
} from '../../analysis/ancestry/ancestry.mts';
import { mapsOneValue } from './matches/single-values.mts';
import { chainOf, depthFirst } from '../../../../../../../shared/traversal.mts';

export { memberName, unwrapped };

export type MethodUse =
  | {
      readonly name: string | undefined;
      readonly call: TSESTree.CallExpression;
      readonly member?: undefined;
    }
  | {
      readonly name: string | undefined;
      readonly call?: undefined;
      readonly member: TSESTree.MemberExpression;
    };
type Role = 'loop' | 'callback' | 'handler' | 'recursion';

const WRAPPERS = new Set<string>([
  AST_NODE_TYPES.ChainExpression,
  AST_NODE_TYPES.TSAsExpression,
  AST_NODE_TYPES.TSSatisfiesExpression,
  AST_NODE_TYPES.TSNonNullExpression,
  AST_NODE_TYPES.TSTypeAssertion,
]);
const ITERATION_METHODS = new Set([
  'every',
  'filter',
  'find',
  'findIndex',
  'findLast',
  'findLastIndex',
  'flatMap',
  'forEach',
  'map',
  'reduce',
  'reduceRight',
  'some',
  'sort',
  'toSorted',
]);
const LISTENER_METHODS = new Set([
  'addEventListener',
  'addListener',
  'on',
  'once',
  'prependListener',
  'prependOnceListener',
  'subscribe',
]);

export const LOOPS: ReadonlySet<string> = new Set([
  AST_NODE_TYPES.ForOfStatement,
  AST_NODE_TYPES.ForInStatement,
  AST_NODE_TYPES.ForStatement,
  AST_NODE_TYPES.WhileStatement,
  AST_NODE_TYPES.DoWhileStatement,
]);

export function outerOf(node: TSESTree.Node): TSESTree.Node {
  return outermostWrapper(node, WRAPPERS);
}

export function memberChain(node: TSESTree.Node): TSESTree.Node[] {
  return chainOf<TSESTree.Node>(unwrapped(node), (current) =>
    current.type === AST_NODE_TYPES.MemberExpression ? unwrapped(current.object) : undefined,
  );
}

export function calledMember(call: TSESTree.CallExpression): TSESTree.MemberExpression | undefined {
  const callee = unwrapped(call.callee);
  return callee.type === AST_NODE_TYPES.MemberExpression ? callee : undefined;
}

export function methodCallOn(node: TSESTree.Node): MethodUse | undefined {
  const member = outerOf(node).parent;
  if (member?.type !== AST_NODE_TYPES.MemberExpression || unwrapped(member.object) !== node) {
    return undefined;
  }
  const call = outerOf(member).parent;
  return call?.type === AST_NODE_TYPES.CallExpression && calledMember(call) === member
    ? { name: memberName(member), call }
    : { name: memberName(member), member };
}

function receivingMethod(fn: TSESTree.Node): string | undefined {
  const argument = outerOf(fn);
  const call = argument.parent;
  const args: readonly TSESTree.Node[] =
    call?.type === AST_NODE_TYPES.CallExpression ? call.arguments : [];
  const member =
    call?.type === AST_NODE_TYPES.CallExpression && args.includes(argument)
      ? calledMember(call)
      : undefined;
  return member && !mapsOneValue(member) ? memberName(member) : undefined;
}

export function callbackRole(fn: TSESTree.Node): Role | undefined {
  const name = receivingMethod(fn);
  if (name === undefined) {
    return undefined;
  }
  if (ITERATION_METHODS.has(name)) {
    return 'callback';
  }
  return LISTENER_METHODS.has(name) ? 'handler' : undefined;
}

function repeatsChild(loop: TSESTree.Node, child: TSESTree.Node | undefined): boolean {
  if (loop.type === AST_NODE_TYPES.ForOfStatement || loop.type === AST_NODE_TYPES.ForInStatement) {
    return child === loop.body;
  }
  if (loop.type === AST_NODE_TYPES.ForStatement) {
    return child !== loop.init;
  }
  return (
    loop.type === AST_NODE_TYPES.WhileStatement || loop.type === AST_NODE_TYPES.DoWhileStatement
  );
}

function functionName(fn: FunctionNode): string | undefined {
  if (fn.id !== null) {
    return fn.id.name;
  }
  const declarator = outerOf(fn).parent;
  return declarator?.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.id.type === AST_NODE_TYPES.Identifier
    ? declarator.id.name
    : undefined;
}

function isRecursive(fn: FunctionNode): boolean {
  const name = functionName(fn);
  return name !== undefined && referencesName(fn.body, name);
}

const HANDLER_NAME = /^on[A-Z]/u;

function handlerName(parent: TSESTree.Node | undefined): unknown {
  if (parent?.type === AST_NODE_TYPES.JSXExpressionContainer) {
    return parent.parent.type === AST_NODE_TYPES.JSXAttribute ? parent.parent.name.name : '';
  }
  const named = parent?.type === AST_NODE_TYPES.Property ? parent.key : undefined;
  return named?.type === AST_NODE_TYPES.Identifier ? named.name : '';
}

function isHandlerValue(fn: TSESTree.Node): boolean {
  return HANDLER_NAME.test(String(handlerName(outerOf(fn).parent)));
}

function roleOf(
  node: TSESTree.Node,
  child: TSESTree.Node | undefined,
  recursion: boolean,
): Role | undefined {
  if (repeatsChild(node, child)) {
    return 'loop';
  }
  if (!isFunction(node)) {
    return undefined;
  }
  if (isHandlerValue(node)) {
    return 'handler';
  }
  return callbackRole(node) ?? (recursion && isRecursive(node) ? 'recursion' : undefined);
}

export function repeatedRole(
  node: TSESTree.Node,
  boundary: Ranged,
  { recursion }: Readonly<Record<string, unknown>> = {},
): Role | undefined {
  const chain = [node, ...ancestorsOf(node)];
  const index = chain.findIndex((ancestor, position) => {
    if (position === 0 || contains(ancestor, boundary)) {
      return false;
    }
    return roleOf(ancestor, chain[position - 1], recursion === true) !== undefined;
  });
  const found = index === -1 ? undefined : chain[index];
  return found === undefined ? undefined : roleOf(found, chain[index - 1], recursion === true);
}

function isNameSlot(node: TSESTree.Node, key: string): boolean {
  return (
    (key === 'property' && node.type === AST_NODE_TYPES.MemberExpression && !node.computed) ||
    (key === 'key' && node.type === AST_NODE_TYPES.Property && !node.computed)
  );
}

function codeChildren(node: TSESTree.Node): TSESTree.Node[] {
  return childrenExcept(node, isNameSlot);
}

export function allNodes(node: TSESTree.Node): TSESTree.Node[] {
  return [...depthFirst<TSESTree.Node>(node, codeChildren)];
}

export function someNode(
  node: TSESTree.Node,
  predicate: (node: TSESTree.Node) => boolean,
): boolean {
  return allNodes(node).some(predicate);
}

export function memberNames(links: readonly TSESTree.Node[]): string[] | undefined {
  const names = links
    .filter((link) => link.type === AST_NODE_TYPES.MemberExpression)
    .map((link) => memberName(link))
    .toReversed();
  return names.every((name) => name !== undefined) ? names : undefined;
}

export function repeats(node: TSESTree.Node): boolean {
  return LOOPS.has(node.type) || (isFunction(node) && callbackRole(node) === 'callback');
}

export function repeatsAround(node: TSESTree.Node): TSESTree.Node[] {
  return ancestorsOf(node).filter((ancestor) => !isFunction(ancestor) && repeats(ancestor));
}

export function referencesName(node: TSESTree.Node, name: string): boolean {
  return someNode(node, (child) => child.type === AST_NODE_TYPES.Identifier && child.name === name);
}

function isInlineFunction(
  node: TSESTree.Node | undefined,
): node is TSESTree.ArrowFunctionExpression | TSESTree.FunctionExpression {
  return (
    node?.type === AST_NODE_TYPES.ArrowFunctionExpression ||
    node?.type === AST_NODE_TYPES.FunctionExpression
  );
}

export function returnedExpression(fn: TSESTree.Node | undefined): TSESTree.Node | undefined {
  if (!isInlineFunction(fn)) {
    return undefined;
  }
  if (fn.body.type !== AST_NODE_TYPES.BlockStatement) {
    return fn.body;
  }
  const [only] = fn.body.body;
  return fn.body.body.length === 1 && only?.type === AST_NODE_TYPES.ReturnStatement
    ? (only.argument ?? undefined)
    : undefined;
}

export function singleParameter(fn: TSESTree.Node | undefined): string | undefined {
  if (!isInlineFunction(fn)) {
    return undefined;
  }
  const [parameter] = fn.params;
  return parameter?.type === AST_NODE_TYPES.Identifier ? parameter.name : undefined;
}

export function constDeclarator(
  sourceCode: SourceCode,
  identifier: TSESTree.Identifier,
): TSESTree.VariableDeclarator | undefined {
  const definition = variableNamed(sourceCode, identifier)?.defs[0];
  return definition?.type === TSESLint.Scope.DefinitionType.Variable &&
    definition.parent.kind === 'const'
    ? definition.node
    : undefined;
}

export function equalitySides(
  expression: TSESTree.Node | undefined,
): [TSESTree.Node, TSESTree.Node] | undefined {
  const body = expression === undefined ? undefined : unwrapped(expression);
  return body?.type === AST_NODE_TYPES.BinaryExpression && ['===', '=='].includes(body.operator)
    ? [body.left, body.right]
    : undefined;
}

export function numberValue(node: TSESTree.Node | undefined): number | undefined {
  const value = node === undefined ? undefined : unwrapped(node);
  if (value === undefined) {
    return undefined;
  }
  const negated = value.type === AST_NODE_TYPES.UnaryExpression && value.operator === '-';
  const literal = negated ? unwrapped(value.argument) : value;
  if (literal.type !== AST_NODE_TYPES.Literal || typeof literal.value !== 'number') {
    return undefined;
  }
  return negated ? -literal.value : literal.value;
}
