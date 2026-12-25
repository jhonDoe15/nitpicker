import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import {
  findVariable,
  resolveConstant,
  type SourceContext,
} from '../../analysis/constant-resolution.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { endsIn } from '../../transactions/exclusive-branches.mts';

export type Counter = TSESLint.Scope.Variable;
type Place = { readonly parent: TSESTree.Node; readonly child: TSESTree.Node };
type Claim = { readonly test: TSESTree.Node; readonly holds: boolean };

const MAX_DEPTH = 500;
const MIRRORED: Readonly<Record<string, string>> = { '>': '<', '>=': '<=', '<': '>', '<=': '>=' };
const TRUE_PAST = new Set(['>', '>=', '!==', '!=']);
const FALSE_PAST = new Set(['<', '<=', '===', '==']);
const LEAVING = new Set<string>([
  AST_NODE_TYPES.ReturnStatement,
  AST_NODE_TYPES.ThrowStatement,
  AST_NODE_TYPES.ContinueStatement,
  AST_NODE_TYPES.BreakStatement,
]);

function wholeNumber(context: SourceContext, node: TSESTree.Node): number | undefined {
  const value = resolveConstant(context, node);
  return value.type === AST_NODE_TYPES.Literal && Number.isInteger(value.value)
    ? Number(value.value)
    : undefined;
}

function isCounter(context: SourceContext, node: TSESTree.Node, counter: Counter): boolean {
  return (
    node.type === AST_NODE_TYPES.Identifier && findVariable(context, node, node.name) === counter
  );
}

function addedTo(
  context: SourceContext,
  { left, right }: TSESTree.BinaryExpression,
  counter: Counter,
): number | undefined {
  if (isCounter(context, left, counter)) {
    return wholeNumber(context, right);
  }
  return isCounter(context, right, counter) ? wholeNumber(context, left) : undefined;
}

export function stepFrom(
  context: SourceContext,
  node: TSESTree.Node,
  counter: Counter,
): number | undefined {
  if (isCounter(context, node, counter)) {
    return 0;
  }
  const isSum = node.type === AST_NODE_TYPES.BinaryExpression && node.operator === '+';
  const step = isSum ? addedTo(context, node, counter) : undefined;
  return step !== undefined && step > 0 ? step : undefined;
}

function comparesPast(context: SourceContext, { test, holds }: Claim, counter: Counter): boolean {
  if (test.type !== AST_NODE_TYPES.BinaryExpression) {
    return false;
  }
  const { left, right, operator } = test;
  const sides = [
    { value: left, limit: right, order: operator },
    { value: right, limit: left, order: MIRRORED[operator] ?? operator },
  ];
  return sides.some(
    ({ value, limit, order }) =>
      (holds ? TRUE_PAST : FALSE_PAST).has(order) &&
      stepFrom(context, value, counter) !== undefined &&
      (wholeNumber(context, limit) ?? Infinity) <= MAX_DEPTH,
  );
}

function partsOf({ test, holds }: Claim): Claim[] {
  if (test.type === AST_NODE_TYPES.UnaryExpression && test.operator === '!') {
    return [{ test: test.argument, holds: !holds }];
  }
  return test.type === AST_NODE_TYPES.LogicalExpression && test.operator === (holds ? '||' : '&&')
    ? [
        { test: test.left, holds },
        { test: test.right, holds },
      ]
    : [];
}

function isSettledPast(context: SourceContext, claim: Claim, counter: Counter): boolean {
  const claims = [claim];
  for (const current of claims) {
    if (comparesPast(context, current, counter)) {
      return true;
    }
    appendAll(claims, partsOf(current));
  }
  return false;
}

function claimsBefore(statements: readonly TSESTree.Node[], child: TSESTree.Node): Claim[] {
  return statements
    .slice(0, statements.indexOf(child))
    .flatMap((statement) =>
      statement.type === AST_NODE_TYPES.IfStatement && endsIn(statement.consequent, LEAVING)
        ? [{ test: statement.test, holds: true }]
        : [],
    );
}

function claimsOfArm(
  { test, alternate }: TSESTree.IfStatement | TSESTree.ConditionalExpression,
  child: TSESTree.Node,
): Claim[] {
  return child === test ? [] : [{ test, holds: child === alternate }];
}

function claimsOfOperand(
  { left, right, operator }: TSESTree.LogicalExpression,
  child: TSESTree.Node,
): Claim[] {
  return child === right && operator !== '??' ? [{ test: left, holds: operator === '||' }] : [];
}

function claimsAt({ parent, child }: Place): Claim[] {
  if (
    parent.type === AST_NODE_TYPES.IfStatement ||
    parent.type === AST_NODE_TYPES.ConditionalExpression
  ) {
    return claimsOfArm(parent, child);
  }
  if (parent.type === AST_NODE_TYPES.LogicalExpression) {
    return claimsOfOperand(parent, child);
  }
  if (parent.type === AST_NODE_TYPES.BlockStatement) {
    return claimsBefore(parent.body, child);
  }
  return parent.type === AST_NODE_TYPES.SwitchCase ? claimsBefore(parent.consequent, child) : [];
}

export function stopsAtLimit(
  context: SourceContext,
  { call, source }: { readonly call: TSESTree.Node; readonly source: TSESTree.Node },
  counter: Counter,
): boolean {
  const ancestors = ancestorsOf(call);
  const inside = [call, ...ancestors.slice(0, ancestors.indexOf(source))];
  return inside
    .flatMap((child, index) => {
      const parent = inside[index + 1];
      return parent === undefined ? [] : claimsAt({ parent, child });
    })
    .some((claim) => isSettledPast(context, claim, counter));
}
