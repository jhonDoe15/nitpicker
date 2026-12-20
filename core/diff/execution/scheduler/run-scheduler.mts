import { withSharedBuildDirectory } from '../../../tooling/build-once/build-once.mts';
import { headPolicyEnvironment } from '../../../../shared/head-policy.mts';
import { createProgressReporter, type RunTaskOptions, writeToStream } from '../progress.mts';
import type { GraphResult, ProgressEvent } from '../graph/outcomes.mts';
import { solverAnswersOnce } from './solver-answers.mts';
import { scheduleTasks } from './schedule.mts';
import { untilShutdown, withinDeadline } from './stopping.mts';
import { textOf } from '../../../../shared/values/readers.mts';

const inSharedBuild: <T>(operation: (environment: NodeJS.ProcessEnv) => Promise<T>) => Promise<T> =
  withSharedBuildDirectory;
const solverAnswers = solverAnswersOnce();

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

export function runScheduler(
  tasks: readonly object[],
  headPolicyFile: unknown,
  { progress }: Partial<RunTaskOptions> = {},
): Promise<GraphResult> {
  return inSharedBuild((sharedEnvironment) => {
    const environment: NodeJS.ProcessEnv = {
      ...process.env,
      ...(headPolicyFile === undefined ? {} : headPolicyEnvironment(textOf(headPolicyFile))),
      ...sharedEnvironment,
      ...solverAnswers(),
    };
    const onSettled = progressReporter(tasks.length, progress);
    return untilShutdown((stop) =>
      withinDeadline(schedulerDeadline(tasks), stop, (signal) =>
        scheduleTasks(tasks, { environment, signal, onSettled }),
      ),
    );
  });
}
