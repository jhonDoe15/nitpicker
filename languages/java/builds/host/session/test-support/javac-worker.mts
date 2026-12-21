import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { parentPort, workerData } from 'node:worker_threads';
import { hostedToolSpawn } from '../../client/host-tools.mts';
import { fieldOf, numberOr, textOf } from '../../../../../../shared/values/readers.mts';

const job: unknown = workerData;
const sources = textOf(fieldOf(job, 'sources'));
const output = textOf(fieldOf(job, 'output'));
const statuses: (number | null)[] = [];
for (let index = 0; index < numberOr(fieldOf(job, 'calls'), 1); index += 1) {
  const file = path.join(sources, `C${index}.java`);
  writeFileSync(file, `class C${index} { int x = ${index}; }\n`);
  statuses.push(
    hostedToolSpawn(textOf(fieldOf(job, 'javac')), ['-d', output, file], {
      cwd: textOf(fieldOf(job, 'cwd')),
      encoding: 'utf8',
    }).status,
  );
}
parentPort?.postMessage(statuses);
