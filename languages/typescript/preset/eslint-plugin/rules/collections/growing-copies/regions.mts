import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf, contains, variableNamed, type SourceCode } from '../../typed/node-views.mts';
import { isFunction } from '../../typed/syntax-views.mts';
import {
  allNodes,
  callbackRole,
  LOOPS,
  memberChain,
  memberName,
  outerOf,
} from '../costly-forms/repeated-runs.mts';
import { onlyFixedRepeats } from '../costly-forms/scans/fixed-repeats.mts';

export type Rewrite = {
  readonly site: TSESTree.AssignmentExpression;
  readonly listeners: boolean;
};

const LISTENING = new Set(['addEventListener', 'addListener', 'on', 'prependListener']);
const STREAMED = new Set<unknown>(['data', 'message']);
const LEAVING = new Set<string>([
  AST_NODE_TYPES.BreakStatement,
  AST_NODE_TYPES.ReturnStatement,
  AST_NODE_TYPES.ThrowStatement,
]);

function isDataListener(fn: TSESTree.Node): boolean {
  const call = fn.parent;
  if (call?.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const [event, listener] = call.arguments;
  return (
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    LISTENING.has(memberName(call.callee) ?? '') &&
    event?.type === AST_NODE_TYPES.Literal &&
    STREAMED.has(event.value) &&
    listener === fn
  );
}

function isRepeatedPart(loop: TSESTree.Node, child: TSESTree.Node): boolean {
  return (
    LOOPS.has(loop.type) &&
    (('body' in loop && loop.body === child) ||
      ('test' in loop && loop.test === child) ||
      ('update' in loop && loop.update === child))
  );
}

function repeatedRegion(node: TSESTree.Node, listeners: boolean): TSESTree.Node | undefined {
  const chain = [node, ...ancestorsOf(node)];
  const found = chain.findIndex(
    (ancestor, at) => isFunction(ancestor) || isRepeatedPart(ancestor, chain[at - 1] ?? node),
  );
  const region = chain[found];
  if (region === undefined || !isFunction(region)) {
    return region;
  }
  const repeats = callbackRole(region) === 'callback' || (listeners && isDataListener(region));
  return repeats ? region : undefined;
}

function targetRoot(
  node: TSESTree.Node,
): TSESTree.Identifier | TSESTree.ThisExpression | undefined {
  const chain = memberChain(node);
  const fixedKeys = chain.every(
    (link) =>
      link.type !== AST_NODE_TYPES.MemberExpression ||
      !link.computed ||
      link.property.type === AST_NODE_TYPES.Literal,
  );
  const root = chain.at(-1);
  return fixedKeys &&
    (root?.type === AST_NODE_TYPES.Identifier || root?.type === AST_NODE_TYPES.ThisExpression)
    ? root
    : undefined;
}

function boundaryOf(
  sourceCode: SourceCode,
  root: TSESTree.Identifier | TSESTree.ThisExpression,
): TSESTree.Node {
  const declared =
    root.type === AST_NODE_TYPES.Identifier
      ? variableNamed(sourceCode, root)?.defs[0]?.name
      : ancestorsOf(root).find((node) => node.type === AST_NODE_TYPES.ClassBody);
  return declared ?? sourceCode.ast;
}

function startsAgain(
  sourceCode: SourceCode,
  region: TSESTree.Node,
  site: TSESTree.AssignmentExpression,
): boolean {
  const written = sourceCode.getText(site.left);
  return allNodes(region).some((node) => {
    if (node.type !== AST_NODE_TYPES.AssignmentExpression || node === site) {
      return false;
    }
    const other = sourceCode.getText(node.left);
    return other === written || written.startsWith(`${other}.`);
  });
}

function leavesAfter(site: TSESTree.AssignmentExpression): boolean {
  const block = outerOf(site).parent?.parent;
  const last = block?.type === AST_NODE_TYPES.BlockStatement ? block.body.at(-1) : undefined;
  return LEAVING.has(last?.type ?? '');
}

export function growsEveryPass(sourceCode: SourceCode, { site, listeners }: Rewrite): boolean {
  const region = repeatedRegion(site, listeners);
  const root = targetRoot(site.left);
  if (region === undefined || root === undefined) {
    return false;
  }
  const boundary = boundaryOf(sourceCode, root);
  return !(
    contains(region, boundary) ||
    startsAgain(sourceCode, region, site) ||
    leavesAfter(site) ||
    onlyFixedRepeats(sourceCode, site, boundary)
  );
}

export function assignedFrom(value: TSESTree.Node): TSESTree.AssignmentExpression | undefined {
  const outer = outerOf(value);
  const { parent } = outer;
  return parent?.type === AST_NODE_TYPES.AssignmentExpression &&
    parent.operator === '=' &&
    parent.right === outer
    ? parent
    : undefined;
}
