import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { identifierName } from '../../../typed/node-views.mts';
import { literalValue } from '../../../typed/syntax-views.mts';
import { chainArguments, type Call } from '../../builders/chain-execution.mts';
import { isArithmeticSelfUpdate, isCounterStep } from '../../paging-calls.mts';
import { declaredBindings, takesPicked } from '../../repeats/picked-items.mts';
import {
  isIdentifierAssignment,
  type TestedLoop,
  type VisitorKeys,
} from '../../shapes/loop-shapes.mts';

export type Pass = {
  readonly loop: TestedLoop;
  readonly nodes: readonly TSESTree.Node[];
  readonly visitorKeys: VisitorKeys;
};

function raisedName(node: TSESTree.Node): string | undefined {
  if (node.type === AST_NODE_TYPES.UpdateExpression) {
    return node.operator === '++' ? identifierName(node.argument) : undefined;
  }
  if (!(isIdentifierAssignment(node) && isArithmeticSelfUpdate(node) && isCounterStep(node))) {
    return undefined;
  }
  const raises =
    node.right.type === AST_NODE_TYPES.BinaryExpression
      ? node.right.operator === '+'
      : node.operator === '+=';
  return raises ? node.left.name : undefined;
}

export function declaredValue(node: TSESTree.Node, { nodes }: Pass): TSESTree.Node {
  const name = identifierName(node);
  const declarator = nodes
    .filter((each) => each.type === AST_NODE_TYPES.VariableDeclarator)
    .find(({ id }) => name !== undefined && identifierName(id) === name);
  return declarator?.init ?? node;
}

export function isPageNumber(node: TSESTree.Node, counters: ReadonlySet<string>): boolean {
  const shifted =
    node.type === AST_NODE_TYPES.BinaryExpression &&
    ['+', '-'].includes(node.operator) &&
    typeof literalValue(node.right) === 'number';
  return counters.has(identifierName(shifted ? node.left : node) ?? '');
}

export function countersOf({ nodes, loop }: Pass): ReadonlySet<string> {
  const update = 'update' in loop ? (loop.update ?? undefined) : undefined;
  return new Set(
    [...nodes, ...(update === undefined ? [] : [update])]
      .map(raisedName)
      .filter((name) => name !== undefined),
  );
}

export function picksByNumber(call: Call, pass: Pass, advanced: ReadonlySet<string>): boolean {
  const counters = new Set([...countersOf(pass), ...advanced]);
  return takesPicked(chainArguments(call), declaredBindings(pass.nodes), {
    picks: (node) =>
      node.type === AST_NODE_TYPES.MemberExpression &&
      node.computed &&
      isPageNumber(node.property, counters),
    visitorKeys: pass.visitorKeys,
  });
}

export function isPageOffset(offset: TSESTree.Node, pass: Pass): boolean {
  const counters = countersOf(pass);
  const value = declaredValue(offset, pass);
  const factors =
    value.type === AST_NODE_TYPES.BinaryExpression && value.operator === '*'
      ? [value.left, value.right]
      : [value];
  return factors.some((factor) => isPageNumber(factor, counters));
}

export function isSameAmount(one: TSESTree.Node, other: TSESTree.Node): boolean {
  const name = identifierName(one);
  if (name !== undefined) {
    return identifierName(other) === name;
  }
  const value = literalValue(one);
  return typeof value === 'number' && literalValue(other) === value;
}
