import { writeFileSync } from 'node:fs';
import { insideFolder } from '../../../../../../shared/paths/contained-path.mts';
import { parentPort, workerData } from 'node:worker_threads';
import { hostedToolSpawn } from '../../client/host-tools.mts';
import { fieldOf, numberOr, textOf } from '../../../../../../shared/values/readers.mts';

const job: unknown = workerData;
const sources = textOf(fieldOf(job, 'sources'));
const output = textOf(fieldOf(job, 'output'));

function compile(index: number): number | undefined {
  const name = `C${String(index)}`;
  const file = insideFolder(sources, `${name}.java`, 'Source');
  writeFileSync(file, `class ${name} { int x = ${String(index)}; }\n`);
  return (
    hostedToolSpawn(textOf(fieldOf(job, 'javac')), ['-d', output, file], {
      cwd: textOf(fieldOf(job, 'cwd')),
      encoding: 'utf8',
    }).status ?? undefined
  );
}

parentPort?.postMessage(
  Array.from({ length: numberOr(fieldOf(job, 'calls'), 1) }, (_, index) => compile(index)),
);
