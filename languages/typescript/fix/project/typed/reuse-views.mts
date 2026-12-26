import type TypeScript from 'typescript';
import { analyzeEntryPoints } from '../../../preset/entry-points/analyze.mts';
import { unusedApiFindings } from '../../../preset/unused-api/findings.mts';
import { collectTargets } from '../../../preset/unused-api/syntax/declarations.mts';
import type { ProjectFix } from './project-types.mts';

type ProjectDependency = {
  readonly resolved: string;
  readonly module: string;
  readonly dependencyTypes: readonly string[];
};

export type ProjectGraph = {
  readonly modules: readonly {
    readonly source: string;
    readonly dependencies: readonly ProjectDependency[];
  }[];
};

type RealFinding = ReturnType<typeof unusedApiFindings>[number];

export type ToolFinding = RealFinding & { readonly symbol: string };

export function withSymbol(finding: RealFinding): ToolFinding[] {
  return finding.symbol === undefined ? [] : [{ ...finding, symbol: finding.symbol }];
}

export type UnusedTarget = {
  readonly name: string;
  readonly path: string;
  readonly kind: string;
  readonly members: ReadonlyMap<string, TypeScript.Node>;
};

export type UnusedRegistry = ReturnType<typeof collectTargets>;

type PlanResult = { readonly fixes: ProjectFix[]; readonly notes: string[] };

export { analyzeEntryPoints, collectTargets, unusedApiFindings };
export type { PlanResult };
