import { spawnSync } from 'node:child_process';
import { textOf } from '../../values/readers.mts';

type TreeProcess = {
  readonly script: string;
  readonly request: unknown;
  readonly subject: string;
  readonly maxOutputBytes?: number | undefined;
};

const TIMEOUT_MS = 10 * 60 * 1000;
const MAX_OUTPUT_BYTES = 2 ** 30;
const ERROR_LINE = /^\w*Error\b/u;

function reasonIn(stderr: string): string {
  const lines = stderr.trim().split('\n');
  return lines.findLast((line) => ERROR_LINE.test(line)) ?? textOf(lines.at(-1));
}

export function runTreeProcess({
  script,
  request,
  subject,
  maxOutputBytes = MAX_OUTPUT_BYTES,
}: TreeProcess): unknown {
  const result = spawnSync(process.execPath, [script], {
    input: JSON.stringify(request),
    encoding: 'utf8',
    maxBuffer: maxOutputBytes,
    timeout: TIMEOUT_MS,
  });
  if (result.status !== 0) {
    const reason = result.error?.message ?? reasonIn(result.stderr);
    throw new Error(
      `Reading ${subject} syntax trees for near-duplicate detection failed: ${reason}`,
    );
  }
  return JSON.parse(result.stdout);
}
