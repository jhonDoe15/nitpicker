import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { FileContext, SourceCode } from '../../typed/node-views.mts';
import { ancestorsOf, contains, variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { isFunction } from '../../typed/syntax-views.mts';
import {
  calledMember,
  callbackRole,
  LOOPS,
  memberChain,
  memberName,
  outerOf,
} from '../costly-forms/repeated-runs.mts';
import { onlyFixedRepeats } from '../costly-forms/scans/fixed-repeats.mts';
import { runsOnce } from '../costly-forms/scans/repetition.mts';
import { addsNothingNew, rewrites, staysShort } from './kept-short.mts';

type Held = {
  readonly region: TSESTree.Node;
  readonly boundary: TSESTree.Node;
  readonly listeners: boolean;
};

type Rewrite = {
  readonly site: TSESTree.AssignmentExpression;
  readonly listeners: boolean;
};

const LISTENING = new Set(['addEventListener', 'addListener', 'on', 'prependListener']);
const STREAMED = new Set<unknown>(['data', 'message']);

function isStreamEvent(event: TSESTree.Node | undefined): boolean {
  return event?.type === AST_NODE_TYPES.Literal && STREAMED.has(event.value);
}

function isDataListener(fn: TSESTree.Node): boolean {
  const call = fn.parent;
  if (call?.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const [event, listener] = call.arguments;
  const callee = calledMember(call);
  const listens = callee !== undefined && LISTENING.has(memberName(callee) ?? '');
  return listens && listener === fn && isStreamEvent(event);
}

function isRepeatedPart(loop: TSESTree.Node, child: TSESTree.Node): boolean {
  return (
    LOOPS.has(loop.type) &&
    (('body' in loop && loop.body === child) ||
      ('test' in loop && loop.test === child) ||
      ('update' in loop && loop.update === child))
  );
}

export function isCalledAtOnce(fn: TSESTree.Node): boolean {
  const outer = outerOf(fn);
  return outer.parent?.type === AST_NODE_TYPES.CallExpression && outer.parent.callee === outer;
}

export function repeatedRegion(node: TSESTree.Node, listeners: boolean): TSESTree.Node | undefined {
  const chain = [node, ...ancestorsOf(node)];
  const found = chain.findIndex(
    (ancestor, at) =>
      (isFunction(ancestor) && !isCalledAtOnce(ancestor)) ||
      isRepeatedPart(ancestor, chain[at - 1] ?? node),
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

const GLOBALS = new Set(['document', 'window']);

function isLiveGlobal(sourceCode: SourceCode, root: TSESTree.Node): boolean {
  return (
    root.type === AST_NODE_TYPES.Identifier &&
    GLOBALS.has(root.name) &&
    (variableNamed(sourceCode, root)?.defs.length ?? 0) === 0
  );
}

function enclosingFunction(node: TSESTree.Node): TSESTree.Node | undefined {
  return ancestorsOf(node).find((ancestor) => isFunction(ancestor));
}

function setsUp(write: TSESTree.Node, listener: TSESTree.Node): boolean {
  const added = listener.parent;
  return (
    added !== undefined &&
    write.range[1] <= added.range[0] &&
    enclosingFunction(write) === enclosingFunction(added)
  );
}

function rewrittenElsewhere(
  sourceCode: SourceCode,
  site: TSESTree.AssignmentExpression,
  { boundary, listening }: { boundary: TSESTree.Node; listening: TSESTree.Node },
): boolean {
  return rewrites(sourceCode, { region: sourceCode.ast, site }, (node) => {
    const root = targetRoot(node);
    return (
      root !== undefined && boundaryOf(sourceCode, root) === boundary && !setsUp(node, listening)
    );
  });
}

function isStartedAgain(
  sourceCode: SourceCode,
  site: TSESTree.AssignmentExpression,
  { region, boundary, listeners }: Held,
): boolean {
  if (contains(region, boundary) || rewrites(sourceCode, { region, site })) {
    return true;
  }
  const listening = listeners && isDataListener(region) ? region : undefined;
  return listening !== undefined && rewrittenElsewhere(sourceCode, site, { boundary, listening });
}

function isBounded(
  context: FileContext,
  site: TSESTree.AssignmentExpression,
  { region, boundary }: Held,
): boolean {
  return (
    staysShort(context.sourceCode, region, site) ||
    addsNothingNew(context.sourceCode, region, site) ||
    runsOnce(site, boundary) ||
    onlyFixedRepeats(context, site, boundary)
  );
}

export function growsEveryPass(context: FileContext, { site, listeners }: Rewrite): boolean {
  const region = repeatedRegion(site, listeners);
  const root = targetRoot(site.left);
  if (region === undefined || root === undefined || isLiveGlobal(context.sourceCode, root)) {
    return false;
  }
  const held = { region, boundary: boundaryOf(context.sourceCode, root), listeners };
  return !(isStartedAgain(context.sourceCode, site, held) || isBounded(context, site, held));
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
