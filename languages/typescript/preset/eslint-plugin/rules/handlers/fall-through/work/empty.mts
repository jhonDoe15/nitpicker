import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Loop } from '../../../decided/statement-flow.mts';
import { AT_ONCE } from '../answers/flags.mts';
import { countVerdict, verdictOf } from '../conditions.mts';
import { bare, namedMember, objectOf, shownText, type File } from '../file-view.mts';
import type { State } from '../run/state.mts';

const JOINERS = new Set(['Promise.all', 'Promise.allSettled']);

function isEmpty(file: File, given: TSESTree.Node, state: State): boolean {
  const list = bare(given);
  if (list.type !== AST_NODE_TYPES.Identifier && list.type !== AST_NODE_TYPES.MemberExpression) {
    return false;
  }
  const shown = shownText(file, list);
  const hasNothing = ['.length', '.size'].some(
    (count) => countVerdict(file, { shown, count }, state) === 'fails',
  );
  return hasNothing && verdictOf(file, list, state) !== 'fails';
}

function countedList(test: TSESTree.Node | undefined): TSESTree.Node | undefined {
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
  return loop.type === AST_NODE_TYPES.ForStatement
    ? countedList(loop.test ?? undefined)
    : undefined;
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
