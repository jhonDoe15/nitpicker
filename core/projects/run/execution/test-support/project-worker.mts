import { fakeAnalyzer } from '../../../../command/test-support/cli-harness.mts';
import { runTasksInProcess } from '../../../../diff/execution/test-support/in-process-analyzers.mts';
import { workOnJobs } from '../../../../project-job.mts';

await workOnJobs(
  { input: process.stdin, stdout: process.stdout, stderr: process.stderr },
  { analyzers: [fakeAnalyzer()], runTasks: runTasksInProcess },
);
