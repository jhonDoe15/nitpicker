import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { blockTail, type SourceCode } from '../../../typed/node-views.mts';
import { chainOf } from '../../../../../../../../shared/traversal.mts';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';
import { unwrapExpression, type FunctionNode } from '../../scope/close-scopes.mts';
import { entryAsked, type FunctionReads } from './entries/function-reads.mts';
import { isNothing, valueOf } from './entries/values.mts';

export type Lookup = {
  readonly reads: FunctionReads;
  readonly sourceCode: SourceCode;
  readonly fn: FunctionNode;
  readonly entry: string;
};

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

function isRead({ reads, sourceCode, entry }: Lookup, node: TSESTree.Node): boolean {
  const value = valueOf(node);
  return value.type === AST_NODE_TYPES.Identifier
    ? reads.names.get(entry)?.has(value.name) === true
    : entryAsked(sourceCode, value, 'get') === entry;
}

function comparesRead(lookup: Lookup, { left, right }: TSESTree.BinaryExpression): boolean {
  return (isRead(lookup, left) && isNothing(right)) || (isRead(lookup, right) && isNothing(left));
}

function negated(test: TSESTree.Node): TSESTree.Node | undefined {
  return test.type === AST_NODE_TYPES.UnaryExpression && test.operator === '!'
    ? unwrapExpression(test.argument)
    : undefined;
}

function statedPresence(lookup: Lookup, test: TSESTree.Node): Presence {
  if (test.type === AST_NODE_TYPES.BinaryExpression) {
    return comparesRead(lookup, test) ? COMPARED.get(test.operator) : undefined;
  }
  return isRead(lookup, test) || entryAsked(lookup.sourceCode, test, 'has') === lookup.entry
    ? PRESENT
    : undefined;
}

function opposite(presence: Presence): Presence {
  return presence && (presence === PRESENT ? ABSENT : PRESENT);
}

function presenceIn(lookup: Lookup, written: TSESTree.Node): Presence {
  const [test = written, ...negations] = chainOf(unwrapExpression(written), negated).toReversed();
  const stated = statedPresence(lookup, test);
  return negations.length % 2 === 0 ? stated : opposite(stated);
}

function leavesOnHit(lookup: Lookup, statement: TSESTree.Node): boolean {
  return (
    statement.type === AST_NODE_TYPES.IfStatement &&
    presenceIn(lookup, statement.test) === PRESENT &&
    EXITS.has(blockTail(statement.consequent)?.type)
  );
}

function logicalMiss(lookup: Lookup, node: TSESTree.LogicalExpression): boolean {
  return presenceIn(lookup, node.left) === (node.operator === '&&' ? ABSENT : PRESENT);
}

function followsHitExit(
  lookup: Lookup,
  block: TSESTree.BlockStatement,
  inner: TSESTree.Node,
): boolean {
  const before = block.body.slice(
    0,
    block.body.findIndex((statement) => statement === inner),
  );
  return before.some((statement) => leavesOnHit(lookup, statement));
}

function isMissArm(
  lookup: Lookup,
  { test, consequent }: TSESTree.IfStatement | TSESTree.ConditionalExpression,
  inner: TSESTree.Node,
): boolean {
  return test !== inner && presenceIn(lookup, test) === (consequent === inner ? ABSENT : PRESENT);
}

function isMissStep(lookup: Lookup, holder: TSESTree.Node, inner: TSESTree.Node): boolean {
  if (
    holder.type === AST_NODE_TYPES.IfStatement ||
    holder.type === AST_NODE_TYPES.ConditionalExpression
  ) {
    return isMissArm(lookup, holder, inner);
  }
  return holder.type === AST_NODE_TYPES.LogicalExpression
    ? holder.right === inner && logicalMiss(lookup, holder)
    : holder.type === AST_NODE_TYPES.BlockStatement && followsHitExit(lookup, holder, inner);
}

function isStoredOnMiss(lookup: Lookup, call: TSESTree.Node): boolean {
  const around = ancestorsOf(call);
  const inside = [call, ...around.slice(0, around.indexOf(lookup.fn))];
  return inside.slice(1).some((holder, index) => {
    const inner = inside[index];
    return inner !== undefined && isMissStep(lookup, holder, inner);
  });
}

function servesHits({ reads, entry }: Lookup): boolean {
  return (
    reads.servedEntries.has(entry) ||
    [...(reads.names.get(entry) ?? [])].some((name) => reads.servedNames.has(name))
  );
}

export function isStoredOnceAndServed(lookup: Lookup, call: TSESTree.Node): boolean {
  const { reads, entry } = lookup;
  const names = [...(reads.names.get(entry) ?? [])];
  return (
    reads.asked.has(entry) &&
    !names.some((name) => (reads.retriedFrom.get(name) ?? Infinity) < call.range[0]) &&
    isStoredOnMiss(lookup, call) &&
    servesHits(lookup)
  );
}
