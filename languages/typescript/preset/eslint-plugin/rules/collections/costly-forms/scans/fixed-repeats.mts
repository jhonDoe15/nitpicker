import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { Ranged, FileContext, SourceCode } from '../../../typed/node-views.mts';
import { ancestorsOf, contains, variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import { isFunction } from '../../../typed/syntax-views.mts';
import { LOOPS, repeats, outerOf, someNode, unwrapped } from '../repeated-runs.mts';
import { isShortList } from '../receivers/written/short-lists.mts';

const { DefinitionType } = TSESLint.Scope;

const BOUNDS = new Set(['<', '<=']);
const FEW_TURNS = 100;

function hasLiteralBound(loop: TSESTree.ForStatement): boolean {
  const { test } = loop;
  return (
    test?.type === AST_NODE_TYPES.BinaryExpression &&
    BOUNDS.has(test.operator) &&
    test.right.type === AST_NODE_TYPES.Literal &&
    typeof test.right.value === 'number' &&
    test.right.value <= FEW_TURNS
  );
}

export function iteratesFixedList(context: FileContext, node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.ForOfStatement) {
    return isShortList(context, node.right);
  }
  if (node.type === AST_NODE_TYPES.ForStatement) {
    return hasLiteralBound(node);
  }
  if (!isFunction(node)) {
    return false;
  }
  const call = outerOf(node).parent;
  const callee = call?.type === AST_NODE_TYPES.CallExpression ? unwrapped(call.callee) : undefined;
  return callee?.type === AST_NODE_TYPES.MemberExpression && isShortList(context, callee.object);
}

export function onlyFixedRepeats(
  context: FileContext,
  node: TSESTree.Node,
  boundary: Ranged,
): boolean {
  const repeating = ancestorsOf(node).filter(
    (ancestor) => !contains(ancestor, boundary) && repeats(ancestor),
  );
  return (
    repeating.length > 0 && repeating.every((ancestor) => iteratesFixedList(context, ancestor))
  );
}

function countsUpIn(variable: TSESLint.Scope.Variable, owner: TSESTree.Node): boolean {
  return (
    LOOPS.has(owner.type) &&
    variable.references.some(({ identifier }) => {
      const { parent } = identifier;
      const counts =
        (parent.type === AST_NODE_TYPES.UpdateExpression && parent.operator === '++') ||
        (parent.type === AST_NODE_TYPES.AssignmentExpression &&
          parent.operator === '+=' &&
          parent.left === identifier);
      return counts && contains(owner, identifier);
    })
  );
}

function perPass(sourceCode: SourceCode, identifier: TSESTree.Identifier, owner: TSESTree.Node) {
  const variable = variableNamed(sourceCode, identifier);
  const definition = variable?.defs[0];
  if (variable === undefined || definition === undefined) {
    return false;
  }
  if (!contains(owner, definition.name)) {
    return countsUpIn(variable, owner);
  }
  return (
    definition.type !== DefinitionType.Parameter ||
    !('params' in definition.node) ||
    definition.node.params.indexOf(definition.name) < 2
  );
}

export function readsElement(
  sourceCode: SourceCode,
  value: TSESTree.Node,
  node: TSESTree.Node,
): boolean {
  const owner = ancestorsOf(node).find(repeats);
  return (
    owner !== undefined &&
    someNode(
      value,
      (child) => child.type === AST_NODE_TYPES.Identifier && perPass(sourceCode, child, owner),
    )
  );
}
