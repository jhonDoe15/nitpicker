import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  ancestorsOf,
  contains,
  variableNamed,
  type Ranged,
  type SourceCode,
} from '../../../typed/node-views.mts';
import { isFunction } from '../../../typed/syntax-views.mts';
import {
  callbackRole,
  memberName,
  methodCallOn,
  numberValue,
  outerOf,
  someNode,
  unwrapped,
} from '../repeated-runs.mts';
import { isAssignmentTarget } from '../receivers/read-only-uses.mts';

const { DefinitionType } = TSESLint.Scope;

export const LOOPS = new Set<string>([
  AST_NODE_TYPES.ForOfStatement,
  AST_NODE_TYPES.ForInStatement,
  AST_NODE_TYPES.ForStatement,
  AST_NODE_TYPES.WhileStatement,
  AST_NODE_TYPES.DoWhileStatement,
]);
const BOUNDS = new Set(['<', '<=']);

function isLiteralList(node: TSESTree.Node): boolean {
  const value = unwrapped(node);
  return (
    value.type === AST_NODE_TYPES.ArrayExpression &&
    value.elements.length > 0 &&
    value.elements.every(
      (element) => element !== null && element.type !== AST_NODE_TYPES.SpreadElement,
    )
  );
}

const GROWING = new Set(['push', 'splice', 'unshift']);

function isGrown(sourceCode: SourceCode, identifier: TSESTree.Identifier): boolean {
  const references = variableNamed(sourceCode, identifier)?.references ?? [];
  return references.some((reference) => {
    const method = methodCallOn(reference.identifier);
    if (method?.call !== undefined) {
      return method.name !== undefined && GROWING.has(method.name);
    }
    return method !== undefined && isAssignmentTarget(method.member);
  });
}

function constantValue(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node {
  const value = unwrapped(node);
  if (value.type !== AST_NODE_TYPES.Identifier) {
    return value;
  }
  const definition = variableNamed(sourceCode, value)?.defs[0];
  return definition?.type === DefinitionType.Variable &&
    !isGrown(sourceCode, value) &&
    definition.parent.kind === 'const' &&
    definition.node.id.type === AST_NODE_TYPES.Identifier &&
    definition.node.init
    ? definition.node.init
    : value;
}

function hasLiteralBounds(call: TSESTree.CallExpression): boolean {
  const bounds = call.arguments.map((argument) => numberValue(argument));
  const [first, second] = bounds;
  if (first === undefined) {
    return false;
  }
  return bounds.length === 1 ? first < 0 : second !== undefined;
}

export function isShortList(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  const value = constantValue(sourceCode, node);
  if (value.type !== AST_NODE_TYPES.CallExpression) {
    return isLiteralList(value);
  }
  const callee = unwrapped(value.callee);
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return false;
  }
  return memberName(callee) === 'slice' && hasLiteralBounds(value);
}

function hasLiteralBound(loop: TSESTree.ForStatement): boolean {
  const { test } = loop;
  return (
    test?.type === AST_NODE_TYPES.BinaryExpression &&
    BOUNDS.has(test.operator) &&
    test.right.type === AST_NODE_TYPES.Literal &&
    typeof test.right.value === 'number'
  );
}

function iteratesFixedList(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.ForOfStatement) {
    return isShortList(sourceCode, node.right);
  }
  if (node.type === AST_NODE_TYPES.ForStatement) {
    return hasLiteralBound(node);
  }
  if (!isFunction(node)) {
    return false;
  }
  const call = outerOf(node).parent;
  const callee = call?.type === AST_NODE_TYPES.CallExpression ? unwrapped(call.callee) : undefined;
  return callee?.type === AST_NODE_TYPES.MemberExpression && isShortList(sourceCode, callee.object);
}

export function repeats(node: TSESTree.Node): boolean {
  return LOOPS.has(node.type) || (isFunction(node) && callbackRole(node) === 'callback');
}

export function onlyFixedRepeats(
  sourceCode: SourceCode,
  node: TSESTree.Node,
  boundary: Ranged,
): boolean {
  const repeating = ancestorsOf(node).filter(
    (ancestor) => !contains(ancestor, boundary) && repeats(ancestor),
  );
  return (
    repeating.length > 0 && repeating.every((ancestor) => iteratesFixedList(sourceCode, ancestor))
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
