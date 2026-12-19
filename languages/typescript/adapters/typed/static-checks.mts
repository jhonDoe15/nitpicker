import { realpathSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import type { ReachModule } from '../../preset/architecture/typed/rule-types.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import type { Finding } from '../static-checks/shared.mts';
import type { CruiseViolation } from '../dependency-graph/project-dependency-graph.mts';
import { withTypeScriptHint } from '../hints/tool-failure-hint.mts';
import { withEngineNotices } from '../../../../shared/engine/notices/notice-scope.mts';
import {
  prepareSnapshotDependencies as prepareUntypedSnapshotDependencies,
  removeSnapshotDependencies as removeUntypedSnapshotDependencies,
} from '../static-checks/dependencies.mts';
import { sharedReachPath as untypedSharedReachPath } from '../../preset/architecture/strict-boundary-rules.mts';
import { existingRoots as untypedExistingRoots } from '../../preset/layout.mts';
import {
  compactJsonLines,
  writePieces,
} from '../../../../shared/report-output/pieces/json-pieces.mts';
import { compactMetricFindings as untypedCompactMetricFindings } from '../../../../shared/report-output/metric-groups.mts';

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

const compactMetricFindings: (findings: readonly Finding[]) => readonly unknown[] =
  untypedCompactMetricFindings;

export const prepareSnapshotDependencies: (options: SnapshotDependencyRequest) => unknown =
  prepareUntypedSnapshotDependencies;

export const removeSnapshotDependencies: (dependencies: unknown) => void =
  removeUntypedSnapshotDependencies;

export function isInvokedModule(moduleUrl: string): boolean {
  const invokedPath = process.argv[1];
  return invokedPath !== undefined && moduleUrl === pathToFileURL(realpathSync(invokedPath)).href;
}

export type AdapterOutput = {
  readonly stdout: { write(text: string): unknown };
  readonly stderr: { write(text: string): unknown };
};

export async function writeAdapterFindings(
  failurePrefix: string,
  findingsOf: () => Promise<readonly Finding[]>,
  output: AdapterOutput,
  analyzerName?: string,
): Promise<number> {
  return writeAdapterReport(
    failurePrefix,
    async () => ({ findings: await findingsOf() }),
    output,
    analyzerName,
  );
}

export function analyzerNameOf(args: readonly string[]): string | undefined {
  const index = args.indexOf('--analyzer-name');
  return index === -1 ? undefined : args[index + 1];
}

export async function writeAdapterReport(
  failurePrefix: string,
  reportOf: () => Promise<{ readonly findings: readonly Finding[] }>,
  output: AdapterOutput,
  analyzerName?: string,
): Promise<number> {
  try {
    const noticed = await withEngineNotices(reportOf, analyzerName);
    const { value: report, runNotes, failures } = noticed;
    const findings = compactMetricFindings([...report.findings, ...failures]);
    writePieces(
      compactJsonLines({ ...report, findings, ...(runNotes.length === 0 ? {} : { runNotes }) }),
      (text) => output.stdout.write(text),
    );
    output.stdout.write('\n');
    return 0;
  } catch (failure) {
    const error = withTypeScriptHint(failure);
    output.stderr.write(`${failurePrefix}: ${error.message}\n`);
    return 2;
  }
}
