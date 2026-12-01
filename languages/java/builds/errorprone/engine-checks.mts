import PORTED_CHECKS from '../../gradle/errorprone/engine-checks.json' with { type: 'json' };
import {
  lombokTested,
  lombokVersions,
  ownClasses,
  ownPackages,
  processorPathEntries,
  runsLombok,
  TESTED_LOMBOK,
  type ArgumentSet,
} from './engine-arguments.mts';
import { NOT_DISABLEABLE, QUIET_AT_SUGGESTION, type CheckLevels } from './options/check-levels.mts';
import { optionReaders, unsupportedOption } from './options/project-options.mts';
import { runnerLevels } from './options/runner-levels.mts';
import { immutableInReach } from './skip/runner-checks.mts';
import { lombokMarksGenerated, processorKind } from '../spotbugs/spotbugs-lombok.mts';
import { marksGeneratedByDefault } from '../spotbugs/spotbugs-lombok-version.mts';
import { processorReason } from './processors/processor-sources.mts';

export { runsLombok };
export const NULL_AWAY = 'NullAway';
export const ENGINE_CHECKS: readonly string[] = [...PORTED_CHECKS, NULL_AWAY];

export type EngineChecks = {
  readonly checks: readonly string[];
  readonly packages: readonly string[];
};

const NONE: EngineChecks = { checks: [], packages: [] };
const TEST_ONLY = '--test-only';

export function testOnly(head: readonly string[]): boolean {
  return head.includes(TEST_ONLY);
}

/** The checks Error Prone's runner runs on the source set outside Lombok groups, undefined if it refuses its flags. */
export function sourceSetLevels(set: ArgumentSet): CheckLevels | undefined {
  return runnerLevels(set.head, {
    lombokUnsuppressed: false,
    immutableInReach: immutableInReach(set.head, set.sources),
  });
}

/**
 * Why a source set that runs Lombok cannot have its checks on the engine, if it cannot: another processor may rewrite
 * classes, or a `lombok.config` does not mark what Lombok writes, so the engine could not tell it from written code.
 */
function lombokReason(set: ArgumentSet, version: string | undefined): string | undefined {
  if (processorKind(processorPathEntries(set.head)) !== 'lombok') {
    return 'it runs Lombok next to an annotation processor that may rewrite classes';
  }
  return lombokMarksGenerated(set.sources, marksGeneratedByDefault(version))
    ? undefined
    : 'it runs Lombok under a lombok.config that does not mark what Lombok writes';
}

/** Why the source set stays whole on Error Prone and the engine runs none of its checks there, if it does. */
export function wholeReason(
  set: ArgumentSet,
  levels: CheckLevels | undefined = sourceSetLevels(set),
): string | undefined {
  const unsupported = unsupportedOption(set.head);
  if (unsupported !== undefined) {
    return `the project sets the Error Prone option ${unsupported}`;
  }
  if (levels === undefined) {
    return 'Error Prone refuses the project check levels';
  }
  const versions = lombokVersions(set.head);
  const untested = versions.find((version) => !lombokTested(version));
  if (untested !== undefined) {
    const { lowest, highest } = TESTED_LOMBOK;
    return `it runs Lombok ${untested}, outside the versions compared with Error Prone (${lowest} to ${highest})`;
  }
  return (
    (versions.length > 0 ? lombokReason(set, versions[0]) : undefined) ?? processorReason(set.head)
  );
}

function runsOnEngine(check: string, levels: CheckLevels): boolean {
  const level = levels.get(check);
  // A companion check at its default suggestion level reports nothing, so there is nothing for the engine to run.
  if (level === 'SUGGESTION' && QUIET_AT_SUGGESTION.includes(check)) {
    return false;
  }
  return level !== undefined && (level !== 'ERROR' || NOT_DISABLEABLE.has(check));
}

/**
 * The engine's checks that Error Prone's runner would run on the source set at warning level and without a project
 * option they read; NullAway only on main sources with own packages, and not where Lombok runs (the corpus ran with it off).
 */
export function engineChecksFor(
  set: ArgumentSet,
  levels: CheckLevels | undefined = sourceSetLevels(set),
): EngineChecks {
  if (levels === undefined || wholeReason(set, levels) !== undefined) {
    return NONE;
  }
  const readers = optionReaders(set.head);
  const packages = testOnly(set.head) ? [] : ownPackages(ownClasses(set.head));
  const checks = ENGINE_CHECKS.filter(
    (check) =>
      runsOnEngine(check, levels) &&
      !readers.has(check) &&
      (check !== NULL_AWAY || (packages.length > 0 && !runsLombok(set.head))),
  );
  return { checks, packages: checks.includes(NULL_AWAY) ? packages : [] };
}
