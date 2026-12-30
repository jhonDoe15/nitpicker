import { execFileSync } from 'node:child_process';
import { statSync } from 'node:fs';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { PROBE_TIMEOUT_MS } from '../../../../shared/processes/deadlines.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';

const BUILD_ID = /^[0-9a-f]{64}$/u;

const known = new Map<string, string>();

export function engineIdentity(environment: Environment): string {
  const binary = findEngine(environment);
  if (binary === undefined) {
    return 'no-engine';
  }
  const { size, mtimeMs } = statSync(binary);
  const file = JSON.stringify([binary, size, mtimeMs]);
  const identity = known.get(file) ?? buildIdOf(binary) ?? `engine-file:${file}`;
  known.set(file, identity);
  return identity;
}

function buildIdOf(binary: string): string | undefined {
  try {
    const answer = execFileSync(binary, ['--build-id'], {
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
      timeout: PROBE_TIMEOUT_MS,
    }).trim();
    return BUILD_ID.test(answer) ? `engine-build:${answer}` : undefined;
  } catch {
    return undefined;
  }
}
