import { spawnSync } from 'node:child_process';

type TreeProcess = {
  readonly script: string;
  readonly request: unknown;
  readonly subject: string;
  readonly maxOutputBytes?: number | undefined;
};

const TIMEOUT_MS = 10 * 60 * 1000;
const MAX_OUTPUT_BYTES = 2 ** 30;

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
    const reason = result.error?.message ?? result.stderr.trim().split('\n').slice(-1).join('');
    throw new Error(
      `Reading ${subject} syntax trees for near-duplicate detection failed: ${reason}`,
    );
  }
  return JSON.parse(result.stdout);
}
