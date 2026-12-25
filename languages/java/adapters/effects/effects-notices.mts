import type { Finding } from '../../../../shared/values/findings.mts';
import type { EffectsReport } from './effects-types.mts';

export const EFFECTS_TOOL = 'effects';
const SKIPPED_RULE = 'effects-skipped-classes';
const DEGRADED_RULE = 'effects-degraded';
const CLASSPATH_RULE = 'effects-classpath-incomplete';
const UNAVAILABLE_RULE = 'effects-unavailable';
const MIN_UNRESOLVED = 3;
const UNRESOLVED_SHARE = 10;

function notice(rule: string, message: string): Finding[] {
  return [
    { tool: EFFECTS_TOOL, rule, path: '.', identity: rule, message, classification: 'descriptive' },
  ];
}

function skippedNotice({ skipped, unreadableLibraries }: EffectsReport): Finding[] {
  if (skipped === 0 && unreadableLibraries === 0) {
    return [];
  }
  return notice(
    SKIPPED_RULE,
    [
      `The effects engine could not read ${String(skipped)} class files of this module and`,
      `${String(unreadableLibraries)} library classes, so its rules did not check that code; class files`,
      'of a newer Java release than the engine reads are the usual cause: compile for an older release, or',
      'upgrade nitpicker.',
    ].join(' '),
  );
}

function degradedNotice({ degraded }: EffectsReport): Finding[] {
  const { oversizedMethods, timeBudgetExceeded } = degraded;
  if (oversizedMethods === 0 && !timeBudgetExceeded) {
    return [];
  }
  const reasons = [
    oversizedMethods === 0 ? undefined : `${String(oversizedMethods)} methods too large to analyze`,
    timeBudgetExceeded ? 'the time budget ran out' : undefined,
  ].filter((reason) => reason !== undefined);
  return notice(
    DEGRADED_RULE,
    `The effects engine skipped part of this module (${reasons.join(' and ')}), so its rules did not check that code; split the large methods, or set the effects option timeBudgetSeconds higher.`,
  );
}

function classpathNotice({ unresolved }: EffectsReport): Finding[] {
  const { supertypes, total } = unresolved;
  if (supertypes < MIN_UNRESOLVED || supertypes * UNRESOLVED_SHARE < total) {
    return [];
  }
  return notice(
    CLASSPATH_RULE,
    `The effects engine could not find ${String(supertypes)} of the ${String(total)} parent types of this module's classes on its classpath, so it may miss clients and entities behind them; make the module's compile classpath complete (run the build that resolves its dependencies).`,
  );
}

function unavailableNotice({ unavailable, failed }: EffectsReport): Finding[] {
  if (unavailable === undefined) {
    return [];
  }
  const found = notice(UNAVAILABLE_RULE, unavailable);
  return failed ? found.map((finding) => ({ ...finding, classification: 'tool-error' })) : found;
}

export function noticesOf(report: EffectsReport): Finding[] {
  return [
    ...skippedNotice(report),
    ...degradedNotice(report),
    ...classpathNotice(report),
    ...unavailableNotice(report),
  ];
}
