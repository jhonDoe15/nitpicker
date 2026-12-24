import type { ReachModule } from '../../preset/architecture/typed/rule-types.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import type { CruiseViolation } from '../dependency-graph/project-dependency-graph.mts';
import {
  prepareSnapshotDependencies as prepareUntypedSnapshotDependencies,
  removeSnapshotDependencies as removeUntypedSnapshotDependencies,
} from '../static-checks/dependencies.mts';
import { sharedReachPath as untypedSharedReachPath } from '../../preset/architecture/strict-boundary-rules.mts';
import { existingRoots as untypedExistingRoots } from '../../preset/layout.mts';

export type SnapshotDependencyRequest = {
  readonly projectRoot: string;
  readonly policyRoot: string;
  readonly liveProjectRoot: string;
};

export {
  type CruiseReport,
  type CruiseSummary,
  type CruiseViolation,
  loadDependencyGraph,
} from '../dependency-graph/project-dependency-graph.mts';

type ReachDependency = NonNullable<ReachModule['dependencies']>[number];

function reachDependencyOf(value: unknown): ReachDependency[] {
  const resolved = fieldOf(value, 'resolved');
  const types = fieldOf(value, 'dependencyTypes');
  const preCompilationOnly = fieldOf(value, 'preCompilationOnly');
  return typeof resolved === 'string'
    ? [
        {
          resolved,
          ...(Array.isArray(types) ? { dependencyTypes: types.map(textOf) } : {}),
          ...(preCompilationOnly === true ? { preCompilationOnly } : {}),
        },
      ]
    : [];
}

export function reachModuleOf(value: unknown): ReachModule[] {
  const source = fieldOf(value, 'source');
  const dependencies = fieldOf(value, 'dependencies');
  return typeof source === 'string'
    ? [
        {
          source,
          ...(Array.isArray(dependencies)
            ? { dependencies: dependencies.flatMap(reachDependencyOf) }
            : {}),
        },
      ]
    : [];
}

export function sharedReachPath(
  violation: CruiseViolation,
  modules: readonly unknown[],
): string[] | undefined {
  const { from, to } = violation;
  return typeof from === 'string' && typeof to === 'string'
    ? untypedSharedReachPath({ from, to }, modules.flatMap(reachModuleOf))
    : undefined;
}

export const existingRoots: (projectRoot: string, roots: readonly string[]) => string[] =
  untypedExistingRoots;

export const prepareSnapshotDependencies: (options: SnapshotDependencyRequest) => unknown =
  prepareUntypedSnapshotDependencies;

export const removeSnapshotDependencies: (dependencies: unknown) => void =
  removeUntypedSnapshotDependencies;
