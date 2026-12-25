import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../../shared/lists/lists.mts';
import { stringValue } from '../../../../analysis/constant-resolution.mts';
import { matches } from '../../../../lifecycles/shared/scopes.mts';
import { callName, namespaceMember, type Context } from '../../../../security/security-values.mts';
import { isBooleanUse } from '../../../columns/boolean-uses.mts';
import { nextStep } from '../../../query-chains.mts';
import { outerOf } from '../../../result-uses.mts';
import { carrierCall, isWait } from './carried-rows.mts';

type MaybeNode = TSESTree.Node | undefined;

const PROMISE = 'Promise';
const ALL_SETTLED = 'allSettled';
const RUNNER =
  /^(?:(?:execute|query|run)(?:Raw)?(?:$|All|First|One|Quer|Rows?|Select|SQL|Sql|Statement|Take|With)|takeFirst)/u;

function allCall(call: MaybeNode): MaybeNode {
  return call?.type === AST_NODE_TYPES.CallExpression &&
    ([PROMISE, 'Effect'].some((owner) => namespaceMember(call, owner) === 'all') ||
      namespaceMember(call, PROMISE) === ALL_SETTLED)
    ? call
    : undefined;
}

export function isSettledList(site: TSESTree.Node): boolean {
  const call = site.parent?.parent;
  return (
    call?.type === AST_NODE_TYPES.CallExpression && namespaceMember(call, PROMISE) === ALL_SETTLED
  );
}

function declaredPattern(value: TSESTree.Node, index: number): MaybeNode {
  const declarator = outerOf(value).parent;
  return declarator?.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.id.type === AST_NODE_TYPES.ArrayPattern
    ? (declarator.id.elements[index] ?? undefined)
    : undefined;
}

export function parallelPattern(context: Context, site: TSESTree.Node): MaybeNode {
  const list = site.parent;
  const all = allCall(list?.parent);
  if (list?.type !== AST_NODE_TYPES.ArrayExpression || all === undefined) {
    return undefined;
  }
  const waited = (carrierCall(context, all) ?? all).parent;
  const index = list.elements.findIndex((element) => element === site);
  return isWait(waited) ? declaredPattern(waited, index) : undefined;
}

export function runnerCall(site: TSESTree.Node): TSESTree.CallExpression | undefined {
  const { parent } = site;
  if (parent?.type !== AST_NODE_TYPES.CallExpression || parent.callee === site) {
    return undefined;
  }
  return matches(RUNNER, callName(parent)) ? parent : undefined;
}

/** Whether `site` is the list in `expect(rows).toHaveLength(1)`. */
export function isLengthAssertion(site: TSESTree.Node): boolean {
  const { parent } = site;
  const isExpected =
    parent?.type === AST_NODE_TYPES.CallExpression &&
    parent.arguments[0] === site &&
    callName(parent) === 'expect';
  const assertion = isExpected ? nextStep(parent) : undefined;
  return assertion !== undefined && callName(assertion) === 'toHaveLength';
}

export function isPresenceTest(node: TSESTree.Node): boolean {
  const path = [outerOf(node)];
  for (const site of path) {
    const { parent } = site;
    const isLogical = parent?.type === AST_NODE_TYPES.LogicalExpression && parent.operator !== '??';
    if (isLogical && parent.operator === '&&' && parent.left === site) {
      return true;
    }
    appendAll(path, isLogical ? [outerOf(parent)] : []);
  }
  return path.some((site) => isBooleanUse(site));
}

export function isWritten(member: TSESTree.Node): boolean {
  const { parent } = member;
  return (
    parent?.type === AST_NODE_TYPES.UpdateExpression ||
    (parent?.type === AST_NODE_TYPES.AssignmentExpression && parent.left === member)
  );
}

export function elementOf(
  member: TSESTree.MemberExpression,
  name: string | undefined,
): TSESTree.Node | undefined {
  if (name === 'at') {
    return nextStep(member.object);
  }
  return member.computed && stringValue(member.property) === undefined ? member : undefined;
}

/** The choice between `site` and another value that the code goes on with. */
export function choiceOf(site: TSESTree.Node): TSESTree.Node | undefined {
  const { parent } = site;
  const isChoice =
    (parent?.type === AST_NODE_TYPES.ConditionalExpression && parent.test !== site) ||
    (parent?.type === AST_NODE_TYPES.LogicalExpression && parent.operator !== '&&');
  return isChoice ? parent : undefined;
}
