import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../../shared/lists/lists.mts';
import { isFunctionNode } from '../../../../analysis/constant-resolution.mts';
import { matches } from '../../../../lifecycles/shared/scopes.mts';
import { callName, namespaceMember } from '../../../../security/security-values.mts';
import { enclosingFunction } from '../../../../typed/syntax-views.mts';
import { isBooleanUse } from '../../../columns/boolean-uses.mts';
import { nextStep } from '../../../query-chains.mts';
import { outerOf } from '../../../result-uses.mts';

type MaybeNode = TSESTree.Node | undefined;

const RUNNER =
  /^(?:(?:execute|query|run)(?:Raw)?(?:$|All|First|One|Quer|Rows?|Select|SQL|Sql|Statement|Take|With)|takeFirst)/u;

function isAwaitedAll(call: MaybeNode): call is TSESTree.CallExpression {
  return (
    call?.type === AST_NODE_TYPES.CallExpression &&
    namespaceMember(call, 'Promise') === 'all' &&
    call.parent.type === AST_NODE_TYPES.AwaitExpression
  );
}

function declaredPattern(value: TSESTree.Node, index: number): MaybeNode {
  const declarator = outerOf(value).parent;
  return declarator?.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.id.type === AST_NODE_TYPES.ArrayPattern
    ? (declarator.id.elements[index] ?? undefined)
    : undefined;
}

export function parallelPattern(site: TSESTree.Node): MaybeNode {
  const list = site.parent;
  if (list?.type !== AST_NODE_TYPES.ArrayExpression || !isAwaitedAll(list.parent)) {
    return undefined;
  }
  const index = list.elements.findIndex((element) => element === site);
  return declaredPattern(list.parent.parent, index);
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

/** The choice between `site` and another value that the code goes on with. */
export function choiceOf(site: TSESTree.Node): TSESTree.Node | undefined {
  const { parent } = site;
  const isChoice =
    (parent?.type === AST_NODE_TYPES.ConditionalExpression && parent.test !== site) ||
    (parent?.type === AST_NODE_TYPES.LogicalExpression && parent.operator !== '&&');
  return isChoice ? parent : undefined;
}

function returningCallback(site: TSESTree.Node): MaybeNode {
  const { parent } = site;
  return parent?.type === AST_NODE_TYPES.ReturnStatement ? enclosingFunction(parent) : parent;
}

export function thenCall(site: TSESTree.Node): TSESTree.CallExpression | undefined {
  const callback = returningCallback(site);
  const call = callback?.parent;
  return isFunctionNode(callback) &&
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.arguments[0] === callback &&
    callName(call) === 'then' &&
    nextStep(call) === undefined
    ? call
    : undefined;
}
