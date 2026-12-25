import type { DependencyType } from 'dependency-cruiser';
import { outsideRootsRule as rule } from '../outside-roots/outside-roots.mts';

export type ProductionSource = {
  readonly path: string;
  readonly pathNot?: string | string[];
};

export type OutsideRootsOptions = {
  readonly excludePattern?: string;
  readonly generatedFilePattern?: string;
  readonly gatedElsewhere?: string;
};

type OutsideRootsRule = {
  readonly name: string;
  readonly severity: 'error';
  readonly comment: string;
  readonly from: ProductionSource;
  readonly to: { readonly pathNot: string; readonly dependencyTypesNot: DependencyType[] };
};

export function outsideRootsRule(
  productionSource: ProductionSource,
  roots: readonly string[],
  { excludePattern, generatedFilePattern, gatedElsewhere }: OutsideRootsOptions = {},
): OutsideRootsRule {
  return rule({
    productionSource,
    roots,
    excludePattern,
    generatedFilePattern,
    gatedElsewhere,
  });
}
