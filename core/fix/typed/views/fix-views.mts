import type { FixFile, FixStep } from '../fix-types.mts';

export type RecipeResult = FixStep & {
  readonly files: readonly FixFile[];
  readonly fixedFindings: readonly string[];
};
