import CHECKS from '../../../../gradle/errorprone/checks.json' with { type: 'json' };

const OFF = new Set([...CHECKS.defaultOff, ...CHECKS.disable]);

export const ENABLED_CHECKS: readonly string[] = CHECKS.reviewedChecks.filter(
  (check) => !OFF.has(check),
);
