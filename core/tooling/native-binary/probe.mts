import { spawnSync } from 'node:child_process';
import { statSync } from 'node:fs';
import { cachedValue } from '../../../shared/values/caching/cached-value.mts';

export type BinaryProbe =
  { readonly usable: true } | { readonly usable: false; readonly reason: string };

const PROBE_TIMEOUT_MS = 30_000;
const probes = new Map<string, BinaryProbe>();

function identityOf(file: string, args: readonly string[], shell: boolean): string {
  const stats = statSync(file, { throwIfNoEntry: false });
  const built = `${String(stats?.size ?? 0)}:${String(stats?.mtimeMs ?? 0)}`;
  return `${file}@${built} ${String(shell)} ${args.join(' ')}`;
}

function firstLine(text: string): string | undefined {
  return text
    .split('\n')
    .map((line) => line.trim())
    .find((line) => line !== '');
}

function runProbe(file: string, args: readonly string[], shell: boolean): BinaryProbe {
  const result = spawnSync(file, [...args], {
    shell,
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

export function probeBinary(
  file: string,
  args: readonly string[] = ['--version'],
  { shell = false }: { readonly shell?: boolean } = {},
): BinaryProbe {
  return cachedValue(probes, identityOf(file, args, shell), () => runProbe(file, args, shell));
}

export type ProbeFailure = { readonly name: string; readonly reason: string };

export function firstUsableBinary(
  packages: readonly string[],
  locate: (name: string) => string | undefined,
): {
  readonly file: string | undefined;
  readonly name: string;
  readonly failures: readonly ProbeFailure[];
} {
  const failures: ProbeFailure[] = [];
  for (const name of packages) {
    const file = locate(name);
    const probe = file === undefined ? undefined : probeBinary(file);
    if (file !== undefined && probe?.usable === true) {
      return { file, name, failures };
    }
    if (probe !== undefined && !probe.usable) {
      failures.push({ name, reason: probe.reason });
    }
  }
  return { file: undefined, name: '', failures };
}
