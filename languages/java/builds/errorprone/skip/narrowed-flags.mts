import { IMMUTABLE } from './runner-checks.mts';
import type { SourceSetPlan } from './source-set-plan.mts';
import {
  checksNamed,
  knownName,
  NOT_DISABLEABLE,
  type CheckLevels,
  type Severity,
} from '../options/check-levels.mts';
import { lombokOff, runnerLevels, type RunnerGroup } from '../options/runner-levels.mts';

const LEVEL_NAMES: Readonly<Record<Severity, string>> = {
  ERROR: 'ERROR',
  WARNING: 'WARN',
  SUGGESTION: 'DEFAULT',
};
const FIX_ROUNDS = 3;
const PLAIN: RunnerGroup = { lombokUnsuppressed: false, immutableInReach: true };
const LOMBOK: RunnerGroup = { lombokUnsuppressed: true, immutableInReach: true };

function fixes(now: CheckLevels, kept: ReadonlySet<string>, wanted: CheckLevels): string[] {
  const levels = [...kept].flatMap((check) => {
    const level = wanted.get(check);
    return level === undefined || now.get(check) === level
      ? []
      : [`-Xep:${check}:${LEVEL_NAMES[level]}`];
  });
  const off = [...now.keys()]
    .filter((check) => !(kept.has(check) || NOT_DISABLEABLE.has(check)))
    .map((check) => `-Xep:${check}:OFF`);
  return [...levels, ...off];
}

function lombokKeeps(
  head: readonly string[],
  flags: readonly string[],
  kept: ReadonlySet<string>,
): boolean {
  const now = runnerLevels(head, LOMBOK, flags);
  const off = lombokOff(head, true);
  return (
    now !== undefined &&
    [...now.keys()].every((check) => kept.has(check) || NOT_DISABLEABLE.has(check)) &&
    [...kept].every((check) => now.has(check) || off.includes(check) || !knownName(check))
  );
}

type Narrowing = {
  readonly head: readonly string[];
  readonly kept: ReadonlySet<string>;
  readonly wanted: CheckLevels;
};

function nextFlags(
  { head, kept, wanted }: Narrowing,
  flags: readonly string[],
): string[] | undefined {
  const now = runnerLevels(head, PLAIN, flags);
  const more = now === undefined ? undefined : fixes(now, kept, wanted);
  return more !== undefined && more.length === 0 && lombokKeeps(head, flags, kept)
    ? undefined
    : [...flags, ...(more ?? [])];
}

function settledFlags(narrowing: Narrowing): string[] | undefined {
  const attempts: string[][] = [[]];
  for (const flags of attempts) {
    const next = nextFlags(narrowing, flags);
    if (next === undefined) {
      return flags;
    }
    if (attempts.length <= FIX_ROUNDS) {
      attempts.push(next);
    }
  }
  return undefined;
}

function sharesName(check: string, kept: ReadonlySet<string>): boolean {
  return (
    checksNamed(check).some((named) => kept.has(named)) ||
    [...kept].some((named) => checksNamed(named).includes(check))
  );
}

function namedTogether(grown: ReadonlySet<string>, wanted: CheckLevels): ReadonlySet<string> {
  const rounds: ReadonlySet<string>[] = [grown];
  for (const current of rounds) {
    const sharing = [...wanted.keys()].filter((name) => sharesName(name, current));
    const next = new Set([...current, ...sharing]);
    if (next.size !== current.size) {
      rounds.push(next);
    }
  }
  return rounds.reduce((_, round) => round, grown);
}

function wholeRunFlags(wanted: CheckLevels): string[] {
  return wanted.has(IMMUTABLE) ? [] : [`-Xep:${IMMUTABLE}:OFF`];
}

type NarrowedRun = { readonly checks: readonly string[]; readonly flags: readonly string[] };

/**
 * The checks a narrowed Error Prone run keeps and the level flags that keep only them, each at the level the whole run
 * gives it. Turning a check off by name also turns off the checks that carry that name, so the flags are checked
 * against Error Prone's option rules and fixed until they settle. When they cannot settle on the planned checks, the
 * run also keeps the checks of the whole run that share a name with them. When even that cannot settle, it keeps
 * every check of the whole run, so the narrowed files get what a whole run gives them. A narrowed compile always
 * leaves Immutable on, so that run turns it off when the whole run does.
 */
export function narrowedRun(
  head: readonly string[],
  checks: readonly string[],
  wanted: CheckLevels,
): NarrowedRun {
  const planned = settledFlags({ head, kept: new Set(checks), wanted });
  if (planned !== undefined) {
    return { checks, flags: planned };
  }
  const grown = namedTogether(new Set(checks), wanted);
  const widened = settledFlags({ head, kept: grown, wanted });
  return widened === undefined
    ? {
        checks: [...new Set([...checks, ...wanted.keys()])].toSorted(),
        flags: wholeRunFlags(wanted),
      }
    : { checks: [...grown].toSorted(), flags: widened };
}

/** The plan Error Prone runs and its level flags: a narrowed plan's checks grow to what `narrowedRun` keeps. */
export function narrowedPlan(
  head: readonly string[],
  plan: SourceSetPlan,
  wanted: CheckLevels,
): { readonly plan: SourceSetPlan; readonly flags: readonly string[] } {
  if (plan.kind === 'none') {
    return { plan, flags: [] };
  }
  const { checks, flags } = narrowedRun(head, plan.checks, wanted);
  return { plan: { ...plan, checks }, flags };
}
