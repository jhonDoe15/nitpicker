import { writeFileSync } from 'node:fs';
import path from 'node:path';
import type { EngineLog } from '../../../../../shared/engine/engine-run.mts';
import { HAND_BACK_RULE, type EngineFinding } from '../../../../../shared/engine/engine-rows.mts';
import { messageOf } from '../../../../../shared/values/readers.mts';
import { engineReadsJdk } from '../../../../../shared/engine/engine-binary.mts';
import {
  NO_ENGINE_REASON,
  noJdkReason,
} from '../../../../../shared/engine/notices/engine-notices.mts';
import { loadFailure, type LoadCheck, type LoadCheckPlan } from './load/pmd-load-check.mts';
import type { EngineRule } from './pmd-rule-parts.mts';
import {
  wholeRunOnEngine,
  withMore,
  type EngineSplits,
  type Split,
  type SplitPlan,
} from './pmd-splits.mts';

type StopPlan = SplitPlan & LoadCheckPlan;
export type EngineStop = {
  readonly plan: StopPlan;
  readonly found: EngineSplits;
  readonly rules: readonly EngineRule[];
  readonly loadCheck: LoadCheck;
};

const SHOWN_HAND_BACKS = 3;

export const ENGINE_FALLBACK = 'pmd-engine-fallback.txt';

function logFallback(
  reportDir: string,
  log: EngineLog | undefined,
  reasons: readonly string[],
): void {
  const [first = '', ...more] = reasons;
  const line = `nitpicker: the engine did not run the PMD rules, PMD runs them: ${withMore(first, more.length)}\n`;
  log?.write(line);
  try {
    writeFileSync(path.join(reportDir, ENGINE_FALLBACK), line);
  } catch (error) {
    log?.write(`nitpicker: could not record the PMD engine fallback: ${messageOf(error)}\n`);
  }
}

/** Every ruleset for PMD, for a module the engine hands back; the reasons, if any, go to the log in one line. */
export function fellBack(
  { rulesets, reportDir }: { readonly rulesets: readonly string[]; readonly reportDir: string },
  log: EngineLog | undefined,
  reasons: readonly string[],
): string[] {
  if (reasons.length > 0) {
    logFallback(reportDir, log, reasons);
  }
  return [...rulesets];
}

function loadStop(
  plan: LoadCheckPlan,
  splits: ReadonlyMap<string, Split>,
  loadCheck: LoadCheck,
): readonly string[] | undefined {
  const touched = [...splits.values()].filter(({ vouched }) => vouched.size > 0);
  const failure =
    touched.length === 0
      ? undefined
      : loadFailure(
          plan,
          touched.map(({ file }) => file),
          loadCheck,
        );
  return failure === undefined ? undefined : [failure];
}

/**
 * What stops the engine from answering before it starts, once it is known to be there: the reasons to
 * log, an empty list to stay quiet (nothing for the engine to run), or undefined to go on.
 *
 * PMD drops a ruleset it rejects (an unknown property, priority 9, a bad pattern) and still runs the
 * others, with only stderr to say so. A rule the engine answers from such a file would report where PMD
 * reports nothing, so the rulesets are loaded by PMD first, with no file to check.
 */
export function stopBeforeEngine({
  plan,
  found,
  rules,
  loadCheck,
}: EngineStop): readonly string[] | undefined {
  return (
    projectStop(plan, found) ?? (rules.length === 0 ? [] : loadStop(plan, found.splits, loadCheck))
  );
}

/** The project's rulesets that keep every ruleset on PMD, wherever the engine stands; undefined when none. */
export function projectStop(
  plan: SplitPlan,
  { splits, unsplit }: EngineSplits,
): string[] | undefined {
  return unsplit.length > 0 || !wholeRunOnEngine(plan, splits)
    ? [...unsplit, ...[...splits.values()].flatMap((split) => split.reasons)]
    : undefined;
}

/** The rules the engine handed back, as one log reason; undefined when it answered every rule. */
export function handBackReason(rows: readonly EngineFinding[]): string | undefined {
  const names = [
    ...new Set(
      rows
        .filter(({ rule }) => rule === HAND_BACK_RULE)
        .flatMap(({ message }) => message.split(',').filter((name) => name !== '')),
    ),
  ];
  const shown = names.slice(0, SHOWN_HAND_BACKS).join(', ');
  return names.length === 0
    ? undefined
    : `the engine handed back ${withMore(shown, Math.max(0, names.length - SHOWN_HAND_BACKS))}`;
}

export function unavailableReason(
  plan: { readonly javaHome: string },
  binary: string | undefined,
): string | undefined {
  if (binary === undefined) {
    return NO_ENGINE_REASON;
  }
  return engineReadsJdk(plan.javaHome) ? undefined : noJdkReason(plan.javaHome);
}
