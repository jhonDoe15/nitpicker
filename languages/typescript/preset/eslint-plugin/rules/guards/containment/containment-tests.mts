import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  resolveConstant,
  stringValue,
  type SourceContext,
} from '../../analysis/constant-resolution.mts';
import { importedCalleeName, type ModuleBindings } from '../../analysis/subprocess-calls.mts';
import {
  chainOf,
  depthFirst,
  nameOf,
  variableNamed,
  type SourceCode,
} from '../../typed/node-views.mts';
import { unwrapOf } from '../../typed/syntax-views.mts';
import { lastOf } from '../../../../../../../shared/lists/lists.mts';

type Node = TSESTree.Node;
export const INSIDE = 'inside';
export const OUTSIDE = 'outside';
const PARENT = '..';

type Containment = typeof INSIDE | typeof OUTSIDE;
export type ContainmentScope = {
  readonly context: SourceContext;
  readonly sourceCode: SourceCode;
  readonly pathModule: ModuleBindings;
  readonly fs: ModuleBindings;
};
export type Check = ContainmentScope & { readonly variable: TSESLint.Scope.Variable };

export const CONTAINMENT_WRAPPERS = [
  AST_NODE_TYPES.TSAsExpression,
  AST_NODE_TYPES.TSNonNullExpression,
  AST_NODE_TYPES.TSSatisfiesExpression,
  AST_NODE_TYPES.ChainExpression,
];

function lastPiece(scope: ContainmentScope, node: Node): Node | undefined {
  const resolved = resolveConstant(scope.context, node);
  if (resolved.type === AST_NODE_TYPES.BinaryExpression && resolved.operator === '+') {
    return resolved.right;
  }
  const endsWithExpression =
    resolved.type === AST_NODE_TYPES.TemplateLiteral && resolved.quasis.at(-1)?.value.cooked === '';
  return endsWithExpression ? resolved.expressions.at(-1) : undefined;
}

function endsWithSeparator(scope: ContainmentScope, node: Node): boolean {
  const pieces = chainOf<Node>(node, (piece) => lastPiece(scope, piece));
  const last = resolveConstant(scope.context, lastOf(pieces, node));
  const text =
    last.type === AST_NODE_TYPES.TemplateLiteral
      ? last.quasis.at(-1)?.value.cooked
      : stringValue(last);
  return importedCalleeName(last, scope.pathModule) === 'sep' || /[\\/]$/.test(text ?? '');
}

export function isPathOf(check: Check, node: Node): boolean {
  const expression = unwrapOf(node, CONTAINMENT_WRAPPERS);
  const callee =
    expression.type === AST_NODE_TYPES.CallExpression
      ? importedCalleeName(expression.callee, check.pathModule)
      : undefined;
  const target =
    expression.type === AST_NODE_TYPES.CallExpression &&
    expression.arguments.length === 1 &&
    callee !== undefined &&
    ['resolve', 'normalize'].includes(callee)
      ? unwrapOf(expression.arguments[0], CONTAINMENT_WRAPPERS)
      : expression;
  return (
    target?.type === AST_NODE_TYPES.Identifier &&
    variableNamed(check.sourceCode, target) === check.variable
  );
}

function isRelativeOf(check: Check, node: Node): boolean {
  const call = unwrapOf(
    resolveConstant(check.context, unwrapOf(node, CONTAINMENT_WRAPPERS)),
    CONTAINMENT_WRAPPERS,
  );
  return (
    call.type === AST_NODE_TYPES.CallExpression &&
    importedCalleeName(call.callee, check.pathModule) === 'relative' &&
    call.arguments[1] !== undefined &&
    isPathOf(check, call.arguments[1])
  );
}

function directContainment(check: Check, node: Node): Containment | undefined {
  const call = unwrapOf(node, CONTAINMENT_WRAPPERS);
  if (
    call.type !== AST_NODE_TYPES.CallExpression ||
    call.callee.type !== AST_NODE_TYPES.MemberExpression ||
    call.callee.computed ||
    nameOf(call.callee.property) !== 'startsWith'
  ) {
    return undefined;
  }
  const [prefix] = call.arguments;
  if (prefix === undefined) {
    return undefined;
  }
  const receiver = call.callee.object;
  if (isPathOf(check, receiver) && endsWithSeparator(check, prefix)) {
    return INSIDE;
  }
  const escapes = stringValue(resolveConstant(check.context, prefix)) === PARENT;
  return escapes && isRelativeOf(check, receiver) ? OUTSIDE : undefined;
}

function isSeparator(check: Check, node: Node): boolean {
  return importedCalleeName(node, check.pathModule) === 'sep';
}

function isParentPrefix(check: Check, node: Node): boolean {
  const prefix = resolveConstant(check.context, node);
  if (prefix.type === AST_NODE_TYPES.TemplateLiteral) {
    const [expression, ...others] = prefix.expressions;
    const quasis = prefix.quasis.map((quasi) => quasi.value.cooked).join('|');
    return (
      expression !== undefined &&
      others.length === 0 &&
      quasis === `${PARENT}|` &&
      isSeparator(check, expression)
    );
  }
  if (prefix.type === AST_NODE_TYPES.BinaryExpression && prefix.operator === '+') {
    return stringValue(prefix.left) === PARENT && isSeparator(check, prefix.right);
  }
  return false;
}

function isSeparatorEscape(check: Check, node: Node, wanted: Containment): boolean {
  let test = unwrapOf(node, CONTAINMENT_WRAPPERS);
  if (wanted === INSIDE) {
    if (test.type !== AST_NODE_TYPES.UnaryExpression || test.operator !== '!') {
      return false;
    }
    test = unwrapOf(test.argument, CONTAINMENT_WRAPPERS);
  }
  if (
    test.type !== AST_NODE_TYPES.CallExpression ||
    test.callee.type !== AST_NODE_TYPES.MemberExpression ||
    test.callee.computed ||
    nameOf(test.callee.property) !== 'startsWith'
  ) {
    return false;
  }
  const [prefix] = test.arguments;
  return (
    prefix !== undefined && isRelativeOf(check, test.callee.object) && isParentPrefix(check, prefix)
  );
}

function isParentEquality(check: Check, node: Node, wanted: Containment): boolean {
  const test = unwrapOf(node, CONTAINMENT_WRAPPERS);
  const operators = wanted === OUTSIDE ? ['===', '=='] : ['!==', '!='];
  if (test.type !== AST_NODE_TYPES.BinaryExpression || !operators.includes(test.operator)) {
    return false;
  }
  const sides: readonly (readonly [Node, Node])[] = [
    [test.left, test.right],
    [test.right, test.left],
  ];
  return sides.some(
    ([relative, parent]) =>
      stringValue(resolveConstant(check.context, parent)) === PARENT &&
      isRelativeOf(check, relative),
  );
}

const NEGATED: Record<Containment, Containment> = { [INSIDE]: OUTSIDE, [OUTSIDE]: INSIDE };
const OPERATORS: Record<Containment, string> = { [INSIDE]: '&&', [OUTSIDE]: '||' };

function containment(check: Check, node: Node): Containment | undefined {
  const test = unwrapOf(node, CONTAINMENT_WRAPPERS);
  if (test.type === AST_NODE_TYPES.UnaryExpression && test.operator === '!') {
    const direct = directContainment(check, test.argument);
    return direct === undefined ? undefined : NEGATED[direct];
  }
  return directContainment(check, test);
}

function logicalOperands(test: Node, operator: string): Node[] {
  function joins(node: Node): node is TSESTree.LogicalExpression {
    return node.type === AST_NODE_TYPES.LogicalExpression && node.operator === operator;
  }
  function children(node: Node): Node[] {
    return joins(node) ? [node.left, node.right] : [];
  }
  return [...depthFirst<Node>(test, children)].filter((node) => !joins(node));
}

export function checkOperands(
  check: Check,
  test: Node,
  wanted: Containment,
): { readonly node: Node; readonly checks: boolean }[] {
  return logicalOperands(test, OPERATORS[wanted])
    .sort((left, right) => left.range[0] - right.range[0])
    .map((node) => ({
      node,
      checks:
        containment(check, node) === wanted ||
        isSeparatorEscape(check, node, wanted) ||
        isParentEquality(check, node, wanted),
    }));
}

export function proves(check: Check, test: Node, wanted: Containment): boolean {
  const operands = logicalOperands(test, OPERATORS[wanted]);
  return (
    operands.some((operand) => containment(check, operand) === wanted) ||
    (operands.some((operand) => isSeparatorEscape(check, operand, wanted)) &&
      operands.some((operand) => isParentEquality(check, operand, wanted)))
  );
}

function lastStatement(statement: TSESTree.Statement): TSESTree.Statement | undefined {
  return statement.type === AST_NODE_TYPES.BlockStatement ? statement.body.at(-1) : statement;
}

export function leavesWhenOutside(
  check: Check,
  statement: Node,
  exits: ReadonlySet<string>,
): boolean {
  if (statement.type !== AST_NODE_TYPES.IfStatement) {
    return false;
  }
  const last = lastStatement(statement.consequent);
  return last !== undefined && exits.has(last.type) && proves(check, statement.test, OUTSIDE);
}
