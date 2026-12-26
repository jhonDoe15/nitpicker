import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { stringValue } from '../../security/security-values.mts';
import { TYPE_ASSERTIONS, unwrapOf } from '../../typed/syntax-views.mts';

export type OrmSite = { readonly table: string | undefined };
export type ChainStep = {
  readonly name: string | undefined;
  readonly args: readonly TSESTree.Node[] | undefined;
};
export type CallChain = { readonly root: string | undefined; readonly steps: ChainStep[] };

type Found = {
  readonly step?: ChainStep;
  readonly next?: TSESTree.Node;
  readonly root?: string | undefined;
};

const CALL = AST_NODE_TYPES.CallExpression;
const MEMBER = AST_NODE_TYPES.MemberExpression;

const WRAPPERS = [
  ...TYPE_ASSERTIONS,
  AST_NODE_TYPES.TSNonNullExpression,
  AST_NODE_TYPES.ChainExpression,
  AST_NODE_TYPES.AwaitExpression,
];

function unwrapped(node: TSESTree.Node): TSESTree.Node {
  return unwrapOf(node, WRAPPERS);
}

function memberName(member: TSESTree.MemberExpression): string | undefined {
  return member.computed ? stringValue(member.property) : member.property.name;
}

function rootName(node: TSESTree.Node): string | undefined {
  if (node.type === AST_NODE_TYPES.Identifier) {
    return node.name;
  }
  return node.type === AST_NODE_TYPES.ThisExpression ? 'this' : undefined;
}

function callStep(current: TSESTree.CallExpression): Found {
  const callee = unwrapped(current.callee);
  if (callee.type === MEMBER) {
    return {
      step: { name: memberName(callee), args: current.arguments },
      next: unwrapped(callee.object),
    };
  }
  const name = callee.type === AST_NODE_TYPES.Identifier ? callee.name : undefined;
  return { step: { name, args: current.arguments }, root: name };
}

function stepOf(current: TSESTree.Node): Found {
  if (current.type === CALL) {
    return callStep(current);
  }
  if (current.type === MEMBER) {
    return {
      step: { name: memberName(current), args: undefined },
      next: unwrapped(current.object),
    };
  }
  return { root: rootName(current) };
}

export function callChain(call: TSESTree.Node): CallChain {
  const steps: ChainStep[] = [];
  const pending = [unwrapped(call)];
  let root: string | undefined;
  for (const current of pending) {
    const found = stepOf(current);
    if (found.step !== undefined) {
      steps.push(found.step);
    }
    root = found.root;
    if (found.next !== undefined) {
      pending.push(found.next);
    }
  }
  return { root, steps: steps.toReversed() };
}

export function firstString(args: readonly TSESTree.Node[] | undefined): string | undefined {
  return stringValue(args?.[0]);
}
