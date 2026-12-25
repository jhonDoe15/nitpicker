import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { lastOf } from '../../../../../../../shared/lists/lists.mts';
import type { SourceCode } from '../../typed/node-views.mts';
import { chainOf } from '../../../../../../../shared/traversal.mts';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { descendantsOf, nodesOutsideNestedFunctions } from '../react-effects.mts';
import { isInside, isReassigned, variablesIn, type Run, type Values } from './value-flow.mts';

const PENDING =
  /loading|pending|busy|fetching|searching|submitting|waiting|progress|flight|running|locked/iu;
const PURE = new Set(['Array', 'Boolean', 'Number', 'Object', 'String']);

export function testOf(node: TSESTree.Node): TSESTree.Node | undefined {
  if (
    node.type === AST_NODE_TYPES.IfStatement ||
    node.type === AST_NODE_TYPES.ConditionalExpression
  ) {
    return node.test;
  }
  if (node.type === AST_NODE_TYPES.LogicalExpression) {
    return node.left;
  }
  return node.type === AST_NODE_TYPES.SwitchStatement ? node.discriminant : undefined;
}

export function covers(outer: TSESTree.Node, inner: TSESTree.Node): boolean {
  return outer.range[0] <= inner.range[0] && inner.range[1] <= outer.range[1];
}

export function leaves(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.IfStatement &&
    nodesOutsideNestedFunctions(node.consequent).some(
      (each) =>
        each.type === AST_NODE_TYPES.ReturnStatement || each.type === AST_NODE_TYPES.ThrowStatement,
    )
  );
}

export function isPending(test: TSESTree.Node): boolean {
  return [test, ...descendantsOf(test)].some(
    (node) =>
      (node.type === AST_NODE_TYPES.Identifier && PENDING.test(node.name)) ||
      (node.type === AST_NODE_TYPES.Literal &&
        typeof node.value === 'string' &&
        PENDING.test(node.value)),
  );
}

function waitsForTurn(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.AwaitExpression && node.argument.type === AST_NODE_TYPES.Identifier
  );
}

export function isHeldBack(sourceCode: SourceCode, run: Run, at: TSESTree.Node): boolean {
  return nodesOutsideNestedFunctions(run.fn).some((node) => {
    if (waitsForTurn(node) && node.range[0] < at.range[0]) {
      return true;
    }
    const test = node.range[0] < at.range[0] || covers(node, at) ? testOf(node) : undefined;
    if (test === undefined || !(covers(node, at) || leaves(node))) {
      return false;
    }
    const asked = variablesIn(sourceCode, test).filter((variable) => !run.text.has(variable));
    return (
      isPending(test) ||
      asked.some((variable) => isReassigned(variable) || (leaves(node) && isInside(variable)))
    );
  });
}

function innerOf(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return node.object;
  }
  if (node.type === AST_NODE_TYPES.CallExpression || node.type === AST_NODE_TYPES.NewExpression) {
    return node.callee;
  }
  const isWrapper =
    node.type === AST_NODE_TYPES.ChainExpression ||
    node.type === AST_NODE_TYPES.TSNonNullExpression;
  return isWrapper ? node.expression : undefined;
}

function rootOf(node: TSESTree.Node): TSESTree.Node {
  return lastOf(chainOf(node, innerOf), node);
}

function readsKept(sourceCode: SourceCode, node: TSESTree.Node, answer: Values): boolean {
  const root = rootOf(node);
  if (root === node) {
    return false;
  }
  if (root.type !== AST_NODE_TYPES.Identifier) {
    return root.type === AST_NODE_TYPES.ThisExpression;
  }
  const variable = variableNamed(sourceCode, root);
  return variable === undefined || variable.defs.length === 0
    ? !PURE.has(root.name)
    : !answer.has(variable);
}

export function mayHaveChanged(
  sourceCode: SourceCode,
  test: TSESTree.Node,
  { answer, read }: { readonly answer: Values; readonly read: TSESTree.Node },
): boolean {
  const isLater = variablesIn(sourceCode, test).some(
    (variable) =>
      !answer.has(variable) &&
      (isReassigned(variable) ||
        variable.defs.some(({ name }) => name.range[0] > read.range[0] && !covers(test, name))),
  );
  return (
    isLater || nodesOutsideNestedFunctions(test).some((node) => readsKept(sourceCode, node, answer))
  );
}
