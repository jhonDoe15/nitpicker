import { text } from 'node:stream/consumers';
import * as prettier from 'prettier';
import { formatOne } from './format-file.mts';
import { inputOf, layersOf } from './prettier-runner-types.mts';

const input = inputOf(await text(process.stdin));
const layers = layersOf(input, process.argv);
const results = await Promise.all(
  input.files.map((file) => formatOne(prettier, { input, layers }, file)),
);
for (const result of results) {
  process.stdout.write(`${JSON.stringify(result)}\n`);
}
