import { readFileSync } from 'node:fs';
import { fieldsOf, parseJson } from '../../../../../shared/values/readers.mts';

type RecordedRun = { command: readonly string[]; options: unknown; request: unknown };

function requestOf(file: string): unknown {
  const lines = readFileSync(file, 'utf8').split(/\r?\n/u).filter(Boolean);
  const [header, ...files] = lines.map(parseJson);
  return files.length === 0 ? header : { ...fieldsOf(header), files };
}

export function recordingRun(stdout: string): {
  calls: RecordedRun[];
  run: (context: unknown, command: readonly string[], options: unknown) => { stdout: string };
} {
  const calls: RecordedRun[] = [];
  function run(_: unknown, command: readonly string[], options: unknown): { stdout: string } {
    calls.push({
      command,
      options,
      request: requestOf(command.at(-1) ?? ''),
    });
    return { stdout };
  }
  return { calls, run };
}
