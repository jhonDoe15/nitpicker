import { spawnSync } from 'node:child_process';
import { statSync } from 'node:fs';

export type BinaryProbe =
  | { readonly usable: true }
  | { readonly usable: false; readonly reason: string };

const PROBE_TIMEOUT_MS = 30_000;
const probes = new Map<string, BinaryProbe>();

function identityOf(file: string, args: readonly string[]): string {
  const stats = statSync(file, { throwIfNoEntry: false });
  return `${file}@${String(stats?.size ?? 0)}:${String(stats?.mtimeMs ?? 0)} ${args.join(' ')}`;
}

function firstLine(text: string): string | undefined {
  return text
    .split('\n')
    .map((line) => line.trim())
    .find((line) => line !== '');
}

function runProbe(file: string, args: readonly string[]): BinaryProbe {
  const result = spawnSync(file, [...args], {
    encoding: 'utf8',
    timeout: PROBE_TIMEOUT_MS,
    stdio: ['ignore', 'ignore', 'pipe'],
  });
  if (result.error !== undefined) {
    return { usable: false, reason: result.error.message };
  }
  if (result.status === 0) {
    return { usable: true };
  }
  const detail = firstLine(result.stderr);
  return {
    usable: false,
    reason: detail ?? `exited with ${result.signal ?? `status ${String(result.status)}`}`,
  };
}

export function probeBinary(file: string, args: readonly string[] = ['--version']): BinaryProbe {
  const key = identityOf(file, args);
  const known = probes.get(key);
  if (known !== undefined) {
    return known;
  }
  const probe = runProbe(file, args);
  probes.set(key, probe);
  return probe;
}
