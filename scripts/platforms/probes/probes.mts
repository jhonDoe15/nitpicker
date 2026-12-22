import { spawnSync } from 'node:child_process';
import { probeBinary } from '../../../core/tooling/native-binary/probe.mts';
import { messageOf, textOf } from '../../../shared/values/readers.mts';

const PROBE_TIMEOUT_MS = 30_000;

export type Check = { readonly name: string; readonly run: () => string };

export function executableSuffix(platform: string): string {
  return platform === 'win32' ? '.exe' : '';
}

export function started(file: string | undefined, name: string, args?: readonly string[]): string {
  if (file === undefined) {
    throw new Error(`${name} is not installed`);
  }
  const probe = probeBinary(file, args);
  if (!probe.usable) {
    throw new Error(`${name} cannot start: ${probe.reason}`);
  }
  return `started ${file}`;
}

export function startedScript(name: string, script: string): string {
  const result = spawnSync(process.execPath, [script, '--version'], {
    encoding: 'utf8',
    timeout: PROBE_TIMEOUT_MS,
  });
  if (result.status !== 0) {
    throw new Error(`${name} cannot start: ${textOf(result.stderr.trim().split('\n')[0])}`);
  }
  return 'started';
}

export function report(check: Check, write: (text: string) => void): boolean {
  try {
    write(`${check.name}: ${check.run()}\n`);
    return true;
  } catch (error) {
    write(`${check.name}: ${messageOf(error)}\n`);
    return false;
  }
}

export function exitCodeOf(results: readonly boolean[]): number {
  return results.every(Boolean) ? 0 : 1;
}
