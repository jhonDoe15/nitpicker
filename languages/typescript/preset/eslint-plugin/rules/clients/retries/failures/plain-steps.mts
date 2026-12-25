import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { resolveFunction } from '../../../analysis/constant-resolution.mts';
import { unwrapped, type Context } from '../../../security/security-values.mts';
import { lastOf } from '../../../../../../../../shared/lists/lists.mts';
import { ancestorsOf, contains } from '../../../analysis/ancestry/ancestry.mts';
import { chainOf } from '../../../../../../../../shared/traversal.mts';
import { isFunction } from '../../../typed/syntax-views.mts';
import { calledName, isEmptyValue, methodOf } from '../built-clients.mts';
import { within } from './read-names.mts';

const PLAIN_STEPS = [
  /^on[A-Z]|^(?:error|info|set(?:Timeout|Attribute))$|log|warn|debug|trace|report|track|record/iu,
  /print|sleep|delay|wait|pause|back_?off|metric|increment|capture|emit|notify|write/iu,
];
const DECIDES = /throw|assert|abort|fail|exit|check|ensure|switch|rotat|fallback|mark/iu;

function outermostCalls(context: Context, step: TSESTree.Node): TSESTree.CallExpression[] {
  return within(context, step)
    .filter((node) => node.type === AST_NODE_TYPES.CallExpression)
    .filter(
      (call) =>
        !ancestorsOf(call).some(
          (node) => node.type === AST_NODE_TYPES.CallExpression && contains(step, node),
        ),
    );
}

function isPlainName(call: TSESTree.CallExpression): boolean {
  const name = calledName(call);
  return PLAIN_STEPS.some((words) => words.test(name)) && !DECIDES.test(name);
}

function isPlainCall(context: Context, call: TSESTree.CallExpression): boolean {
  const found = resolveFunction(context, unwrapped(call.callee));
  const [body] = found !== undefined && isFunction(found) ? [found.body] : methodOf(call);
  if (body === undefined) {
    return isPlainName(call);
  }
  const nodes = within(context, body);
  const acts = nodes.some(
    (node) =>
      node.type === AST_NODE_TYPES.ThrowStatement ||
      (node.type === AST_NODE_TYPES.AssignmentExpression && !isEmptyValue(node.right)),
  );
  const calls = nodes.filter((node) => node.type === AST_NODE_TYPES.CallExpression);
  return !acts && (isPlainName(call) || calls.every((each) => isPlainName(each)));
}

function isStep(node: TSESTree.Node): boolean {
  if (node.type !== AST_NODE_TYPES.ExpressionStatement) {
    return false;
  }
  const chain = chainOf<TSESTree.Node>(node.expression, (link) =>
    link.type === AST_NODE_TYPES.AwaitExpression ||
    (link.type === AST_NODE_TYPES.UnaryExpression && link.operator === 'void')
      ? link.argument
      : undefined,
  );
  const { type } = unwrapped(lastOf(chain, node.expression));
  return (
    type === AST_NODE_TYPES.CallExpression ||
    type === AST_NODE_TYPES.LogicalExpression ||
    type === AST_NODE_TYPES.ConditionalExpression
  );
}

export function runsPlainCalls(context: Context, step: TSESTree.Node): boolean {
  return outermostCalls(context, step).every((call) => isPlainCall(context, call));
}

export function hasPlainSteps(context: Context, node: TSESTree.Node): boolean {
  return within(context, node)
    .filter((each) => isStep(each))
    .every((step) => runsPlainCalls(context, step));
}
