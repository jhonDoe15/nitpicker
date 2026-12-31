import { referenceBuild } from '../../../../shared/reference/ahead/build-ahead.mts';
import { withSharedBuildDirectory } from '../../../tooling/build-once/build-once.mts';
import { headPolicyEnvironment } from '../../../../shared/head-policy.mts';
import { createProgressReporter, type RunTaskOptions, writeToStream } from '../progress.mts';
import type { GraphResult, ProgressEvent } from '../graph/outcomes.mts';
import { scheduleTasks } from './schedule.mts';
import { untilShutdown, withinDeadline } from './stopping.mts';
import { textOf } from '../../../../shared/values/readers.mts';

const SCHEDULER_GRACE_MS = 60 * 1000;

const TASK_STOP_GRACE_MS = 5 * 1000;

function schedulerDeadline(tasks: readonly { readonly timeoutMs?: unknown }[]): number {
  return tasks.reduce(
    (total, task) => total + Number(task.timeoutMs) + TASK_STOP_GRACE_MS,
    SCHEDULER_GRACE_MS,
  );
}

function progressReporter(
  total: number,
  progress: RunTaskOptions['progress'],
): ((event: ProgressEvent) => void) | undefined {
  if (progress === undefined || !Number.isInteger(progress.stream.fd)) {
    return undefined;
  }
  const report = createProgressReporter({
    write: (line) => writeToStream(progress.stream, line),
    label: progress.label,
    total,
  });
  return (event) => {
    report({ because: undefined, ...event });
  };
}

function settledReporter(
  total: number,
  progress: RunTaskOptions['progress'],
): (event: ProgressEvent) => void {
  const report = progressReporter(total, progress);
  return (event) => {
    if (event.found === true) {
      referenceBuild.start();
    }
    report?.(event);
  };
}

export function runScheduler(
  tasks: readonly object[],
  headPolicyFile: unknown,
  { progress, environment: runEnvironment }: Partial<RunTaskOptions> = {},
): Promise<GraphResult> {
  return withSharedBuildDirectory((sharedEnvironment) => {
    const cacheHome = runEnvironment?.['XDG_CACHE_HOME'];
    const environment: NodeJS.ProcessEnv = {
      ...process.env,
      ...(cacheHome === undefined ? {} : { XDG_CACHE_HOME: cacheHome }),
      ...(headPolicyFile === undefined ? {} : headPolicyEnvironment(textOf(headPolicyFile))),
      ...sharedEnvironment,
    };
    const onSettled = settledReporter(tasks.length, progress);
    return untilShutdown((stop) =>
      withinDeadline(schedulerDeadline(tasks), stop, (signal) =>
        scheduleTasks(tasks, { environment, signal, onSettled }),
      ),
    );
  });
}
