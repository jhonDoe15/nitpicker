import { existsSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { withAddedCounts } from '../../../languages/typescript/adapters/test-runners/v8-coverage/merge-coverage.mts';
import { jsonFile } from '../../../shared/values/json/json-file.mts';
import { fieldsOf } from '../../../shared/values/readers.mts';
import { RECORDED_FILE } from './record.mts';

export function addRecordedCoverage(resultsFile: string, recordings: string): number {
  const found = existsSync(recordings)
    ? readdirSync(recordings, { recursive: true, encoding: 'utf8' }).filter(
        (name) => path.basename(name) === RECORDED_FILE,
      )
    : [];
  const total = new Map(
    Object.entries(fieldsOf(jsonFile(resultsFile))).map(([file, data]) => [file, fieldsOf(data)]),
  );
  for (const name of found) {
    for (const [file, data] of Object.entries(fieldsOf(jsonFile(path.join(recordings, name))))) {
      const known = total.get(file);
      if (known !== undefined) {
        total.set(file, withAddedCounts(known, fieldsOf(data)));
      }
    }
  }
  writeFileSync(resultsFile, JSON.stringify(Object.fromEntries(total)));
  return found.length;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [resultsFile = '', recordings = ''] = process.argv.slice(2);
  const count = addRecordedCoverage(resultsFile, recordings);
  process.stdout.write(`added the coverage of ${String(count)} end-to-end shards\n`);
}
