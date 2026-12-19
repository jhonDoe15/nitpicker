import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { generatedRoots, argumentSetOf, type ArgumentSet } from '../engine-arguments.mts';
import { sourceSetLevels, wholeReason, type EngineChecks } from '../engine-checks.mts';
import {
  diagnosticsOf as engineDiagnostics,
  type EngineDiagnostic,
} from '../engine-diagnostics.mts';
import type { SetSetting as Setting } from '../engine-sets.mts';
import type { CheckLevels } from '../options/check-levels.mts';
import { excludedFile } from '../options/project-options.mts';
import { lombokOff } from '../options/runner-levels.mts';
import { contextRoots, rewrittenOf } from '../processors/processor-sources.mts';
import {
  announceHandBacks,
  compilesHandBacks,
  withoutHandedBack,
} from '../skip/hand-back-plan.mts';
import { narrowedPlan } from '../skip/narrowed-flags.mts';
import { planRecord, wholeRecord } from '../skip/plan-record.mts';
import {
  handBackOf,
  joinedHandBacks,
  keptRows,
  lombokRewriteNotes,
  lombokRewritesOf,
  mayReportOf,
  recompiledHandBacks,
  survivingRows,
  unreadHandBacks,
  withoutFiles,
} from '../skip/plan-rows.mts';
import { lombokUnsuppressed } from '../skip/runner-checks.mts';
import {
  handBackChecks,
  plannedArguments,
  planLine,
  sourceSetPlan,
  type SourceSetPlan,
} from '../skip/source-set-plan.mts';
import type { EntryHolds } from '../../spotbugs/processors/processor-entries.mts';

export type Selected = EngineChecks &
  ArgumentSet & {
    readonly file: string;
    readonly remaining: readonly string[];
    readonly levels: CheckLevels;
  };

type Planned = {
  readonly set: ArgumentSet;
  readonly plan: SourceSetPlan;
  readonly levels: CheckLevels;
};

function announcePlan(
  file: string,
  planned: Planned & { name: string },
  setting: Setting,
): SourceSetPlan {
  const { set, name } = planned;
  const { plan, flags } = narrowedPlan(set.head, planned.plan, planned.levels);
  writeFileSync(file, plannedArguments(set, plan, flags));
  setting.records.push(planRecord(name, set, { plan, asked: planned.plan }));
  setting.log.write(planLine(name, set, plan));
  return plan;
}

export type EngineSet = {
  readonly set: ArgumentSet;
  readonly name: string;
  readonly levels: CheckLevels;
};

export function engineSetOf(
  file: string,
  setting: Setting,
  holds: EntryHolds,
): EngineSet | undefined {
  const text = new TextDecoder('utf-8', { fatal: true }).decode(readFileSync(file));
  const set = argumentSetOf(text);
  const name = path.basename(file, '.args');
  const levels = sourceSetLevels(set, holds);
  const whole = wholeReason(set, levels);
  if (whole !== undefined) {
    setting.log.write(`nitpicker: Error Prone compiles ${name} whole: ${whole}\n`);
    setting.records.push(wholeRecord(name, set.sources.length, whole));
  } else if (set.sources.length === 0) {
    setting.records.push(planRecord(name, set, { plan: { kind: 'none' } }));
  }
  return whole !== undefined || levels === undefined || set.sources.length === 0
    ? undefined
    : { set, name, levels };
}

function unreportedRoots(set: ArgumentSet): string[] {
  return [...generatedRoots(set.head), ...contextRoots(set.head, set.sources)];
}

function changedClass(report: unknown, { set, name }: EngineSet, setting: Setting): boolean {
  const [rewritten] = rewrittenOf(report);
  if (rewritten !== undefined) {
    const reason = `a class file does not match its source (${rewritten})`;
    setting.log.write(`nitpicker: Error Prone compiles ${name} whole: ${reason}\n`);
    setting.records.push(wholeRecord(name, set.sources.length, reason));
  }
  return rewritten !== undefined;
}

function loggedRewrites(
  report: unknown,
  { name, checks }: { name: string; checks: readonly string[] },
  setting: Setting,
): ReturnType<typeof lombokRewritesOf> {
  const [feature] = lombokRewriteNotes(report);
  const rewrites = lombokRewritesOf(report, checks);
  if (feature !== undefined) {
    const files = `${String(rewrites.size)} files of ${name}`;
    setting.log.write(
      `nitpicker: Error Prone checks ${files} where Lombok rewrites written code (${feature})\n`,
    );
  }
  return rewrites;
}

type Surviving = ReturnType<typeof survivingRows>;

type Decided = {
  readonly engineSet: EngineSet;
  readonly selected: Selected;
  readonly passes: Parameters<typeof survivingRows>[2];
  readonly mayReport: ReturnType<typeof withoutFiles>;
  readonly handedBack: ReturnType<typeof joinedHandBacks>;
};

function plannedDiagnostics(
  decided: Decided,
  { found, withCrashed }: Pick<Surviving, 'found' | 'withCrashed'>,
  setting: Setting,
): EngineDiagnostic[] {
  const { engineSet, selected, passes, mayReport, handedBack } = decided;
  const { set, name, levels } = engineSet;
  const { file, remaining } = selected;
  const kept = { lombokOff: passes.lombokOff, excluded: passes.excluded };
  const asked = sourceSetPlan(set, remaining, { mayReport });
  const back = handBackChecks(set, handedBack);
  if (asked.kind === 'none' && back.size > 0 && !compilesHandBacks(setting.environment)) {
    announceHandBacks(file, { set, name, back }, setting);
    const unhanded = withoutHandedBack(withCrashed, back);
    return engineDiagnostics(keptRows(unhanded, { set, plan: asked, ...kept }));
  }
  const plan = sourceSetPlan(set, remaining, { mayReport, handedBack });
  const run = announcePlan(file, { set, plan, levels, name }, setting);
  return engineDiagnostics(keptRows(found, { set, plan: run, ...kept }));
}

export function diagnosticsFrom(
  report: unknown,
  { engineSet, selected }: { engineSet: EngineSet; selected: Selected },
  setting: Setting,
): EngineDiagnostic[] {
  const { set, name } = engineSet;
  const { remaining } = selected;
  const unread = unreadHandBacks(report, selected.checks);
  if (changedClass(report, engineSet, setting)) {
    return [];
  }
  const passes = {
    unsuppressed: lombokUnsuppressed(set.sources),
    lombokOff: lombokOff(set.head, true),
    excluded: excludedFile(set.head),
  };
  const surviving = survivingRows(
    report,
    { selected: selected.checks, remaining, roots: unreportedRoots(set) },
    passes,
  );
  const { crashes, found } = surviving;
  const mayReport = withoutFiles(mayReportOf(report), unread);
  const handedBack = joinedHandBacks(
    joinedHandBacks(joinedHandBacks(handBackOf(report), unread), recompiledHandBacks(set, found)),
    joinedHandBacks(loggedRewrites(report, { name, checks: selected.checks }, setting), crashes),
  );
  return plannedDiagnostics(
    { engineSet, selected, passes, mayReport, handedBack },
    surviving,
    setting,
  );
}
