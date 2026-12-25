import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../analysis/constant-resolution.mts';
import { childrenOf } from '../loops/shapes/loop-shapes.mts';
import type { Context } from '../security/security-values.mts';
import { isOwned } from '../support/flow/scope-owners.mts';
import { estreeRunsWithCaller } from '../support/flow/sync-callbacks.mts';
import { estreeCallView } from '../support/io/call-views.mts';
import type { CallView } from '../support/io/views/call-shapes.mts';
import { cachedValue } from '../../../../../../shared/values/caching/cached-value.mts';
import { nameOf, type SourceCode } from '../typed/node-views.mts';
import { ancestorsOf, contains } from '../analysis/ancestry/ancestry.mts';
import { chainOf } from '../../../../../../shared/traversal.mts';

import { BEGIN_TEXT, END_TEXT, SCOPES, SQL_METHODS, TRANSACTION } from './scopes/scope-words.mts';
import type {
  Branch,
  BodyIndex,
  Call,
  Construct,
  FunctionNode,
  HeldScope,
  Marker,
  OpenerFunction,
  Part,
  Role,
  ScopeKind,
  VisitorKeys,
} from './scopes/scope-types.mts';
import { appendAll, lastOf } from '../../../../../../shared/lists/lists.mts';

const BEGINS = 'begins';
const ENDS = 'ends';
const EXITS = new Set<string>([AST_NODE_TYPES.ReturnStatement, AST_NODE_TYPES.ThrowStatement]);
const bodyIndexes = new WeakMap<TSESTree.Node, Map<ScopeKind, BodyIndex>>();
const callbackScopes = new WeakMap<FunctionNode, HeldScope>();

function isBranch(node: TSESTree.Node): node is Branch {
  return (
    node.type === AST_NODE_TYPES.IfStatement ||
    node.type === AST_NODE_TYPES.CatchClause ||
    node.type === AST_NODE_TYPES.SwitchCase ||
    node.type === AST_NODE_TYPES.ConditionalExpression
  );
}

function hasCallback(call: TSESTree.CallExpression): boolean {
  return call.arguments.some(isFunctionNode);
}

function runsWithCaller(node: TSESTree.Node): boolean {
  return !isFunctionNode(node) || estreeRunsWithCaller(node);
}

export function callsWithin(root: TSESTree.Node, visitorKeys: VisitorKeys): Call[] {
  const calls: Call[] = [];
  const pending = [root];
  for (const node of pending) {
    if (
      node.type === AST_NODE_TYPES.CallExpression ||
      node.type === AST_NODE_TYPES.TaggedTemplateExpression
    ) {
      calls.push(node);
    }
    appendAll(pending, childrenOf(node, visitorKeys).filter(runsWithCaller));
  }
  return calls.toSorted((left, right) => left.range[0] - right.range[0]);
}

export function calleeMethod(call: TSESTree.CallExpression): string | undefined {
  const { callee } = call;
  if (callee.type === AST_NODE_TYPES.MemberExpression) {
    return callee.computed ? undefined : nameOf(callee.property);
  }
  return callee.type === AST_NODE_TYPES.Identifier ? callee.name : undefined;
}

function isCallbackOpener(
  kind: ScopeKind,
  fn: FunctionNode,
  context: Context,
): fn is OpenerFunction {
  const call = fn.parent;
  if (call.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const argumentNodes: readonly TSESTree.Node[] = call.arguments;
  if (!(argumentNodes.includes(fn) && SCOPES[kind].callbacks.has(calleeMethod(call) ?? ''))) {
    return false;
  }
  return isOwned(kind, { call, view: estreeCallView(call, undefined), role: 'callbacks' }, context);
}

function statementText(kind: ScopeKind, method: string, view: CallView): string {
  const [first] = view.args;
  const isSql = kind === TRANSACTION && SQL_METHODS.has(method) && first?.type === 'text';
  return isSql ? first.text : '';
}

function isMarkerCandidate(kind: ScopeKind, method: string): boolean {
  const scope = SCOPES[kind];
  return (
    scope.ends.has(method) ||
    scope.begins.has(method) ||
    (kind === TRANSACTION && SQL_METHODS.has(method))
  );
}

function textRole(kind: ScopeKind, method: string, text: string): Role | undefined {
  if (SCOPES[kind].ends.has(method) || END_TEXT.test(text)) {
    return ENDS;
  }
  return SCOPES[kind].begins.has(method) || BEGIN_TEXT.test(text) ? BEGINS : undefined;
}

function markerRole(kind: ScopeKind, call: Call, context: Context): Role | undefined {
  if (call.type !== AST_NODE_TYPES.CallExpression || hasCallback(call)) {
    return undefined;
  }
  const method = calleeMethod(call);
  if (method === undefined || !isMarkerCandidate(kind, method)) {
    return undefined;
  }
  const view = estreeCallView(call, undefined);
  const role = textRole(kind, method, statementText(kind, method, view));
  return role === BEGINS && !isOwned(kind, { call, view, role }, context) ? undefined : role;
}

function inTest(ancestor: Branch, node: TSESTree.Node): boolean {
  return 'test' in ancestor && ancestor.test !== null && contains(ancestor.test, node);
}

function branchOf(node: TSESTree.Node, body: TSESTree.Node): Branch | undefined {
  const inside = ancestorsOf(node).filter((ancestor) => contains(body, ancestor));
  return inside.find(
    (ancestor): ancestor is Branch => isBranch(ancestor) && !inTest(ancestor, node),
  );
}

function bodyIndex(kind: ScopeKind, body: TSESTree.Node, context: Context): BodyIndex {
  const perBody = cachedValue(bodyIndexes, body, () => new Map<ScopeKind, BodyIndex>());
  return cachedValue(perBody, kind, () => {
    const calls = callsWithin(body, context.sourceCode.visitorKeys);
    const markers = calls.flatMap((call) => {
      const role = markerRole(kind, call, context);
      return role === undefined ? [] : [{ call, role, branch: branchOf(call, body) }];
    });
    return { body, calls, markers, scopes: new Map<Call, HeldScope>() };
  });
}

function closes(marker: Marker, node: TSESTree.Node): boolean {
  return marker.branch === undefined || contains(marker.branch, node);
}

function alternatives(construct: Exclude<Construct, TSESTree.CatchClause>): Part[] {
  if (construct.type === AST_NODE_TYPES.SwitchStatement) {
    const hasDefault = construct.cases.some((each) => each.test === null);
    return hasDefault ? construct.cases.filter((each) => each.consequent.length > 0) : [undefined];
  }
  if (construct.type !== AST_NODE_TYPES.IfStatement) {
    return [construct.consequent, construct.alternate];
  }
  const chain = chainOf<TSESTree.IfStatement>(construct, (each) =>
    each.alternate?.type === AST_NODE_TYPES.IfStatement ? each.alternate : undefined,
  );
  return [...chain.map((each) => each.consequent), chain.at(-1)?.alternate ?? undefined];
}

function statementsOf(part: TSESTree.Node): readonly TSESTree.Node[] {
  if (part.type === AST_NODE_TYPES.BlockStatement) {
    return part.body;
  }
  return part.type === AST_NODE_TYPES.SwitchCase ? part.consequent : [];
}

function exits(part: TSESTree.Node): boolean {
  return EXITS.has(lastOf(statementsOf(part), part).type);
}

function endsAlternative(index: BodyIndex, part: Part): boolean {
  if (part === undefined) {
    return false;
  }
  return (
    exits(part) ||
    index.markers.some((marker) => marker.role === ENDS && contains(part, marker.call))
  );
}

function constructOf(branch: Branch): Construct | undefined {
  if (branch.type === AST_NODE_TYPES.SwitchCase) {
    return branch.parent;
  }
  return chainOf<TSESTree.IfStatement | TSESTree.CatchClause | TSESTree.ConditionalExpression>(
    branch,
    (each) =>
      each.parent.type === AST_NODE_TYPES.IfStatement && each.parent.alternate === each
        ? each.parent
        : undefined,
  ).at(-1);
}

function endsAfter(index: BodyIndex, branch: Branch, node: TSESTree.Node): boolean {
  const construct = constructOf(branch);
  return (
    construct !== undefined &&
    construct.type !== AST_NODE_TYPES.CatchClause &&
    construct.range[1] <= node.range[0] &&
    alternatives(construct).every((part) => endsAlternative(index, part))
  );
}

function reaches(index: BodyIndex, marker: Marker, node: TSESTree.Node): boolean {
  const { branch } = marker;
  return (
    marker.role === BEGINS ||
    branch === undefined ||
    contains(branch, node) ||
    endsAfter(index, branch, node)
  );
}

function openScope(index: BodyIndex, begin: Call): HeldScope {
  const end = index.markers.find(
    (marker) =>
      marker.role === ENDS && marker.call.range[0] >= begin.range[1] && closes(marker, begin),
  )?.call;
  const calls = index.calls.filter(
    (call) =>
      call.range[0] >= begin.range[1] && (end === undefined || call.range[1] <= end.range[0]),
  );
  const root = index.body;
  return {
    opener: begin,
    calls,
    param: estreeCallView(begin, undefined).root,
    closing: end,
    root,
  };
}

function rangeScope(index: BodyIndex, node: TSESTree.Node): HeldScope | undefined {
  const last = index.markers
    .filter((marker) => marker.call.range[1] <= node.range[0])
    .filter((marker) => reaches(index, marker, node))
    .at(-1);
  return last?.role === BEGINS
    ? cachedValue(index.scopes, last.call, () => openScope(index, last.call))
    : undefined;
}

function callbackScope(
  kind: ScopeKind,
  node: TSESTree.Node,
  context: Context,
): HeldScope | undefined {
  for (const fn of ancestorsOf(node).filter(isFunctionNode)) {
    if (isCallbackOpener(kind, fn, context)) {
      return cachedValue(callbackScopes, fn, () => ({
        opener: fn.parent,
        calls: callsWithin(fn.body, context.sourceCode.visitorKeys),
        param: fn.params[0],
        root: fn.body,
        closing: fn.parent.parent.type === AST_NODE_TYPES.AwaitExpression ? fn.parent : undefined,
      }));
    }
    if (!estreeRunsWithCaller(fn)) {
      return undefined;
    }
  }
  return undefined;
}

function unitBody(node: TSESTree.Node, sourceCode: SourceCode): TSESTree.Node {
  const fn = ancestorsOf(node)
    .filter(isFunctionNode)
    .find((each) => !estreeRunsWithCaller(each));
  return fn === undefined ? sourceCode.ast : fn.body;
}

export function heldScope(
  kind: ScopeKind,
  node: TSESTree.Node,
  context: Context,
): HeldScope | undefined {
  const callback = callbackScope(kind, node, context);
  if (callback !== undefined) {
    return callback;
  }
  return rangeScope(bodyIndex(kind, unitBody(node, context.sourceCode), context), node);
}

export function isOnParameter(call: Call, param: TSESTree.Node | undefined): boolean {
  const { root } = estreeCallView(call, undefined);
  return param?.type === AST_NODE_TYPES.Identifier && root?.name === param.name;
}

export function scopeLabel(scope: HeldScope): string {
  return estreeCallView(scope.opener, undefined).label;
}
