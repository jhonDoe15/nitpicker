import { spawnSync } from 'node:child_process';
import { describeProcessEnd } from '../../../shared/processes/process-failure.mts';

const MAX_OUTPUT_BYTES = 50 * 1024 * 1024;
const JSCPD_TIMEOUT_MS = 10 * 60 * 1000;

export function spawnJscpd({
  binary,
  args,
  cwd,
  name,
  where,
}: {
  readonly binary: string;
  readonly args: readonly string[];
  readonly cwd: string;
  readonly name: string;
  readonly where?: string;
}): void {
  const result = spawnSync(binary, [...args], {
    cwd,
    encoding: 'utf8',
    maxBuffer: MAX_OUTPUT_BYTES,
    timeout: JSCPD_TIMEOUT_MS,
  });
  if (result.error !== undefined) {
    throw result.error;
  }
  if (result.status !== 0) {
    throw new Error(describeProcessEnd(name, result, where === undefined ? {} : { where }));
  }
}
