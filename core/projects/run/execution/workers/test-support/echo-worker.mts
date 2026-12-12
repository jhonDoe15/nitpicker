import { writeFileSync, writeSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { fieldOf, textOf } from '../../../../../../shared/values/readers.mts';
import { JOB_END_MARKER, JOB_START_MARKER } from '../job-streams.mts';

const PROGRESS = 3;
const CRASH_EXIT_CODE = 3;

for await (const line of createInterface({ input: process.stdin })) {
  const job: unknown = JSON.parse(line);
  const name = textOf(fieldOf(fieldOf(job, 'input'), 'workingDirectory'));
  writeSync(1, JOB_START_MARKER);
  writeSync(2, JOB_START_MARKER);
  writeSync(PROGRESS, JOB_START_MARKER);
  if (name === 'crash') {
    process.stderr.write('stopping\n');
    process.exit(CRASH_EXIT_CODE);
  }
  writeSync(PROGRESS, `step of ${name}\n`);
  process.stdout.write(`${name} in ${String(process.pid)}`);
  const retire = name === 'heavy';
  writeFileSync(textOf(fieldOf(job, 'resultFile')), JSON.stringify({ exitCode: 0, retire }));
  writeSync(1, JOB_END_MARKER);
  writeSync(2, JOB_END_MARKER);
  writeSync(PROGRESS, JOB_END_MARKER);
  process.stdout.write('late output');
}
