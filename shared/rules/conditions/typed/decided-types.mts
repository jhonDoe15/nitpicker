import type { NearUnit, TreeNode } from '../../../near-duplicates/tree/tree-types.mts';

export type FlowNode = TreeNode & { readonly equal?: true };

type UnitImports = {
  readonly names: readonly string[];
  readonly stars: readonly string[];
  readonly classes: readonly string[];
};

export type DecidedUnit = NearUnit & { readonly imports?: UnitImports | undefined };

export type RuleContext = {
  readonly analyzerName: string;
  readonly isExcepted: (rule: string, file: string) => boolean;
};
