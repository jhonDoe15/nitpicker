import { readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { argumentSetOf, type ArgumentSet } from '../engine-arguments.mts';
import type { SourceSetPlan } from './source-set-plan.mts';

/** The plan of one arguments file as plain data, with the reason Error Prone does or does not start there. */
export type PlanRecord = {
  readonly set: string;
  readonly plan: 'none' | 'narrowed' | 'whole';
  readonly reason: string;
  readonly files: number;
  readonly of: number;
  readonly checks: readonly string[];
  readonly planned?: readonly string[];
  readonly handedBack?: readonly { readonly file: string; readonly checks: readonly string[] }[];
};

const NO_CHECK_NEEDED = 'the engine ran every check that can report there';

/** The record for a source set that stays whole on Error Prone, with the reason the engine ran nothing there. */
export function wholeRecord(set: string, sources: number, reason: string): PlanRecord {
  return { set, plan: 'whole', reason, files: sources, of: sources, checks: ['*'] };
}

/**
 * The record for the plan the engine's answer gave: none, or narrowed to files and the sorted checks. When Error Prone
 * runs more checks than were `asked`, because no level flags keep only those, `planned` names the asked ones.
 */
export function planRecord(
  name: string,
  set: ArgumentSet,
  { plan, asked = plan }: { readonly plan: SourceSetPlan; readonly asked?: SourceSetPlan },
): PlanRecord {
  const of = set.sources.length;
  if (plan.kind === 'none') {
    return { set: name, plan: 'none', reason: NO_CHECK_NEEDED, files: 0, of, checks: [] };
  }
  const checks = plan.checks.toSorted();
  const files = plan.files.length;
  const record: PlanRecord = {
    set: name,
    plan: 'narrowed',
    reason: checks.join(', '),
    files,
    of,
    checks,
  };
  const planned = asked.kind === 'narrowed' ? asked.checks.toSorted() : checks;
  return checks.every((check) => planned.includes(check)) ? record : { ...record, planned };
}

/** The record of an arguments file that stays whole for a reason found before its sources could be read. */
export function wholeRecordOfFile(file: string, reason: string): PlanRecord {
  const name = path.basename(file, '.args');
  const readable = statSync(file, { throwIfNoEntry: false })?.isFile() === true;
  const sources = readable ? argumentSetOf(readFileSync(file, 'utf8')).sources.length : 0;
  return wholeRecord(name, sources, reason);
}
