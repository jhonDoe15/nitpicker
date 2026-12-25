import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  ancestorsOf,
  blockTail,
  chainOf,
  depthFirst,
  nameOf,
  staticMethod,
  type SourceCode,
} from '../../../typed/node-views.mts';
import { unwrapExpression, type FunctionNode } from '../../scope/close-scopes.mts';
import { ownNodes, returnedFrom } from './makers.mts';

export type AskedEntries = WeakMap<FunctionNode, ReadonlySet<string>>;
export type Lookup = {
  readonly asked: AskedEntries;
  readonly sourceCode: SourceCode;
  readonly fn: FunctionNode;
  readonly map: string;
  readonly key: string;
};
type Reads = Lookup & { readonly names: ReadonlySet<string | undefined> };

const PRESENT = 'present';
const ABSENT = 'absent';
type Presence = typeof PRESENT | typeof ABSENT | undefined;
const COMPARED = new Map<string, Presence>([
  ['!==', PRESENT],
  ['!=', PRESENT],
  ['===', ABSENT],
  ['==', ABSENT],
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

function negated(test: TSESTree.Node): TSESTree.Node | undefined {
  return test.type === AST_NODE_TYPES.UnaryExpression && test.operator === '!'
    ? unwrapExpression(test.argument)
    : undefined;
}

function statedPresence(reads: Reads, test: TSESTree.Node): Presence {
  if (test.type === AST_NODE_TYPES.BinaryExpression) {
    return comparesRead(reads, test) ? COMPARED.get(test.operator) : undefined;
  }
  return isRead(reads, test) || asks(reads, test, 'has') ? PRESENT : undefined;
}

function opposite(presence: Presence): Presence {
  return presence && (presence === PRESENT ? ABSENT : PRESENT);
}

function presenceIn(reads: Reads, written: TSESTree.Node): Presence {
  const [test = written, ...negations] = chainOf(unwrapExpression(written), negated).toReversed();
  const stated = statedPresence(reads, test);
  return negations.length % 2 === 0 ? stated : opposite(stated);
}

function leavesOnHit(reads: Reads, statement: TSESTree.Node): boolean {
  return (
    statement.type === AST_NODE_TYPES.IfStatement &&
    presenceIn(reads, statement.test) === PRESENT &&
    EXITS.has(blockTail(statement.consequent)?.type)
  );
}

function logicalMiss(reads: Reads, node: TSESTree.LogicalExpression): boolean {
  return presenceIn(reads, node.left) === (node.operator === '&&' ? ABSENT : PRESENT);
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
  return test !== inner && presenceIn(reads, test) === (consequent === inner ? ABSENT : PRESENT);
}

function isMissStep(reads: Reads, holder: TSESTree.Node, inner: TSESTree.Node): boolean {
  if (
    holder.type === AST_NODE_TYPES.IfStatement ||
    holder.type === AST_NODE_TYPES.ConditionalExpression
  ) {
    return isMissArm(reads, holder, inner);
  }
  return holder.type === AST_NODE_TYPES.LogicalExpression
    ? holder.right === inner && logicalMiss(reads, holder)
    : holder.type === AST_NODE_TYPES.BlockStatement && followsHitExit(reads, holder, inner);
}

function isStoredOnMiss(reads: Reads, call: TSESTree.Node): boolean {
  const around = ancestorsOf(call);
  const inside = [call, ...around.slice(0, around.indexOf(reads.fn))];
  return inside.slice(1).some((holder, index) => {
    const inner = inside[index];
    return inner !== undefined && isMissStep(reads, holder, inner);
  });
}

function servedParts(written: TSESTree.Node): TSESTree.Node[] {
  const value = valueOf(written);
  if (value.type === AST_NODE_TYPES.LogicalExpression) {
    return [value.left, value.right];
  }
  if (value.type === AST_NODE_TYPES.ConditionalExpression) {
    return [value.consequent, value.alternate];
  }
  const called = value.type === AST_NODE_TYPES.CallExpression ? staticMethod(value) : undefined;
  return called?.name === 'then' ? [called.receiver] : [];
}

function isServed(reads: Reads, value: TSESTree.Node): boolean {
  return [...depthFirst(value, servedParts)].some((part) => isRead(reads, part));
}

function servesHits(reads: Reads): boolean {
  const awaited = ownNodes(reads.fn.body).flatMap((node) =>
    node.type === AST_NODE_TYPES.AwaitExpression ? [node.argument] : [],
  );
  return [...returnedFrom(reads.fn), ...awaited].some((value) => isServed(reads, value));
}

function entryName(map: string, key: string): string {
  return JSON.stringify([map, key]);
}

function writtenEntry(sourceCode: SourceCode, node: TSESTree.Node): string[] {
  const called = node.type === AST_NODE_TYPES.CallExpression ? staticMethod(node) : undefined;
  const key = node.type === AST_NODE_TYPES.CallExpression ? node.arguments[0] : undefined;
  return key !== undefined && (called?.name === 'get' || called?.name === 'has')
    ? [
        entryName(
          sourceCode.getText(unwrapExpression(called.receiver)),
          sourceCode.getText(unwrapExpression(key)),
        ),
      ]
    : [];
}

function entriesAskedIn({ sourceCode, fn, asked }: Lookup): ReadonlySet<string> {
  const known = asked.get(fn);
  if (known !== undefined) {
    return known;
  }
  const entries = new Set(ownNodes(fn.body).flatMap((node) => writtenEntry(sourceCode, node)));
  asked.set(fn, entries);
  return entries;
}

export function isStoredOnceAndServed(lookup: Lookup, call: TSESTree.Node): boolean {
  if (!entriesAskedIn(lookup).has(entryName(lookup.map, lookup.key))) {
    return false;
  }
  const reads = { ...lookup, names: readNames(lookup) };
  return isStoredOnMiss(reads, call) && servesHits(reads);
}
