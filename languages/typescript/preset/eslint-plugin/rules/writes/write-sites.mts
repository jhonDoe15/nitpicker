import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../analysis/constant-resolution.mts';
import { calleeMethod, callsWithin, heldScope } from '../effects/held-scopes.mts';
import type { HeldScope } from '../effects/scopes/scope-types.mts';
import type { Context } from '../security/security-values.mts';
import type { Effects } from '../support/io/call-tags.mts';
import { estreeCallView } from '../support/io/call-views.mts';
import { nameOf } from '../typed/node-views.mts';
import { ancestorsOf, contains } from '../analysis/ancestry/ancestry.mts';

export type Site = {
  readonly call: TSESTree.CallExpression | TSESTree.TaggedTemplateExpression;
  readonly effects: Effects;
};
type Callback = TSESTree.ArrowFunctionExpression | TSESTree.FunctionExpression;

const RUNNER_BEGINS = new Set<string | undefined>(['startTransaction', 'beginTransaction']);
const RUNNER_ENDS = new Set<string | undefined>([
  'commit',
  'commitTransaction',
  'rollback',
  'rollbackTransaction',
]);

function isCallback(node: TSESTree.Node): node is Callback {
  return (
    node.type === AST_NODE_TYPES.ArrowFunctionExpression ||
    node.type === AST_NODE_TYPES.FunctionExpression
  );
}

function isCommittedBefore(write: Site, publish: Site, context: Context): boolean {
  const scope = heldScope('transaction', write.call, context);
  const closing = scope?.closing;
  return closing !== undefined && closing.range[1] <= publish.call.range[0];
}

function isInAfterCommitHook(call: TSESTree.Node, unit: TSESTree.Node): boolean {
  return ancestorsOf(call)
    .filter(
      (ancestor): ancestor is Callback =>
        isCallback(ancestor) && contains(unit, ancestor) && ancestor !== unit,
    )
    .some(
      (fn) =>
        fn.parent.type === AST_NODE_TYPES.CallExpression &&
        fn.parent.arguments.some((argument) => argument === fn) &&
        fn.parent.callee.type === AST_NODE_TYPES.MemberExpression &&
        nameOf(fn.parent.callee.property) === 'afterCommit',
    );
}

function handedOn(argument: TSESTree.Node): TSESTree.Node[] {
  return argument.type === AST_NODE_TYPES.ObjectExpression
    ? argument.properties.flatMap((property) =>
        property.type === AST_NODE_TYPES.Property ? [property.value] : [],
      )
    : [argument];
}

function clientUses(call: Site['call']): TSESTree.Node[] {
  const { root } = estreeCallView(call, undefined);
  const given = call.type === AST_NODE_TYPES.CallExpression ? call.arguments.flatMap(handedOn) : [];
  return root === undefined ? given : [root, ...given];
}

function calls(call: Site['call'], methods: ReadonlySet<string | undefined>): boolean {
  return call.type === AST_NODE_TYPES.CallExpression && methods.has(calleeMethod(call));
}

function isSurelyOpen({ opener, root }: HeldScope, publish: Site, { sourceCode }: Context) {
  if (
    opener.type === AST_NODE_TYPES.CallExpression &&
    opener.arguments.some((argument) => isCallback(argument) && argument.body === root)
  ) {
    return true;
  }
  const ended = callsWithin(root, sourceCode.visitorKeys).some(
    (call) =>
      call.range[0] >= opener.range[1] &&
      call.range[1] <= publish.call.range[0] &&
      calls(call, RUNNER_ENDS),
  );
  return calls(opener, RUNNER_BEGINS) && !ended;
}

export function writeInOpenTransaction(
  publish: Site,
  writes: readonly Site[],
  context: Context,
): Site | undefined {
  const scope = heldScope('transaction', publish.call, context);
  if (scope?.param?.type !== AST_NODE_TYPES.Identifier || !isSurelyOpen(scope, publish, context)) {
    return undefined;
  }
  const { calls: held, param } = scope;
  const client = findVariable(context, param, param.name);
  function usesClient(node: TSESTree.Node): boolean {
    return (
      node.type === AST_NODE_TYPES.Identifier &&
      node.name === param.name &&
      findVariable(context, node, node.name) === client
    );
  }
  return writes.find(
    ({ call }) => held.includes(call) && clientUses(call).some((node) => usesClient(node)),
  );
}

export function publishesAfterCommit(
  publish: Site,
  writes: Site[],
  { context, unit }: { readonly context: Context; readonly unit: TSESTree.Node },
): boolean {
  return (
    isInAfterCommitHook(publish.call, unit) ||
    writes.every((write) => isCommittedBefore(write, publish, context))
  );
}
