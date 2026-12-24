import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { contains, nameOf, type VisitorKeys } from '../typed/node-views.mts';
import { isFunction } from '../typed/syntax-views.mts';
import { pageOffsets } from './pages/page-reads.mts';
import {
  descendants,
  exitsLoop,
  isIdentifierAssignment,
  type IdentifierAssignment,
  type LoopNode,
  type TestedLoop,
} from './shapes/loop-shapes.mts';

type PagedCall = TSESTree.CallExpression | TSESTree.TaggedTemplateExpression;

type Binding = {
  readonly target: TSESTree.Node;
  readonly value: TSESTree.Node | undefined;
  readonly assigned: boolean;
};

const CURSOR = /cursor|token|^(?:after|before|since)$|^next(?:page|link|url|key|id|offset)?$/iu;
const ARITHMETIC_OPERATORS = new Set(['+', '-', '*', '/', '%', '**']);

function argumentsOf(call: PagedCall): readonly TSESTree.Node[] {
  return call.type === AST_NODE_TYPES.CallExpression ? call.arguments : [];
}

export function isArithmeticSelfUpdate({ operator, left, right }: IdentifierAssignment): boolean {
  if (operator !== '=') {
    return ARITHMETIC_OPERATORS.has(operator.slice(0, -1));
  }
  return (
    right.type === AST_NODE_TYPES.BinaryExpression &&
    ARITHMETIC_OPERATORS.has(right.operator) &&
    [right.left, right.right].some(
      (side) => side.type === AST_NODE_TYPES.Identifier && side.name === left.name,
    )
  );
}

function isOpenLoop(loop: TestedLoop): boolean {
  const { test } = loop;
  return test === null || (test.type === AST_NODE_TYPES.Literal && test.value === true);
}

function isUnit(node: TSESTree.Node): boolean {
  const value = node.type === AST_NODE_TYPES.UnaryExpression ? node.argument : node;
  return value.type === AST_NODE_TYPES.Literal && value.value === 1;
}

export function isCounterStep({ operator, left, right }: IdentifierAssignment): boolean {
  if (operator !== '=') {
    return isUnit(right);
  }
  return (
    right.type === AST_NODE_TYPES.BinaryExpression &&
    isUnit(
      right.left.type === AST_NODE_TYPES.Identifier && right.left.name === left.name
        ? right.right
        : right.left,
    )
  );
}

function steppedNames(loop: LoopNode, visitorKeys: VisitorKeys): Set<string> {
  const update = 'update' in loop ? loop.update : undefined;
  const roots: TSESTree.Node[] =
    update === null || update === undefined ? [loop.body] : [loop.body, update];
  return new Set(
    roots
      .flatMap((root) => descendants(root, visitorKeys, isFunction))
      .filter(isIdentifierAssignment)
      .filter((node) => isArithmeticSelfUpdate(node) && !isCounterStep(node))
      .map((node) => node.left.name),
  );
}

function isCountingLoop(
  loop: LoopNode | undefined,
): loop is TSESTree.ForOfStatement | TSESTree.ForInStatement | undefined {
  return (
    loop === undefined ||
    loop.type === AST_NODE_TYPES.ForOfStatement ||
    loop.type === AST_NODE_TYPES.ForInStatement
  );
}

function isPagingLoop(
  loop: TestedLoop,
  passNodes: readonly TSESTree.Node[],
  visitorKeys: VisitorKeys,
): boolean {
  if (loop.test === null || isOpenLoop(loop)) {
    return true;
  }
  const tested = new Set(
    descendants(loop.test, visitorKeys, isFunction)
      .filter((node) => node.type === AST_NODE_TYPES.Identifier)
      .map(({ name }) => name),
  );
  return passNodes.some(
    (node) =>
      isIdentifierAssignment(node) && tested.has(node.left.name) && !isArithmeticSelfUpdate(node),
  );
}

function isPropertyName(node: TSESTree.Node): boolean {
  const { parent } = node;
  return (
    (parent?.type === AST_NODE_TYPES.MemberExpression &&
      parent.property === node &&
      !parent.computed) ||
    (parent?.type === AST_NODE_TYPES.Property && parent.key === node && !parent.shorthand)
  );
}

export function isReference(node: TSESTree.Node): node is TSESTree.Identifier {
  return node.type === AST_NODE_TYPES.Identifier && !isPropertyName(node);
}

export function namesIn(node: TSESTree.Node, visitorKeys: VisitorKeys): Set<string> {
  return new Set(
    descendants(node, visitorKeys, isFunction)
      .filter(isReference)
      .map(({ name }) => name),
  );
}

function bindingOf(node: TSESTree.Node): Binding | undefined {
  if (node.type === AST_NODE_TYPES.AssignmentExpression) {
    return { target: node.left, value: node.right, assigned: true };
  }
  return node.type === AST_NODE_TYPES.VariableDeclarator
    ? { target: node.id, value: node.init ?? undefined, assigned: false }
    : undefined;
}

function boundNames(target: TSESTree.Node, visitorKeys: VisitorKeys): Set<string> {
  return target.type === AST_NODE_TYPES.MemberExpression ? new Set() : namesIn(target, visitorKeys);
}

type Fetched = { readonly call: PagedCall; readonly names: ReadonlySet<string> };

function withDerived(
  { call, names }: Fetched,
  bindings: readonly Binding[],
  visitorKeys: VisitorKeys,
): ReadonlySet<string> {
  const derived = bindings
    .filter(({ value }) => value !== undefined && derivesFrom(value, { call, names }, visitorKeys))
    .flatMap(({ target }) => [...boundNames(target, visitorKeys)]);
  return new Set([...names, ...derived]);
}

function resultNames(
  call: PagedCall,
  nodes: readonly TSESTree.Node[],
  visitorKeys: VisitorKeys,
): ReadonlySet<string> {
  const bindings = nodes.map(bindingOf).filter((binding) => binding !== undefined);
  return bindings.reduce<ReadonlySet<string>>(
    (names) => withDerived({ call, names }, bindings, visitorKeys),
    new Set(),
  );
}

function derivesFrom(
  value: TSESTree.Node,
  { call, names }: Fetched,
  visitorKeys: VisitorKeys,
): boolean {
  return contains(value, call) || [...namesIn(value, visitorKeys)].some((name) => names.has(name));
}

function awaits(node: TSESTree.Node, visitorKeys: VisitorKeys): boolean {
  return descendants(node, visitorKeys, isFunction).some(
    (each) => each.type === AST_NODE_TYPES.AwaitExpression,
  );
}

function nodesPerPass(
  call: PagedCall,
  loop: TestedLoop,
  visitorKeys: VisitorKeys,
): TSESTree.Node[] {
  const body = descendants(loop.body, visitorKeys, isFunction);
  const update = 'update' in loop ? (loop.update ?? undefined) : undefined;
  if (update === undefined) {
    return body;
  }
  const results = resultNames(call, body, visitorKeys);
  const fetching = descendants(update, visitorKeys, isFunction)
    .filter(isIdentifierAssignment)
    .filter(({ left, right }) => {
      const names = new Set([...results].filter((name) => name !== left.name));
      return awaits(right, visitorKeys) || derivesFrom(right, { call, names }, visitorKeys);
    });
  return [...body, ...fetching];
}

function loopAssignments(
  nodes: readonly TSESTree.Node[],
  visitorKeys: VisitorKeys,
): Map<string, boolean> {
  const varying = new Map<string, boolean>();
  for (const node of nodes) {
    const binding = bindingOf(node);
    if (
      binding !== undefined &&
      binding.target.type === AST_NODE_TYPES.Identifier &&
      binding.value !== undefined
    ) {
      const { name } = binding.target;
      const sources = [...namesIn(binding.value, visitorKeys)].filter((each) => each !== name);
      const carried = binding.assigned && sources.length > 0;
      varying.set(name, carried || sources.some((each) => varying.get(each) === true));
    }
  }
  return varying;
}

function takesOneItem(call: PagedCall, visitorKeys: VisitorKeys): boolean {
  return argumentsOf(call)
    .flatMap((argument) => descendants(argument, visitorKeys, isFunction))
    .some((node) => node.type === AST_NODE_TYPES.MemberExpression && node.computed);
}

function followsCursor(
  call: PagedCall,
  loop: TestedLoop,
  nodes: readonly TSESTree.Node[],
  visitorKeys: VisitorKeys,
): boolean {
  const inputs = argumentsOf(call).flatMap((argument) => [...namesIn(argument, visitorKeys)]);
  const results = resultNames(call, nodes, visitorKeys);
  return (
    !takesOneItem(call, visitorKeys) &&
    exitsLoop(loop.body, visitorKeys) &&
    nodes.filter(isIdentifierAssignment).some(({ operator, left, right }) => {
      const names = new Set([...results].filter((name) => name !== left.name));
      const read = descendants(right, visitorKeys, isFunction).map(nameOf);
      return (
        operator === '=' &&
        inputs.includes(left.name) &&
        derivesFrom(right, { call, names }, visitorKeys) &&
        [left.name, ...read].some((name) => name !== undefined && CURSOR.test(name))
      );
    })
  );
}

function isPolling(call: TSESTree.Node, loop: TestedLoop): boolean {
  return loop.test !== null && contains(loop.test, call);
}

export function isPagingCall(
  call: PagedCall,
  loop: LoopNode | undefined,
  visitorKeys: VisitorKeys,
): boolean {
  if (isCountingLoop(loop)) {
    return false;
  }
  const inputs = argumentsOf(call).flatMap((argument) => [...namesIn(argument, visitorKeys)]);
  const stepped = steppedNames(loop, visitorKeys);
  const offsets = pageOffsets(call, visitorKeys).flatMap((offset) => [
    ...namesIn(offset, visitorKeys),
  ]);
  if (isPolling(call, loop) || [...inputs, ...offsets].some((name) => stepped.has(name))) {
    return true;
  }
  const nodes = nodesPerPass(call, loop, visitorKeys);
  if (followsCursor(call, loop, nodes, visitorKeys)) {
    return true;
  }
  if (!isPagingLoop(loop, nodes, visitorKeys)) {
    return false;
  }
  const varying = loopAssignments(nodes, visitorKeys);
  const changing = inputs.filter((name) => varying.has(name));
  const carried = changing.some((name) => varying.get(name));
  return isOpenLoop(loop) ? carried : changing.length === 0 || carried;
}
