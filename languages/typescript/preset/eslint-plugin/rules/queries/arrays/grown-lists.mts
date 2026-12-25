import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  constantNumber,
  isFunctionNode,
  referencesOf,
} from '../../analysis/constant-resolution.mts';
import { callName, memberName, unwrapped, type Context } from '../../security/security-values.mts';
import { isNode, nameOf } from '../../typed/node-views.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { nextStep } from '../query-chains.mts';
import { outerOf } from '../result-uses.mts';

const GROWING = new Set<string | undefined>(['add', 'push', 'splice', 'unshift']);
const REMOVED_ONLY = 2;
const REPEATING = new Set<string>([
  AST_NODE_TYPES.DoWhileStatement,
  AST_NODE_TYPES.ForInStatement,
  AST_NODE_TYPES.WhileStatement,
]);

const CONSTANT = /^[A-Z][A-Z\d]*(?:_[A-Z\d]+)*$/u;
const RISING = new Set<string>(['<', '<=']);
const FALLING = new Set<string>(['>', '>=']);

export type Parts = readonly TSESTree.Node[] | undefined;
type Growth = {
  readonly added: readonly TSESTree.Node[];
  readonly isUnlimited: boolean;
};

function growingCall(identifier: TSESTree.Node): TSESTree.CallExpression | undefined {
  const member = outerOf(identifier).parent;
  return member?.type === AST_NODE_TYPES.MemberExpression && GROWING.has(memberName(member))
    ? nextStep(identifier)
    : undefined;
}

function addsItems(call: TSESTree.CallExpression): boolean {
  return callName(call) !== 'splice' || call.arguments.length > REMOVED_ONLY;
}

/** Whether `node` is named like a constant, as in `ROLES` or `roles.ADMIN_ROLES`. */
export function isNamedConstant(node: TSESTree.Node): boolean {
  const name = node.type === AST_NODE_TYPES.MemberExpression ? memberName(node) : nameOf(node);
  return CONSTANT.test(name ?? '');
}

function isFixedNumber(context: Context, node: unknown): boolean {
  return (
    isNode(node) &&
    (constantNumber(context, node) !== undefined || isNamedConstant(unwrapped(node)))
  );
}

function conditionsOf(test: unknown): readonly TSESTree.Node[] {
  const conditions = [test].filter(isNode);
  for (const condition of conditions) {
    if (condition.type === AST_NODE_TYPES.LogicalExpression && condition.operator === '&&') {
      conditions.push(condition.left, condition.right);
    }
  }
  return conditions;
}

function endsLoop(
  context: Context,
  counter: TSESTree.VariableDeclarator,
  condition: TSESTree.Node,
): boolean {
  if (condition.type !== AST_NODE_TYPES.BinaryExpression) {
    return false;
  }
  const { left, right, operator } = condition;
  const name = nameOf(counter.id);
  const [end, rising, falling] =
    nameOf(left) === name ? [right, RISING, FALLING] : [left, FALLING, RISING];
  const isCompared = nameOf(left) === name || nameOf(right) === name;
  const isEnding =
    rising.has(operator) || (falling.has(operator) && isFixedNumber(context, counter.init));
  return isCompared && isEnding && isFixedNumber(context, end);
}

function isCountedLoop(context: Context, { init, test }: TSESTree.ForStatement): boolean {
  const counters = init?.type === AST_NODE_TYPES.VariableDeclaration ? init.declarations : [];
  const conditions = conditionsOf(test);
  return counters.some((counter) =>
    conditions.some((condition) => endsLoop(context, counter, condition)),
  );
}

function repeats(context: Context, node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.ForStatement) {
    return !isCountedLoop(context, node);
  }
  return REPEATING.has(node.type) || isFunctionNode(node);
}

function growthOf(
  context: Context,
  declared: TSESTree.Node,
  { identifier }: TSESLint.Scope.Reference,
): Growth | undefined {
  const call = growingCall(identifier);
  if (call === undefined || !addsItems(call)) {
    return undefined;
  }
  const outside = ancestorsOf(declared);
  const around = ancestorsOf(call).filter((ancestor) => !outside.includes(ancestor));
  const spreads = call.arguments.filter(
    (argument) => argument.type === AST_NODE_TYPES.SpreadElement,
  );
  const loops = around.filter((ancestor) => ancestor.type === AST_NODE_TYPES.ForOfStatement);
  return {
    added: [...spreads.map(({ argument }) => argument), ...loops.map(({ right }) => right)],
    isUnlimited: around.some((ancestor) => repeats(context, ancestor)),
  };
}

/** What `push`, `unshift`, `splice` and a set's `add` put into the list that `name` holds. */
export function growthsOf(context: Context, name: TSESTree.Identifier): readonly Growth[] {
  const references = referencesOf(context, name, name.name);
  const declared = references.find(({ init }) => init === true)?.identifier ?? name;
  return references
    .map((reference) => growthOf(context, declared, reference))
    .filter((growth) => growth !== undefined);
}

/** The lists that `node` gets items from when it is a list that grows. `undefined` when it grows without a limit. */
export function grownParts(context: Context, node: TSESTree.Node): Parts {
  const growths = node.type === AST_NODE_TYPES.Identifier ? growthsOf(context, node) : [];
  return growths.some(({ isUnlimited }) => isUnlimited)
    ? undefined
    : growths.flatMap(({ added }) => added);
}
