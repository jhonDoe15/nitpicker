import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberName } from '../../../collections/costly-forms/repeated-runs.mts';
import type { SourceCode } from '../../../typed/node-views.mts';
import { variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import { unwrapped } from '../../../typed/syntax-views.mts';
import { factsAt, FALSY, type Fact } from './known-facts.mts';
import { mayChange, type Variable } from './unchanged-lists.mts';

type Pair = readonly [TSESTree.Node, TSESTree.Node];

const EMPTY = new Set(['=== 0', '<= 0', '< 1']);
const TURNED = new Map<string | undefined, string>([
  ['===', '==='],
  ['<=', '>='],
]);
const EMPTY_FROM_RIGHT = new Set(['0 ===', '0 >=', '1 >']);

export function listNamed(sourceCode: SourceCode, node: TSESTree.Node): Variable | undefined {
  const name = unwrapped(node);
  return name.type === AST_NODE_TYPES.Identifier ? variableNamed(sourceCode, name) : undefined;
}

function measured(sourceCode: SourceCode, side: TSESTree.Node | undefined): Variable | undefined {
  const value = side && unwrapped(side);
  return value?.type === AST_NODE_TYPES.MemberExpression && memberName(value) === 'length'
    ? listNamed(sourceCode, value.object)
    : undefined;
}

export function isKnownEmpty(sourceCode: SourceCode, fact: Fact, list: Variable): boolean {
  const { left, operator, right } = fact;
  if (right === undefined) {
    return operator === FALSY && measured(sourceCode, left) === list;
  }
  return (
    (EMPTY.has(`${String(operator)} ${sourceCode.getText(right)}`) &&
      measured(sourceCode, left) === list) ||
    (EMPTY_FROM_RIGHT.has(`${sourceCode.getText(left)} ${String(operator)}`) &&
      measured(sourceCode, right) === list)
  );
}

function comparisonOf(
  sourceCode: SourceCode,
  { left, operator, right }: Fact,
  [first, second]: readonly [Variable, Variable],
): string | undefined {
  const sides = [measured(sourceCode, left), measured(sourceCode, right)];
  if (sides[0] === first && sides[1] === second) {
    return operator;
  }
  return sides[0] === second && sides[1] === first ? TURNED.get(operator) : undefined;
}

export function lengthsMatch(
  sourceCode: SourceCode,
  { pair, matching }: { readonly pair: Pair; readonly matching: ReadonlySet<string> },
  at: TSESTree.Node,
): boolean {
  const [left, right] = pair.map((side) => listNamed(sourceCode, side));
  if (left === undefined || right === undefined) {
    return false;
  }
  return factsAt(sourceCode, at).some(
    (fact) =>
      matching.has(comparisonOf(sourceCode, fact, [left, right]) ?? '') &&
      !mayChange([left, right], fact.since),
  );
}
