import type { MavenRun } from '../typed/maven-build-types.mts';
import { type ToolTask, runToolsConcurrently } from './concurrent-tools.mts';
import { reuseStored, type StoredModule } from '../result-store/module-store.mts';

export type ModuleAnalysis<Failure> = {
  readonly tasks: readonly ToolTask[];
  readonly finish: () => Failure | undefined;
  readonly stored?: StoredModule | undefined;
};
export type Together = { readonly besideModules: boolean };
type Prepare<Failure> = (together: Together) => ModuleAnalysis<Failure>;

const STORE_LOG = process.stderr;

function runTogether<Failure>(
  modules: readonly Prepare<Failure>[],
  spawn: MavenRun['spawn'],
): Failure[] {
  const besideModules = modules.length > 1;
  const analyses = modules.map((prepare) => prepare({ besideModules }));
  const { tasks, keep } = reuseStored(analyses, STORE_LOG);
  runToolsConcurrently(tasks, { spawn });
  keep();
  return analyses.map(({ finish }) => finish()).filter((failure) => failure !== undefined);
}

export function runAnalyses<Failure>(
  modules: readonly Prepare<Failure>[],
  { quick, spawn }: Pick<MavenRun, 'quick' | 'spawn'>,
): Failure[] {
  return quick
    ? runTogether(modules, spawn)
    : modules.flatMap((prepare) => runTogether([prepare], spawn));
}
