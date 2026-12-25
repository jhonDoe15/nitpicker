import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  constantNumber,
  findVariable,
  isFunctionNode,
  resolveConstant,
} from '../../../analysis/constant-resolution.mts';
import { memberName, type Context } from '../../../security/security-values.mts';
import { exits } from '../../../support/flow/fill-once.mts';
import { nodeChildren } from '../../../typed/node-views.mts';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';
import { depthFirst } from '../../../../../../../../shared/traversal.mts';
import { skipped } from '../../io-origin.mts';
import { countOf } from '../fixed-collections.mts';
import { importedNumber } from './imported-constants.mts';

const SAME_OR_FEWER = new Set<string | undefined>([
  'filter',
  'map',
  'sort',
  'toSorted',
  'reverse',
  'toReversed',
]);
const GROWS = new Set<string | undefined>(['push', 'unshift', 'splice']);
const MOST_AT_ONCE = 100;
type TextOf = (node: TSESTree.Node) => string;
type List = { readonly text: string; readonly root: TSESTree.Node };

function listOf(collection: TSESTree.Node): TSESTree.Node {
  let list = skipped(collection);
  const chain = [list];
  for (const node of chain) {
    list = node;
    if (
      node.type === AST_NODE_TYPES.CallExpression &&
      node.callee.type === AST_NODE_TYPES.MemberExpression &&
      SAME_OR_FEWER.has(memberName(node.callee))
    ) {
      chain.push(skipped(node.callee.object));
    }
  }
  return list;
}

function rootOf(node: TSESTree.Node): TSESTree.Node {
  let root = node;
  const chain = [node];
  for (const current of chain) {
    root = current;
    if (current.type === AST_NODE_TYPES.MemberExpression) {
      chain.push(current.object);
    }
  }
  return root;
}

function declarationName(context: Context, node: TSESTree.Node): TSESTree.Node | undefined {
  return node.type === AST_NODE_TYPES.Identifier
    ? findVariable(context, node, node.name)?.defs[0]?.name
    : undefined;
}

function isLengthOf(context: Context, size: TSESTree.Node, list: List): boolean {
  return (
    size.type === AST_NODE_TYPES.MemberExpression &&
    memberName(size) === 'length' &&
    context.sourceCode.getText(size.object) === list.text &&
    declarationName(context, rootOf(size.object)) === declarationName(context, list.root)
  );
}

function comparesLength(context: Context, test: TSESTree.Node, list: List): boolean {
  if (test.type !== AST_NODE_TYPES.BinaryExpression) {
    return false;
  }
  const { left, operator, right } = test;
  const [size, most] = operator.startsWith('>') ? [left, right] : [right, left];
  return (
    ['>', '>=', '<', '<='].includes(operator) &&
    isLengthOf(context, size, list) &&
    countOf(context, most) &&
    !isSmall(most) &&
    !isLarge(context, most, operator)
  );
}

function limits(context: Context, test: TSESTree.Node, list: List): boolean {
  const sides = [test];
  for (const side of sides) {
    if (side.type === AST_NODE_TYPES.LogicalExpression && side.operator === '||') {
      sides.push(side.left, side.right);
    }
  }
  return sides.some((side) => comparesLength(context, side, list));
}

function isLarge(context: Context, most: TSESTree.Node, operator: string): boolean {
  const named = resolveConstant(context, skipped(most));
  const value = constantNumber(context, named) ?? importedNumber(context, named);
  const allowed = operator.endsWith('=') ? MOST_AT_ONCE + 1 : MOST_AT_ONCE;
  return value !== undefined && value > allowed;
}

function isSmall(most: TSESTree.Node): boolean {
  return most.type === AST_NODE_TYPES.Literal && (most.value === 0 || most.value === 1);
}

function replaces(target: TSESTree.Node, list: List, textOf: TextOf): boolean {
  if (target.type === AST_NODE_TYPES.MemberExpression) {
    return textOf(target) === list.text;
  }
  const root = textOf(list.root);
  return [...depthFirst(target, nodeChildren)].some(
    (part) => part.type === AST_NODE_TYPES.Identifier && part.name === root,
  );
}

function writes(node: TSESTree.Node, list: List, textOf: TextOf): boolean {
  if (node.type === AST_NODE_TYPES.AssignmentExpression) {
    return replaces(node.left, list, textOf);
  }
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    GROWS.has(memberName(node.callee)) &&
    textOf(node.callee.object) === list.text
  );
}

function statementsBefore(node: TSESTree.Node): TSESTree.Node[] {
  const { parent } = node;
  return parent?.type === AST_NODE_TYPES.BlockStatement || parent?.type === AST_NODE_TYPES.Program
    ? parent.body.slice(
        0,
        parent.body.findIndex((statement) => statement === node),
      )
    : [];
}

function earlier(at: TSESTree.Node): TSESTree.Node[] {
  const chain = [at, ...ancestorsOf(at)];
  const end = chain.findIndex((node) => isFunctionNode(node));
  return chain
    .slice(0, end < 0 ? chain.length : end)
    .reverse()
    .flatMap(statementsBefore);
}

export function isCheckedSize(
  context: Context,
  collection: TSESTree.Node,
  at: TSESTree.Node,
): boolean {
  function textOf(part: TSESTree.Node): string {
    return context.sourceCode.getText(part);
  }
  const node = listOf(collection);
  const list: List = { text: textOf(node), root: rootOf(node) };
  const before = earlier(at);
  const check = before.findLastIndex(
    (node) =>
      node.type === AST_NODE_TYPES.IfStatement &&
      exits(node.consequent) &&
      limits(context, node.test, list),
  );
  const found = before[check];
  const otherwise = found?.type === AST_NODE_TYPES.IfStatement ? found.alternate : undefined;
  return (
    found !== undefined &&
    ![...(otherwise ? [otherwise] : []), ...before.slice(check + 1)].some((node) =>
      [...depthFirst(node, nodeChildren)].some((part) => writes(part, list, textOf)),
    )
  );
}
