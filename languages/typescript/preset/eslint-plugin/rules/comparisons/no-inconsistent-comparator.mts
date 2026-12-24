import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { resolveFunction, type SourceContext } from '../analysis/constant-resolution.mts';
import { isFunction, type FunctionNode } from '../typed/syntax-views.mts';
import { nameOf } from '../typed/node-views.mts';
import {
  branchesOf,
  comparatorOf,
  isNonZeroNumber,
  outcomesOf,
  returnedValues,
  sortsUniqueItems,
  type Comparator,
} from './comparator-outcomes.mts';
import {
  isSideIndependent,
  testsMissingBothSides,
  testsPresentBothSides,
} from './missing-checks.mts';

const SORT_METHODS = new Set(['sort', 'toSorted']);
const MIN_OUTCOMES = 2;

type Sorted = { readonly receiver: TSESTree.Node; readonly argument: TSESTree.Node };

function sortArgument(node: TSESTree.CallExpression): Sorted | undefined {
  const { callee, arguments: args } = node;
  const [argument] = args;
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.computed ||
    !SORT_METHODS.has(String(nameOf(callee.property))) ||
    args.length !== 1 ||
    argument === undefined
  ) {
    return undefined;
  }
  return { receiver: callee.object, argument };
}

function sortedWith(
  context: SourceContext,
  node: TSESTree.CallExpression,
): { readonly receiver: TSESTree.Node; readonly fn: FunctionNode } | undefined {
  const sorted = sortArgument(node);
  if (sorted === undefined) {
    return undefined;
  }
  const { receiver, argument } = sorted;
  const resolved = isFunction(argument) ? argument : resolveFunction(context, argument);
  return resolved !== undefined && isFunction(resolved) ? { receiver, fn: resolved } : undefined;
}

function neverEqual(comparator: Comparator): boolean {
  const outcomes = returnedValues(comparator.fn).flatMap(outcomesOf);
  return outcomes.length >= MIN_OUTCOMES && outcomes.every(isNonZeroNumber);
}

function asymmetricBranch(comparator: Comparator): TSESTree.Node | undefined {
  return branchesOf(comparator.fn).find(
    ({ test, outcome, otherwise }) =>
      (testsMissingBothSides(test, comparator) && isSideIndependent(outcome, comparator)) ||
      (testsPresentBothSides(test, comparator) && isSideIndependent(otherwise, comparator)),
  )?.node;
}

export const rule: TSESLint.RuleModule<'neverEqual' | 'asymmetric'> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Report sort comparators that never return 0 or return one value ' +
        'for both orders of a missing value',
    },
    schema: [],
    messages: {
      neverEqual:
        'This comparator never returns 0, so equal items swap places and the result depends on the ' +
        'engine. Return `a - b`, `a.localeCompare(b)` or `0` when the keys are equal.',
      asymmetric:
        'This branch returns the same value when `a` is missing and when `b` is missing, so the ' +
        'order depends on which one the engine passes first. Handle each side on its own: `a` ' +
        'missing sorts first, `b` missing sorts last.',
    },
  },
  create(context) {
    return {
      CallExpression(node: TSESTree.CallExpression) {
        const sorted = sortedWith(context, node);
        const comparator = sorted === undefined ? undefined : comparatorOf(sorted.fn);
        if (sorted === undefined || comparator === undefined) {
          return;
        }
        const text = context.sourceCode.getText(comparator.fn);
        const unique = sortsUniqueItems(sorted.receiver, text);
        if (!unique && neverEqual(comparator)) {
          context.report({ node: comparator.fn, messageId: 'neverEqual' });
          return;
        }
        const branch = asymmetricBranch(comparator);
        if (branch !== undefined) {
          context.report({ node: branch, messageId: 'asymmetric' });
        }
      },
    };
  },
};
