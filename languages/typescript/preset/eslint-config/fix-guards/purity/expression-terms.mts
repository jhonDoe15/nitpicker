import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isSideEffectFree } from '../../../../../../shared/logic/purity.mts';
import { term } from '../../../../../../shared/logic/terms.mts';
import type { Term } from '../../../../../../shared/logic/typed/term-types.mts';
import { foldTree } from '../../../../../../shared/traversal.mts';
import { TYPE_ASSERTIONS, unwrapOf } from '../../../eslint-plugin/rules/typed/syntax-views.mts';

type Shape = {
  readonly kind: string;
  readonly value?: string;
  readonly parts?: readonly TSESTree.Node[];
};

const OPAQUE: Shape = { kind: 'opaque' };
const TRANSPARENT = [
  ...TYPE_ASSERTIONS,
  AST_NODE_TYPES.TSNonNullExpression,
  AST_NODE_TYPES.TSInstantiationExpression,
];

function operatorShape(node: TSESTree.Node): Shape | undefined {
  if (node.type === AST_NODE_TYPES.UnaryExpression) {
    return { kind: 'unary', value: node.operator, parts: [node.argument] };
  }
  if (node.type === AST_NODE_TYPES.BinaryExpression) {
    return { kind: 'binary', value: node.operator, parts: [node.left, node.right] };
  }
  if (node.type === AST_NODE_TYPES.LogicalExpression) {
    return { kind: 'logical', value: node.operator, parts: [node.left, node.right] };
  }
  return node.type === AST_NODE_TYPES.ConditionalExpression
    ? { kind: 'conditional', parts: [node.test, node.consequent, node.alternate] }
    : undefined;
}

function memberShape({ object, property, computed }: TSESTree.MemberExpression): Shape {
  if (computed) {
    return { kind: 'index', parts: [object, property] };
  }
  const isPrivate = property.type === AST_NODE_TYPES.PrivateIdentifier;
  return { kind: 'member', value: `${isPrivate ? '#' : ''}${property.name}`, parts: [object] };
}

function accessShape(node: TSESTree.Node): Shape | undefined {
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return memberShape(node);
  }
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return { kind: 'call', parts: [node.callee, ...node.arguments] };
  }
  return undefined;
}

function isConstant(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.Literal
    ? !('regex' in node)
    : node.type === AST_NODE_TYPES.TemplateLiteral && node.expressions.length === 0;
}

function leafShape(node: TSESTree.Node): Shape {
  if (isConstant(node)) {
    return { kind: 'literal' };
  }
  if (node.type === AST_NODE_TYPES.Identifier) {
    return { kind: 'name', value: node.name };
  }
  return node.type === AST_NODE_TYPES.ThisExpression ? { kind: 'this' } : OPAQUE;
}

function shapeOf(node: TSESTree.Node): Shape {
  const inner = unwrapOf(node, TRANSPARENT);
  return operatorShape(inner) ?? accessShape(inner) ?? leafShape(inner);
}

function termOf(root: TSESTree.Node): Term {
  return foldTree<TSESTree.Node, undefined, Term>(root, undefined, {
    expand: (node) => (shapeOf(node).parts ?? []).map((part) => [part, undefined]),
    combine: (node, _context, children) => {
      const { kind, value } = shapeOf(node);
      return term(kind, value, children);
    },
  });
}

/** Whether evaluating an expression changes nothing, so that it may run fewer times. */
export function isPureExpression(node: TSESTree.Node): boolean {
  return isSideEffectFree(termOf(node));
}
