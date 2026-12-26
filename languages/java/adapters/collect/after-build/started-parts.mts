import type { ReportProject } from '../../../builds/typed/project-wide-views.mts';
import {
  type AfterBuildRun,
  afterBuildRun,
  startAfterBuild,
} from '../../../builds/reuse-ahead/after-build/after-build.mts';
import type { JavaRunOptions } from '../../typed/java-run-options.mts';

type Finished = {
  readonly reportRoot: string;
  readonly manifest: unknown;
  readonly projects: readonly ReportProject[];
  readonly unseenModules: boolean;
};
export type StartedParts = {
  readonly run: AfterBuildRun;
  readonly joins: {
    readonly awaitDuplicates: () => unknown;
    readonly classUses: () => unknown;
  };
};

export function startParts(
  projectRoot: string,
  options: JavaRunOptions,
  { reportRoot, manifest, projects, unseenModules }: Finished,
): StartedParts {
  const run = afterBuildRun(projectRoot, options, projects);
  const duplicates = { projectRoot, policy: options.policy, reportRoot, manifest };
  return {
    run,
    joins: {
      awaitDuplicates: startAfterBuild('duplicates', duplicates, run),
      classUses: startAfterBuild('class-uses', { projectRoot, projects, unseenModules }, run),
    },
  };
}
