import { readFileSync, writeFileSync } from 'node:fs';
import { textsOf } from '../../../../shared/values/readers.mts';
import { withGuardChecks } from '../checkstyle/checkstyle-config.mts';

export type RulesPlan = Readonly<Record<string, unknown>>;

function parsedPlan(file: string): unknown {
  try {
    return JSON.parse(
      readFileSync(file, 'utf8'),
      (_: string, value: unknown) => value ?? undefined,
    );
  } catch (error) {
    throw new TypeError(`${file} must hold a rule configuration plan object`, { cause: error });
  }
}

export function readPlan(file: string): RulesPlan {
  const plan = parsedPlan(file);
  if (typeof plan !== 'object' || plan === null || Array.isArray(plan)) {
    throw new TypeError(`${file} must hold a rule configuration plan object`);
  }
  return Object.fromEntries(Object.entries(plan));
}

export function planText(plan: RulesPlan, key: string): string {
  const value = plan[key];
  if (typeof value !== 'string') {
    throw new TypeError(`The rule configuration plan needs a string ${key}`);
  }
  return value;
}

export function writeCheckstyleGuards(plan: RulesPlan): void {
  writeFileSync(
    planText(plan, 'output'),
    withGuardChecks(readFileSync(planText(plan, 'source'), 'utf8'), textsOf(plan['files'])),
  );
}
