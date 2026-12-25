import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { identifierName } from '../../typed/node-views.mts';
import { chainOf } from '../../../../../../../shared/traversal.mts';
import { calleeName, isFunction, literalValue } from '../../typed/syntax-views.mts';
import { isReference } from '../repeats/loop-names.mts';
import { descendants, type VisitorKeys } from '../shapes/loop-shapes.mts';

export type Attempt = { readonly call: TSESTree.Node; readonly names: ReadonlySet<string> };
export const SUCCESS = 'success';
export const FAILURE = 'failure';
export const NOTHING = 'nothing';
type Outcome = typeof SUCCESS | typeof FAILURE | typeof NOTHING;

const ERROR = /(?:^e|E)rr(?:ors?)?(?![a-z])|^ex?$|[Ff]ail/u;
const EMPTY = new Set<unknown>([0, false, '']);
const EQUAL = new Set(['==', '===']);
const UNEQUAL = new Set(['!=', '!==']);

function memberAbove(node: TSESTree.Node): TSESTree.Node | undefined {
  const { parent } = node;
  return parent?.type === AST_NODE_TYPES.MemberExpression && parent.object === node
    ? parent
    : undefined;
}

export function readsError(read: TSESTree.Node): boolean {
  return chainOf<TSESTree.Node>(read, memberAbove).some((link) => ERROR.test(calleeName(link)));
}

function isEmpty(node: TSESTree.Node): boolean {
  const isNull = node.type === AST_NODE_TYPES.Literal && node.raw === 'null';
  return isNull || identifierName(node) === 'undefined' || EMPTY.has(literalValue(node));
}

function comparesAway(
  { operator, left, right }: TSESTree.BinaryExpression,
  link: TSESTree.Node,
): boolean {
  const other = right === link ? left : right;
  const isValue = other.type === AST_NODE_TYPES.Literal && !isEmpty(other);
  return (EQUAL.has(operator) && isEmpty(other)) || (UNEQUAL.has(operator) && isValue);
}

function turnsOver(link: TSESTree.Node): boolean {
  const { parent } = link;
  return (
    (parent?.type === AST_NODE_TYPES.UnaryExpression && parent.operator === '!') ||
    (parent?.type === AST_NODE_TYPES.BinaryExpression && comparesAway(parent, link))
  );
}

function isNegated(read: TSESTree.Node, test: TSESTree.Node): boolean {
  const links = chainOf<TSESTree.Node>(read, (link) => (link === test ? undefined : link.parent));
  return links.filter((link) => link !== test && turnsOver(link)).length % 2 === 1;
}

export function readsOf(
  nodes: readonly TSESTree.Node[],
  { call, names }: Attempt,
): readonly TSESTree.Node[] {
  return nodes.filter((node) => node === call || (isReference(node) && names.has(node.name)));
}

export function outcomeOf(
  test: TSESTree.Node,
  attempt: Attempt,
  visitorKeys: VisitorKeys,
): Outcome | undefined {
  const reads = readsOf(descendants(test, visitorKeys, isFunction), attempt);
  if (reads.length === 0) {
    return undefined;
  }
  const errors = reads.filter(readsError);
  if (errors.length > 0) {
    return errors.every((read) => isNegated(read, test)) ? SUCCESS : FAILURE;
  }
  return reads.every((read) => isNegated(read, test)) ? NOTHING : SUCCESS;
}
