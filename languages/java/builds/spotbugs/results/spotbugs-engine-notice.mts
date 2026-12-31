import { rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { engineReadsJdk } from '../../../../../shared/engine/engine-binary.mts';
import type { EngineHooks } from '../../../../../shared/engine/engine-run.mts';
import {
  clearEngineNotice,
  engineReasonOf,
  NO_ENGINE_REASON,
  noJdkReason,
  noticeFor,
  writeEngineNotice,
} from '../../../../../shared/engine/notices/engine-notices.mts';
import { EXCLUDE_FILE } from '../detectors/spotbugs-detectors.mts';
import { engineSarif } from './spotbugs-engine-sarif.mts';

export const SPOTBUGS_ENGINE_SARIF = 'spotbugs-engine.sarif';
export const SPOTBUGS_ENGINE_LEFT_OUT = 'spotbugs-engine-left-out.txt';
export const SPOTBUGS_ENGINE_ARGUMENTS = 'spotbugs-engine-arguments.txt';
export const SPOTBUGS_HAND_BACK_ARGUMENTS = 'spotbugs-hand-back-arguments.txt';

const SPOTBUGS_STEP = {
  step: 'spotbugs',
  tool: 'spotbugs',
  label: 'SpotBugs',
  unchecked: 'The SpotBugs patterns that run on the engine',
};

export function withoutSpotbugsEngineReport(reportDir: string): void {
  for (const name of [
    SPOTBUGS_ENGINE_SARIF,
    SPOTBUGS_ENGINE_LEFT_OUT,
    EXCLUDE_FILE,
    SPOTBUGS_ENGINE_ARGUMENTS,
    SPOTBUGS_HAND_BACK_ARGUMENTS,
  ]) {
    rmSync(path.join(reportDir, name), { force: true });
  }
  clearEngineNotice(reportDir, SPOTBUGS_STEP.step);
}

function moduleOf(reportDir: string): string | undefined {
  const folders = path.resolve(reportDir).split(path.sep);
  const build = Math.max(folders.lastIndexOf('target'), folders.lastIndexOf('build'));
  return build > 0 ? folders[build - 1] : undefined;
}

function noticeLeftToSpotbugs(reportDir: string, reason: string, module: string | undefined): void {
  const where = module === undefined ? '' : `in module ${module}, `;
  writeEngineNotice(reportDir, {
    ...noticeFor(SPOTBUGS_STEP, `${where}${reason}`),
    ranInstead: true,
  });
}

export function handedBack(reportDir: string, reason: string, log: EngineHooks['log']): void {
  noticeLeftToSpotbugs(reportDir, reason, moduleOf(reportDir));
  log?.write(
    `nitpicker: the engine handed its SpotBugs patterns back, SpotBugs runs them: ${reason}\n`,
  );
}

export const KOTLIN_REASON =
  'with the Kotlin preset SpotBugs reads the Java classes next to the Kotlin ones';
export const OWN_SETTINGS_REASON = 'the run uses SpotBugs settings of the project';
const WHOLE_RUN_REASONS = new Set([KOTLIN_REASON, OWN_SETTINGS_REASON]);

export function processorArgumentReason(option: string): string {
  return `the compiler arguments name annotation processors (${option})`;
}

export function leftToSpotbugs(
  reportDir: string,
  reason: string,
  {
    log,
    module,
  }: { readonly log: EngineHooks['log'] | undefined; readonly module?: string | undefined },
): void {
  noticeLeftToSpotbugs(
    reportDir,
    reason,
    WHOLE_RUN_REASONS.has(reason) ? undefined : (module ?? moduleOf(reportDir)),
  );
  log?.write(
    `nitpicker: the engine does not run its SpotBugs patterns, SpotBugs runs them: ${reason}\n`,
  );
}

export function notChecked(
  plan: { readonly reportDir: string; readonly javaHome: string },
  { reason, failed }: { readonly reason: string; readonly failed: boolean },
  log: EngineHooks['log'],
): true {
  writeFileSync(
    path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF),
    engineSarif({ findings: [] }, { patterns: [], contextRoots: [] }),
  );
  writeEngineNotice(plan.reportDir, noticeFor(SPOTBUGS_STEP, reason, failed));
  log?.write(
    `nitpicker: the engine did not run its SpotBugs patterns, and SpotBugs does not run them: ${reason}\n`,
  );
  return true;
}

export function unavailableReason(
  plan: { readonly reportDir: string; readonly javaHome: string },
  binary: string | undefined,
): string | undefined {
  if (binary === undefined) {
    return NO_ENGINE_REASON;
  }
  return engineReadsJdk(plan.javaHome) ? undefined : noJdkReason(plan.javaHome);
}

export function failed(
  plan: { readonly reportDir: string; readonly javaHome: string },
  error: unknown,
  log: EngineHooks['log'],
): true {
  return notChecked(plan, { reason: engineReasonOf(error), failed: true }, log);
}
