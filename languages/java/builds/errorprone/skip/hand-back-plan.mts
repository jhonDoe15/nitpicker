import type { EngineEnvironment } from '../../../../../shared/engine/engine-run.mts';
import { writeFileSync } from 'node:fs';
import type { ArgumentSet } from '../engine-arguments.mts';
import type { SetSetting } from '../engine-sets.mts';
import { planRecord, type PlanRecord } from './plan-record.mts';
import { plannedArguments, planLine } from './source-set-plan.mts';

export const HAND_BACKS_SWITCH = 'NITPICKER_ERRORPRONE_HAND_BACKS';
const COMPILE = 'compile';
export const HANDED_BACK_REASON =
  'the engine cannot check these files exactly for the checks named, and Error Prone does not start for them';

/** Whether Error Prone still compiles the files the engine hands back (`NITPICKER_ERRORPRONE_HAND_BACKS=compile`). */
export function compilesHandBacks(environment: EngineEnvironment): boolean {
  return environment[HAND_BACKS_SWITCH] === COMPILE;
}

/** The rows without those of a check in a file the engine handed it back for: the engine cannot answer them exactly. */
export function withoutHandedBack<Row extends { readonly rule: string; readonly file: string }>(
  rows: readonly Row[],
  back: ReadonlyMap<string, readonly string[]>,
): Row[] {
  return rows.filter(({ rule, file }) => !(back.get(file) ?? []).includes(rule));
}

/** The record of a source set where Error Prone does not start although the engine handed files back. */
export function handBackRecord(
  name: string,
  set: ArgumentSet,
  back: ReadonlyMap<string, readonly string[]>,
): PlanRecord {
  return {
    set: name,
    plan: 'none',
    reason: HANDED_BACK_REASON,
    files: 0,
    of: set.sources.length,
    checks: [],
    handedBack: [...back].map(([file, checks]) => ({ file, checks })),
  };
}

/** One line for the log: the files of the source set that no Error Prone check looked at for the checks handed back. */
export function handBackLine(name: string, back: ReadonlyMap<string, readonly string[]>): string {
  const checks = new Set([...back.values()].flat());
  return (
    `nitpicker: Error Prone does not compile ${name}: the engine handed back ${String(back.size)} files for ` +
    `${String(checks.size)} checks, which are not checked there\n`
  );
}

type HandBacks = {
  readonly set: ArgumentSet;
  readonly name: string;
  readonly back: ReadonlyMap<string, readonly string[]>;
};

/**
 * Writes the arguments file with no sources for Error Prone, and the record and log line of the source set: that the
 * engine ran every check, or the files it handed back that no check looked at.
 */
export function announceHandBacks(
  file: string,
  { set, name, back }: HandBacks,
  setting: SetSetting,
): void {
  writeFileSync(file, plannedArguments(set, { kind: 'none' }, []));
  if (back.size === 0) {
    setting.records.push(planRecord(name, set, { kind: 'none' }));
    setting.log.write(planLine(name, set, { kind: 'none' }));
    return;
  }
  setting.records.push(handBackRecord(name, set, back));
  setting.log.write(handBackLine(name, back));
}
