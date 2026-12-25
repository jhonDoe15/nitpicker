import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import { cachedValue } from '../../../../../../../../../../shared/values/caching/cached-value.mts';
import { findVariable } from '../../../../../analysis/constant-resolution.mts';
import type { FileContext } from '../../../../../typed/node-views.mts';
import { chainOf } from '../../../../../../../../../../shared/traversal.mts';
import { methodCallOn, outerOf } from '../../../repeated-runs.mts';
import { contains } from '../../../../../analysis/ancestry/ancestry.mts';
import { isAssignmentTarget } from '../../read-only-uses.mts';
import { namesGiven, partAbove } from './handed-on.mts';

type Variable = TSESLint.Scope.Variable;

const GROWING = new Set(['push', 'splice', 'unshift']);
const MAX_NAMES = 50;
const known = new WeakMap<Variable, boolean>();

export function grows(node: TSESTree.Node): boolean {
  const method = methodCallOn(node);
  if (method?.call !== undefined) {
    return method.name !== undefined && GROWING.has(method.name);
  }
  return method !== undefined && isAssignmentTarget(method.member);
}

function usesOf({ references }: Variable): TSESTree.Node[] {
  return references.filter(({ init }) => init !== true).map(({ identifier }) => identifier);
}

function variablesGiven(module: FileContext, parts: readonly TSESTree.Node[]): Variable[] {
  return parts
    .flatMap((part) => namesGiven(module, outerOf(part)))
    .map((given) => findVariable(module, given, given.name))
    .filter((variable) => variable !== undefined);
}

type Change = {
  readonly isChange: (part: TSESTree.Node) => boolean;
  readonly within?: TSESTree.Node | undefined;
};

export function isChangedThroughNames(
  module: FileContext,
  start: Variable,
  { isChange, within }: Change,
): boolean {
  const names = new Set([start]);
  for (const name of names) {
    const parts = usesOf(name)
      .filter((use) => name !== start || within === undefined || contains(within, use))
      .flatMap((use) => chainOf(use, partAbove));
    if (names.size > MAX_NAMES || parts.some(isChange)) {
      return true;
    }
    for (const variable of variablesGiven(module, parts)) {
      names.add(variable);
    }
  }
  return false;
}

export function isGrownAnywhere(module: FileContext, variable: Variable): boolean {
  return cachedValue(
    known,
    variable,
    () =>
      usesOf(variable).some(isAssignmentTarget) ||
      isChangedThroughNames(module, variable, { isChange: grows }),
  );
}
