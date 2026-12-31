import type { MavenRun } from '../typed/maven-build-types.mts';
import { type ToolTask, runToolsConcurrently } from './concurrent-tools.mts';

export type ModuleAnalysis<Failure> = {
  readonly tasks: readonly ToolTask[];
  readonly finish: () => Failure | undefined;
};
type Prepare<Failure> = () => ModuleAnalysis<Failure>;

function runTogether<Failure>(
  modules: readonly Prepare<Failure>[],
  spawn: MavenRun['spawn'],
): Failure[] {
  const analyses = modules.map((prepare) => prepare());
  runToolsConcurrently(
    analyses.flatMap(({ tasks }) => tasks),
    { spawn },
  );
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
