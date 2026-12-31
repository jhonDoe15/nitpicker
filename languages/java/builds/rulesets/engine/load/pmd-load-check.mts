import { rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import {
  buildOnce,
  TransientBuildError,
} from '../../../../../../core/tooling/build-once/build-once.mts';
import { runEngineSync, type EngineRun } from '../../../../../../shared/engine/engine-run.mts';
import { TOOL_TIMEOUT_MS } from '../../../../../../shared/processes/deadlines.mts';
import { loadCheckKey } from './load-check-key.mts';
import { surelyLoads } from './sure/surely-loads.mts';

export type LoadCheck = (java: string, argumentList: readonly string[]) => EngineRun;
export type LoadCheckPlan = {
  readonly reportDir: string;
  readonly javaHome: string;
  readonly pmdClasspath: readonly string[];
};

const LOAD_CHECK_REPORT = 'pmd-load-check.txt';
const LOAD_CHECK_FILES = 'pmd-load-check-files.txt';
const ERROR_LINE = 'ERROR';
const LOADED = '';

export function loadCheckJava(javaHome: string): string {
  return path.join(javaHome, 'bin', 'java');
}

export function spawnedLoadCheck(java: string, argumentList: readonly string[]): EngineRun {
  return runEngineSync(argumentList, { binary: java, timeoutMs: TOOL_TIMEOUT_MS });
}

function rejection({ status, stderr }: EngineRun): string {
  if (status === 0) {
    return LOADED;
  }
  const line = stderr.split('\n').find((text) => text.includes(ERROR_LINE));
  const reason = (line ?? `exit status ${String(status)}`).trim();
  if (status === undefined) {
    throw new TransientBuildError(reason);
  }
  return reason;
}

function checkedByPmd(
  { reportDir, javaHome, pmdClasspath }: LoadCheckPlan,
  rulesets: readonly string[],
  check: LoadCheck,
): string {
  const report = path.join(reportDir, LOAD_CHECK_REPORT);
  const files = path.join(reportDir, LOAD_CHECK_FILES);
  writeFileSync(files, '');
  try {
    return rejection(
      check(loadCheckJava(javaHome), [
        ...['-cp', pmdClasspath.join(path.delimiter), 'net.sourceforge.pmd.cli.PmdCli', 'check'],
        ...['--no-cache', '--no-progress', '--format', 'text', '--report-file', report],
        ...['--rulesets', rulesets.join(','), '--file-list', files],
      ]),
    );
  } finally {
    rmSync(report, { force: true });
    rmSync(files, { force: true });
  }
}

export function loadFailure(
  plan: LoadCheckPlan,
  rulesets: readonly string[],
  check: LoadCheck,
): string | undefined {
  if (surelyLoads(plan.pmdClasspath, rulesets)) {
    return undefined;
  }
  const names = rulesets.join(', ');
  try {
    const reason = buildOnce(loadCheckKey(plan, rulesets), () =>
      checkedByPmd(plan, rulesets, check),
    );
    return reason === LOADED ? undefined : `PMD does not load ${names}: ${reason}`;
  } catch (error) {
    if (error instanceof TransientBuildError) {
      return `PMD does not load ${names}: ${error.message}`;
    }
    throw error;
  }
}
