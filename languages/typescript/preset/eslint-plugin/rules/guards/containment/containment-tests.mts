import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  resolveConstant,
  stringValue,
  type SourceContext,
} from '../../analysis/constant-resolution.mts';
import { importedCalleeName, type ModuleBindings } from '../../analysis/subprocess-calls.mts';
import { nameOf, type SourceCode } from '../../typed/node-views.mts';
import { chainOf, depthFirst } from '../../../../../../../shared/traversal.mts';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { unwrapOf } from '../../typed/syntax-views.mts';
import { CONTAINMENT_WRAPPERS, baseOf, isSameBase } from './bases/base-paths.mts';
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

type PrefixTest = { readonly receiver: Node; readonly prefix: Node };

function prefixTest(node: Node): PrefixTest | undefined {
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
  return prefix && { receiver: call.callee.object, prefix };
}

function directContainment(check: Check, node: Node): Containment | undefined {
  const test = prefixTest(node);
  if (test === undefined) {
    return undefined;
  }
  const { receiver, prefix } = test;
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

function negated(node: Node): Node | undefined {
  const test = unwrapOf(node, CONTAINMENT_WRAPPERS);
  return test.type === AST_NODE_TYPES.UnaryExpression && test.operator === '!'
    ? test.argument
    : undefined;
}

function isSeparatorEscape(check: Check, node: Node, wanted: Containment): boolean {
  const escape = wanted === INSIDE ? negated(node) : node;
  const test = escape && prefixTest(escape);
  return (
    test !== undefined && isRelativeOf(check, test.receiver) && isParentPrefix(check, test.prefix)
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
const SIDES: readonly Containment[] = [INSIDE, OUTSIDE];
const OPERATORS: Record<Containment, string> = { [INSIDE]: '&&', [OUTSIDE]: '||' };

function orNegated(
  node: Node,
  read: (test: Node) => Containment | undefined,
): Containment | undefined {
  const opposite = negated(node);
  if (opposite === undefined) {
    return read(node);
  }
  const stated = read(opposite);
  return stated && NEGATED[stated];
}

function prefixContainment(check: Check, node: Node): Containment | undefined {
  return orNegated(node, (test) => directContainment(check, test));
}

function baseTested(check: Check, node: Node, wanted: Containment): Node | undefined {
  const test = wanted === OUTSIDE ? negated(node) : node;
  const prefix = test && prefixTest(test)?.prefix;
  return prefix !== undefined && prefixContainment(check, node) === wanted
    ? baseOf(check, prefix)
    : undefined;
}

function comparesPath(check: Check, node: Node, wanted: Containment): Node | undefined {
  const test = unwrapOf(node, CONTAINMENT_WRAPPERS);
  const operators = wanted === INSIDE ? ['===', '=='] : ['!==', '!='];
  if (test.type !== AST_NODE_TYPES.BinaryExpression || !operators.includes(test.operator)) {
    return undefined;
  }
  if (isPathOf(check, test.left)) {
    return test.right;
  }
  return isPathOf(check, test.right) ? test.left : undefined;
}

function allowsTheBase(check: Check, node: Node, wanted: Containment): boolean {
  const operands = logicalOperands(
    unwrapOf(node, CONTAINMENT_WRAPPERS),
    OPERATORS[NEGATED[wanted]],
  );
  const bases = operands.map((operand) => baseTested(check, operand, wanted));
  const base = bases.find((found) => found !== undefined);
  return (
    base !== undefined &&
    operands.every((operand, index) => {
      const compared = bases[index] ?? comparesPath(check, operand, wanted);
      return compared !== undefined && isSameBase(check.sourceCode, compared, base);
    })
  );
}

function statedContainment(check: Check, node: Node): Containment | undefined {
  return (
    prefixContainment(check, node) ?? SIDES.find((wanted) => allowsTheBase(check, node, wanted))
  );
}

function containment(check: Check, node: Node): Containment | undefined {
  return orNegated(node, (test) => statedContainment(check, test));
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
