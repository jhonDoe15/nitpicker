import { spawnSync } from 'node:child_process';
import { describeError } from '../../shared/messages/error-chain.mts';
import { textOf } from '../../shared/values/readers.mts';
import { PROBE_TIMEOUT_MS } from '../../shared/processes/deadlines.mts';
import { SUPPORT, type SupportId } from '../../shared/support/support-table.mts';
import { meetsFloor } from '../../shared/support/versions.mts';
import { probeBinary } from '../tooling/native-binary/probe.mts';
import type { DoctorCheck } from './doctor-types.mts';

export type Found = Omit<DoctorCheck, 'name' | 'override'>;

export function ok(found: string): Found {
  return { status: 'ok', found };
}

export function checked(name: string, override: string | undefined, run: () => Found): DoctorCheck {
  try {
    return { name, override, ...run() };
  } catch (error) {
    return { name, override, status: 'problem', found: textOf(describeError(error)) };
  }
}

export function whenStarts(
  file: string,
  found: Found,
  args: readonly string[] = ['--version'],
  options: { readonly shell?: boolean } = {},
): Found {
  const probe = probeBinary(file, args, options);
  return probe.usable
    ? found
    : { status: 'problem', found: `${file} cannot start: ${probe.reason}` };
}

export function startedTool(
  name: string,
  file: string,
  args?: readonly string[],
  options?: { readonly shell?: boolean },
): DoctorCheck {
  return checked(name, undefined, () => whenStarts(file, ok(`${file} starts`), args, options));
}

export type Detected = { readonly version: string; readonly at: string };

export function versionFound(id: SupportId, { version, at }: Detected): Found {
  if (meetsFloor(id, version)) {
    return ok(`${version} (${at})`);
  }
  const { floor, below, effect } = SUPPORT[id];
  return {
    status: below === 'refused' ? 'problem' : 'skipped',
    found: `${version} (${at}); nitpicker needs ${floor} or newer, so ${effect}`,
  };
}

type VersionCommand = {
  readonly args: readonly string[];
  readonly pattern: RegExp;
  readonly shell?: boolean | undefined;
  readonly cwd?: string | undefined;
  readonly environment?: NodeJS.ProcessEnv | undefined;
};

export function reportedVersion(
  file: string,
  { args, pattern, shell = false, cwd, environment }: VersionCommand,
): string {
  const { error, status, stdout, stderr } = spawnSync(file, [...args], {
    shell,
    cwd,
    env: environment,
    encoding: 'utf8',
    timeout: PROBE_TIMEOUT_MS,
  });
  if (error !== undefined || status !== 0) {
    const reason = error?.message ?? (stderr.trim().split('\n')[0] || `status ${String(status)}`);
    throw new Error(`${file} cannot start: ${reason}`);
  }
  const version = pattern.exec(`${stdout}\n${stderr}`)?.[1];
  if (version === undefined) {
    throw new Error(`${file} starts, but reports no version nitpicker can read`);
  }
  return version;
}
