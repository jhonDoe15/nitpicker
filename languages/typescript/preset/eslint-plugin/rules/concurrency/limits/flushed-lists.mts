import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../analysis/constant-resolution.mts';
import { memberName, type Context } from '../../security/security-values.mts';
import { isIdentifierNamed, nodeChildren } from '../../typed/node-views.mts';
import { depthFirst } from '../../../../../../../shared/traversal.mts';
import { countOf } from '../collections/fixed-collections.mts';
import { enclosingLoopStatement } from '../collections/part-variables.mts';
import { skipped } from '../io-origin.mts';
import { isEveryNth, type Loop } from './counted/every-nth.mts';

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

function isBelowSize(context: Context, node: TSESTree.Node, list: string): boolean {
  if (node.type !== AST_NODE_TYPES.BinaryExpression) {
    return false;
  }
  const { left, operator, right } = node;
  const [size, most, below] = isSizeOf(left, list)
    ? [left, right, ['<', '<=']]
    : [right, left, ['>', '>=']];
  return isSizeOf(size, list) && below.includes(operator) && countOf(context, most);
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

function flushes(statements: readonly TSESTree.Node[], list: string): boolean {
  const nodes = statements.flatMap(within);
  return nodes.some((part) => waitsFor(part, list)) && nodes.some((part) => empties(part, list));
}

function onlyContinues(node: TSESTree.Statement): boolean {
  const [first, ...others] = node.type === AST_NODE_TYPES.BlockStatement ? node.body : [node];
  return first?.type === AST_NODE_TYPES.ContinueStatement && others.length === 0;
}

function skipsUntilFull(context: Context, node: TSESTree.IfStatement, loop: Loop): boolean {
  const { parent, test } = node;
  if (parent.type !== AST_NODE_TYPES.BlockStatement || !onlyContinues(node.consequent)) {
    return false;
  }
  return (
    (isBelowSize(context, test, loop.list) || isEveryNth(context, test, { ...loop, sign: '!' })) &&
    flushes(parent.body.slice(parent.body.indexOf(node) + 1), loop.list)
  );
}

function isFlush(context: Context, node: TSESTree.Node, loop: Loop): boolean {
  if (node.type !== AST_NODE_TYPES.IfStatement) {
    return false;
  }
  const full = within(node.test).some(
    (part) =>
      comparesSize(context, part, loop.list) || isEveryNth(context, part, { ...loop, sign: '=' }),
  );
  return (full && flushes([node.consequent], loop.list)) || skipsUntilFull(context, node, loop);
}

export function flushCheck(context: Context): (name: TSESTree.Node) => boolean {
  const answers = new Map<TSESTree.Node, boolean>();
  return (name) => {
    const loop = enclosingLoopStatement(name);
    if (loop === undefined || name.type !== AST_NODE_TYPES.Identifier) {
      return false;
    }
    const answer =
      answers.get(loop) ??
      within(loop).some((node) => isFlush(context, node, { list: name.name, statement: loop }));
    answers.set(loop, answer);
    return answer;
  };
}
