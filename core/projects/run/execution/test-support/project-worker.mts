import { fakeAnalyzer } from '../../../../command/test-support/cli-harness.mts';
import { runTasksInProcess } from '../../../../diff/execution/test-support/in-process-analyzers.mts';
import { workerStreamsOf, workOnJobs } from '../../../../project-job.mts';

await workOnJobs(workerStreamsOf(process), {
  analyzers: [fakeAnalyzer()],
  runTasks: runTasksInProcess,
});
