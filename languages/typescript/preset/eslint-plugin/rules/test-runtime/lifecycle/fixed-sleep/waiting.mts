import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { SourceContext } from '../../../analysis/constant-resolution.mts';
import { memberName } from '../../../analysis/test-code-analysis.mts';
import { nameOf } from '../../../typed/node-views.mts';
import { chainOf } from '../../../../../../../../shared/traversal.mts';
import { lastOf } from '../../../../../../../../shared/lists/lists.mts';
import { enclosingFunction } from '../../../../test-quality/test-calls.mts';
import { ancestorsOf, argumentOwner, descendantsOf, given, referencesTo } from './flow.mts';

const CHAINED = new Set(['then', 'catch', 'finally']);
const ALL = new Set(['all', 'allSettled']);
const LOOPS = new Set<AST_NODE_TYPES>([
  AST_NODE_TYPES.WhileStatement,
  AST_NODE_TYPES.DoWhileStatement,
  AST_NODE_TYPES.ForStatement,
]);
const MAX_DEPTH = 4;

function nextInChain(current: TSESTree.Node): TSESTree.Node | undefined {
  const member = current.parent;
  const chains =
    member?.type === AST_NODE_TYPES.MemberExpression &&
    member.object === current &&
    CHAINED.has(memberName(member) ?? '') &&
    member.parent.type === AST_NODE_TYPES.CallExpression;
  return chains ? member.parent : undefined;
}

export function chained(node: TSESTree.Node): TSESTree.Node {
  return lastOf(chainOf<TSESTree.Node>(node, nextInChain), node);
}

function joinedInAll(node: TSESTree.Node): boolean {
  const { parent } = node;
  const call = parent?.type === AST_NODE_TYPES.ArrayExpression ? argumentOwner(parent) : undefined;
  return (
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    nameOf(call.callee.object) === 'Promise' &&
    ALL.has(memberName(call.callee) ?? '')
  );
}

function isArrowBody(value: TSESTree.Node, parent?: TSESTree.Node): parent is TSESTree.Node {
  return parent?.type === AST_NODE_TYPES.ArrowFunctionExpression && parent.body === value;
}

function keptIn(value: TSESTree.Node, parent?: TSESTree.Node): TSESTree.Identifier | undefined {
  return parent?.type === AST_NODE_TYPES.VariableDeclarator &&
    parent.init === value &&
    parent.id.type === AST_NODE_TYPES.Identifier
    ? parent.id
    : undefined;
}

function handedStraightBack(value: TSESTree.Node, parent?: TSESTree.Node): boolean {
  return (
    parent?.type === AST_NODE_TYPES.AwaitExpression ||
    parent?.type === AST_NODE_TYPES.ReturnStatement ||
    joinedInAll(value)
  );
}

function returnedToTheRunner(value: TSESTree.Node): boolean {
  const { parent } = value;
  if (!isArrowBody(value, parent)) {
    return false;
  }
  const owner = argumentOwner(parent);
  return owner !== undefined && given(owner) !== 'away';
}

function keptReferences(context: SourceContext, value: TSESTree.Node): TSESTree.Node[] {
  const id = keptIn(value, value.parent);
  return id === undefined ? [] : referencesTo(context, id);
}

export function waited(context: SourceContext, node: TSESTree.Node): boolean {
  const pending = [{ node, depth: 0 }];
  const expanded = new Set<TSESTree.Node>();
  for (const step of pending) {
    const value = chained(step.node);
    if (handedStraightBack(value, value.parent) || returnedToTheRunner(value)) {
      return true;
    }
    const further = step.depth < MAX_DEPTH && !expanded.has(value);
    expanded.add(value);
    for (const reference of further ? keptReferences(context, value) : []) {
      pending.push({ node: reference, depth: step.depth + 1 });
    }
  }
  return false;
}

function waitsForACondition(looped: TSESTree.Node): boolean {
  if (
    looped.type === AST_NODE_TYPES.WhileStatement ||
    looped.type === AST_NODE_TYPES.DoWhileStatement
  ) {
    return true;
  }
  return (
    looped.type === AST_NODE_TYPES.ForStatement &&
    (looped.test?.type === AST_NODE_TYPES.LogicalExpression ||
      descendantsOf(looped).some(
        (node) =>
          node.type === AST_NODE_TYPES.BreakStatement ||
          node.type === AST_NODE_TYPES.ReturnStatement,
      ))
  );
}

function ancestorsInFunction(node: TSESTree.Node): TSESTree.Node[] {
  const boundary = enclosingFunction(node);
  const ancestors = ancestorsOf(node);
  return boundary === undefined ? ancestors : ancestors.slice(0, ancestors.indexOf(boundary));
}

export function polls(node: TSESTree.Node): boolean {
  return ancestorsInFunction(node).some(waitsForACondition);
}

export function polled(node: TSESTree.Node): boolean {
  return ancestorsInFunction(node).some((ancestor) => LOOPS.has(ancestor.type));
}
