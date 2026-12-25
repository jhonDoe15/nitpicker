import type { TSESTree } from '@typescript-eslint/utils';
import { variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import type { FileContext } from '../../../typed/node-views.mts';
import { isAssignmentTarget } from '../receivers/read-only-uses.mts';
import { isChangedThroughNames } from '../receivers/written/growth/growth.mts';
import { methodCallOn } from '../repeated-runs.mts';

const CHANGING: ReadonlySet<string | undefined> = new Set([
  'add',
  'clear',
  'copyWithin',
  'delete',
  'fill',
  'pop',
  'push',
  'reverse',
  'set',
  'shift',
  'sort',
  'splice',
  'unshift',
]);

function isChange(part: TSESTree.Node): boolean {
  const method = methodCallOn(part);
  if (method?.call !== undefined) {
    return CHANGING.has(method.name);
  }
  return isAssignmentTarget(part) || (method !== undefined && isAssignmentTarget(method.member));
}

export function changesWithin(
  module: FileContext,
  name: TSESTree.Identifier,
  within?: TSESTree.Node,
): boolean {
  const variable = variableNamed(module.sourceCode, name);
  return variable !== undefined && isChangedThroughNames(module, variable, { isChange, within });
}
