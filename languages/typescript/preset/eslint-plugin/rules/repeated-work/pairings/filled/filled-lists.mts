import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { methodCallOn } from '../../../collections/costly-forms/repeated-runs.mts';
import type { SourceCode } from '../../../typed/node-views.mts';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';
import { listNamed } from '../guards/list-lengths.mts';
import { mayChange, onlyReads, type Variable } from '../guards/unchanged-lists.mts';
import { emptyDeclaration } from './empty-lists.mts';
import { keepsEveryElement } from './left-out.mts';
import { walkAround, type Walk } from './walks.mts';

export type Filled = 'each' | 'fewer';
type Pair = readonly [TSESTree.Node, TSESTree.Node];

function pushedOnce(use: TSESTree.Node): TSESTree.CallExpression | undefined {
  const method = methodCallOn(use);
  const call = method?.name === 'push' ? method.call : undefined;
  const isOne =
    call?.arguments.length === 1 && call.arguments[0]?.type !== AST_NODE_TYPES.SpreadElement;
  return isOne ? call : undefined;
}

function solePush({ references }: Variable): TSESTree.CallExpression | undefined {
  const [change, ...others] = references
    .filter(({ init }) => init !== true)
    .filter((reference) => reference.isWrite() || !onlyReads(reference.identifier));
  return change === undefined || others.length > 0 ? undefined : pushedOnce(change.identifier);
}

function isWholeWalk(
  { node }: Walk,
  declarator: TSESTree.VariableDeclarator,
  at: TSESTree.Node,
): boolean {
  const block = declarator.parent.parent;
  const holder = node.parent?.type === AST_NODE_TYPES.LabeledStatement ? node.parent : node;
  return holder.parent === block && at.range[0] >= node.range[1] && ancestorsOf(at).includes(block);
}

function loopFilling(list: Variable) {
  const declarator = emptyDeclaration(list);
  const push = solePush(list);
  const walk = push && walkAround(push);
  return declarator === undefined || push === undefined || walk === undefined
    ? undefined
    : { declarator, push, walk };
}

function filledBy(sourceCode: SourceCode, [node, other]: Pair, at: TSESTree.Node) {
  const list = listNamed(sourceCode, node);
  const filling = list && loopFilling(list);
  const walked = filling && listNamed(sourceCode, filling.walk.list);
  if (filling === undefined || walked === undefined || walked !== listNamed(sourceCode, other)) {
    return undefined;
  }
  const { declarator, walk } = filling;
  return isWholeWalk(walk, declarator, at) && !mayChange([walked, walked], walk.node)
    ? filling
    : undefined;
}

export function filledFrom(
  sourceCode: SourceCode,
  pair: Pair,
  at: TSESTree.Node,
): Filled | undefined {
  const found = filledBy(sourceCode, pair, at);
  const isKept = found && keepsEveryElement(sourceCode, found, at);
  if (isKept === undefined) {
    return undefined;
  }
  return isKept ? 'each' : 'fewer';
}
