import path from 'node:path';
import { readOptional } from '../../../../shared/filesystem.mts';
import { escapeRegExp } from '../../../../shared/paths/glob.mts';
import type { Rerun, TestOptions, TestRun } from '../test-runners/typed/runner-types.mts';
import type { TestRunTime } from './slow-test-rules.mts';
import { runProjectTests } from '../test-runners/run-project-tests.mts';
import { passedRuns, runKey } from './report-runs.mts';

type RunTests = (options: TestOptions) => Promise<Pick<TestRun, 'report'>>;

function rerunSelection(projectRoot: string, suspects: readonly TestRunTime[]): Rerun {
  const files = new Set(suspects.map(({ file }) => path.join(projectRoot, file)));
  const names = new Set(suspects.map(({ name }) => escapeRegExp(name)));
  return {
    files: [...files],
    namePattern: `^(?:${[...names].join('|')})$`,
    withoutMockPin: false,
  };
}

export async function retimeWithoutCoverage(
  options: TestOptions,
  suspects: readonly TestRunTime[],
  runTests: RunTests = runProjectTests,
): Promise<Map<string, number>> {
  try {
    const run = await runTests({
      ...options,
      rerun: rerunSelection(options.projectRoot, suspects),
    });
    return new Map(
      passedRuns(run.report, options.projectRoot).map((rerun) => [runKey(rerun), rerun.seconds]),
    );
  } catch (error) {
    throw new Error('Could not rerun slow tests without coverage', { cause: error });
  }
}

export async function retimeRecorded(
  options: TestOptions & { readonly liveProjectRoot: string },
  suspects: readonly TestRunTime[],
  runTests?: RunTests,
): Promise<Map<string, number>> {
  const isLive = suspects.every(
    ({ file }) =>
      readOptional(options.liveProjectRoot, file) === readOptional(options.projectRoot, file),
  );
  const projectRoot = isLive ? options.liveProjectRoot : options.projectRoot;
  return retimeWithoutCoverage({ ...options, projectRoot }, suspects, runTests);
}
