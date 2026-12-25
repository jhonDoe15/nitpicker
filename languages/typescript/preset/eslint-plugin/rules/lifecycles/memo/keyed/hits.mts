import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  ancestorsOf,
  blockTail,
  nameOf,
  staticMethod,
  type SourceCode,
} from '../../../typed/node-views.mts';
import { unwrapExpression, type FunctionNode } from '../../scope/close-scopes.mts';
import { ownNodes, returnedFrom } from './makers.mts';

export type Lookup = {
  readonly sourceCode: SourceCode;
  readonly fn: FunctionNode;
  readonly map: string;
  readonly key: string;
};
type Reads = Lookup & { readonly names: ReadonlySet<string | undefined> };
type Presence = 'present' | 'absent' | undefined;

const OPPOSITE = { present: 'absent', absent: 'present' } as const;
const COMPARED = new Map<string, Presence>([
  ['!==', 'present'],
  ['!=', 'present'],
  ['===', 'absent'],
  ['==', 'absent'],
]);
const EXITS = new Set<string | undefined>([
  AST_NODE_TYPES.ReturnStatement,
  AST_NODE_TYPES.ThrowStatement,
]);

function asks(lookup: Lookup, node: TSESTree.Node, method: string): boolean {
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const called = staticMethod(node);
  const [key] = node.arguments;
  return (
    called?.name === method &&
    key !== undefined &&
    lookup.sourceCode.getText(unwrapExpression(called.receiver)) === lookup.map &&
    lookup.sourceCode.getText(unwrapExpression(key)) === lookup.key
  );
}

function valueOf(node: TSESTree.Node): TSESTree.Node {
  const inner = unwrapExpression(node);
  return inner.type === AST_NODE_TYPES.AwaitExpression ? unwrapExpression(inner.argument) : inner;
}

function readNames(lookup: Lookup): Set<string | undefined> {
  const names = ownNodes(lookup.fn.body).flatMap((node) => {
    if (node.type === AST_NODE_TYPES.VariableDeclarator && node.init !== null) {
      return asks(lookup, valueOf(node.init), 'get') ? [nameOf(node.id)] : [];
    }
    return node.type === AST_NODE_TYPES.AssignmentExpression &&
      asks(lookup, valueOf(node.right), 'get')
      ? [nameOf(node.left)]
      : [];
  });
  return new Set(names.filter((name) => name !== undefined));
}

function isRead(reads: Reads, node: TSESTree.Node): boolean {
  const value = valueOf(node);
  return value.type === AST_NODE_TYPES.Identifier
    ? reads.names.has(value.name)
    : asks(reads, value, 'get');
}

function isNothing(node: TSESTree.Node): boolean {
  return (
    (node.type === AST_NODE_TYPES.Identifier && node.name === 'undefined') ||
    (node.type === AST_NODE_TYPES.Literal && node.value === null) ||
    (node.type === AST_NODE_TYPES.UnaryExpression && node.operator === 'void')
  );
}

function comparesRead(reads: Reads, { left, right }: TSESTree.BinaryExpression): boolean {
  return (isRead(reads, left) && isNothing(right)) || (isRead(reads, right) && isNothing(left));
}

function presenceIn(reads: Reads, written: TSESTree.Node): Presence {
  const test = unwrapExpression(written);
  if (test.type === AST_NODE_TYPES.UnaryExpression && test.operator === '!') {
    const inner = presenceIn(reads, test.argument);
    return inner && OPPOSITE[inner];
  }
  if (test.type === AST_NODE_TYPES.BinaryExpression) {
    return comparesRead(reads, test) ? COMPARED.get(test.operator) : undefined;
  }
  return isRead(reads, test) || asks(reads, test, 'has') ? 'present' : undefined;
}

function leavesOnHit(reads: Reads, statement: TSESTree.Node): boolean {
  return (
    statement.type === AST_NODE_TYPES.IfStatement &&
    presenceIn(reads, statement.test) === 'present' &&
    EXITS.has(blockTail(statement.consequent)?.type)
  );
}

function logicalMiss(reads: Reads, node: TSESTree.LogicalExpression): boolean {
  return presenceIn(reads, node.left) === (node.operator === '&&' ? 'absent' : 'present');
}

function followsHitExit(
  reads: Reads,
  block: TSESTree.BlockStatement,
  inner: TSESTree.Node,
): boolean {
  const before = block.body.slice(
    0,
    block.body.findIndex((statement) => statement === inner),
  );
  return before.some((statement) => leavesOnHit(reads, statement));
}

function isMissArm(
  reads: Reads,
  { test, consequent }: TSESTree.IfStatement | TSESTree.ConditionalExpression,
  inner: TSESTree.Node,
): boolean {
  return (
    test !== inner && presenceIn(reads, test) === (consequent === inner ? 'absent' : 'present')
  );
}

function isMissStep(reads: Reads, holder: TSESTree.Node, inner: TSESTree.Node): boolean {
  switch (holder.type) {
    case AST_NODE_TYPES.IfStatement:
    case AST_NODE_TYPES.ConditionalExpression:
      return isMissArm(reads, holder, inner);
    case AST_NODE_TYPES.LogicalExpression:
      return holder.right === inner && logicalMiss(reads, holder);
    case AST_NODE_TYPES.BlockStatement:
      return followsHitExit(reads, holder, inner);
    default:
      return false;
  }
}

function isStoredOnMiss(reads: Reads, call: TSESTree.Node): boolean {
  const around = ancestorsOf(call);
  const inside = [call, ...around.slice(0, around.indexOf(reads.fn))];
  return inside.slice(1).some((holder, index) => {
    const inner = inside[index];
    return inner !== undefined && isMissStep(reads, holder, inner);
  });
}

function servedParts(value: TSESTree.Node): TSESTree.Node[] {
  switch (value.type) {
    case AST_NODE_TYPES.LogicalExpression:
      return [value.left, value.right];
    case AST_NODE_TYPES.ConditionalExpression:
      return [value.consequent, value.alternate];
    case AST_NODE_TYPES.CallExpression: {
      const called = staticMethod(value);
      return called?.name === 'then' ? [called.receiver] : [];
    }
    default:
      return [];
  }
}

function isServed(reads: Reads, value: TSESTree.Node): boolean {
  const inner = valueOf(value);
  return isRead(reads, inner) || servedParts(inner).some((part) => isServed(reads, part));
}

function servesHits(reads: Reads): boolean {
  const awaited = ownNodes(reads.fn.body).flatMap((node) =>
    node.type === AST_NODE_TYPES.AwaitExpression ? [node.argument] : [],
  );
  return [...returnedFrom(reads.fn), ...awaited].some((value) => isServed(reads, value));
}

const askedEntries = new WeakMap<FunctionNode, ReadonlySet<string>>();

function entryName(map: string, key: string): string {
  return JSON.stringify([map, key]);
}

function entriesAskedIn({ sourceCode, fn }: Lookup): ReadonlySet<string> {
  const known = askedEntries.get(fn);
  if (known !== undefined) {
    return known;
  }
  const written = (node: TSESTree.Node) => sourceCode.getText(unwrapExpression(node));
  const asked = ownNodes(fn.body).flatMap((node) => {
    const called = node.type === AST_NODE_TYPES.CallExpression ? staticMethod(node) : undefined;
    const key = node.type === AST_NODE_TYPES.CallExpression ? node.arguments[0] : undefined;
    return key !== undefined && (called?.name === 'get' || called?.name === 'has')
      ? [entryName(written(called.receiver), written(key))]
      : [];
  });
  const entries = new Set(asked);
  askedEntries.set(fn, entries);
  return entries;
}

export function isStoredOnceAndServed(lookup: Lookup, call: TSESTree.Node): boolean {
  if (!entriesAskedIn(lookup).has(entryName(lookup.map, lookup.key))) {
    return false;
  }
  const reads = { ...lookup, names: readNames(lookup) };
  return isStoredOnMiss(reads, call) && servesHits(reads);
}
