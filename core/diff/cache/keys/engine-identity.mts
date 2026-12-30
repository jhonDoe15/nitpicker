import { execFileSync } from 'node:child_process';
import { statSync } from 'node:fs';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { PROBE_TIMEOUT_MS } from '../../../../shared/processes/deadlines.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';

const BUILD_ID = /^[0-9a-f]{64}$/u;

type Answer =
  | { readonly kind: 'answered'; readonly text: string }
  | { readonly kind: 'refused'; readonly error: unknown };

export function engineFile(environment: Environment): string | undefined {
  const binary = findEngine(environment);
  if (binary === undefined) {
    return undefined;
  }
  const { size, mtimeMs } = statSync(binary);
  return JSON.stringify([binary, size, mtimeMs]);
}

export function engineIdentity(environment: Environment): string {
  const binary = findEngine(environment);
  if (binary === undefined) {
    return 'no-engine';
  }
  const answer = askBuildId(binary);
  return answer.kind === 'answered' && BUILD_ID.test(answer.text)
    ? `engine-build:${answer.text}`
    : `engine-file:${String(engineFile(environment))}`;
}

function askBuildId(binary: string): Answer {
  try {
    const output = execFileSync(binary, ['--build-id'], {
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
      timeout: PROBE_TIMEOUT_MS,
    });
    return { kind: 'answered', text: output.trim() };
  } catch (error) {
    return { kind: 'refused', error };
  }
}
