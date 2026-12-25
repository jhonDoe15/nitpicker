import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
  resolveConstant,
  resolveFunction,
} from '../../analysis/constant-resolution.mts';
import { memberName, staticKey, unwrapped, type Context } from '../../security/security-values.mts';
import { lastOf } from '../../../../../../../shared/lists/lists.mts';
import { ancestorsOf, contains } from '../../analysis/ancestry/ancestry.mts';
import { chainOf } from '../../../../../../../shared/traversal.mts';
import { isFunction } from '../../typed/syntax-views.mts';
import {
  assignmentTo,
  calledName,
  isEmptyValue,
  isOwnField,
  methodOf,
  ownMethods,
  PICKS_NEXT,
  RETRY_OPTIONS,
} from './built-clients.mts';
import { everyNode, namesReadBy } from './failures/read-names.mts';
import type { OuterRetry } from './outer-retries.mts';

const MUTATORS = new Set([
  'push',
  'unshift',
  'splice',
  'pop',
  'shift',
  'set',
  'delete',
  'append',
  'add',
]);
const SWITCHES = /rotat|switch|fallback|exhaust|mark|disable|advance/iu;
const STREAM_COMMAND = /Stream\w*Command$/u;
const UPLOADS = new Set(['Body', 'file']);
const STREAMS = /createReadStream|readable/iu;
const RETRY_VARIABLES = new Set(['AWS_MAX_ATTEMPTS', 'AWS_RETRY_MODE']);

function isPattern(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.ArrayPattern || node.type === AST_NODE_TYPES.ObjectPattern;
}

function isPatternTarget(node: TSESTree.Node): boolean {
  return ancestorsOf(node).some(
    (parent) =>
      parent.type === AST_NODE_TYPES.AssignmentExpression &&
      isPattern(parent.left) &&
      contains(parent.left, node),
  );
}

function isLastStep(call: TSESTree.Node): boolean {
  const around = ancestorsOf(call);
  const end = around.findIndex((node) => isFunction(node));
  return around
    .slice(0, end === -1 ? undefined : end)
    .some(
      ({ type }) =>
        type === AST_NODE_TYPES.ReturnStatement || type === AST_NODE_TYPES.ThrowStatement,
    );
}

function isMutated(target: TSESTree.Node): boolean {
  const { parent } = target;
  return (
    target.type === AST_NODE_TYPES.MemberExpression &&
    parent?.type === AST_NODE_TYPES.CallExpression &&
    parent.callee === target &&
    MUTATORS.has(String(memberName(target)))
  );
}

function isRewritten(target: TSESTree.Node): boolean {
  const { parent } = target;
  const isDeleted = parent?.type === AST_NODE_TYPES.UnaryExpression && parent.operator === 'delete';
  const assignment = assignmentTo(target);
  return (
    isDeleted ||
    parent?.type === AST_NODE_TYPES.UpdateExpression ||
    (assignment !== undefined && !isEmptyValue(assignment.right))
  );
}

function isChange(node: TSESTree.Node): boolean {
  const chain = chainOf(node, (link) =>
    link.parent?.type === AST_NODE_TYPES.MemberExpression && link.parent.object === link
      ? link.parent
      : undefined,
  );
  const target = lastOf(chain, node);
  return isMutated(target) || isPatternTarget(target) || isRewritten(target);
}

function codeRunBetween(
  context: Context,
  request: TSESTree.CallExpression,
  whole: TSESTree.Node,
): TSESTree.Node[] {
  const calls = everyNode(context, whole)
    .filter((node) => node.type === AST_NODE_TYPES.CallExpression)
    .filter((node) => !contains(request, node));
  const called = calls.flatMap((call) => {
    const found = resolveFunction(context, unwrapped(call.callee));
    return found !== undefined && isFunction(found) ? [found] : methodOf(call);
  });
  return [whole, ...called.filter((node) => !contains(node, request))];
}

function changesOwnField(
  context: Context,
  values: ReadonlySet<TSESTree.Node>,
  regions: readonly TSESTree.Node[],
): boolean {
  const changed = regions
    .flatMap((region) => everyNode(context, region))
    .filter((node) => node.type === AST_NODE_TYPES.ThisExpression)
    .filter((node) => isChange(node))
    .map(({ parent }) => parent)
    .filter((node) => node.type === AST_NODE_TYPES.MemberExpression)
    .map((field) => memberName(field));
  return [...values]
    .flatMap((value) => everyNode(context, value))
    .some((node) => changed.some((name) => name !== undefined && isOwnField(node, name)));
}

function valuesInside(
  context: Context,
  name: TSESTree.Identifier,
  whole: TSESTree.Node,
): TSESTree.Node[] {
  const definitions = findVariable(context, name, name.name)?.defs ?? [];
  return definitions.flatMap(({ node }) =>
    node.type === AST_NODE_TYPES.VariableDeclarator && node.init !== null && contains(whole, node)
      ? [node.init]
      : [],
  );
}

function codeBehind(context: Context, value: TSESTree.Node): TSESTree.Node[] {
  return everyNode(context, value).flatMap((node) => {
    if (node.type === AST_NODE_TYPES.MemberExpression) {
      const owner = ancestorsOf(node).find(({ type }) => type === AST_NODE_TYPES.ClassBody);
      const isOwn = node.object.type === AST_NODE_TYPES.ThisExpression;
      return isOwn && owner?.type === AST_NODE_TYPES.ClassBody
        ? ownMethods(owner, memberName(node))
        : [];
    }
    const called =
      node.type === AST_NODE_TYPES.CallExpression
        ? resolveFunction(context, unwrapped(node.callee))
        : undefined;
    return called !== undefined && isFunction(called) ? [called.body] : [];
  });
}

function changesName(
  context: Context,
  name: TSESTree.Identifier,
  { params, regions }: Record<'params' | 'regions', readonly TSESTree.Node[]>,
): boolean {
  const variable = findVariable(context, name, name.name);
  const isParam = variable?.defs.some((definition) =>
    params.some((param) => contains(param, definition.name)),
  );
  return (
    isParam === true ||
    variable?.references.some(
      ({ identifier }) =>
        isChange(identifier) && regions.some((region) => contains(region, identifier)),
    ) === true
  );
}

function picksAnother(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.CallExpression && PICKS_NEXT.test(calledName(node));
}

function isUpload(node: TSESTree.Node): boolean {
  return (
    (node.type === AST_NODE_TYPES.Property && UPLOADS.has(String(staticKey(node)))) ||
    (node.type === AST_NODE_TYPES.CallExpression && STREAMS.test(calledName(node)))
  );
}

export function sendsTheSameRequest(
  context: Context,
  request: TSESTree.CallExpression,
  { whole, params }: OuterRetry,
): boolean {
  const regions = codeRunBetween(context, request, whole);
  const read = new Set<TSESTree.Node>([request]);
  for (const value of read) {
    const names = namesReadBy(context, value);
    if (names.some((name) => changesName(context, name, { params, regions }))) {
      return false;
    }
    const inside = names.flatMap((name) => valuesInside(context, name, whole));
    for (const next of [...inside, ...codeBehind(context, value)]) {
      read.add(next);
    }
  }
  const sent = [...read].flatMap((value) => everyNode(context, value));
  const isSwitched = everyNode(context, whole).some(
    (node) =>
      node.type === AST_NODE_TYPES.CallExpression &&
      SWITCHES.test(calledName(node)) &&
      !isLastStep(node),
  );
  return !(
    isSwitched ||
    sent.some((node) => picksAnother(node) || isUpload(node)) ||
    changesOwnField(context, read, regions)
  );
}

function isStreamed(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.Property &&
    staticKey(node) === 'stream' &&
    !(node.value.type === AST_NODE_TYPES.Literal && node.value.value === false)
  );
}

export function readsStream(
  context: Context,
  request: TSESTree.CallExpression,
  attempt: TSESTree.Node,
): boolean {
  const sent = request.arguments.flatMap((each) => [each, resolveConstant(context, each)]);
  const streams = sent.flatMap((each) => everyNode(context, each)).some((node) => isStreamed(node));
  return (
    streams ||
    everyNode(context, attempt).some(
      (node) =>
        (node.type === AST_NODE_TYPES.NewExpression &&
          STREAM_COMMAND.test(context.sourceCode.getText(node.callee))) ||
        (node.type === AST_NODE_TYPES.ForOfStatement && node.await) ||
        (node.type === AST_NODE_TYPES.YieldExpression && node.delegate),
    )
  );
}

function setsRetries(node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.Identifier) {
    return RETRY_VARIABLES.has(node.name);
  }
  return (
    node.type === AST_NODE_TYPES.AssignmentExpression &&
    node.left.type === AST_NODE_TYPES.MemberExpression &&
    node.left.object.type !== AST_NODE_TYPES.ThisExpression &&
    RETRY_OPTIONS.has(String(memberName(node.left)))
  );
}

export function setsRetriesLater(context: Context): boolean {
  return everyNode(context, context.sourceCode.ast).some(setsRetries);
}
