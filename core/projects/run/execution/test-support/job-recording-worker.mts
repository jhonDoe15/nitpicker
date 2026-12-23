import { appendFileSync } from 'node:fs';
import { Transform } from 'node:stream';
import { fakeAnalyzer } from '../../../../command/test-support/cli-harness.mts';
import { runTasksInProcess } from '../../../../diff/execution/test-support/in-process-analyzers.mts';
import { workerStreamsOf, workOnJobs } from '../../../../project-job.mts';

const streams = workerStreamsOf(process);
const recorded = new Transform({
  transform(chunk: Buffer, _encoding, done) {
    appendFileSync(String(streams.environment?.['NITPICKER_TEST_JOBS']), chunk);
    done(undefined, chunk);
  },
});

await workOnJobs(
  { ...streams, input: streams.input.pipe(recorded) },
  { analyzers: [fakeAnalyzer()], runTasks: runTasksInProcess },
);
