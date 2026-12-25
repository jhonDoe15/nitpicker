import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../analysis/constant-resolution.mts';
import { memberName, type Context } from '../../security/security-values.mts';
import { depthFirst, isIdentifierNamed, nodeChildren } from '../../typed/node-views.mts';
import { countOf } from '../collections/fixed-collections.mts';
import { enclosingLoopStatement } from '../collections/part-variables.mts';
import { skipped } from '../io-origin.mts';

const COMPARISONS = new Set(['>', '>=', '<', '<=', '===', '==']);
const FIRST_ONLY = new Set<string | undefined>(['race', 'any']);
const STARTED_WORK = new Set<string | undefined>(['splice', 'map', 'slice', 'concat', 'values']);

function runsNow(node: TSESTree.Node): TSESTree.Node[] {
  return isFunctionNode(node) ? [] : nodeChildren(node);
}

function within(root: TSESTree.Node): TSESTree.Node[] {
  return [...depthFirst(root, runsNow)];
}

function isSizeOf(node: TSESTree.Node, list: string): boolean {
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    memberName(node) === 'length' &&
    isIdentifierNamed(node.object, list)
  );
}

function comparesSize(context: Context, node: TSESTree.Node, list: string): boolean {
  if (node.type !== AST_NODE_TYPES.BinaryExpression || !COMPARISONS.has(node.operator)) {
    return false;
  }
  const readsList = [node.left, node.right].map((side) =>
    within(side).some((part) => isSizeOf(part, list)),
  );
  const [left, right] = readsList;
  return left !== right && countOf(context, left === true ? node.right : node.left);
}

function isRace(node: TSESTree.Node): boolean {
  const target = skipped(node);
  return (
    target.type === AST_NODE_TYPES.CallExpression &&
    target.callee.type === AST_NODE_TYPES.MemberExpression &&
    isIdentifierNamed(target.callee.object, 'Promise') &&
    FIRST_ONLY.has(memberName(target.callee))
  );
}

function isWholeList(node: TSESTree.Node, list: string): boolean {
  const { parent } = node;
  return (
    isIdentifierNamed(node, list) &&
    (parent?.type !== AST_NODE_TYPES.MemberExpression ||
      (parent.object === node && STARTED_WORK.has(memberName(parent))))
  );
}

function waitsFor(node: TSESTree.Node, list: string): boolean {
  return (
    node.type === AST_NODE_TYPES.AwaitExpression &&
    !isRace(node.argument) &&
    [...depthFirst(node.argument, nodeChildren)].some((part) => isWholeList(part, list))
  );
}

function isZero(node: TSESTree.Node | undefined): boolean {
  return node?.type === AST_NODE_TYPES.Literal && node.value === 0;
}

function splicesAll(node: TSESTree.Node, list: string): boolean {
  if (
    node.type !== AST_NODE_TYPES.CallExpression ||
    node.callee.type !== AST_NODE_TYPES.MemberExpression
  ) {
    return false;
  }
  const [start, count] = node.arguments;
  return (
    isIdentifierNamed(node.callee.object, list) &&
    memberName(node.callee) === 'splice' &&
    isZero(start) &&
    (count === undefined || isSizeOf(count, list))
  );
}

function empties(node: TSESTree.Node, list: string): boolean {
  if (node.type !== AST_NODE_TYPES.AssignmentExpression) {
    return splicesAll(node, list);
  }
  const { left, right } = node;
  return isIdentifierNamed(left, list)
    ? right.type === AST_NODE_TYPES.ArrayExpression && right.elements.length === 0
    : isSizeOf(left, list) && isZero(right);
}

function isFlush(context: Context, node: TSESTree.Node, list: string): boolean {
  if (node.type !== AST_NODE_TYPES.IfStatement) {
    return false;
  }
  const branch = within(node.consequent);
  return (
    within(node.test).some((part) => comparesSize(context, part, list)) &&
    branch.some((part) => waitsFor(part, list)) &&
    branch.some((part) => empties(part, list))
  );
}

export function flushCheck(context: Context): (name: TSESTree.Node) => boolean {
  const answers = new Map<TSESTree.Node, boolean>();
  return (name) => {
    const loop = enclosingLoopStatement(name);
    if (loop === undefined || name.type !== AST_NODE_TYPES.Identifier) {
      return false;
    }
    const answer =
      answers.get(loop) ?? within(loop).some((node) => isFlush(context, node, name.name));
    answers.set(loop, answer);
    return answer;
  };
}
