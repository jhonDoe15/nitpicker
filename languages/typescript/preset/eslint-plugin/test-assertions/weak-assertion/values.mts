import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberName } from '../../rules/analysis/test-code-analysis.mts';

type MaybeNode = TSESTree.Node | undefined;
type Comparison = { readonly subject: TSESTree.Node; readonly bound: TSESTree.Node };

const UNDEFINED = 'undefined';
const LENGTH_NAMES = new Set(['length', 'size']);

function unwrapChain(node: MaybeNode): MaybeNode {
  return node?.type === AST_NODE_TYPES.ChainExpression ? node.expression : node;
}

function isNullLiteral(node: MaybeNode): boolean {
  return node?.type === AST_NODE_TYPES.Literal && node.value === null && node.raw === 'null';
}

function isUndefinedName(node: MaybeNode): boolean {
  return node?.type === AST_NODE_TYPES.Identifier && node.name === UNDEFINED;
}

function isVoidLiteral(node: MaybeNode): boolean {
  return (
    node?.type === AST_NODE_TYPES.UnaryExpression &&
    node.operator === 'void' &&
    node.argument.type === AST_NODE_TYPES.Literal
  );
}

export function nullishName(node: MaybeNode): 'null' | typeof UNDEFINED | undefined {
  if (isNullLiteral(node)) {
    return 'null';
  }
  return isUndefinedName(node) || isVoidLiteral(node) ? UNDEFINED : undefined;
}

export function isNumber(node: MaybeNode, expected: number): boolean {
  return (
    node?.type === AST_NODE_TYPES.Literal &&
    typeof node.value === 'number' &&
    node.value === expected
  );
}

export function lengthName(node: MaybeNode): string | undefined {
  const member = unwrapChain(node);
  const name = member?.type === AST_NODE_TYPES.MemberExpression ? memberName(member) : undefined;
  return name !== undefined && LENGTH_NAMES.has(name) ? name : undefined;
}

function isEmptyTemplate(node: MaybeNode): boolean {
  return (
    node?.type === AST_NODE_TYPES.TemplateLiteral &&
    node.expressions.length === 0 &&
    node.quasis[0]?.value.cooked === ''
  );
}

export function isEmptyLiteral(node: MaybeNode): boolean {
  if (node?.type === AST_NODE_TYPES.ArrayExpression) {
    return node.elements.length === 0;
  }
  return node?.type === AST_NODE_TYPES.Literal ? node.value === '' : isEmptyTemplate(node);
}

const ORDERED = new Map<string, { lengthOnLeft: boolean; bound: number }>([
  ['>', { lengthOnLeft: true, bound: 0 }],
  ['<', { lengthOnLeft: false, bound: 0 }],
  ['>=', { lengthOnLeft: true, bound: 1 }],
  ['<=', { lengthOnLeft: false, bound: 1 }],
]);

const UNEQUAL = new Set(['!==', '!=']);

function sized({ subject, bound }: Comparison, expected: number): Comparison | undefined {
  return lengthName(subject) !== undefined && isNumber(bound, expected)
    ? { subject, bound }
    : undefined;
}

function unequalToZero(node: TSESTree.BinaryExpression): Comparison | undefined {
  if (!UNEQUAL.has(node.operator)) {
    return undefined;
  }
  const comparison =
    lengthName(node.left) === undefined
      ? { subject: node.right, bound: node.left }
      : { subject: node.left, bound: node.right };
  return sized(comparison, 0);
}

export function nonEmptyComparison(node: MaybeNode): Comparison | undefined {
  if (node?.type !== AST_NODE_TYPES.BinaryExpression) {
    return undefined;
  }
  const ordered = ORDERED.get(node.operator);
  if (ordered === undefined) {
    return unequalToZero(node);
  }
  const comparison = ordered.lengthOnLeft
    ? { subject: node.left, bound: node.right }
    : { subject: node.right, bound: node.left };
  return sized(comparison, ordered.bound);
}

export function presenceComparison(
  node: MaybeNode,
): { readonly absent: string; readonly subject: TSESTree.Node } | undefined {
  if (node?.type !== AST_NODE_TYPES.BinaryExpression || !UNEQUAL.has(node.operator)) {
    return undefined;
  }
  const absent = nullishName(node.right) ?? nullishName(node.left);
  if (absent === undefined) {
    return undefined;
  }
  return { absent, subject: nullishName(node.right) === undefined ? node.right : node.left };
}
