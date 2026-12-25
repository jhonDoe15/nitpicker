import type { TSESTree } from '@typescript-eslint/utils';
import { memberName, methodCallOn } from '../repeated-runs.mts';
import { isAssignmentTarget } from './read-only-uses.mts';

export const MUTATORS: ReadonlySet<string> = new Set([
  'copyWithin',
  'fill',
  'pop',
  'push',
  'reverse',
  'shift',
  'sort',
  'splice',
  'unshift',
]);
export const KEEPING_METHODS: ReadonlySet<string> = new Set([
  'at',
  'concat',
  'entries',
  'every',
  'filter',
  'find',
  'findIndex',
  'findLast',
  'findLastIndex',
  'flatMap',
  'forEach',
  'get',
  'has',
  'includes',
  'indexOf',
  'join',
  'keys',
  'lastIndexOf',
  'map',
  'reduce',
  'reduceRight',
  'slice',
  'some',
  'values',
]);
export function isMutation(node: TSESTree.Node): boolean {
  const method = methodCallOn(node);
  if (method === undefined) {
    return false;
  }
  if (method.call !== undefined) {
    return method.name !== undefined && MUTATORS.has(method.name);
  }
  return isAssignmentTarget(method.member);
}
