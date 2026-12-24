import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf, nameOf } from '../../rules/typed/node-views.mts';
import { isCallLike } from '../unowned-async/node-facts/node-facts.mts';
import { propertyName } from '../unowned-async/nodes.mts';

export type Construct = {
  readonly node: TSESTree.Node;
  readonly name: string;
  readonly collection: TSESTree.Node | undefined;
};
type LoopNode =
  | TSESTree.ForStatement
  | TSESTree.ForInStatement
  | TSESTree.ForOfStatement
  | TSESTree.WhileStatement;

const LOOP_NAMES = new Map<string, string>([
  ['ForStatement', 'for'],
  ['ForInStatement', 'for...in'],
  ['ForOfStatement', 'for...of'],
  ['WhileStatement', 'while'],
]);
const COMPARISONS = new Map<string, (left: number, right: number) => boolean>([
  ['<', (left, right) => left < right],
  ['<=', (left, right) => left <= right],
  ['>', (left, right) => left > right],
  ['>=', (left, right) => left >= right],
  ['!=', (left, right) => left !== right],
  ['!==', (left, right) => left !== right],
]);
const ITERATING_METHODS = new Set([
  'forEach',
  'map',
  'flatMap',
  'filter',
  'some',
  'every',
  'reduce',
  'reduceRight',
  'find',
  'findIndex',
  'findLast',
  'findLastIndex',
]);
const ARRAY_FROM_MAPPER = 1;

function isArrayFrom(callee: TSESTree.Node): boolean {
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    propertyName(callee) === 'from' &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    callee.object.name === 'Array'
  );
}

function isPositiveNumber(node: TSESTree.Node | undefined): boolean {
  return node?.type === AST_NODE_TYPES.Literal && typeof node.value === 'number' && node.value > 0;
}

function isFixedLength(spec: TSESTree.Node | undefined): boolean {
  return (
    spec?.type === AST_NODE_TYPES.ObjectExpression &&
    spec.properties.some(
      (property) =>
        property.type === AST_NODE_TYPES.Property &&
        nameOf(property.key) === 'length' &&
        isPositiveNumber(property.value),
    )
  );
}

function isFixedLengthArray(node: TSESTree.Node | undefined): boolean {
  return (
    node?.type === AST_NODE_TYPES.CallExpression &&
    isArrayFrom(node.callee) &&
    isFixedLength(node.arguments[0])
  );
}

function mappedByArrayFrom(
  call: TSESTree.CallExpression,
  argument: TSESTree.Node,
): Construct | undefined {
  const [spec] = call.arguments;
  const isMapper = call.arguments.findIndex((each) => each === argument) === ARRAY_FROM_MAPPER;
  return isMapper && !isFixedLength(spec)
    ? { node: call, name: 'Array.from', collection: spec }
    : undefined;
}

function iterationOf(
  call: TSESTree.CallExpression,
  argument: TSESTree.Node,
): Construct | undefined {
  const { callee } = call;
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const name = propertyName(callee);
  if (isArrayFrom(callee)) {
    return mappedByArrayFrom(call, argument);
  }
  const iterates =
    name !== undefined &&
    ITERATING_METHODS.has(name) &&
    call.arguments.some((each) => each === argument);
  return iterates && !isFixedLengthArray(callee.object)
    ? { node: call, name, collection: callee.object }
    : undefined;
}

type Initial = TSESTree.VariableDeclarator['init'];

function literalNumber(node: Initial | TSESTree.Node | undefined): number | undefined {
  return node?.type === AST_NODE_TYPES.Literal && typeof node.value === 'number'
    ? node.value
    : undefined;
}

function firstDeclarator(
  init: TSESTree.ForStatement['init'],
): TSESTree.VariableDeclarator | undefined {
  return init?.type === AST_NODE_TYPES.VariableDeclaration ? init.declarations[0] : undefined;
}

function holdsAtStart(init: Initial, { operator, right }: TSESTree.BinaryExpression): boolean {
  const start = literalNumber(init);
  const bound = literalNumber(right);
  return (
    start !== undefined && bound !== undefined && COMPARISONS.get(operator)?.(start, bound) === true
  );
}

function startsRunning(node: TSESTree.ForStatement): boolean {
  const declaration = firstDeclarator(node.init);
  const binary = node.test?.type === AST_NODE_TYPES.BinaryExpression ? node.test : undefined;
  return (
    declaration !== undefined &&
    binary !== undefined &&
    nameOf(declaration.id) === nameOf(binary.left) &&
    holdsAtStart(declaration.init, binary)
  );
}

function isLoop(node: TSESTree.Node): node is LoopNode {
  return LOOP_NAMES.has(node.type);
}

function runsOnce(node: LoopNode, child: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.ForStatement) {
    return node.init === child;
  }
  return node.type !== AST_NODE_TYPES.WhileStatement && node.right === child;
}

function iteratedBy(node: LoopNode): TSESTree.Node | undefined {
  return node.type === AST_NODE_TYPES.ForOfStatement || node.type === AST_NODE_TYPES.ForInStatement
    ? node.right
    : undefined;
}

function alwaysRuns(node: LoopNode, collection: TSESTree.Node | undefined): boolean {
  return (
    isFixedLengthArray(collection) ||
    (node.type === AST_NODE_TYPES.ForStatement && startsRunning(node))
  );
}

function loopName(node: LoopNode, name: string): string {
  return node.type === AST_NODE_TYPES.ForOfStatement && node.await ? 'for await...of' : name;
}

function loopOf(node: TSESTree.Node, child: TSESTree.Node): Construct | undefined {
  const name = LOOP_NAMES.get(node.type);
  if (name === undefined || !isLoop(node) || runsOnce(node, child)) {
    return undefined;
  }
  const collection = iteratedBy(node);
  return alwaysRuns(node, collection)
    ? undefined
    : { node, name: loopName(node, name), collection };
}

function constructAt(node: TSESTree.Node, child: TSESTree.Node): Construct | undefined {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return iterationOf(node, child);
  }
  return loopOf(node, child);
}

export function isInline(fn: TSESTree.Node): boolean {
  const { parent } = fn;
  return (
    parent !== undefined &&
    isCallLike(parent) &&
    (parent.arguments.some((argument) => argument === fn) || parent.callee === fn)
  );
}

export function isIterationArgument(node: TSESTree.Node): boolean {
  return (
    node.parent?.type === AST_NODE_TYPES.CallExpression &&
    iterationOf(node.parent, node) !== undefined
  );
}

export function loopsAround(site: TSESTree.Node, test: TSESTree.Node): Construct[] {
  const path = [site, ...ancestorsOf(site)];
  const inside = path.slice(0, path.indexOf(test));
  return inside
    .map((node, index) => constructAt(inside[index + 1] ?? test, node))
    .filter((construct) => construct !== undefined);
}
