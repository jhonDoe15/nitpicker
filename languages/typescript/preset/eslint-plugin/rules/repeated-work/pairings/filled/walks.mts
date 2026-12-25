import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isAssignmentTarget } from '../../../collections/costly-forms/receivers/read-only-uses.mts';
import {
  calledMember,
  memberName,
  someNode,
} from '../../../collections/costly-forms/repeated-runs.mts';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';
import { isFunction, unwrapped, type FunctionNode } from '../../../typed/syntax-views.mts';
import { countedLoop } from '../positional-reads.mts';

export type Walk = {
  readonly node: TSESTree.Node;
  readonly body: TSESTree.Node;
  readonly list: TSESTree.Node;
};

const PLAIN_STEPS = new Set<string>([
  AST_NODE_TYPES.BlockStatement,
  AST_NODE_TYPES.ExpressionStatement,
  AST_NODE_TYPES.IfStatement,
]);

function listOf(node: TSESTree.Node): TSESTree.Node {
  const value = unwrapped(node);
  const member = value.type === AST_NODE_TYPES.CallExpression ? calledMember(value) : undefined;
  return member !== undefined && memberName(member) === 'entries' ? member.object : value;
}

function isIndex(node: TSESTree.Node, index: string): boolean {
  return node.type === AST_NODE_TYPES.Identifier && node.name === index;
}

function addsOne({ operator, right }: TSESTree.AssignmentExpression): boolean {
  return operator === '+=' && right.type === AST_NODE_TYPES.Literal && right.value === 1;
}

function stepsByOne({ update }: TSESTree.ForStatement, index: string): boolean {
  if (update?.type === AST_NODE_TYPES.UpdateExpression) {
    return update.operator === '++' && isIndex(update.argument, index);
  }
  return (
    update?.type === AST_NODE_TYPES.AssignmentExpression &&
    addsOne(update) &&
    isIndex(update.left, index)
  );
}

function setsIndex(body: TSESTree.Node, index: string): boolean {
  return someNode(body, (node) => isIndex(node, index) && isAssignmentTarget(node));
}

function countedWalk(loop: TSESTree.ForStatement): Walk | undefined {
  const counted = countedLoop(loop);
  return counted !== undefined &&
    counted.isFromStart &&
    stepsByOne(loop, counted.index) &&
    !setsIndex(loop.body, counted.index)
    ? { node: loop, body: loop.body, list: counted.bound }
    : undefined;
}

function calledWalk(callback: FunctionNode): Walk | undefined {
  const call = callback.parent;
  const member = call.type === AST_NODE_TYPES.CallExpression ? calledMember(call) : undefined;
  return member !== undefined &&
    memberName(member) === 'forEach' &&
    call.parent?.type === AST_NODE_TYPES.ExpressionStatement
    ? { node: call.parent, body: callback.body, list: member.object }
    : undefined;
}

export function walkAround(push: TSESTree.CallExpression): Walk | undefined {
  const holder = ancestorsOf(push).find(({ type }) => !PLAIN_STEPS.has(type));
  if (holder?.type === AST_NODE_TYPES.ForOfStatement) {
    return { node: holder, body: holder.body, list: listOf(holder.right) };
  }
  if (holder?.type === AST_NODE_TYPES.ForStatement) {
    return countedWalk(holder);
  }
  return holder !== undefined && isFunction(holder) ? calledWalk(holder) : undefined;
}
