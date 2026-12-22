import { existsSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import {
  type EngineEnvironment,
  type EngineHooks,
  type EngineLog,
} from '../../../../shared/engine/engine-run.mts';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import {
  clearEngineNotice,
  NO_ENGINE_REASON,
  noticeFor,
  writeEngineNotice,
} from '../../../../shared/engine/notices/engine-notices.mts';

export type CpdEnginePlan = {
  readonly report: string;
  readonly directories: readonly string[];
};

export const CPD_ENGINE_LOG = 'cpd-engine-log.txt';
const ENGINE_USED = 'the engine wrote this report\n';

export function environmentOf(value: unknown): EngineEnvironment {
  if (typeof value !== 'object' || value === null) {
    return {};
  }
  return Object.fromEntries(
    Object.entries(value).map(([name, setting]) => [
      name,
      typeof setting === 'string' ? setting : undefined,
    ]),
  );
}

export function cpdPlanOf(plan: unknown): CpdEnginePlan {
  return {
    report: String(fieldOf(plan, 'report')),
    directories: textsOf(fieldOf(plan, 'directories')),
  };
}

const CPD_STEP = {
  step: 'cpd',
  tool: 'cpd',
  label: 'PMD CPD',
  unchecked: 'The copy-paste search',
};
const EMPTY_REPORT = [
  '<?xml version="1.0" encoding="UTF-8" standalone="no"?>',
  '<pmd-cpd xmlns="https://pmd-code.org/schema/cpd-report" version="1.0.0">',
  '</pmd-cpd>',
  '',
].join('\n');

const LEFT_TO_CPD = 3;

function leftToCpd(plan: CpdEnginePlan, reason: string, log: EngineLog | undefined): boolean {
  rmSync(plan.report, { force: true });
  writeFileSync(path.join(path.dirname(plan.report), CPD_ENGINE_LOG), `CPD runs: ${reason}\n`);
  log?.write(`nitpicker: the engine did not look for duplicates, PMD CPD does: ${reason}\n`);
  return false;
}

type NotChecked = {
  readonly reason: string;
  readonly log: EngineLog | undefined;
  readonly failed: boolean;
};

function notChecked(plan: CpdEnginePlan, { reason, log, failed }: NotChecked): true {
  const directory = path.dirname(plan.report);
  writeFileSync(plan.report, EMPTY_REPORT);
  writeFileSync(path.join(directory, CPD_ENGINE_LOG), `not checked: ${reason}\n`);
  writeEngineNotice(directory, noticeFor(CPD_STEP, reason, failed));
  log?.write(
    `nitpicker: the engine did not look for duplicates, and PMD CPD does not run: ${reason}\n`,
  );
  return true;
}

function clearedOutputs(plan: CpdEnginePlan): string {
  const directory = path.dirname(plan.report);
  const logFile = path.join(directory, CPD_ENGINE_LOG);
  rmSync(plan.report, { force: true });
  rmSync(logFile, { force: true });
  clearEngineNotice(directory, CPD_STEP.step);
  return logFile;
}

export function* cpdSteps(
  plan: CpdEnginePlan,
  environment: EngineEnvironment,
  log?: EngineLog,
): EngineSteps<boolean> {
  const logFile = clearedOutputs(plan);
  if (plan.directories.length === 0) {
    return false;
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    return notChecked(plan, { reason: NO_ENGINE_REASON, log, failed: false });
  }
  const { status, stderr } = yield {
    argumentList: ['cpd', '--report', plan.report, ...plan.directories],
    binary,
    environment,
  };
  const why = stderr.trim() === '' ? `exit status ${String(status)}` : stderr.trim();
  if (status === LEFT_TO_CPD) {
    return leftToCpd(plan, why, log);
  }
  if (status !== 0 || !existsSync(plan.report)) {
    return notChecked(plan, { reason: `the engine failed: ${why}`, log, failed: true });
  }
  writeFileSync(logFile, ENGINE_USED);
  return true;
}

export function cpdOnEngine(
  plan: CpdEnginePlan,
  environment: EngineEnvironment,
  { run, log }: EngineHooks = {},
): boolean {
  return runSteps(cpdSteps(plan, environment, log), run);
}
