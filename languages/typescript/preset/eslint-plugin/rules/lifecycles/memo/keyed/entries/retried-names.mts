import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, staticMethod } from '../../../../typed/node-views.mts';
import { ancestorsOf } from '../../../../analysis/ancestry/ancestry.mts';
import { unwrapExpression, type FunctionNode } from '../../../scope/close-scopes.mts';
import { ownNodes } from '../makers.mts';
import { isNothing, valueOf } from './values.mts';

const PLAIN = new Set<string>([AST_NODE_TYPES.BlockStatement, AST_NODE_TYPES.ExpressionStatement]);

type Retry = { readonly name: string; readonly fn: FunctionNode };

function isCaught(written: TSESTree.Node, name: string): boolean {
  const value = valueOf(written);
  const called = value.type === AST_NODE_TYPES.CallExpression ? staticMethod(value) : undefined;
  return called?.name === 'catch' && nameOf(called.receiver) === name;
}

function isOutcome(node: TSESTree.Node, { name, fn }: Retry): boolean {
  const outcome = nameOf(unwrapExpression(node));
  return (
    isCaught(node, name) ||
    (outcome !== undefined &&
      ownNodes(fn.body).some(
        (each) =>
          each.type === AST_NODE_TYPES.VariableDeclarator &&
          nameOf(each.id) === outcome &&
          each.init !== null &&
          isCaught(each.init, name),
      ))
  );
}

function asksForFailure(written: TSESTree.Node, retry: Retry): boolean {
  const test = unwrapExpression(written);
  if (test.type === AST_NODE_TYPES.UnaryExpression) {
    return test.operator === '!' && isOutcome(test.argument, retry);
  }
  return (
    test.type === AST_NODE_TYPES.BinaryExpression &&
    /^={2,3}$/u.test(test.operator) &&
    isNothing(test.right) &&
    isOutcome(test.left, retry)
  );
}

function isOnFailure(written: TSESTree.Node, retry: Retry): boolean {
  const test = unwrapExpression(written);
  return test.type === AST_NODE_TYPES.LogicalExpression && test.operator === '||'
    ? [test.left, test.right].some((side) => asksForFailure(side, retry))
    : asksForFailure(test, retry);
}

function isStraight(steps: readonly TSESTree.Node[]): boolean {
  return steps.every((step) =>
    step.type === AST_NODE_TYPES.IfStatement
      ? steps.includes(step.consequent)
      : PLAIN.has(step.type),
  );
}

export function retriedName(node: TSESTree.Node, fn: FunctionNode): string | undefined {
  if (node.type !== AST_NODE_TYPES.AssignmentExpression || !isNothing(node.right)) {
    return undefined;
  }
  const name = nameOf(node.left);
  const around = ancestorsOf(node);
  const steps = around.slice(0, around.indexOf(fn));
  const [nearest, ...outer] = steps.filter((each) => each.type === AST_NODE_TYPES.IfStatement);
  return name !== undefined &&
    nearest !== undefined &&
    isStraight(steps) &&
    isOnFailure(nearest.test, { name, fn }) &&
    outer.every(({ test }) => nameOf(unwrapExpression(test)) === name)
    ? name
    : undefined;
}
