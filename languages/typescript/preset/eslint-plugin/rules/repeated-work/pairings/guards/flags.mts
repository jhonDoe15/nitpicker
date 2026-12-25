import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isNode, type SourceCode } from '../../../typed/node-views.mts';
import { FALSY, TRUTHY, type Fact } from './known-facts.mts';
import { listNamed } from './list-lengths.mts';
import type { Variable } from './unchanged-lists.mts';

const OPPOSITES = new Map([
  ['false', 'true'],
  ['true', 'false'],
]);

function flagText(node: unknown): string | undefined {
  return isNode(node) && node.type === AST_NODE_TYPES.Literal && typeof node.value === 'boolean'
    ? node.raw
    : undefined;
}

function startOf({ defs }: Variable): string | undefined {
  const [definition] = defs;
  return definition?.node.type === AST_NODE_TYPES.VariableDeclarator
    ? flagText(definition.node.init)
    : undefined;
}

export function clearFlagOf(
  sourceCode: SourceCode,
  assignment: TSESTree.Node,
): ((fact: Fact) => boolean) | undefined {
  if (assignment.type !== AST_NODE_TYPES.AssignmentExpression || assignment.operator !== '=') {
    return undefined;
  }
  const flag = listNamed(sourceCode, assignment.left);
  const start = flag && startOf(flag);
  if (flag === undefined || start === undefined) {
    return undefined;
  }
  const isOnlyRaised = flag.references
    .filter((reference) => reference.isWrite() && reference.init !== true)
    .every(({ writeExpr }) => flagText(writeExpr) === OPPOSITES.get(start));
  return ({ left, operator, right }) =>
    isOnlyRaised &&
    listNamed(sourceCode, left) === flag &&
    (right === undefined
      ? operator === (start === 'true' ? TRUTHY : FALSY)
      : operator === '===' && flagText(right) === start);
}
