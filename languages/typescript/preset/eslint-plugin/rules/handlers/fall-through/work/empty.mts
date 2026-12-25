import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { term } from '../../../analysis/logic/term-views.mts';
import type { Loop } from '../../../decided/statement-flow.mts';
import { atom, settledBy, verdictOf } from '../conditions.mts';
import { bare, namedMember, objectOf, shownText, type File } from '../file-view.mts';
import { factOf, type State } from '../run/state.mts';

export const AT_ONCE: ReadonlySet<string | undefined> = new Set([
  'forEach',
  'map',
  'filter',
  'some',
  'every',
  'find',
  'reduce',
  'flatMap',
  'each',
]);
const JOINERS = new Set(['Promise.all', 'Promise.allSettled']);

function isEmpty(file: File, given: TSESTree.Node, state: State): boolean {
  const list = bare(given);
  if (list.type !== AST_NODE_TYPES.Identifier && list.type !== AST_NODE_TYPES.MemberExpression) {
    return false;
  }
  const shown = shownText(file, list);
  const hasNothing = [`${shown}.length`, `${shown}.size`].some((counted) => {
    const filled = term('logical', '&&', [atom(shown), atom(counted)]);
    return settledBy(file, factOf(filled, new Set([shown, counted])), state) === 'fails';
  });
  return hasNothing && verdictOf(file, list, state) !== 'fails';
}

function countedList(test: TSESTree.Node | null): TSESTree.Node | undefined {
  if (test?.type !== AST_NODE_TYPES.BinaryExpression || test.operator !== '<') {
    return undefined;
  }
  const count = bare(test.right);
  return namedMember(count) === 'length' ? objectOf(count) : undefined;
}

function listOf(loop: Loop): TSESTree.Node | undefined {
  if (loop.type === AST_NODE_TYPES.ForOfStatement || loop.type === AST_NODE_TYPES.ForInStatement) {
    return loop.right;
  }
  return loop.type === AST_NODE_TYPES.ForStatement ? countedList(loop.test) : undefined;
}

export function hasNoRounds(file: File, loop: Loop, state: State): boolean {
  const list = listOf(loop);
  return list !== undefined && isEmpty(file, list, state);
}

function joinedCall(file: File, call: TSESTree.CallExpression): TSESTree.Node | undefined {
  const [first] = call.arguments;
  return JOINERS.has(shownText(file, bare(call.callee))) ? first && bare(first) : undefined;
}

export function isOverNothing(file: File, call: TSESTree.CallExpression, state: State): boolean {
  const joined = joinedCall(file, call);
  const callee = bare(joined?.type === AST_NODE_TYPES.CallExpression ? joined.callee : call.callee);
  const list = objectOf(callee);
  return list !== undefined && AT_ONCE.has(namedMember(callee)) && isEmpty(file, list, state);
}
