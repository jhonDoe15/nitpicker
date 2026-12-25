import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../../analysis/constant-resolution.mts';
import { memberName, type Context } from '../../../security/security-values.mts';
import { ancestorsOf, depthFirst, nodeChildren } from '../../../typed/node-views.mts';
import { skipped } from '../../io-origin.mts';
import { countOf } from '../fixed-collections.mts';

const SAME_OR_FEWER = new Set<string | undefined>([
  'filter',
  'map',
  'sort',
  'toSorted',
  'reverse',
  'toReversed',
]);
const GROWS = new Set<string | undefined>(['push', 'unshift', 'splice']);
type TextOf = (node: TSESTree.Node) => string;

function listOf(collection: TSESTree.Node): TSESTree.Node {
  let node = skipped(collection);
  while (
    node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    SAME_OR_FEWER.has(memberName(node.callee))
  ) {
    node = skipped(node.callee.object);
  }
  return node;
}

function exits(node: TSESTree.Statement): boolean {
  const last = node.type === AST_NODE_TYPES.BlockStatement ? node.body.at(-1) : node;
  return (
    last?.type === AST_NODE_TYPES.ReturnStatement || last?.type === AST_NODE_TYPES.ThrowStatement
  );
}

function comparesLength(context: Context, test: TSESTree.Node, list: string): boolean {
  if (test.type !== AST_NODE_TYPES.BinaryExpression) {
    return false;
  }
  const { left, operator, right } = test;
  const [size, most] = operator.startsWith('>') ? [left, right] : [right, left];
  return (
    ['>', '>=', '<', '<='].includes(operator) &&
    size.type === AST_NODE_TYPES.MemberExpression &&
    memberName(size) === 'length' &&
    context.sourceCode.getText(size.object) === list &&
    countOf(context, most) &&
    !isSmall(most)
  );
}

function limits(context: Context, test: TSESTree.Node, list: string): boolean {
  if (test.type === AST_NODE_TYPES.LogicalExpression) {
    const { left, operator, right } = test;
    return operator === '||' && [left, right].some((side) => limits(context, side, list));
  }
  return comparesLength(context, test, list);
}

function isSmall(most: TSESTree.Node): boolean {
  return most.type === AST_NODE_TYPES.Literal && (most.value === 0 || most.value === 1);
}

function writes(node: TSESTree.Node, list: string, textOf: TextOf): boolean {
  if (node.type === AST_NODE_TYPES.AssignmentExpression) {
    return textOf(node.left) === list;
  }
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    GROWS.has(memberName(node.callee)) &&
    textOf(node.callee.object) === list
  );
}

function statementsBefore(node: TSESTree.Node): TSESTree.Node[] {
  const { parent } = node;
  return parent?.type === AST_NODE_TYPES.BlockStatement || parent?.type === AST_NODE_TYPES.Program
    ? parent.body.slice(0, parent.body.indexOf(node as TSESTree.Statement))
    : [];
}

function earlier(at: TSESTree.Node): TSESTree.Node[] {
  const found: TSESTree.Node[] = [];
  for (const node of [at, ...ancestorsOf(at)]) {
    if (isFunctionNode(node)) {
      break;
    }
    found.unshift(...statementsBefore(node));
  }
  return found;
}

export function isCheckedSize(
  context: Context,
  collection: TSESTree.Node,
  at: TSESTree.Node,
): boolean {
  const textOf: TextOf = (node) => context.sourceCode.getText(node);
  const list = textOf(listOf(collection));
  const before = earlier(at);
  const check = before.findLastIndex(
    (node) =>
      node.type === AST_NODE_TYPES.IfStatement &&
      exits(node.consequent) &&
      limits(context, node.test, list),
  );
  return (
    check >= 0 &&
    !before
      .slice(check + 1)
      .some((node) =>
        [...depthFirst(node, nodeChildren)].some((part) => writes(part, list, textOf)),
      )
  );
}
