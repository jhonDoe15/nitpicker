import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import {
  findVariable,
  resolveConstant,
  type SourceContext,
} from '../../analysis/constant-resolution.mts';
import { ancestorsOf } from '../../typed/node-views.mts';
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

export function stepFrom(
  context: SourceContext,
  node: TSESTree.Node,
  counter: Counter,
): number | undefined {
  if (isCounter(context, node, counter)) {
    return 0;
  }
  if (node.type !== AST_NODE_TYPES.BinaryExpression || node.operator !== '+') {
    return undefined;
  }
  const { left, right } = node;
  const step = isCounter(context, left, counter) ? right : left;
  const by = isCounter(context, step === right ? left : right, counter)
    ? wholeNumber(context, step)
    : undefined;
  return by !== undefined && by > 0 ? by : undefined;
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

function claimsAt({ parent, child }: Place): Claim[] {
  if (
    parent.type === AST_NODE_TYPES.IfStatement ||
    parent.type === AST_NODE_TYPES.ConditionalExpression
  ) {
    return child === parent.test ? [] : [{ test: parent.test, holds: child === parent.alternate }];
  }
  if (parent.type === AST_NODE_TYPES.LogicalExpression) {
    return child === parent.right && parent.operator !== '??'
      ? [{ test: parent.left, holds: parent.operator === '||' }]
      : [];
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
